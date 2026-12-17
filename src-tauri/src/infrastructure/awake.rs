//! Whether the rounds have had their chance to read an account, which is what makes one late.
//!
//! An account counts among those not updating once three rounds have gone by without a pass of
//! its finishing. Only time in which the rounds could run counts: none before they begin, and none
//! while the machine sleeps. After a night with the lid shut every account's last pass is hours
//! old, and the round the wake starts reads them all within seconds, so the count starts again
//! when the rounds begin and at every wake.
//!
//! The rounds themselves are not asked how they are doing. A pass that never ends — a server
//! sending a byte every half minute is never silent, and the network deadline measures silence —
//! and a round timer that stopped are what this has to catch, so it keeps its own watch on the
//! clock, the way the wait between rounds does.

use std::sync::atomic::{AtomicBool, AtomicI64, Ordering};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use super::schedule::{slept_through, BETWEEN_ROUNDS, GLANCE};

/// How long an account may go without a pass of its finishing, while the rounds run, before it is
/// late: three rounds.
pub const LATE_AFTER: Duration = Duration::from_secs(3 * BETWEEN_ROUNDS.as_secs());

/// The rounds have not begun.
const NOT_YET: i64 = i64::MIN;

/// Since when the rounds have run with the machine awake throughout.
pub struct Awake {
    /// Unix seconds: the later of the rounds beginning and the machine's last wake, or `NOT_YET`.
    since: AtomicI64,
    /// Whether the clock is being watched, so that beginning again starts no second watch.
    watching: AtomicBool,
}

impl Awake {
    const fn new() -> Self {
        Self {
            since: AtomicI64::new(NOT_YET),
            watching: AtomicBool::new(false),
        }
    }

    /// The rounds begin: counted from now, and from every wake after it, for as long as the
    /// application runs. Asked once a run; asked again, it changes nothing.
    pub fn rounds_begin(&'static self, runtime: &tokio::runtime::Handle) {
        if self.watching.swap(true, Ordering::SeqCst) {
            return;
        }
        self.since.store(seconds_now(), Ordering::SeqCst);

        // In glances, each held against the wall clock: the clock a wait is measured on stops while
        // the machine sleeps, so a glance that took much longer by the wall than it was meant to is
        // one the machine slept through.
        runtime.spawn(async move {
            loop {
                let before = SystemTime::now();
                tokio::time::sleep(GLANCE).await;

                // A clock set back meanwhile reads as no time at all, which is a glance like any
                // other.
                self.glanced(SystemTime::now().duration_since(before).unwrap_or(GLANCE));
            }
        });
    }

    /// A glance that took `by_the_wall` by the wall clock: one the machine slept through starts the
    /// count again from now.
    fn glanced(&self, by_the_wall: Duration) {
        if slept_through(GLANCE, by_the_wall) {
            self.since.store(seconds_now(), Ordering::SeqCst);
        }
    }

    /// The moment before which an account is late, if no pass of its has finished since and it
    /// was added before it. `None` until the rounds have run for three rounds with the machine
    /// awake throughout: before they begin, and for three rounds after every wake.
    pub fn late_before(&self) -> Option<i64> {
        let since = self.since.load(Ordering::SeqCst);
        late_before((since != NOT_YET).then_some(since), seconds_now())
    }

    /// Whether the rounds have begun, for the test that holds them to beginning the count.
    #[cfg(test)]
    pub(crate) fn has_begun(&self) -> bool {
        self.since.load(Ordering::SeqCst) != NOT_YET
    }
}

/// The same moment, asked at `now`, for rounds that have run with the machine awake since `since`.
pub(crate) fn late_before(since: Option<i64>, now: i64) -> Option<i64> {
    let back = now.checked_sub(LATE_AFTER.as_secs() as i64)?;
    since.filter(|since| *since <= back).map(|_| back)
}

/// The one for this run: the rounds begin once.
pub fn awake() -> &'static Awake {
    static AWAKE: Awake = Awake::new();
    &AWAKE
}

/// Unix seconds, as the profile counts time.
fn seconds_now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|since| since.as_secs() as i64)
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOW: i64 = 1_780_000_000;
    const THREE_ROUNDS: i64 = 360;

    #[test]
    fn nothing_is_late_before_the_rounds_begin() {
        assert_eq!(late_before(None, NOW), None);
    }

    #[test]
    fn an_account_can_be_late_only_once_the_rounds_have_run_three_rounds_awake() {
        // A second short: the rounds have not yet had their three chances.
        assert_eq!(late_before(Some(NOW - THREE_ROUNDS + 1), NOW), None);
        assert_eq!(
            late_before(Some(NOW - THREE_ROUNDS), NOW),
            Some(NOW - THREE_ROUNDS)
        );
        // Running far longer moves nothing: what is late is three rounds old, however long the
        // rounds have run.
        assert_eq!(
            late_before(Some(NOW - 10 * THREE_ROUNDS), NOW),
            Some(NOW - THREE_ROUNDS)
        );
    }

    #[test]
    fn three_rounds_are_what_makes_an_account_late() {
        assert_eq!(LATE_AFTER, BETWEEN_ROUNDS * 3);
    }

    #[test]
    fn a_glance_the_machine_slept_through_starts_the_count_again_and_any_other_leaves_it() {
        let awake = Awake::new();
        awake.since.store(seconds_now() - 3_600, Ordering::SeqCst);

        awake.glanced(GLANCE);
        assert!(
            awake.late_before().is_some(),
            "a glance like any other took the count back to now"
        );

        // A night with the lid shut: every account's last pass is hours old, and the round the
        // wake starts has not had a chance to read one of them yet.
        awake.glanced(Duration::from_secs(8 * 3_600));
        assert_eq!(awake.late_before(), None);
        assert!((seconds_now() - awake.since.load(Ordering::SeqCst)).abs() <= 1);
    }

    #[test]
    fn rounds_that_have_just_begun_find_nothing_late_and_beginning_again_changes_nothing() {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .expect("a runtime");
        let awake: &'static Awake = Box::leak(Box::new(Awake::new()));
        assert_eq!(awake.late_before(), None);

        awake.rounds_begin(runtime.handle());
        let began = awake.since.load(Ordering::SeqCst);
        assert!(
            (seconds_now() - began).abs() <= 1,
            "the rounds began at {began}, not now"
        );
        assert_eq!(
            awake.late_before(),
            None,
            "nothing is late the moment the rounds begin"
        );

        // An hour of rounds, as if they had begun then: the count runs from that moment, and the
        // rounds beginning a second time does not take it back to now.
        awake.since.store(seconds_now() - 3_600, Ordering::SeqCst);
        awake.rounds_begin(runtime.handle());
        let later = awake.late_before().expect("three rounds have gone by");
        assert!((seconds_now() - THREE_ROUNDS - later).abs() <= 1);
    }
}
