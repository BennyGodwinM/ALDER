//! Cooperative cancellation of long analyses. A front end runs a computation inside [`run`] with a
//! flag it can set from another thread; the analysis loops call [`checkpoint`], which abandons the
//! computation once the flag is set. Without [`run`] (the CLI, the browser build) a checkpoint does
//! nothing.

use std::cell::RefCell;
use std::panic::{catch_unwind, resume_unwind, AssertUnwindSafe};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

thread_local! {
    static FLAG: RefCell<Option<Arc<AtomicBool>>> = const { RefCell::new(None) };
}

/// Unwinds the stack from a checkpoint to [`run`]; never seen outside this module.
struct Cancelled;

/// Restores the previous flag, also when the computation unwinds.
struct Restore(Option<Arc<AtomicBool>>);

impl Drop for Restore {
    fn drop(&mut self) {
        let previous = self.0.take();
        FLAG.with(|f| *f.borrow_mut() = previous);
    }
}

/// Run `f` on this thread; `None` when it was abandoned because `flag` was set. Partial results are
/// never returned.
pub fn run<T>(flag: Arc<AtomicBool>, f: impl FnOnce() -> T) -> Option<T> {
    let _restore = Restore(FLAG.with(|c| c.borrow_mut().replace(flag)));
    // Analyses borrow their inputs and build their own results, so nothing is left half updated.
    match catch_unwind(AssertUnwindSafe(f)) {
        Ok(v) => Some(v),
        Err(p) if p.is::<Cancelled>() => None,
        Err(p) => resume_unwind(p),
    }
}

/// Call often inside long loops.
pub fn checkpoint() {
    let stop = FLAG.with(|f| {
        f.borrow()
            .as_ref()
            .is_some_and(|f| f.load(Ordering::Relaxed))
    });
    if stop {
        // `resume_unwind` skips the panic hook, so nothing is printed.
        resume_unwind(Box::new(Cancelled));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_set_flag_stops_at_the_next_checkpoint_and_the_flag_is_removed_afterwards() {
        let flag = Arc::new(AtomicBool::new(false));
        assert_eq!(run(flag.clone(), || (checkpoint(), 7).1), Some(7));
        let mut reached = false;
        let out = run(flag.clone(), || {
            flag.store(true, Ordering::Relaxed);
            checkpoint();
            reached = true;
        });
        assert!(out.is_none() && !reached);
        checkpoint(); // outside `run` the set flag no longer applies
    }

    #[test]
    fn a_long_analysis_stops_part_way() {
        let flag = Arc::new(AtomicBool::new(true));
        let model = || {
            let c = crate::contract::Contract::from_toml_str(include_str!(
                "../../../examples/transport_far25_flexible.toml"
            ))
            .unwrap();
            crate::gust25::compute(&c)
        };
        assert!(run(flag, model).is_none());
    }
}
