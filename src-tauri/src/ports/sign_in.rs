//! Signing an account in through the person's browser, at the provider that keeps its mail.
//!
//! Two outside things, so two ports. The provider's own service is reached over the network: it
//! builds the page a person signs in on, exchanges what the browser brings back for tokens, renews
//! them and takes them back. The person's browser is on this machine: it shows that page and comes
//! back to this application with the answer. The use case that adds the account walks between the
//! two, and neither knows the other.
//!
//! Everything here is this application's own shape. What a provider writes on the wire is read
//! into these types inside its service and goes no further.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;

use secrecy::SecretString;
use thiserror::Error;

use lyonoyl_domain::provider::ServerSettings;
use lyonoyl_domain::sign_in::SignIn;

/// One sign-in as the provider's page is told about it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Attempt {
    /// The address on this machine the browser is sent back to.
    pub returns_to: String,
    /// A value the answer has to carry back unchanged. An answer without it is not this sign-in's.
    pub state: String,
    /// The hash of a secret only this sign-in holds. The answer is exchanged for tokens with the
    /// secret itself, so an answer taken by anybody else on the way back is worth nothing to them.
    pub challenge: String,
}

/// What the browser came back with, and what proves it was this sign-in that asked.
pub struct Authorized {
    /// The provider's answer, exchanged for tokens once and worth nothing after.
    pub code: SecretString,
    /// The secret whose hash the page was given.
    pub verifier: SecretString,
    /// Where the browser came back to, which the exchange names again.
    pub returned_to: String,
}

/// Never the code or the verifier, in any form.
impl std::fmt::Debug for Authorized {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        out.debug_struct("Authorized")
            .field("returned_to", &self.returned_to)
            .finish_non_exhaustive()
    }
}

/// What a sign-in brings: who signed in, and the tokens their mail is read and sent with.
pub struct Grant {
    /// The address of the mailbox the tokens open, as the provider says it.
    pub email: String,
    /// The name that mailbox signs its mail with at the provider, or nothing.
    pub name: String,
    /// What buys a new access token without asking the person again. Kept in the store this
    /// device keeps its secrets in, and nowhere else.
    pub refresh_token: SecretString,
    /// What the servers are sent, for as long as it lasts.
    pub access_token: SecretString,
    pub lasts: Duration,
}

/// Never a token, and never the address: this is personal data.
impl std::fmt::Debug for Grant {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        out.debug_struct("Grant")
            .field("lasts", &self.lasts)
            .finish_non_exhaustive()
    }
}

/// An access token renewed.
pub struct Renewed {
    pub token: SecretString,
    pub lasts: Duration,
}

impl std::fmt::Debug for Renewed {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        out.debug_struct("Renewed")
            .field("lasts", &self.lasts)
            .finish_non_exhaustive()
    }
}

/// How a sign-in, or a renewal, did not go.
///
/// Each one is a different next step for the person, so none of them is folded into another.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum SignInError {
    /// The person stopped waiting, or left the page for longer than a sign-in is waited for.
    #[error("the sign-in was stopped")]
    Stopped,
    /// The person said no on the provider's page, or took away the permission to read their mail.
    #[error("access to the mail was not given")]
    NotGiven,
    /// The provider no longer accepts what this application holds: the access was taken back, or
    /// has lapsed. Only signing in again puts it right.
    #[error("the provider no longer accepts this sign-in")]
    Refused,
    /// The provider could not be reached.
    #[error("the provider cannot be reached")]
    Offline,
    /// The provider answered in a way this build cannot use.
    #[error("the provider answered in a way this build cannot use")]
    Protocol,
    /// The browser could not be asked to show the page, or there was nowhere on this machine for
    /// it to come back to.
    #[error("the browser could not be used to sign in")]
    NoBrowser,
}

/// Whether the person has stopped waiting for a sign-in.
///
/// Held by whoever waits and by whoever can stop the wait. Once stopped, it stays stopped: a new
/// sign-in gets a new one.
#[derive(Debug, Clone, Default)]
pub struct StopSignIn(Arc<AtomicBool>);

impl StopSignIn {
    pub fn stop(&self) {
        self.0.store(true, Ordering::SeqCst);
    }

    pub fn stopped(&self) -> bool {
        self.0.load(Ordering::SeqCst)
    }
}

/// A provider's own service, reached over the network.
pub trait SignInService: Send + Sync {
    /// The way of signing in this service is.
    fn signs_in(&self) -> SignIn;

    /// The page the person signs in on, for this attempt. `hint` is the address expected, when an
    /// account already here is signed in again, so the provider offers that one first.
    fn page(&self, attempt: &Attempt, hint: Option<&str>) -> String;

    /// Exchanges what the browser brought back for the account's tokens, and says who signed in.
    fn exchange(&self, authorized: &Authorized) -> Result<Grant, SignInError>;

    /// A new access token, bought with the refresh token a sign-in gave.
    fn refresh(&self, refresh_token: &SecretString) -> Result<Renewed, SignInError>;

    /// Tells the provider the access it gave is no longer wanted.
    fn revoke(&self, token: &SecretString) -> Result<(), SignInError>;

    /// Where the provider's mail is read and where messages are handed over.
    fn servers(&self) -> ServerSettings;
}

/// The person's browser, on this machine.
pub trait Browser: Send + Sync {
    /// Shows the page `page_for` gives for a new attempt, and waits for the browser to come back
    /// with the answer. `words` is what the browser shows once it is back.
    fn authorize(
        &self,
        page_for: &dyn Fn(&Attempt) -> String,
        words: &str,
        stop: &StopSignIn,
    ) -> Result<Authorized, SignInError>;
}

/// The services this build can sign in through: the ones it was built with a client for.
#[derive(Clone, Default)]
pub struct SignInServices(Vec<Arc<dyn SignInService>>);

impl SignInServices {
    pub fn new(services: Vec<Arc<dyn SignInService>>) -> Self {
        Self(services)
    }

    /// The service for a way of signing in, if this build has one.
    pub fn of(&self, kind: SignIn) -> Option<Arc<dyn SignInService>> {
        self.0
            .iter()
            .find(|service| service.signs_in() == kind)
            .cloned()
    }

    /// Every way of signing in this build offers besides a password, in the order it offers them.
    pub fn offered(&self) -> Vec<SignIn> {
        self.0.iter().map(|service| service.signs_in()).collect()
    }
}
