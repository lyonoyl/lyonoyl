//! Signing in through a browser, against a browser, a provider, a store and a mail server all made
//! up here.
//!
//! The store is told which secrets it keeps and how many times each was written, never what they
//! are: a secret is unwrapped only where it leaves for its destination, and these are stand-ins for
//! those places rather than the places themselves.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use secrecy::SecretString;

use super::SignInAccount;
use crate::application::error::UseCaseError;
use crate::ports::account_repository::{AccountRepository, AccountRepositoryError};
use crate::ports::credential::Credential;
use crate::ports::credential_store::{
    CredentialError, CredentialPurpose, CredentialRef, CredentialStore,
};
use crate::ports::mail_provider::{
    DiscoveredMailbox, MailFetch, MailProviderError, MailSync, MailWatch, MailboxDiscovery,
    ProviderFactory,
};
use crate::ports::sign_in::{
    Attempt, Authorized, Browser, Grant, Renewed, SignInError, SignInService, SignInServices,
    StopSignIn,
};
use lyonoyl_domain::account::{Encryption, MailAccount, MailAccountSummary, ServerSettings};
use lyonoyl_domain::folder::FolderRole;
use lyonoyl_domain::provider;
use lyonoyl_domain::sign_in::SignIn;

/// A browser that shows the page it is given and comes back as it is told to.
#[derive(Default)]
struct FakeBrowser {
    /// Why it does not come back with a code, when it does not.
    failing: Mutex<Option<SignInError>>,
    shown: Mutex<Vec<String>>,
}

impl Browser for FakeBrowser {
    fn authorize(
        &self,
        page_for: &dyn Fn(&Attempt) -> String,
        _words: &str,
        _stop: &StopSignIn,
    ) -> Result<Authorized, SignInError> {
        let attempt = Attempt {
            returns_to: "http://127.0.0.1:1/".to_owned(),
            state: "state-0".to_owned(),
            challenge: "challenge-0".to_owned(),
        };
        self.shown
            .lock()
            .expect("the lock")
            .push(page_for(&attempt));

        match *self.failing.lock().expect("the lock") {
            Some(why) => Err(why),
            None => Ok(Authorized {
                code: SecretString::from("code-0".to_owned()),
                verifier: SecretString::from("verifier-0".to_owned()),
                returned_to: attempt.returns_to,
            }),
        }
    }
}

/// A provider whose page the person signs in on as somebody, or which will not complete the
/// sign-in.
struct FakeService {
    /// Who the person signs in as, or why the exchange fails.
    signs_in_as: Mutex<Result<&'static str, SignInError>>,
    /// Whether its servers take messages to send.
    sends: bool,
    revoked: AtomicUsize,
}

impl Default for FakeService {
    fn default() -> Self {
        Self {
            signs_in_as: Mutex::new(Ok("zeta@example.com")),
            sends: true,
            revoked: AtomicUsize::new(0),
        }
    }
}

impl SignInService for FakeService {
    fn signs_in(&self) -> SignIn {
        SignIn::Google
    }

    fn page(&self, _attempt: &Attempt, hint: Option<&str>) -> String {
        format!("signing in as {}", hint.unwrap_or("anybody"))
    }

    fn exchange(&self, _authorized: &Authorized) -> Result<Grant, SignInError> {
        let email = (*self.signs_in_as.lock().expect("the lock"))?;

        Ok(Grant {
            email: email.to_owned(),
            name: "Zeta Quorin".to_owned(),
            refresh_token: SecretString::from("refresh-1".to_owned()),
            access_token: SecretString::from("access-1".to_owned()),
            lasts: Duration::from_secs(3599),
        })
    }

    fn refresh(&self, _refresh_token: &SecretString) -> Result<Renewed, SignInError> {
        unreachable!("signing in buys nothing after the exchange")
    }

    fn revoke(&self, _token: &SecretString) -> Result<(), SignInError> {
        self.revoked.fetch_add(1, Ordering::SeqCst);
        Ok(())
    }

    fn servers(&self) -> provider::ServerSettings {
        provider::ServerSettings {
            imap_host: "imap.example.com".to_owned(),
            imap_port: 993,
            imap_encryption: Encryption::Tls,
            smtp: self.sends.then(|| provider::Submission {
                host: "smtp.example.com".to_owned(),
                port: 465,
                encryption: Encryption::Tls,
            }),
        }
    }
}

/// A mail server that lists an inbox or refuses, and writes down who it was opened as, and with
/// which kind of credential.
#[derive(Default, Clone)]
struct FakeMail {
    refusing: Option<MailProviderError>,
    opened: Arc<Mutex<Vec<(String, &'static str)>>>,
}

struct Listing(Option<MailProviderError>);

impl MailboxDiscovery for Listing {
    fn list_mailboxes(&self) -> Result<Vec<DiscoveredMailbox>, MailProviderError> {
        match self.0 {
            Some(why) => Err(why),
            None => Ok(vec![DiscoveredMailbox {
                name: "INBOX".to_owned(),
                role: FolderRole::Custom,
                uid_validity: None,
                uid_next: None,
            }]),
        }
    }
}

impl ProviderFactory for FakeMail {
    fn discovery(
        &self,
        account: &MailAccount,
        credential: &Credential,
    ) -> Result<Box<dyn MailboxDiscovery>, MailProviderError> {
        let kind = match credential {
            Credential::Password(_) => "a password",
            Credential::AccessToken(_) => "an access token",
        };
        self.opened
            .lock()
            .expect("the lock")
            .push((account.imap_username().to_owned(), kind));

        Ok(Box::new(Listing(self.refusing)))
    }

    fn sync(
        &self,
        _account: &MailAccount,
        _credential: &Credential,
    ) -> Result<Box<dyn MailSync>, MailProviderError> {
        unreachable!("signing in reads no mail")
    }

    fn reading(
        &self,
        _account: &MailAccount,
        _credential: &Credential,
    ) -> Result<Box<dyn MailFetch>, MailProviderError> {
        unreachable!("signing in reads no message")
    }

    fn watch(
        &self,
        _account: &MailAccount,
        _credential: &Credential,
    ) -> Result<Box<dyn MailWatch>, MailProviderError> {
        unreachable!("signing in watches nothing")
    }
}

#[derive(Default, Clone)]
struct FakeAccounts {
    stored: Arc<Mutex<Vec<MailAccount>>>,
    refusing_to_save: bool,
}

impl FakeAccounts {
    fn ids(&self) -> Vec<String> {
        self.stored
            .lock()
            .expect("the lock")
            .iter()
            .map(|account| account.summary().id().to_owned())
            .collect()
    }
}

impl AccountRepository for FakeAccounts {
    fn list(&self) -> Result<Vec<MailAccountSummary>, AccountRepositoryError> {
        unreachable!("signing in lists no accounts")
    }

    fn able_to_send(&self) -> Result<Vec<String>, AccountRepositoryError> {
        unreachable!("signing in asks nobody who can send")
    }

    fn find(&self, account_id: &str) -> Result<Option<MailAccount>, AccountRepositoryError> {
        Ok(self
            .stored
            .lock()
            .expect("the lock")
            .iter()
            .find(|account| account.summary().id() == account_id)
            .cloned())
    }

    fn find_by_email(&self, email: &str) -> Result<Option<String>, AccountRepositoryError> {
        Ok(self
            .stored
            .lock()
            .expect("the lock")
            .iter()
            .find(|account| account.summary().email().eq_ignore_ascii_case(email))
            .map(|account| account.summary().id().to_owned()))
    }

    fn save(&self, account: &MailAccount) -> Result<(), AccountRepositoryError> {
        if self.refusing_to_save {
            return Err(AccountRepositoryError::Unavailable);
        }
        let mut stored = self.stored.lock().expect("the lock");
        stored.retain(|kept| kept.summary().id() != account.summary().id());
        stored.push(account.clone());
        Ok(())
    }

    fn delete(&self, _account_id: &str) -> Result<(), AccountRepositoryError> {
        unreachable!("signing in removes no account")
    }

    fn number_of(&self, _account_id: &str) -> Result<Option<i64>, AccountRepositoryError> {
        unreachable!("signing in opens no mail file")
    }

    fn set_collapsed(
        &self,
        _account_id: &str,
        _collapsed: bool,
    ) -> Result<(), AccountRepositoryError> {
        unreachable!("signing in folds nothing")
    }
}

/// Which secrets are kept, and how many times each has been written.
#[derive(Default, Clone)]
struct FakeSecrets {
    kept: Arc<Mutex<Vec<(CredentialRef, u32)>>>,
}

impl FakeSecrets {
    fn keeping(self, account_id: &str, purpose: CredentialPurpose) -> Self {
        self.kept
            .lock()
            .expect("the lock")
            .push((CredentialRef::new(account_id, purpose), 1));
        self
    }

    fn kept(&self) -> Vec<(CredentialRef, u32)> {
        self.kept.lock().expect("the lock").clone()
    }
}

impl CredentialStore for FakeSecrets {
    fn save(
        &self,
        reference: &CredentialRef,
        _secret: &SecretString,
    ) -> Result<(), CredentialError> {
        let mut kept = self.kept.lock().expect("the lock");
        match kept.iter_mut().find(|(kept, _)| kept == reference) {
            Some((_, writes)) => *writes += 1,
            None => kept.push((reference.clone(), 1)),
        }
        Ok(())
    }

    fn read(&self, reference: &CredentialRef) -> Result<SecretString, CredentialError> {
        self.kept
            .lock()
            .expect("the lock")
            .iter()
            .any(|(kept, _)| kept == reference)
            .then(|| SecretString::from("kept".to_owned()))
            .ok_or(CredentialError::NotFound)
    }

    fn delete(&self, reference: &CredentialRef) -> Result<(), CredentialError> {
        self.kept
            .lock()
            .expect("the lock")
            .retain(|(kept, _)| kept != reference);
        Ok(())
    }
}

/// Everything a sign-in reaches, with a handle on each kept by the test.
#[derive(Default)]
struct World {
    accounts: FakeAccounts,
    secrets: FakeSecrets,
    mail: FakeMail,
    service: Arc<FakeService>,
    browser: Arc<FakeBrowser>,
    /// Whether this build offers no way of signing in but a password.
    without_services: bool,
}

impl World {
    fn holding(self, account: MailAccount) -> Self {
        self.accounts.stored.lock().expect("the lock").push(account);
        self
    }

    fn signing_in(&self) -> SignInAccount<FakeAccounts, FakeSecrets, FakeMail> {
        let services = if self.without_services {
            SignInServices::default()
        } else {
            SignInServices::new(vec![self.service.clone()])
        };

        SignInAccount::new(
            self.accounts.clone(),
            self.secrets.clone(),
            self.mail.clone(),
            services,
            self.browser.clone(),
        )
    }

    fn add(&self) -> Result<MailAccount, UseCaseError> {
        self.signing_in().add(
            SignIn::Google,
            "acc-new".to_owned(),
            "You can close this tab",
            &StopSignIn::default(),
        )
    }

    fn again(&self, account_id: &str) -> Result<MailAccount, UseCaseError> {
        self.signing_in()
            .again(account_id, "You can close this tab", &StopSignIn::default())
    }

    fn shown(&self) -> Vec<String> {
        self.browser.shown.lock().expect("the lock").clone()
    }

    fn opened(&self) -> Vec<(String, &'static str)> {
        self.mail.opened.lock().expect("the lock").clone()
    }

    fn revoked(&self) -> usize {
        self.service.revoked.load(Ordering::SeqCst)
    }

    fn failing(&self, why: SignInError) {
        *self.browser.failing.lock().expect("the lock") = Some(why);
    }

    fn signs_in_as(&self, who: Result<&'static str, SignInError>) {
        *self.service.signs_in_as.lock().expect("the lock") = who;
    }
}

fn an_account(id: &str, provider: &str) -> MailAccount {
    MailAccount::new(
        MailAccountSummary::new(id, "zeta@example.com", "Zeta Quorin", provider)
            .expect("well-formed"),
        ServerSettings::new("imap.example.com", 993, Encryption::Tls).expect("valid"),
        "zeta@example.com",
    )
    .expect("well-formed")
}

fn the_token_of(account_id: &str) -> CredentialRef {
    CredentialRef::new(account_id, CredentialPurpose::OAuthRefreshToken)
}

#[test]
fn an_account_signed_in_on_the_page_is_added_on_its_providers_servers() {
    let world = World::default();

    let account = world.add().expect("added");

    assert_eq!(account.summary().id(), "acc-new");
    assert_eq!(account.summary().email(), "zeta@example.com");
    assert_eq!(
        account.summary().sender_name(),
        "Zeta Quorin",
        "its mail is signed with the name its provider signs it with"
    );
    assert_eq!(
        account.summary().display_name(),
        "",
        "it is shown by its address until its owner names it"
    );
    assert_eq!(account.summary().sign_in(), SignIn::Google);
    assert_eq!(account.imap().host(), "imap.example.com");
    assert_eq!(account.imap_username(), "zeta@example.com");
    let sending = account.submission().expect("it sends");
    assert_eq!(sending.server().host(), "smtp.example.com");
    assert_eq!(sending.username(), "zeta@example.com");
    assert_eq!(world.accounts.ids(), ["acc-new"]);
}

#[test]
fn an_account_added_keeps_its_refresh_token_once_its_mail_opened_with_the_access_token() {
    let world = World::default();

    world.add().expect("added");

    assert_eq!(world.shown(), ["signing in as anybody"]);
    assert_eq!(
        world.opened(),
        [("zeta@example.com".to_owned(), "an access token")]
    );
    assert_eq!(world.secrets.kept(), [(the_token_of("acc-new"), 1)]);
}

#[test]
fn a_provider_with_nowhere_to_send_makes_an_account_that_only_reads() {
    let world = World {
        service: Arc::new(FakeService {
            sends: false,
            ..FakeService::default()
        }),
        ..World::default()
    };

    let account = world.add().expect("added");

    assert!(account.submission().is_none());
}

#[test]
fn a_sign_in_stopped_adds_nothing() {
    let world = World::default();
    world.failing(SignInError::Stopped);

    assert!(matches!(world.add(), Err(UseCaseError::SignInStopped)));
    assert!(world.accounts.ids().is_empty());
    assert!(world.secrets.kept().is_empty());
    assert!(world.opened().is_empty());
}

#[test]
fn access_refused_on_the_page_adds_nothing() {
    let world = World::default();
    world.failing(SignInError::NotGiven);

    assert!(matches!(world.add(), Err(UseCaseError::SignInNotGiven)));
    assert!(world.accounts.ids().is_empty());
    assert!(world.secrets.kept().is_empty());
}

#[test]
fn a_browser_that_cannot_be_used_is_said_to_be_so() {
    let world = World::default();
    world.failing(SignInError::NoBrowser);

    assert!(matches!(world.add(), Err(UseCaseError::NoBrowser)));
}

#[test]
fn an_exchange_the_provider_would_not_complete_is_a_failed_sign_in() {
    let world = World::default();

    world.signs_in_as(Err(SignInError::Refused));
    assert!(matches!(world.add(), Err(UseCaseError::SignInFailed)));
    world.signs_in_as(Err(SignInError::Protocol));
    assert!(matches!(world.add(), Err(UseCaseError::SignInFailed)));

    assert!(world.accounts.ids().is_empty());
    assert!(world.secrets.kept().is_empty());
}

#[test]
fn a_provider_out_of_reach_for_the_exchange_is_offline() {
    let world = World::default();
    world.signs_in_as(Err(SignInError::Offline));

    assert!(matches!(world.add(), Err(UseCaseError::Offline)));
}

#[test]
fn an_address_here_with_its_token_is_not_added_twice() {
    let world = World {
        secrets: FakeSecrets::default().keeping("acc-1", CredentialPurpose::OAuthRefreshToken),
        ..World::default()
    }
    .holding(an_account("acc-1", "google"));

    assert!(matches!(
        world.add(),
        Err(UseCaseError::AccountAlreadyAdded)
    ));
    // What the account had is what it keeps.
    assert_eq!(world.secrets.kept(), [(the_token_of("acc-1"), 1)]);
    assert!(world.opened().is_empty());
}

#[test]
fn an_address_here_with_a_password_is_not_added_again_by_signing_in() {
    let world = World {
        secrets: FakeSecrets::default().keeping("acc-1", CredentialPurpose::ImapPassword),
        ..World::default()
    }
    .holding(an_account("acc-1", "imap"));

    assert!(matches!(
        world.add(),
        Err(UseCaseError::AccountAlreadyAdded)
    ));
    assert_eq!(world.accounts.ids(), ["acc-1"]);
}

#[test]
fn an_address_here_that_lost_its_token_is_signed_in_under_the_identifier_it_had() {
    let world = World::default().holding(an_account("acc-1", "google"));

    let account = world.add().expect("added");

    assert_eq!(account.summary().id(), "acc-1");
    assert_eq!(world.accounts.ids(), ["acc-1"]);
    assert_eq!(world.secrets.kept(), [(the_token_of("acc-1"), 1)]);
}

#[test]
fn an_address_here_that_lost_its_token_keeps_the_names_it_was_given() {
    let world = World::default().holding(
        an_account("acc-1", "google")
            .named("Zeta at Work")
            .signing_as("Ζήτα Κουόριν"),
    );

    let account = world.add().expect("added");

    assert_eq!(account.summary().display_name(), "Zeta at Work");
    assert_eq!(
        account.summary().sender_name(),
        "Ζήτα Κουόριν",
        "the name the provider signs with took the place of the one its owner gave"
    );
    let kept = world
        .accounts
        .find("acc-1")
        .expect("readable")
        .expect("kept");
    assert_eq!(kept, account);
}

#[test]
fn a_mailbox_that_will_not_open_with_the_token_keeps_nothing() {
    let world = World {
        mail: FakeMail {
            refusing: Some(MailProviderError::Unauthorized),
            ..FakeMail::default()
        },
        ..World::default()
    };

    assert!(matches!(world.add(), Err(UseCaseError::Unauthorized)));
    assert!(world.accounts.ids().is_empty());
    assert!(world.secrets.kept().is_empty());
}

#[test]
fn a_row_that_will_not_save_takes_the_token_back_out() {
    let world = World {
        accounts: FakeAccounts {
            refusing_to_save: true,
            ..FakeAccounts::default()
        },
        ..World::default()
    };

    assert!(matches!(world.add(), Err(UseCaseError::StorageUnavailable)));
    assert!(world.secrets.kept().is_empty());
}

#[test]
fn a_sign_in_that_does_not_add_an_account_never_takes_a_grant_back() {
    let world = World {
        secrets: FakeSecrets::default().keeping("acc-1", CredentialPurpose::OAuthRefreshToken),
        mail: FakeMail {
            refusing: Some(MailProviderError::Unauthorized),
            ..FakeMail::default()
        },
        ..World::default()
    }
    .holding(an_account("acc-1", "google"));

    let _ = world.add();
    let _ = world.again("acc-1");
    world.signs_in_as(Ok("kappa@example.net"));
    let _ = world.again("acc-1");

    // Taking a grant back takes back every one the person gave, the account here included.
    assert_eq!(world.revoked(), 0);
}

#[test]
fn a_way_of_signing_in_this_build_does_not_have_opens_no_browser() {
    let world = World {
        without_services: true,
        ..World::default()
    };

    assert!(matches!(world.add(), Err(UseCaseError::SignInNotOffered)));
    assert!(world.shown().is_empty());
}

#[test]
fn signing_in_again_keeps_the_new_token_in_place_of_the_old() {
    let world = World {
        secrets: FakeSecrets::default().keeping("acc-1", CredentialPurpose::OAuthRefreshToken),
        ..World::default()
    }
    .holding(an_account("acc-1", "google"));

    let account = world.again("acc-1").expect("signed in again");

    assert_eq!(account.summary().id(), "acc-1");
    assert_eq!(world.shown(), ["signing in as zeta@example.com"]);
    assert_eq!(
        world.opened(),
        [("zeta@example.com".to_owned(), "an access token")]
    );
    assert_eq!(world.secrets.kept(), [(the_token_of("acc-1"), 2)]);
    assert_eq!(world.accounts.ids(), ["acc-1"]);
}

#[test]
fn signing_in_again_as_somebody_else_keeps_what_the_account_had() {
    let world = World {
        secrets: FakeSecrets::default().keeping("acc-1", CredentialPurpose::OAuthRefreshToken),
        ..World::default()
    }
    .holding(an_account("acc-1", "google"));
    world.signs_in_as(Ok("kappa@example.net"));

    assert!(matches!(
        world.again("acc-1"),
        Err(UseCaseError::SignedInAsAnother)
    ));
    assert_eq!(world.secrets.kept(), [(the_token_of("acc-1"), 1)]);
    assert!(world.opened().is_empty());
}

#[test]
fn an_address_written_in_other_capitals_is_the_same_account() {
    let world = World::default().holding(an_account("acc-1", "google"));
    world.signs_in_as(Ok("Zeta@Example.COM"));

    assert!(world.again("acc-1").is_ok());
}

#[test]
fn a_mailbox_that_will_not_open_after_signing_in_again_keeps_the_old_token() {
    let world = World {
        secrets: FakeSecrets::default().keeping("acc-1", CredentialPurpose::OAuthRefreshToken),
        mail: FakeMail {
            refusing: Some(MailProviderError::Unauthorized),
            ..FakeMail::default()
        },
        ..World::default()
    }
    .holding(an_account("acc-1", "google"));

    assert!(matches!(
        world.again("acc-1"),
        Err(UseCaseError::Unauthorized)
    ));
    assert_eq!(world.secrets.kept(), [(the_token_of("acc-1"), 1)]);
}

#[test]
fn an_account_that_is_not_here_is_not_signed_in_again() {
    let world = World::default();

    assert!(matches!(
        world.again("acc-1"),
        Err(UseCaseError::UnknownAccount)
    ));
    assert!(world.shown().is_empty());
}

#[test]
fn an_account_with_a_password_has_no_sign_in_to_do_again() {
    let world = World::default().holding(an_account("acc-1", "imap"));

    assert!(matches!(
        world.again("acc-1"),
        Err(UseCaseError::SignInNotOffered)
    ));
    assert!(world.shown().is_empty());
}
