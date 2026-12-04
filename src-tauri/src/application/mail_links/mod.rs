//! Opening `mailto:` links here: what the settings show about it, when the corner of the window
//! offers it, and asking the system for it.

use lyonoyl_domain::mail_link::offer_due;

use crate::application::error::UseCaseError;
use crate::ports::account_repository::AccountsAdded;
use crate::ports::mail_links::{MadeDefault, MailLinks, MailLinksHandler};
use crate::ports::settings_repository::PreferencesRepository;

/// What the settings show about mail links.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MailLinksShown {
    /// Which application opens them now, or nothing when the system did not say.
    pub handler: Option<MailLinksHandler>,
    /// Whether this copy can ask to be the one. A development run cannot: it is a program outside
    /// any bundle, which no system hands a link to. Nor can any copy whose system did not say: the
    /// asking goes to the same system by the same means.
    pub can_take: bool,
}

/// Reads which application opens mail links, for the settings to show.
pub struct ShowMailLinks<L: MailLinks> {
    links: L,
    can_take: bool,
}

impl<L: MailLinks> ShowMailLinks<L> {
    pub fn new(links: L, can_take: bool) -> Self {
        Self { links, can_take }
    }

    /// Never a failure: a system that does not say is something the settings show.
    pub fn execute(&self) -> MailLinksShown {
        let handler = self.links.handler().ok();

        MailLinksShown {
            can_take: self.can_take && handler.is_some(),
            handler,
        }
    }
}

/// Decides whether the corner of the window offers to open mail links here.
///
/// Once, and to somebody who has used the application: an account here for more than three days,
/// the offer never answered, and another application or none opening mail links. A copy that
/// cannot take them does not offer.
pub struct OfferMailLinks<L: MailLinks, P: PreferencesRepository, A: AccountsAdded> {
    links: L,
    preferences: P,
    accounts: A,
    can_take: bool,
}

impl<L: MailLinks, P: PreferencesRepository, A: AccountsAdded> OfferMailLinks<L, P, A> {
    pub fn new(links: L, preferences: P, accounts: A, can_take: bool) -> Self {
        Self {
            links,
            preferences,
            accounts,
            can_take,
        }
    }

    /// Whether the offer is due at `now`, in seconds since 1970.
    pub fn execute(&self, now: i64) -> Result<bool, UseCaseError> {
        if !self.can_take || self.preferences.load()?.asked_about_mail_links() {
            return Ok(false);
        }

        let Some(first_added) = self.accounts.earliest_added()? else {
            return Ok(false);
        };
        if !offer_due(first_added, now) {
            return Ok(false);
        }

        // The system is asked last, once everything else says yes: it is the one question that
        // leaves this process. One that does not say is not offered to.
        Ok(matches!(
            self.links.handler(),
            Ok(MailLinksHandler::Elsewhere { .. } | MailLinksHandler::Nobody)
        ))
    }
}

/// What asking for mail links came to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MailLinksTaken {
    /// The system hands them here from now on.
    Done,
    /// The system's own page is open, and the person chooses there.
    AskedTheSystem,
    /// The system did not take this application, or this copy cannot be taken.
    Refused,
}

/// Asks the system to hand mail links to this application, from the corner's offer or from the
/// settings.
///
/// Whatever the system answers, the offer counts as answered and is not made again: the person
/// acted on it, and the settings hold the same choice for later.
pub struct TakeMailLinks<L: MailLinks, P: PreferencesRepository> {
    links: L,
    preferences: P,
    can_take: bool,
}

impl<L: MailLinks, P: PreferencesRepository> TakeMailLinks<L, P> {
    pub fn new(links: L, preferences: P, can_take: bool) -> Self {
        Self {
            links,
            preferences,
            can_take,
        }
    }

    pub fn execute(&self) -> Result<MailLinksTaken, UseCaseError> {
        if !self.can_take {
            return Ok(MailLinksTaken::Refused);
        }

        // Written down before the system is asked, so a store that cannot be read or written
        // changes nothing: once the system has acted, what it did is what the person is told.
        let preferences = self.preferences.load()?;
        self.preferences
            .save(&preferences.with_asked_about_mail_links(true))?;

        Ok(match self.links.make_default() {
            Ok(MadeDefault::Done) => MailLinksTaken::Done,
            Ok(MadeDefault::AskedTheSystem) => MailLinksTaken::AskedTheSystem,
            Err(_) => MailLinksTaken::Refused,
        })
    }
}

#[cfg(test)]
mod tests;
