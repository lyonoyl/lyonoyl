//! An account signed in through a browser, over a provider that counts what it is asked and a clock
//! a test moves.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime};

use secrecy::{ExposeSecret, SecretString};

use super::signed_in_account::{Moment, SignedInAccount};
use crate::ports::account_provider::{AccountCapabilities, AccountProvider, AccountProviderError};
use crate::ports::credential::Credential;
use crate::ports::sign_in::{Attempt, Authorized, Grant, Renewed, SignInError, SignInService};
use lyonoyl_domain::account::{Encryption, MailAccount, MailAccountSummary, ServerSettings};
use lyonoyl_domain::provider;
use lyonoyl_domain::sign_in::SignIn;

/// A provider that sells numbered tokens lasting an hour, or refuses as it is told to.
#[derive(Default)]
struct Provider {
    sold: AtomicUsize,
    refusing: Mutex<Option<SignInError>>,
    /// How long one sale takes, so several asking at once really are at once.
    slow: Mutex<Duration>,
    revoked: Mutex<Vec<String>>,
}

impl Provider {
    fn refusing(&self, why: Option<SignInError>) {
        *self.refusing.lock().expect("the lock") = why;
    }
}

impl SignInService for Provider {
    fn signs_in(&self) -> SignIn {
        SignIn::Google
    }

    fn page(&self, _attempt: &Attempt, _hint: Option<&str>) -> String {
        String::new()
    }

    fn exchange(&self, _authorized: &Authorized) -> Result<Grant, SignInError> {
        Err(SignInError::Protocol)
    }

    fn refresh(&self, refresh_token: &SecretString) -> Result<Renewed, SignInError> {
        assert_eq!(refresh_token.expose_secret(), "refresh-0");
        std::thread::sleep(*self.slow.lock().expect("the lock"));
        if let Some(why) = *self.refusing.lock().expect("the lock") {
            return Err(why);
        }
        let sold = self.sold.fetch_add(1, Ordering::SeqCst) + 1;

        Ok(Renewed {
            token: SecretString::from(format!("access-{sold}")),
            lasts: Duration::from_secs(3599),
        })
    }

    fn revoke(&self, token: &SecretString) -> Result<(), SignInError> {
        self.revoked
            .lock()
            .expect("the lock")
            .push(token.expose_secret().to_owned());
        match *self.refusing.lock().expect("the lock") {
            Some(why) => Err(why),
            None => Ok(()),
        }
    }

    fn servers(&self) -> provider::ServerSettings {
        provider::ServerSettings {
            imap_host: "imap.example.com".to_owned(),
            imap_port: 993,
            imap_encryption: Encryption::Tls,
            smtp: None,
        }
    }
}

/// A clock that moves only when a test moves it: each of its two hands on its own.
#[derive(Clone)]
struct Clock(Arc<Mutex<Moment>>);

impl Clock {
    fn new() -> Self {
        Self(Arc::new(Mutex::new(Moment {
            wall: SystemTime::now(),
            steady: Instant::now(),
        })))
    }

    fn now(&self) -> Moment {
        *self.0.lock().expect("the lock")
    }

    fn passes(&self, wall: Duration, steady: Duration) {
        let mut now = self.0.lock().expect("the lock");
        now.wall += wall;
        now.steady += steady;
    }

    fn set_back(&self, wall: Duration) {
        self.0.lock().expect("the lock").wall -= wall;
    }
}

fn an_account(id: &str) -> MailAccount {
    MailAccount::new(
        MailAccountSummary::new(id, "zeta@example.com", "Zeta Quorin", "google")
            .expect("well-formed"),
        ServerSettings::new("imap.example.com", 993, Encryption::Tls).expect("valid"),
        "zeta@example.com",
    )
    .expect("well-formed")
}

fn stored() -> SecretString {
    SecretString::from("refresh-0".to_owned())
}

fn signed_in() -> (SignedInAccount, Arc<Provider>, Clock) {
    let provider = Arc::new(Provider::default());
    let clock = Clock::new();
    let telling = clock.clone();
    let account = SignedInAccount::timed_by(provider.clone(), move || telling.now());

    (account, provider, clock)
}

/// The access token a credential is, or a failure if it is a password.
fn token(credential: Result<Credential, AccountProviderError>) -> String {
    match credential.expect("a credential") {
        Credential::AccessToken(token) => token.expose_secret().to_owned(),
        Credential::Password(_) => panic!("an account signed in through a browser has no password"),
    }
}

#[test]
fn a_token_is_bought_once_and_handed_over_while_it_is_good() {
    let (signed_in, provider, clock) = signed_in();
    let account = an_account("acc-1");

    assert_eq!(
        token(signed_in.authenticate(&account, &stored())),
        "access-1"
    );
    clock.passes(Duration::from_secs(50 * 60), Duration::from_secs(50 * 60));
    assert_eq!(
        token(signed_in.authenticate(&account, &stored())),
        "access-1"
    );

    assert_eq!(provider.sold.load(Ordering::SeqCst), 1);
}

#[test]
fn a_token_close_to_running_out_is_bought_again() {
    let (signed_in, _provider, clock) = signed_in();
    let account = an_account("acc-1");

    token(signed_in.authenticate(&account, &stored()));
    // Four minutes left of the hour: within the five a token is renewed ahead of.
    clock.passes(
        Duration::from_secs(3599 - 4 * 60),
        Duration::from_secs(3599 - 4 * 60),
    );

    assert_eq!(
        token(signed_in.authenticate(&account, &stored())),
        "access-2"
    );
}

#[test]
fn a_night_asleep_runs_a_token_out_though_the_steady_clock_stood_still() {
    let (signed_in, _provider, clock) = signed_in();
    let account = an_account("acc-1");

    token(signed_in.authenticate(&account, &stored()));
    clock.passes(Duration::from_secs(8 * 3600), Duration::ZERO);

    assert_eq!(
        token(signed_in.authenticate(&account, &stored())),
        "access-2"
    );
}

#[test]
fn a_clock_set_back_does_not_keep_a_token_past_its_hour() {
    let (signed_in, _provider, clock) = signed_in();
    let account = an_account("acc-1");

    token(signed_in.authenticate(&account, &stored()));
    clock.set_back(Duration::from_secs(3600));
    clock.passes(Duration::from_secs(3600), Duration::from_secs(3600));

    assert_eq!(
        token(signed_in.authenticate(&account, &stored())),
        "access-2"
    );
}

#[test]
fn rounds_asking_for_one_account_at_once_buy_one_token() {
    let (signed_in, provider, _clock) = signed_in();
    *provider.slow.lock().expect("the lock") = Duration::from_millis(100);
    let signed_in = Arc::new(signed_in);

    let asking: Vec<_> = (0..8)
        .map(|_| {
            let signed_in = Arc::clone(&signed_in);
            std::thread::spawn(move || {
                token(signed_in.authenticate(&an_account("acc-1"), &stored()))
            })
        })
        .collect();
    let handed: Vec<String> = asking
        .into_iter()
        .map(|round| round.join().expect("a round"))
        .collect();

    assert_eq!(provider.sold.load(Ordering::SeqCst), 1);
    assert!(handed.iter().all(|token| token == "access-1"), "{handed:?}");
}

#[test]
fn each_account_holds_its_own_token() {
    let (signed_in, provider, _clock) = signed_in();

    let first = token(signed_in.authenticate(&an_account("acc-1"), &stored()));
    let second = token(signed_in.authenticate(&an_account("acc-2"), &stored()));

    assert_ne!(first, second);
    assert_eq!(provider.sold.load(Ordering::SeqCst), 2);
}

#[test]
fn a_grant_taken_back_is_unusable_and_a_provider_out_of_reach_is_not() {
    let (signed_in, provider, _clock) = signed_in();
    let account = an_account("acc-1");

    for (refused, answer) in [
        (SignInError::Refused, AccountProviderError::Unusable),
        (SignInError::NotGiven, AccountProviderError::Unusable),
        (SignInError::Offline, AccountProviderError::Offline),
        (SignInError::Protocol, AccountProviderError::Offline),
    ] {
        provider.refusing(Some(refused));
        assert_eq!(
            signed_in.authenticate(&account, &stored()).map(|_| ()),
            Err(answer),
            "{refused:?}"
        );
    }
}

#[test]
fn a_purchase_that_failed_is_not_held() {
    let (signed_in, provider, _clock) = signed_in();
    let account = an_account("acc-1");

    provider.refusing(Some(SignInError::Offline));
    assert!(signed_in.authenticate(&account, &stored()).is_err());
    provider.refusing(None);

    assert_eq!(
        token(signed_in.authenticate(&account, &stored())),
        "access-1"
    );
}

#[test]
fn refreshing_buys_a_new_token_whatever_is_held() {
    let (signed_in, _provider, _clock) = signed_in();
    let account = an_account("acc-1");

    token(signed_in.authenticate(&account, &stored()));

    assert_eq!(
        token(signed_in.refresh_credentials(&account, &stored())),
        "access-2"
    );
    assert_eq!(
        token(signed_in.authenticate(&account, &stored())),
        "access-2"
    );
}

#[test]
fn a_token_let_go_of_is_bought_again() {
    let (signed_in, _provider, _clock) = signed_in();
    let account = an_account("acc-1");

    token(signed_in.authenticate(&account, &stored()));
    signed_in.forget("acc-1");

    assert_eq!(
        token(signed_in.authenticate(&account, &stored())),
        "access-2"
    );
}

#[test]
fn removing_an_account_takes_its_grant_back_and_lets_go_of_its_token() {
    let (signed_in, provider, _clock) = signed_in();
    let account = an_account("acc-1");
    token(signed_in.authenticate(&account, &stored()));

    assert_eq!(signed_in.revoke_credentials(&account, &stored()), Ok(()));

    assert_eq!(*provider.revoked.lock().expect("the lock"), ["refresh-0"]);
    assert_eq!(
        token(signed_in.authenticate(&account, &stored())),
        "access-2"
    );
}

#[test]
fn a_grant_that_could_not_be_taken_back_says_why() {
    let (signed_in, provider, _clock) = signed_in();
    let account = an_account("acc-1");

    provider.refusing(Some(SignInError::Offline));
    assert_eq!(
        signed_in.revoke_credentials(&account, &stored()),
        Err(AccountProviderError::Offline)
    );
}

#[test]
fn an_account_signed_in_through_a_browser_renews_and_can_be_taken_back() {
    let (signed_in, _provider, _clock) = signed_in();

    assert_eq!(signed_in.capabilities(), AccountCapabilities::OF_A_SIGN_IN);
}
