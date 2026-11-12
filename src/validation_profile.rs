//! Opt-in validation diagnostics, independent of simulation profiling and saved state.
use serde::Serialize;
use serde_json::{json, Value};
use std::{cell::RefCell, collections::BTreeMap, marker::PhantomData, rc::Rc, time::Instant};

#[derive(Default, Serialize)]
struct Row {
    calls: u64,
    seconds: f64,
}
#[derive(Default, Serialize)]
struct Run {
    components: BTreeMap<&'static str, Row>,
    counters: BTreeMap<&'static str, u64>,
    counters_saturated: bool,
}
#[derive(Default)]
struct State {
    generation: u64,
    active: Option<Run>,
}
thread_local! { static PROFILE: RefCell<State> = RefCell::new(State::default()); }

/// One optional diagnostic run on this execution thread. Errors/unwinding reset it.
#[must_use]
struct Session {
    generation: u64,
    finished: bool,
    thread: PhantomData<Rc<()>>,
}
impl Session {
    fn start() -> crate::Result<Self> {
        PROFILE.with(|cell| {
            let mut state = cell.borrow_mut();
            if state.active.is_some() {
                return Err("Validation profiling is already active on this thread".into());
            }
            state.generation = state
                .generation
                .checked_add(1)
                .ok_or("Validation profile generation exhausted")?;
            state.active = Some(Run::default());
            Ok(Self {
                generation: state.generation,
                finished: false,
                thread: PhantomData,
            })
        })
    }
    /// Finish after all measured guards have left scope. Times are inclusive;
    /// nested rows overlap and must not be summed into end-to-end elapsed time.
    fn finish(mut self) -> Run {
        let rows = PROFILE.with(|cell| {
            let mut state = cell.borrow_mut();
            if state.generation == self.generation {
                state.active.take().unwrap_or_default()
            } else {
                Run::default()
            }
        });
        self.finished = true;
        rows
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
    generation: u64,
    started: Instant,
    thread: PhantomData<Rc<()>>,
}
/// Disabled calls do not read the clock or allocate a diagnostic row.
pub fn scope(name: &'static str) -> Option<Scope> {
    PROFILE.with(|cell| {
        let state = cell.borrow();
        state.active.as_ref().map(|_| Scope {
            name,
            generation: state.generation,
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
            }
        });
    }
}

/// Fixed phase keys keep long-run diagnostics bounded.
#[derive(Clone, Copy)]
pub enum Phase {
    Initial,
    Checkpoint,
    Final,
}
impl Phase {
    fn name(self) -> &'static str {
        match self {
            Self::Initial => "initial",
            Self::Checkpoint => "checkpoint",
            Self::Final => "final",
        }
    }
}
#[derive(Default, Serialize)]
struct PhaseData {
    calls: u64,
    seconds: f64,
    #[serde(flatten)]
    run: Run,
}
/// Aggregates completed validation invocations; inactive between those calls.
/// Independent TLS permits checkpoint checks inside a function-profile session.
pub struct Report {
    enabled: bool,
    phases: BTreeMap<&'static str, PhaseData>,
}
fn add_count(dst: &mut u64, value: u64, saturated: &mut bool) {
    match dst.checked_add(value) {
        Some(n) => *dst = n,
        None => {
            *dst = u64::MAX;
            *saturated = true;
        }
    }
}
impl Report {
    pub fn new(enabled: bool) -> Self {
        Self {
            enabled,
            phases: BTreeMap::new(),
        }
    }
    /// Disabled mode executes the original check with no clocks or row allocations.
    /// A panic drops the session before unwinding; errors returned by the check
    /// are observations too, not automatically successful validations.
    pub fn measure<T>(&mut self, phase: Phase, check: impl FnOnce() -> T) -> crate::Result<T> {
        if !self.enabled {
            return Ok(check());
        }
        let session = Session::start()?;
        let started = Instant::now();
        let result = check();
        let seconds = started.elapsed().as_secs_f64();
        let run = session.finish();
        let data = self.phases.entry(phase.name()).or_default();
        let saturated = &mut data.run.counters_saturated;
        *saturated |= run.counters_saturated;
        add_count(&mut data.calls, 1, saturated);
        data.seconds += seconds;
        for (name, row) in run.components {
            let into = data.run.components.entry(name).or_default();
            add_count(&mut into.calls, row.calls, saturated);
            into.seconds += row.seconds;
        }
        for (name, value) in run.counters {
            add_count(data.run.counters.entry(name).or_default(), value, saturated);
        }
        Ok(result)
    }
    pub fn finish(self) -> Value {
        if !self.enabled {
            return json!({"enabled":false,"phases":{}});
        }
        json!({"enabled":true,"format_version":1,
            "scope":"initial/checkpoint/final validation invocations; inclusive nested component times overlap; decode counters count operations, not unique blocks",
            "phases":self.phases})
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn disabled_is_lazy_and_nested_times_and_counters_are_bounded() {
        let called = std::cell::Cell::new(false);
        counts(|| {
            called.set(true);
            [("disabled", 1)]
        });
        assert!(!called.get());
        assert!(scope("disabled").is_none());
        let mut off = Report::new(false);
        assert_eq!(off.measure(Phase::Initial, || 17).unwrap(), 17);
        assert_eq!(off.finish(), json!({"enabled":false,"phases":{}}));
        let mut report = Report::new(true);
        for _ in 0..2 {
            report
                .measure(Phase::Checkpoint, || {
                    let _outer = scope("outer");
                    {
                        let _inner = scope("inner");
                        counts(|| [("rows", 2), ("large", u64::MAX)]);
                    }
                })
                .unwrap();
        }
        let v = report.finish();
        let p = &v["phases"]["checkpoint"];
        assert_eq!(p["calls"], 2);
        assert_eq!(p["components"]["outer"]["calls"], 2);
        assert_eq!(p["components"]["inner"]["calls"], 2);
        assert!(
            p["components"]["outer"]["seconds"].as_f64().unwrap()
                >= p["components"]["inner"]["seconds"].as_f64().unwrap()
        );
        assert_eq!(p["counters"]["rows"], 4);
        assert_eq!(p["counters_saturated"], true);
        assert_eq!(p["counters"]["large"].as_u64(), Some(u64::MAX));
    }
    #[test]
    fn unwind_nested_rejection_late_guards_and_threads_do_not_leak() {
        let mut report = Report::new(true);
        let mut late = None;
        report
            .measure(Phase::Initial, || {
                late = scope("late");
                assert!(Report::new(true).measure(Phase::Final, || ()).is_err());
                assert!(std::thread::spawn(|| scope("other thread").is_none())
                    .join()
                    .unwrap());
            })
            .unwrap();
        report
            .measure(Phase::Final, || {
                drop(late.take());
                let _guard = scope("current");
            })
            .unwrap();
        let v = report.finish();
        assert!(v["phases"]["final"]["components"].get("late").is_none());
        assert_eq!(v["phases"]["final"]["components"]["current"]["calls"], 1);
        let failed = std::panic::catch_unwind(|| {
            Report::new(true)
                .measure(Phase::Initial, || {
                    let _s = scope("panic");
                    panic!("test failure")
                })
                .unwrap();
        });
        assert!(failed.is_err());
        let mut fresh = Report::new(true);
        fresh.measure(Phase::Initial, || ()).unwrap();
        assert_eq!(fresh.finish()["phases"]["initial"]["components"], json!({}));
        // Counters from a retired invocation cannot contaminate its replacement.
        let run = Session::start().unwrap();
        let mut replacement = None;
        counts(|| {
            run.finish();
            replacement = Some(Session::start().unwrap());
            [("retired", 1)]
        });
        assert!(replacement.unwrap().finish().counters.is_empty());
    }
    #[test]
    fn decode_observes_real_integrity_work_and_remains_independent_of_simulation() {
        let block = crate::codec::pack(&[json!({"id":1}), json!({"id":2})]).unwrap();
        let original = block.clone();
        let simulation = crate::profiling::Session::start().unwrap();
        let mut report = Report::new(true);
        report
            .measure(Phase::Initial, || {
                assert_eq!(crate::codec::decode(&block, 10).unwrap().len(), 2);
                let mut bad = block.clone();
                bad["sha256"] = json!("bad");
                assert!(crate::codec::decode(&bad, 10).is_err());
            })
            .unwrap();
        // Outside a validation invocation, decoding is deliberately not counted.
        crate::codec::decode(&block, 10).unwrap();
        let p = report.finish();
        let c = &p["phases"]["initial"]["counters"];
        assert_eq!(c["archive.decode_attempts"], 2);
        assert_eq!(c["archive.decoded_blocks"], 1);
        assert_eq!(c["archive.decoded_rows"], 2);
        assert_eq!(c["archive.decoded_json_bytes"], block["bytes"]);
        assert_eq!(
            p["phases"]["initial"]["components"]["codec.decode"]["calls"],
            2
        );
        assert_eq!(simulation.finish()["components"], json!({}));
        assert_eq!(block, original);
    }
}
