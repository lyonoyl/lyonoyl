//! Which application the system hands a `mailto:` link to, and asking it to hand them here.

use thiserror::Error;

/// Which application the system hands a `mailto:` link to now.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MailLinksHandler {
    /// This application.
    Here,
    /// Another application: its name and its icon, where the system gives them.
    Elsewhere {
        name: Option<String>,
        icon: Option<HandlerIcon>,
    },
    /// None at all.
    Nobody,
}

/// An application's icon as the system draws it, in a format the window can show.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HandlerIcon {
    pub media_type: &'static str,
    pub bytes: Vec<u8>,
}

/// What asking the system to hand mail links here came to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MadeDefault {
    /// The system hands them here from now on. Never on Windows, whose own page makes the choice.
    #[cfg_attr(target_os = "windows", allow(dead_code))]
    Done,
    /// The system's own page for the choice is open, and the person makes it there: Windows lets
    /// no application make itself the default, and only its adapter answers this.
    #[cfg_attr(not(target_os = "windows"), allow(dead_code))]
    AskedTheSystem,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum MailLinksError {
    #[error("the system did not say which application opens mail links")]
    Unknown,
    #[error("the system did not take this application for mail links")]
    Refused,
}

/// The system's choice of the application for mail links.
pub trait MailLinks: Send + Sync {
    /// Which application opens them now.
    fn handler(&self) -> Result<MailLinksHandler, MailLinksError>;

    /// Asks the system to hand them to this application from now on.
    fn make_default(&self) -> Result<MadeDefault, MailLinksError>;
}
