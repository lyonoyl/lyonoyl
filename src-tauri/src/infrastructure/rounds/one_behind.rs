//! Running work again for a burst of asking: once while it runs, and once more after it.

use std::sync::Mutex;

/// Work whose last request is the only one that matters: at most one running, and one behind it.
///
/// What a burst of clicking asks of anything that reads everything again — the number on the icon
/// walks every account's inbox. Started once per click, thirty clicks a second is thirty of those
/// queued on the threads a push and a pass need, each answering a question the next one replaces.
/// One behind the running one is enough for the last click to be counted.
pub struct OneBehind(Mutex<(bool, bool)>);

impl OneBehind {
    pub const fn new() -> Self {
        Self(Mutex::new((false, false)))
    }

    /// Whether the caller starts the work now. When it is already running, it is run once more
    /// when it ends, and the caller does nothing.
    pub fn asked(&self) -> bool {
        let mut state = self.0.lock().expect("the lock is never poisoned");
        match *state {
            (true, _) => {
                state.1 = true;
                false
            }
            (false, _) => {
                *state = (true, false);
                true
            }
        }
    }

    /// Said by the one running it, when a run ends: whether to run it again.
    pub fn finished(&self) -> bool {
        let mut state = self.0.lock().expect("the lock is never poisoned");
        let again = state.1;
        *state = (again, false);
        again
    }
}

impl Default for OneBehind {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_burst_of_asking_is_one_run_and_one_behind_it() {
        let drawing = OneBehind::new();

        assert!(drawing.asked(), "nothing running: run it");
        for _ in 0..30 {
            assert!(!drawing.asked(), "started again while it was running");
        }

        assert!(drawing.finished(), "the last of the burst was not counted");
        assert!(!drawing.finished(), "run more than once for the burst");
        assert!(drawing.asked(), "stuck after the burst");
    }
}
