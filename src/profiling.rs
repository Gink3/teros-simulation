//! Optional thread-local internal timings, entirely outside persisted world state.
use serde::Serialize;
use serde_json::{json, Value};
use std::{cell::RefCell, collections::BTreeMap, marker::PhantomData, rc::Rc, time::Instant};

#[derive(Default, Serialize)]
struct Row {
    calls: u64,
    seconds: f64,
}

const EDGE_LIMIT: usize = 1024;
const DEPTH_LIMIT: usize = 64;
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Parent {
    Root,
    Scope(&'static str),
    Untracked,
}
#[derive(Clone, Copy)]
struct TraceStamp {
    frame: Option<u64>,
    parent: Parent,
}
struct Callers {
    edges: BTreeMap<(Parent, &'static str), Row>,
    frames: Vec<(u64, &'static str)>,
    next_frame: u64,
    untracked_active: u64,
    max_active: u64,
    dropped_edges: u64,
    untracked_frames: u64,
    saturated: bool,
    edge_limit: usize,
    depth_limit: usize,
}
impl Default for Callers {
    fn default() -> Self {
        Self {
            edges: BTreeMap::new(),
            frames: Vec::new(),
            next_frame: 0,
            untracked_active: 0,
            max_active: 0,
            dropped_edges: 0,
            untracked_frames: 0,
            saturated: false,
            edge_limit: EDGE_LIMIT,
            depth_limit: DEPTH_LIMIT,
        }
    }
}
fn increment(value: &mut u64, saturated: &mut bool) {
    match value.checked_add(1) {
        Some(n) => *value = n,
        None => {
            *value = u64::MAX;
            *saturated = true;
        }
    }
}
impl Callers {
    fn enter(&mut self, name: &'static str) -> TraceStamp {
        let parent = if self.untracked_active > 0 {
            Parent::Untracked
        } else {
            self.frames
                .last()
                .map_or(Parent::Root, |(_, name)| Parent::Scope(name))
        };
        let next = self.next_frame.checked_add(1);
        let frame =
            if self.untracked_active == 0 && self.frames.len() < self.depth_limit && next.is_some()
            {
                self.next_frame = next.unwrap();
                self.frames.push((self.next_frame, name));
                Some(self.next_frame)
            } else {
                increment(&mut self.untracked_active, &mut self.saturated);
                increment(&mut self.untracked_frames, &mut self.saturated);
                None
            };
        self.max_active = self
            .max_active
            .max((self.frames.len() as u64).saturating_add(self.untracked_active));
        TraceStamp { frame, parent }
    }
    fn leave(&mut self, stamp: TraceStamp, name: &'static str, seconds: f64) {
        if let Some(id) = stamp.frame {
            // Guards may leave out of order. Remove their own frame rather than
            // accidentally popping another guard or retaining a dead parent.
            if let Some(pos) = self.frames.iter().position(|(n, _)| *n == id) {
                self.frames.remove(pos);
            }
        } else {
            self.untracked_active = self.untracked_active.saturating_sub(1);
        }
        let key = (stamp.parent, name);
        if !self.edges.contains_key(&key) && self.edges.len() >= self.edge_limit {
            increment(&mut self.dropped_edges, &mut self.saturated);
            return;
        }
        let row = self.edges.entry(key).or_default();
        increment(&mut row.calls, &mut self.saturated);
        row.seconds += seconds;
    }
    fn report(&self) -> Value {
        let edges:Vec<_>=self.edges.iter().map(|((parent,callee),row)| {
            let (caller,kind)=match parent {Parent::Root=>(None,"root"),Parent::Scope(n)=>(Some(*n),"scope"),Parent::Untracked=>(None,"untracked")};
            json!({"caller":caller,"caller_kind":kind,"callee":callee,"calls":row.calls,"seconds":row.seconds})
        }).collect();
        json!({"enabled":true,"scope":"nearest active instrumented scope at entry; inclusive elapsed times overlap; not a complete program call graph",
            "edges":edges,"edge_limit":self.edge_limit,"depth_limit":self.depth_limit,
            "dropped_edge_observations":self.dropped_edges,"untracked_frames":self.untracked_frames,
            "max_active_scopes":self.max_active,"unfinished_scopes":(self.frames.len() as u64).saturating_add(self.untracked_active),
            "counters_saturated":self.saturated,"frame_ids_exhausted":self.next_frame==u64::MAX,
            "edge_payload_bytes":self.edges.len()*std::mem::size_of::<((Parent,&'static str),Row)>(),
            "stack_capacity_bytes":self.frames.capacity()*std::mem::size_of::<(u64,&'static str)>(),
            "memory_scope":"edge/stack payload only; excludes map/allocator overhead and report serialization"})
    }
}

#[derive(Default)]
struct Run {
    components: BTreeMap<&'static str, Row>,
    counters: BTreeMap<&'static str, u64>,
    counters_saturated: bool,
    callers: Option<Callers>,
}
#[derive(Default)]
struct State {
    generation: u64,
    active: Option<Run>,
}
thread_local! { static PROFILE: RefCell<State> = RefCell::new(State::default()); }

/// One optional diagnostic run on this execution thread. Errors/unwinding reset it.
#[must_use]
pub struct Session {
    generation: u64,
    finished: bool,
    thread: PhantomData<Rc<()>>,
}
impl Session {
    pub fn start() -> crate::Result<Self> {
        Self::start_with_callers(false)
    }
    /// Caller tracing is an additional diagnostic; default sessions allocate no
    /// trace stack/edges and retain their original report shape.
    pub fn start_with_callers(enabled: bool) -> crate::Result<Self> {
        PROFILE.with(|cell| {
            let mut state = cell.borrow_mut();
            if state.active.is_some() {
                return Err("Internal function profiling is already active on this thread".into());
            }
            state.generation = state
                .generation
                .checked_add(1)
                .ok_or("Function profile generation exhausted")?;
            state.active = Some(Run {
                callers: enabled.then(Callers::default),
                ..Run::default()
            });
            Ok(Self {
                generation: state.generation,
                finished: false,
                thread: PhantomData,
            })
        })
    }
    /// Finish after all measured guards have left scope. Times are inclusive;
    /// nested rows overlap and must not be summed into end-to-end elapsed time.
    pub fn finish(mut self) -> Value {
        let rows = PROFILE.with(|cell| {
            let mut state = cell.borrow_mut();
            if state.generation == self.generation {
                state.active.take().unwrap_or_default()
            } else {
                Run::default()
            }
        });
        self.finished = true;
        let callers = rows.callers.as_ref().map(Callers::report);
        let mut report = json!({"enabled":true,"scope":"inclusive elapsed seconds; nested components overlap; simulation only","components":rows.components,"counters":rows.counters,"counters_saturated":rows.counters_saturated,"counter_scope":["shared resident decision records and cache hits","frontier choice evaluations","action lease checks"]});
        if let Some(callers) = callers {
            report["callers"] = callers;
        }
        report
    }
}
impl Drop for Session {
    fn drop(&mut self) {
        if self.finished {
            return;
        }
        PROFILE.with(|cell| {
            let mut state = cell.borrow_mut();
            if state.generation == self.generation {
                state.active = None;
            }
        });
    }
}
/// Record a bounded batch of observations in the current diagnostic run.
/// Disabled mode does not evaluate the closure, read clocks or allocate rows.
/// A closure that changes sessions cannot write into the replacement run.
pub fn counts<const N: usize>(observe: impl FnOnce() -> [(&'static str, u64); N]) {
    let generation = PROFILE.with(|cell| {
        let state = cell.borrow();
        state.active.as_ref().map(|_| state.generation)
    });
    let Some(generation) = generation else { return };
    let values = observe();
    PROFILE.with(|cell| {
        let mut state = cell.borrow_mut();
        if state.generation != generation {
            return;
        }
        if let Some(run) = state.active.as_mut() {
            for (name, amount) in values {
                let counter = run.counters.entry(name).or_default();
                match counter.checked_add(amount) {
                    Some(value) => *counter = value,
                    None => {
                        *counter = u64::MAX;
                        run.counters_saturated = true;
                    }
                }
            }
        }
    });
}

#[must_use]
pub struct Scope {
    name: &'static str,
    trace: Option<TraceStamp>,
    generation: u64,
    started: Instant,
    thread: PhantomData<Rc<()>>,
}
/// Disabled calls do not read the clock or allocate a diagnostic row.
pub fn scope(name: &'static str) -> Option<Scope> {
    PROFILE.with(|cell| {
        let mut state = cell.borrow_mut();
        let generation = state.generation;
        let run = state.active.as_mut()?;
        let trace = run.callers.as_mut().map(|callers| callers.enter(name));
        Some(Scope {
            name,
            trace,
            generation,
            started: Instant::now(),
            thread: PhantomData,
        })
    })
}
impl Drop for Scope {
    fn drop(&mut self) {
        let seconds = self.started.elapsed().as_secs_f64();
        PROFILE.with(|cell| {
            let mut state = cell.borrow_mut();
            if state.generation != self.generation {
                return;
            }
            if let Some(rows) = state.active.as_mut() {
                let row = rows.components.entry(self.name).or_default();
                row.calls += 1;
                row.seconds += seconds;
                if let (Some(trace), Some(callers)) = (self.trace, rows.callers.as_mut()) {
                    callers.leave(trace, self.name, seconds);
                }
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn disabled_nested_scopes_and_dropped_sessions_do_not_leak() {
        assert!(scope("disabled").is_none());
        let run = Session::start().unwrap();
        assert!(Session::start().is_err());
        {
            let _outer = scope("outer");
            {
                let _inner = scope("inner");
            }
        }
        let report = run.finish();
        assert_eq!(report["components"]["outer"]["calls"], 1);
        assert_eq!(report["components"]["inner"]["calls"], 1);
        assert!(
            report["components"]["outer"]["seconds"].as_f64().unwrap()
                >= report["components"]["inner"]["seconds"].as_f64().unwrap()
        );
        assert!(scope("disabled again").is_none());
        {
            let _run = Session::start().unwrap();
            let _guard = scope("aborted");
        }
        let run = Session::start().unwrap();
        assert_eq!(run.finish()["components"], json!({}));
    }
    #[test]
    fn a_guard_cannot_write_into_a_later_run_or_another_thread() {
        let first = Session::start().unwrap();
        let guard = scope("unfinished");
        first.finish();
        let second = Session::start().unwrap();
        drop(guard);
        std::thread::spawn(|| {
            assert!(scope("other thread").is_none());
            let run = Session::start().unwrap();
            {
                let _guard = scope("separate");
            }
            assert_eq!(run.finish()["components"]["separate"]["calls"], 1);
        })
        .join()
        .unwrap();
        assert_eq!(second.finish()["components"], json!({}));
    }
    #[test]
    fn counters_are_lazy_bounded_and_isolated_from_replacement_sessions() {
        let called = std::cell::Cell::new(false);
        counts(|| {
            called.set(true);
            [("disabled", 1)]
        });
        assert!(!called.get());
        let run = Session::start().unwrap();
        counts(|| [("observations", 2), ("known_zero", 0)]);
        counts(|| [("observations", 3), ("large", u64::MAX)]);
        counts(|| [("large", 1)]);
        let report = run.finish();
        assert_eq!(report["counters"]["observations"], 5);
        assert_eq!(report["counters"]["known_zero"], 0);
        assert_eq!(report["counters"]["large"].as_u64(), Some(u64::MAX));
        assert_eq!(report["counters_saturated"], true);
        let first = Session::start().unwrap();
        let mut replacement = None;
        counts(|| {
            first.finish();
            replacement = Some(Session::start().unwrap());
            [("old_run", 1)]
        });
        let report = replacement.unwrap().finish();
        assert_eq!(report["counters"], json!({}));
        assert_eq!(report["counters_saturated"], false);
        std::thread::spawn(|| {
            counts(|| [("outside", 1)]);
            assert_eq!(Session::start().unwrap().finish()["counters"], json!({}));
        })
        .join()
        .unwrap();
    }

    fn edge<'a>(r: &'a Value, caller: Option<&str>, callee: &str) -> &'a Value {
        r["callers"]["edges"]
            .as_array()
            .unwrap()
            .iter()
            .find(|row| row["caller"].as_str() == caller && row["callee"] == callee)
            .unwrap()
    }
    #[test]
    fn callers_account_for_finished_scopes_and_preserve_out_of_order_guards() {
        assert!(Session::start().unwrap().finish().get("callers").is_none());
        let run = Session::start_with_callers(true).unwrap();
        let outer = scope("outer");
        let inner = scope("inner");
        drop(outer);
        {
            let _leaf = scope("leaf");
        }
        drop(inner);
        {
            let _root = scope("root");
        }
        let r = run.finish();
        assert_eq!(edge(&r, None, "outer")["caller_kind"], "root");
        assert_eq!(edge(&r, Some("outer"), "inner")["calls"], 1);
        assert_eq!(edge(&r, Some("inner"), "leaf")["calls"], 1);
        assert_eq!(edge(&r, None, "root")["caller_kind"], "root");
        for (name, component) in r["components"].as_object().unwrap() {
            let rows: Vec<_> = r["callers"]["edges"]
                .as_array()
                .unwrap()
                .iter()
                .filter(|v| v["callee"] == *name)
                .collect();
            assert_eq!(
                rows.iter()
                    .map(|v| v["calls"].as_u64().unwrap())
                    .sum::<u64>(),
                component["calls"].as_u64().unwrap()
            );
            let seconds = rows
                .iter()
                .map(|v| v["seconds"].as_f64().unwrap())
                .sum::<f64>();
            assert!((seconds - component["seconds"].as_f64().unwrap()).abs() < 1e-9);
        }
        assert_eq!(r["callers"]["unfinished_scopes"], 0);
        assert_eq!(r["callers"]["dropped_edge_observations"], 0);
        assert_eq!(r["callers"]["untracked_frames"], 0);
    }
    #[test]
    fn caller_limits_remain_balanced_and_never_invent_a_truncated_parent() {
        let run = Session::start_with_callers(true).unwrap();
        PROFILE.with(|cell| {
            let mut s = cell.borrow_mut();
            let trace = s.active.as_mut().unwrap().callers.as_mut().unwrap();
            trace.edge_limit = 2;
            trace.depth_limit = 2;
        });
        {
            let _a = scope("a");
            let _b = scope("b");
            let _c = scope("c");
            let _d = scope("d");
        }
        let r = run.finish();
        assert_eq!(r["callers"]["edges"].as_array().unwrap().len(), 2);
        assert_eq!(r["callers"]["dropped_edge_observations"], 2);
        assert_eq!(r["callers"]["untracked_frames"], 2);
        assert_eq!(r["callers"]["max_active_scopes"], 4);
        assert_eq!(r["callers"]["unfinished_scopes"], 0);
        assert_eq!(edge(&r, None, "d")["caller_kind"], "untracked");
        assert_eq!(edge(&r, Some("b"), "c")["caller_kind"], "scope");
        let run = Session::start_with_callers(true).unwrap();
        PROFILE.with(|cell| {
            let mut s = cell.borrow_mut();
            let trace = s.active.as_mut().unwrap().callers.as_mut().unwrap();
            trace.next_frame = u64::MAX;
            trace.edge_limit = 0;
            trace.dropped_edges = u64::MAX;
        });
        {
            let _a = scope("exhausted");
        }
        let r = run.finish();
        assert_eq!(r["callers"]["counters_saturated"], true);
        assert_eq!(r["callers"]["frame_ids_exhausted"], true);
        assert_eq!(r["callers"]["unfinished_scopes"], 0);
    }
    #[test]
    fn caller_trace_isolated_from_late_guards_threads_and_panics() {
        let old = Session::start_with_callers(true).unwrap();
        let late = scope("late");
        assert_eq!(old.finish()["callers"]["unfinished_scopes"], 1);
        let run = Session::start_with_callers(true).unwrap();
        let current = scope("current");
        drop(late);
        {
            let _child = scope("child");
        }
        std::thread::spawn(|| {
            assert!(scope("disabled").is_none());
            let run = Session::start_with_callers(true).unwrap();
            {
                let _s = scope("thread");
            }
            let r = run.finish();
            assert_eq!(edge(&r, None, "thread")["caller_kind"], "root");
        })
        .join()
        .unwrap();
        drop(current);
        let r = run.finish();
        assert_eq!(edge(&r, Some("current"), "child")["calls"], 1);
        assert_eq!(r["callers"]["unfinished_scopes"], 0);
        assert!(r["components"].get("late").is_none());
        let panic = std::panic::catch_unwind(|| {
            let _run = Session::start_with_callers(true).unwrap();
            let _s = scope("panic");
            panic!("test unwind");
        });
        assert!(panic.is_err());
        assert!(scope("outside").is_none());
        let r = Session::start_with_callers(true).unwrap().finish();
        assert_eq!(r["components"], json!({}));
        assert_eq!(r["callers"]["edges"], json!([]));
    }
}
