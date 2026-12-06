//! The implementation of `AccountProvider` for an account signed in through the person's browser.
//!
//! What such an account keeps is a refresh token, and what its servers are sent is an access token
//! bought with it, which lasts about an hour. One is held here for each account from the moment it
//! is bought until shortly before it runs out, so a round of every account asks the provider for
//! nothing most of the time, and an account asks for a new one at most once at a time however many
//! rounds want it at once.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant, SystemTime};

use secrecy::SecretString;

use crate::ports::account_provider::{AccountCapabilities, AccountProvider, AccountProviderError};
use crate::ports::credential::Credential;
use crate::ports::sign_in::{SignInError, SignInService};
use lyonoyl_domain::account::MailAccount;

/// How long before it runs out a token is renewed anyway.
///
/// A token handed over a moment before it lapses lapses on the way, and a machine's clock is a
/// little wrong as often as not.
const AHEAD: Duration = Duration::from_secs(5 * 60);

/// A moment, by both of this machine's clocks.
///
/// Neither is enough alone. The wall clock goes on while the machine sleeps, which the steady one
/// does not: a token bought before a night's sleep is long gone by morning, and only the wall clock
/// knows. The steady clock is never set back, which the wall clock can be: a token bought just
/// before the clock went back an hour would look good for two. A token is good while both say so.
#[derive(Debug, Clone, Copy)]
pub struct Moment {
    pub wall: SystemTime,
    pub steady: Instant,
}

impl Moment {
    pub fn now() -> Self {
        Self {
            wall: SystemTime::now(),
            steady: Instant::now(),
        }
    }

    fn later_by(self, time: Duration) -> Self {
        Self {
            wall: self.wall + time,
            steady: self.steady + time,
        }
    }

    fn before(self, other: Self) -> bool {
        self.wall < other.wall && self.steady < other.steady
    }
}

/// An access token, and when it stops being handed over.
struct Held {
    token: SecretString,
    until: Moment,
}

/// Accounts signed in through one provider's sign-in.
pub struct SignedInAccount {
    service: Arc<dyn SignInService>,
    clock: Box<dyn Fn() -> Moment + Send + Sync>,
    /// The token held for each account, by its identifier.
    held: Mutex<HashMap<String, Held>>,
    /// One lock for each account, held while a token is bought for it.
    buying: Mutex<HashMap<String, Arc<Mutex<()>>>>,
}

impl SignedInAccount {
    pub fn new(service: Arc<dyn SignInService>) -> Self {
        Self::timed_by(service, Moment::now)
    }

    /// The same, told the time by `clock`, so a test can make an hour pass.
    pub(super) fn timed_by(
        service: Arc<dyn SignInService>,
        clock: impl Fn() -> Moment + Send + Sync + 'static,
    ) -> Self {
        Self {
            service,
            clock: Box::new(clock),
            held: Mutex::new(HashMap::new()),
            buying: Mutex::new(HashMap::new()),
        }
    }

    fn held(&self) -> MutexGuard<'_, HashMap<String, Held>> {
        self.held.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The token held for an account, while it is still good to hand over.
    fn still_good(&self, account_id: &str) -> Option<SecretString> {
        let now = (self.clock)().later_by(AHEAD);
        self.held()
            .get(account_id)
            .filter(|held| now.before(held.until))
            .map(|held| held.token.clone())
    }

    /// The lock an account's buying is done under.
    fn buying_for(&self, account_id: &str) -> Arc<Mutex<()>> {
        let mut buying = self.buying.lock().unwrap_or_else(PoisonError::into_inner);
        Arc::clone(buying.entry(account_id.to_owned()).or_default())
    }

    /// A token for the account: the one held while it is good, or a new one, bought once however
    /// many ask at the same time.
    fn a_token(
        &self,
        account_id: &str,
        stored: &SecretString,
        whatever_is_held: bool,
    ) -> Result<Credential, AccountProviderError> {
        if !whatever_is_held {
            if let Some(token) = self.still_good(account_id) {
                return Ok(Credential::AccessToken(token));
            }
        }

        let lock = self.buying_for(account_id);
        let _buying = lock.lock().unwrap_or_else(PoisonError::into_inner);
        // Whoever waited here while another bought one has it now.
        if !whatever_is_held {
            if let Some(token) = self.still_good(account_id) {
                return Ok(Credential::AccessToken(token));
            }
        }

        let bought_at = (self.clock)();
        let renewed = self.service.refresh(stored).map_err(|why| match why {
            // Taken back, lapsed, or stripped of the mail: only signing in again helps.
            SignInError::Refused | SignInError::NotGiven => AccountProviderError::Unusable,
            // Out of reach, or answering in a way this build cannot use. Neither is the person's
            // to put right, and asking them to sign in again would not.
            SignInError::Offline
            | SignInError::Protocol
            | SignInError::Stopped
            | SignInError::NoBrowser => AccountProviderError::Offline,
        })?;

        self.held().insert(
            account_id.to_owned(),
            Held {
                token: renewed.token.clone(),
                until: bought_at.later_by(renewed.lasts),
            },
        );

        Ok(Credential::AccessToken(renewed.token))
    }
}

impl AccountProvider for SignedInAccount {
    fn authenticate(
        &self,
        account: &MailAccount,
        stored: &SecretString,
    ) -> Result<Credential, AccountProviderError> {
        self.a_token(account.summary().id(), stored, false)
    }

    fn refresh_credentials(
        &self,
        account: &MailAccount,
        stored: &SecretString,
    ) -> Result<Credential, AccountProviderError> {
        self.a_token(account.summary().id(), stored, true)
    }

    fn revoke_credentials(
        &self,
        account: &MailAccount,
        stored: &SecretString,
    ) -> Result<(), AccountProviderError> {
        self.forget(account.summary().id());

        self.service.revoke(stored).map_err(|why| match why {
            SignInError::Offline => AccountProviderError::Offline,
            _ => AccountProviderError::Unusable,
        })
    }

    fn forget(&self, account_id: &str) {
        self.held().remove(account_id);
    }

    fn capabilities(&self) -> AccountCapabilities {
        AccountCapabilities::OF_A_SIGN_IN
    }
}
