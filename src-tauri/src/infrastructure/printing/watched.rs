//! What a window tells of the dialog that belongs to it.
//!
//! WebView2 opens the system's print dialog and says nothing more of it. A dialog on Windows
//! disables the window it belongs to for as long as it is up, though, so the window a message is
//! printed from is asked, over and over, whether it is disabled, and what its dialog is doing is
//! read from the answers.

use std::time::{Duration, Instant};

/// How long a dialog has to come up before it is taken for one that never will. The system asks
/// after the printers before it shows them, and one that does not answer takes it seconds.
pub const COMES_UP_WITHIN: Duration = Duration::from_secs(30);

/// A dialog, as far as the window it belongs to can tell.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Dialog {
    /// Asked for, and not seen yet.
    OnItsWay,
    /// Up.
    Up,
    /// Closed, or never opened.
    Gone,
}

/// A window whose dialog was asked for.
pub struct Watched {
    asked: Instant,
    came_up: bool,
}

impl Watched {
    /// A window whose dialog was asked for at `asked`.
    pub fn since(asked: Instant) -> Self {
        Self {
            asked,
            came_up: false,
        }
    }

    /// What the dialog is doing, given whether the window is `disabled` at `now`.
    pub fn told(&mut self, disabled: bool, now: Instant) -> Dialog {
        if disabled {
            self.came_up = true;
            return Dialog::Up;
        }

        if self.came_up || now.saturating_duration_since(self.asked) >= COMES_UP_WITHIN {
            Dialog::Gone
        } else {
            Dialog::OnItsWay
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const A_MOMENT: Duration = Duration::from_millis(100);

    #[test]
    fn a_dialog_is_on_its_way_until_its_window_is_disabled_and_gone_once_it_is_not() {
        let asked = Instant::now();
        let mut window = Watched::since(asked);

        assert_eq!(window.told(false, asked), Dialog::OnItsWay);
        assert_eq!(window.told(false, asked + A_MOMENT), Dialog::OnItsWay);
        assert_eq!(window.told(true, asked + A_MOMENT * 2), Dialog::Up);
        assert_eq!(window.told(false, asked + A_MOMENT * 3), Dialog::Gone);
    }

    #[test]
    fn a_dialog_stays_up_for_as_long_as_the_person_leaves_it() {
        let asked = Instant::now();
        let mut window = Watched::since(asked);

        assert_eq!(window.told(true, asked + A_MOMENT), Dialog::Up);
        assert_eq!(window.told(true, asked + COMES_UP_WITHIN * 100), Dialog::Up);
        assert_eq!(
            window.told(false, asked + COMES_UP_WITHIN * 100 + A_MOMENT),
            Dialog::Gone
        );
    }

    #[test]
    fn a_dialog_that_never_comes_up_is_given_up() {
        let asked = Instant::now();
        let mut window = Watched::since(asked);

        assert_eq!(
            window.told(false, asked + COMES_UP_WITHIN - A_MOMENT),
            Dialog::OnItsWay
        );
        assert_eq!(window.told(false, asked + COMES_UP_WITHIN), Dialog::Gone);
    }

    #[test]
    fn a_dialog_that_comes_up_late_is_still_seen() {
        let asked = Instant::now();
        let mut window = Watched::since(asked);
        let late = asked + COMES_UP_WITHIN - A_MOMENT;

        assert_eq!(window.told(false, late - A_MOMENT), Dialog::OnItsWay);
        assert_eq!(window.told(true, late), Dialog::Up);
        assert_eq!(window.told(true, late + A_MOMENT * 5), Dialog::Up);
        assert_eq!(window.told(false, late + A_MOMENT * 6), Dialog::Gone);
    }
}
