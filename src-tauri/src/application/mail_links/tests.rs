use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use lyonoyl_domain::preferences::{Preferences, Theme};

use super::*;
use crate::ports::account_repository::AccountRepositoryError;
use crate::ports::mail_links::{HandlerIcon, MailLinksError};
use crate::ports::settings_repository::SettingsError;

/// Three days, in seconds, and the moment the earliest account in these tests was added.
const THREE_DAYS: i64 = 3 * 24 * 60 * 60;
const ADDED: i64 = 1_000_000_000;

/// The system, answering as it is told and counting what it is asked.
#[derive(Clone)]
struct FakeLinks {
    handler: Result<MailLinksHandler, MailLinksError>,
    made: Result<MadeDefault, MailLinksError>,
    asked_who: Arc<AtomicUsize>,
    asked_to_take: Arc<AtomicUsize>,
}

impl FakeLinks {
    fn answering(handler: Result<MailLinksHandler, MailLinksError>) -> Self {
        Self {
            handler,
            made: Ok(MadeDefault::Done),
            asked_who: Arc::default(),
            asked_to_take: Arc::default(),
        }
    }

    fn making(made: Result<MadeDefault, MailLinksError>) -> Self {
        Self {
            made,
            ..Self::answering(Ok(MailLinksHandler::Nobody))
        }
    }
}

impl MailLinks for FakeLinks {
    fn handler(&self) -> Result<MailLinksHandler, MailLinksError> {
        self.asked_who.fetch_add(1, Ordering::SeqCst);
        self.handler.clone()
    }

    fn make_default(&self) -> Result<MadeDefault, MailLinksError> {
        self.asked_to_take.fetch_add(1, Ordering::SeqCst);
        self.made
    }
}

#[derive(Clone, Default)]
struct FakePreferences {
    stored: Arc<Mutex<Preferences>>,
    unavailable: bool,
    /// Read, but not written: a disk that is full, or a database another process holds.
    unwritable: bool,
}

impl FakePreferences {
    fn holding(preferences: Preferences) -> Self {
        Self {
            stored: Arc::new(Mutex::new(preferences)),
            unavailable: false,
            unwritable: false,
        }
    }

    fn now(&self) -> Preferences {
        self.stored.lock().expect("test lock").clone()
    }
}

impl PreferencesRepository for FakePreferences {
    fn load(&self) -> Result<Preferences, SettingsError> {
        if self.unavailable {
            return Err(SettingsError::Unavailable);
        }
        Ok(self.now())
    }

    fn save(&self, preferences: &Preferences) -> Result<(), SettingsError> {
        if self.unavailable || self.unwritable {
            return Err(SettingsError::Unavailable);
        }
        *self.stored.lock().expect("test lock") = preferences.clone();
        Ok(())
    }
}

/// When the earliest account was added, or a store that cannot say.
struct FakeAccounts(Option<Option<i64>>);

impl AccountsAdded for FakeAccounts {
    fn earliest_added(&self) -> Result<Option<i64>, AccountRepositoryError> {
        self.0.ok_or(AccountRepositoryError::Unavailable)
    }
}

fn elsewhere() -> MailLinksHandler {
    MailLinksHandler::Elsewhere {
        name: Some("Some Mail".to_owned()),
        icon: Some(HandlerIcon {
            media_type: "image/tiff",
            bytes: vec![1, 2, 3],
        }),
    }
}

fn offered(links: &FakeLinks, preferences: FakePreferences, added: Option<i64>, now: i64) -> bool {
    OfferMailLinks::new(links.clone(), preferences, FakeAccounts(Some(added)), true)
        .execute(now)
        .expect("an answer")
}

#[test]
fn the_offer_is_made_after_three_days_while_another_application_opens_mail_links() {
    let links = FakeLinks::answering(Ok(elsewhere()));

    assert!(offered(
        &links,
        FakePreferences::default(),
        Some(ADDED),
        ADDED + THREE_DAYS + 1
    ));
}

#[test]
fn the_offer_is_made_when_no_application_opens_them() {
    let links = FakeLinks::answering(Ok(MailLinksHandler::Nobody));

    assert!(offered(
        &links,
        FakePreferences::default(),
        Some(ADDED),
        ADDED + 2 * THREE_DAYS
    ));
}

#[test]
fn no_offer_while_this_application_opens_them() {
    let links = FakeLinks::answering(Ok(MailLinksHandler::Here));

    assert!(!offered(
        &links,
        FakePreferences::default(),
        Some(ADDED),
        ADDED + 2 * THREE_DAYS
    ));
}

#[test]
fn no_offer_when_the_system_does_not_say() {
    let links = FakeLinks::answering(Err(MailLinksError::Unknown));

    assert!(!offered(
        &links,
        FakePreferences::default(),
        Some(ADDED),
        ADDED + 2 * THREE_DAYS
    ));
}

#[test]
fn the_offer_waits_until_more_than_three_days_have_passed_and_asks_the_system_nothing_before() {
    let links = FakeLinks::answering(Ok(elsewhere()));

    assert!(!offered(
        &links,
        FakePreferences::default(),
        Some(ADDED),
        ADDED + THREE_DAYS
    ));
    assert_eq!(links.asked_who.load(Ordering::SeqCst), 0);
    assert!(offered(
        &links,
        FakePreferences::default(),
        Some(ADDED),
        ADDED + THREE_DAYS + 1
    ));
}

#[test]
fn no_offer_without_an_account() {
    let links = FakeLinks::answering(Ok(elsewhere()));

    assert!(!offered(
        &links,
        FakePreferences::default(),
        None,
        ADDED + 2 * THREE_DAYS
    ));
    assert_eq!(links.asked_who.load(Ordering::SeqCst), 0);
}

#[test]
fn an_offer_answered_once_is_not_made_again() {
    let links = FakeLinks::answering(Ok(elsewhere()));
    let answered =
        FakePreferences::holding(Preferences::default().with_asked_about_mail_links(true));

    assert!(!offered(
        &links,
        answered,
        Some(ADDED),
        ADDED + 2 * THREE_DAYS
    ));
    assert_eq!(links.asked_who.load(Ordering::SeqCst), 0);
}

#[test]
fn a_copy_that_cannot_take_mail_links_offers_nothing_and_asks_nothing() {
    let links = FakeLinks::answering(Ok(elsewhere()));
    let preferences = FakePreferences {
        unavailable: true,
        ..FakePreferences::default()
    };

    let offer = OfferMailLinks::new(links.clone(), preferences, FakeAccounts(None), false)
        .execute(ADDED + 2 * THREE_DAYS);

    assert!(matches!(offer, Ok(false)));
    assert_eq!(links.asked_who.load(Ordering::SeqCst), 0);
}

#[test]
fn a_store_that_cannot_be_read_is_an_error_and_not_an_offer() {
    let links = FakeLinks::answering(Ok(elsewhere()));
    let unreadable = FakePreferences {
        unavailable: true,
        ..FakePreferences::default()
    };
    let without_settings = OfferMailLinks::new(
        links.clone(),
        unreadable,
        FakeAccounts(Some(Some(ADDED))),
        true,
    )
    .execute(ADDED + 2 * THREE_DAYS);
    let without_accounts = OfferMailLinks::new(
        links.clone(),
        FakePreferences::default(),
        FakeAccounts(None),
        true,
    )
    .execute(ADDED + 2 * THREE_DAYS);

    assert!(matches!(
        without_settings,
        Err(UseCaseError::StorageUnavailable)
    ));
    assert!(matches!(
        without_accounts,
        Err(UseCaseError::StorageUnavailable)
    ));
    assert_eq!(links.asked_who.load(Ordering::SeqCst), 0);
}

fn taken(made: Result<MadeDefault, MailLinksError>) -> (MailLinksTaken, FakePreferences) {
    let preferences = FakePreferences::holding(
        Preferences::default()
            .with_theme(Theme::Dark)
            .with_welcomed(true),
    );
    let taken = TakeMailLinks::new(FakeLinks::making(made), preferences.clone(), true)
        .execute()
        .expect("an answer");

    (taken, preferences)
}

#[test]
fn taking_mail_links_answers_the_offer_and_changes_nothing_else() {
    let (taken, preferences) = taken(Ok(MadeDefault::Done));

    assert_eq!(taken, MailLinksTaken::Done);
    assert!(preferences.now().asked_about_mail_links());
    assert_eq!(preferences.now().theme(), Theme::Dark);
    assert!(preferences.now().welcomed());
}

#[test]
fn opening_the_systems_own_page_answers_the_offer_too() {
    let (taken, preferences) = taken(Ok(MadeDefault::AskedTheSystem));

    assert_eq!(taken, MailLinksTaken::AskedTheSystem);
    assert!(preferences.now().asked_about_mail_links());
}

#[test]
fn a_system_that_refuses_still_leaves_the_offer_answered() {
    let (taken, preferences) = taken(Err(MailLinksError::Refused));

    assert_eq!(taken, MailLinksTaken::Refused);
    assert!(preferences.now().asked_about_mail_links());
}

#[test]
fn a_copy_that_cannot_take_mail_links_asks_the_system_nothing_and_writes_nothing() {
    let links = FakeLinks::making(Ok(MadeDefault::Done));
    let preferences = FakePreferences::default();

    let taken = TakeMailLinks::new(links.clone(), preferences.clone(), false)
        .execute()
        .expect("an answer");

    assert_eq!(taken, MailLinksTaken::Refused);
    assert_eq!(links.asked_to_take.load(Ordering::SeqCst), 0);
    assert!(!preferences.now().asked_about_mail_links());
}

#[test]
fn a_store_that_cannot_be_written_leaves_the_system_unasked() {
    // Asked first, the system would open its page or change the default, and the person would be
    // told it failed.
    let links = FakeLinks::making(Ok(MadeDefault::AskedTheSystem));
    let unwritable = FakePreferences {
        unwritable: true,
        ..FakePreferences::default()
    };

    let taken = TakeMailLinks::new(links.clone(), unwritable, true).execute();

    assert!(matches!(taken, Err(UseCaseError::StorageUnavailable)));
    assert_eq!(links.asked_to_take.load(Ordering::SeqCst), 0);
}

#[test]
fn a_store_that_cannot_be_read_leaves_the_system_unasked() {
    let links = FakeLinks::making(Ok(MadeDefault::Done));
    let unreadable = FakePreferences {
        unavailable: true,
        ..FakePreferences::default()
    };

    let taken = TakeMailLinks::new(links.clone(), unreadable, true).execute();

    assert!(matches!(taken, Err(UseCaseError::StorageUnavailable)));
    assert_eq!(links.asked_to_take.load(Ordering::SeqCst), 0);
}

#[test]
fn the_settings_are_shown_the_application_the_system_names() {
    let shown = ShowMailLinks::new(FakeLinks::answering(Ok(elsewhere())), true).execute();

    assert_eq!(
        shown,
        MailLinksShown {
            handler: Some(elsewhere()),
            can_take: true,
        }
    );
}

#[test]
fn a_system_that_does_not_say_is_shown_as_not_known_with_nothing_to_press() {
    let shown =
        ShowMailLinks::new(FakeLinks::answering(Err(MailLinksError::Unknown)), true).execute();

    assert_eq!(
        shown,
        MailLinksShown {
            handler: None,
            can_take: false,
        }
    );
}

#[test]
fn a_system_where_no_application_opens_them_can_be_asked() {
    let shown =
        ShowMailLinks::new(FakeLinks::answering(Ok(MailLinksHandler::Nobody)), true).execute();

    assert_eq!(
        shown,
        MailLinksShown {
            handler: Some(MailLinksHandler::Nobody),
            can_take: true,
        }
    );
}

#[test]
fn a_copy_that_cannot_take_mail_links_still_shows_who_opens_them() {
    let shown =
        ShowMailLinks::new(FakeLinks::answering(Ok(MailLinksHandler::Here)), false).execute();

    assert_eq!(shown.handler, Some(MailLinksHandler::Here));
    assert!(!shown.can_take);
}
