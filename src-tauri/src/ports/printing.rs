//! Printing a message: the page it is printed as, and the system's own dialog for printing it.
//!
//! A message is printed as it is read. The body is the one the reader holds, made safe once, in
//! Rust, when it was opened; the lines above it are the ones the reader shows, in the words and the
//! language of the window, because the core writes no words for a person. What the person chooses
//! once the dialog is up—a printer, a file, how many copies—is the system's business and never
//! reaches here.

use thiserror::Error;

/// What a printed message is headed by: its subject, and the lines the reader shows above its text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Heading {
    /// The subject, or the window's word for a message without one.
    pub title: String,
    /// The lines under it, in the order the reader shows them: who it is from, who it is to, when
    /// it came.
    pub rows: Vec<HeadingRow>,
    /// Which way the window's language runs, which the labels follow.
    pub direction: Direction,
    /// The window's language, as a language tag.
    pub language: String,
}

/// One line of the heading: the window's word for it, and what the message says there.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HeadingRow {
    pub label: String,
    pub value: String,
}

/// Which way a language is written.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Direction {
    LeftToRight,
    RightToLeft,
}

#[derive(Debug, Error, Clone, Copy, PartialEq, Eq)]
pub enum PrintError {
    /// The body asked for is no longer held: the reader moved on, or a redraw replaced it.
    #[error("the body asked for is no longer held")]
    NotHeld,
    /// The heading is not one the window writes: too many lines, a line too long, or a language
    /// that is not a tag.
    #[error("the heading is not one to print")]
    NotAHeading,
    /// A print is under way: its dialog is on its way or open, or its pages are still being drawn.
    /// It is left to finish, and this one is asked for again after it.
    #[error("a print is under way")]
    Busy,
    /// The system's printing could not be started.
    #[error("the system's printing could not be started")]
    NotStarted,
}

/// The page a held body is printed as.
pub trait PrintPages {
    /// Holds the page the body held under `body` is printed as, headed by `heading` and called
    /// `job`, and gives back the name that page is fetched by. `None` when no body is held under
    /// that name.
    fn hold(&self, body: &str, heading: &Heading, job: &str) -> Option<String>;

    /// Lets go of a page held for printing.
    fn let_go(&self, page: &str);
}

/// The system's own dialog for printing.
pub trait Printer {
    /// Opens the system's dialog for printing the page held under `page`, as a job called `job`,
    /// and returns once it is on its way. `body` names the body the page was made from: asked twice
    /// for one whose dialog is already on its way or open, there is nothing more to open, and that
    /// is `Ok` as well.
    ///
    /// From `Ok` on, the page is the printer's to let go of, when the system is done with it. On an
    /// error it was never taken, and stays the caller's.
    fn print(&self, body: &str, page: &str, job: &str) -> Result<(), PrintError>;
}
