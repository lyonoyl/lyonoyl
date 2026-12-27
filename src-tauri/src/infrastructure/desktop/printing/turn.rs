//! Whose turn it is to print, on the systems that open one print dialog at a time.
//!
//! A print has its turn from the moment it is asked for until the system is done with it. Asked for
//! a second dialog before that, WebView2 refuses it with a message of its own and leaves the first
//! dialog over a page that has gone, and GTK opens the second once the first is closed, over a job
//! that went with its window. So a print asked for out of turn is answered here, before any window
//! is touched.

use std::sync::Mutex;

/// The print the system has, if it has one.
pub struct Turn(Mutex<Option<Print>>);

struct Print {
    /// The name of the window it is printed from.
    window: String,
    /// The name of the body it prints, until its dialog is gone.
    body: Option<String>,
}

/// Why a print is not the next one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OutOfTurn {
    /// It is the one under way, asked for again while its dialog is on its way or up: a button
    /// pressed twice.
    AskedAlready,
    /// Another one is under way.
    Another,
}

impl Turn {
    /// Nobody's turn.
    pub const fn free() -> Self {
        Self(Mutex::new(None))
    }

    /// Gives the turn to the print of `body` from `window`, unless another has it.
    pub fn take(&self, window: &str, body: &str) -> Result<(), OutOfTurn> {
        let mut under_way = self.0.lock().expect("the lock is never poisoned");

        match under_way.as_ref() {
            Some(print) if print.body.as_deref() == Some(body) => Err(OutOfTurn::AskedAlready),
            Some(_) => Err(OutOfTurn::Another),
            None => {
                *under_way = Some(Print {
                    window: window.to_owned(),
                    body: Some(body.to_owned()),
                });
                Ok(())
            }
        }
    }

    /// Says that the dialog of the print from `window` is gone and its pages are being drawn. The
    /// same message asked for now is another print of it.
    #[cfg(any(target_os = "linux", test))]
    pub fn drawing(&self, window: &str) {
        let mut under_way = self.0.lock().expect("the lock is never poisoned");

        if let Some(print) = under_way.as_mut().filter(|print| print.window == window) {
            print.body = None;
        }
    }

    /// Ends the turn of the print from `window`, if it is the one that has it.
    pub fn over(&self, window: &str) {
        let mut under_way = self.0.lock().expect("the lock is never poisoned");

        if under_way
            .as_ref()
            .is_some_and(|print| print.window == window)
        {
            *under_way = None;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_print_asked_for_twice_is_one_print() {
        let turn = Turn::free();

        assert_eq!(turn.take("print-1", "a body"), Ok(()));
        assert_eq!(turn.take("print-2", "a body"), Err(OutOfTurn::AskedAlready));
    }

    #[test]
    fn another_message_waits_until_the_one_under_way_is_over() {
        let turn = Turn::free();

        assert_eq!(turn.take("print-1", "a body"), Ok(()));
        assert_eq!(
            turn.take("print-2", "another body"),
            Err(OutOfTurn::Another)
        );

        turn.over("print-1");
        assert_eq!(turn.take("print-3", "another body"), Ok(()));
    }

    #[test]
    fn the_same_message_is_printed_again_once_the_first_print_is_over() {
        let turn = Turn::free();

        assert_eq!(turn.take("print-1", "a body"), Ok(()));
        turn.over("print-1");
        assert_eq!(turn.take("print-2", "a body"), Ok(()));
    }

    #[test]
    fn the_same_message_waits_while_its_first_pages_are_being_drawn() {
        let turn = Turn::free();

        assert_eq!(turn.take("print-1", "a body"), Ok(()));
        turn.drawing("print-1");
        assert_eq!(turn.take("print-2", "a body"), Err(OutOfTurn::Another));

        turn.over("print-1");
        assert_eq!(turn.take("print-3", "a body"), Ok(()));
    }

    #[test]
    fn a_window_closing_late_ends_no_turn_but_its_own() {
        let turn = Turn::free();

        assert_eq!(turn.take("print-1", "a body"), Ok(()));
        turn.over("print-1");
        assert_eq!(turn.take("print-2", "another body"), Ok(()));

        // The first window goes after the second print began.
        turn.over("print-1");
        turn.drawing("print-1");
        assert_eq!(
            turn.take("print-3", "another body"),
            Err(OutOfTurn::AskedAlready)
        );
    }
}
