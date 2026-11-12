//! Optional thread-local internal timings, entirely outside persisted world state.
use serde::Serialize;
use serde_json::{json, Value};
use std::{cell::RefCell, collections::BTreeMap, marker::PhantomData, rc::Rc, time::Instant};

#[derive(Default, Serialize)]
struct Row {
    calls: u64,
    seconds: f64,
}
#[derive(Default)]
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
pub struct Session {
    generation: u64,
    finished: bool,
    thread: PhantomData<Rc<()>>,
}
impl Session {
    pub fn start() -> crate::Result<Self> {
        PROFILE.with(|cell| {
            let mut state = cell.borrow_mut();
            if state.active.is_some() {
                return Err("Internal function profiling is already active on this thread".into());
            }
            state.generation = state
                .generation
                .checked_add(1)
                .ok_or("Function profile generation exhausted")?;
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
        json!({"enabled":true,"scope":"inclusive elapsed seconds; nested components overlap; simulation only","components":rows.components,"counters":rows.counters,"counters_saturated":rows.counters_saturated,"counter_scope":["shared resident decision records and cache hits","frontier choice evaluations","action lease checks"]})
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
}
