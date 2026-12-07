use std::sync::Arc;

use secrecy::SecretString;
use thiserror::Error;

use crate::ports::credential::Credential;
use lyonoyl_domain::account::MailAccount;
use lyonoyl_domain::sign_in::SignIn;

/// How an account proves who it is, whatever kind of account it is.
///
/// One implementation for each way of signing in: `ImapProviderAccount` for a password, which is
/// sent as it was stored, and `SignedInAccount` for an account signed in through the person's
/// browser, which is sent an access token bought with what that sign-in left. Everything above
/// this point asks for the credential to send and does not care which of the two answered.
///
/// The trait is the seam. A provider added later is a new service behind the account signed in
/// through a browser, not a change to the four layers above it. Nothing here names a provider or
/// carries an identifier.
pub trait AccountProvider: Send + Sync {
    /// The credential to send, for an account and the secret stored against it.
    ///
    /// For a password account this is the password, handed straight through. For an account
    /// signed in through a browser it is an access token, held from earlier while it has time left
    /// or bought now with the stored one — which is why this returns a credential rather than
    /// taking one: what to send is the provider's answer, not the caller's.
    fn authenticate(
        &self,
        account: &MailAccount,
        stored: &SecretString,
    ) -> Result<Credential, AccountProviderError>;

    /// Buys a fresh credential, whatever is held.
    ///
    /// A password account has nothing to refresh: the password is as good as it will ever be, and
    /// a server refusing it means the person has to supply another. So this answers
    /// [`AccountProviderError::NothingToRefresh`], and the caller's answer to that is to ask.
    fn refresh_credentials(
        &self,
        account: &MailAccount,
        stored: &SecretString,
    ) -> Result<Credential, AccountProviderError>;

    /// Tells whoever issued the credential that it is no longer wanted.
    ///
    /// Removing an account removes its secrets from this device either way; this is the half that
    /// reaches outward. A password account has nobody to tell — a password is not issued, it is
    /// chosen — so this does nothing and says so.
    fn revoke_credentials(
        &self,
        account: &MailAccount,
        stored: &SecretString,
    ) -> Result<(), AccountProviderError>;

    /// Lets go of whatever this provider holds in memory for an account: a token bought with a
    /// secret that has just been replaced, or taken out. A password account holds nothing.
    fn forget(&self, _account_id: &str) {}

    /// What this kind of account can be asked to do.
    ///
    /// Read by the interface, so that a screen offers what is possible rather than what is
    /// imagined. Every account answers the same, and nothing branches on the kind of account;
    /// whatever does, asks here.
    fn capabilities(&self) -> AccountCapabilities;
}

/// What an account supports, as facts rather than as a provider's name.
///
/// Never "is this Gmail". A screen that asks which provider an account belongs to is a screen that
/// will be wrong about the next one; a screen that asks what the account can do keeps working.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AccountCapabilities {
    /// Whether the credential can be renewed without asking the person for anything.
    ///
    /// False for a password: when a server stops accepting one, somebody has to type another.
    pub can_refresh: bool,
    /// Whether whoever issued the credential can be told it is finished with.
    pub can_revoke: bool,
}

impl AccountCapabilities {
    /// What an account holding a password can do, which is neither of those things.
    pub const OF_A_PASSWORD: Self = Self {
        can_refresh: false,
        can_revoke: false,
    };

    /// What an account signed in through a browser can do, which is both.
    pub const OF_A_SIGN_IN: Self = Self {
        can_refresh: true,
        can_revoke: true,
    };
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum AccountProviderError {
    /// This kind of account has nothing to refresh. Not a failure: the answer is to ask the person.
    #[error("this account's credential cannot be renewed by itself")]
    NothingToRefresh,
    /// Whoever issues the credential could not be reached.
    #[error("the provider cannot be reached")]
    Offline,
    /// The stored secret is not one this provider can use, or not one it accepts any more: the
    /// answer is to sign in again.
    #[error("the stored credential cannot be used")]
    Unusable,
}

/// The provider of each way of signing in this build knows.
///
/// A password always has one. A way of signing in this build was not given a provider for — one a
/// newer build stored, or one this build was made without a client for — has none, and an account
/// of that kind has nothing to send until it is signed in again.
#[derive(Clone)]
pub struct AccountProviders {
    password: Arc<dyn AccountProvider>,
    signed_in: Vec<(SignIn, Arc<dyn AccountProvider>)>,
}

impl AccountProviders {
    /// Every account signs in with a password, and nothing else is known.
    pub fn of_passwords(password: Arc<dyn AccountProvider>) -> Self {
        Self {
            password,
            signed_in: Vec::new(),
        }
    }

    /// The same, knowing one more way of signing in.
    pub fn signing_in(mut self, kind: SignIn, provider: Arc<dyn AccountProvider>) -> Self {
        self.signed_in.retain(|(known, _)| *known != kind);
        self.signed_in.push((kind, provider));
        self
    }

    /// The provider for an account that signs in so, if this build has one.
    pub fn of(&self, kind: SignIn) -> Option<&dyn AccountProvider> {
        match kind {
            SignIn::Password => Some(&*self.password),
            other => self
                .signed_in
                .iter()
                .find(|(known, _)| *known == other)
                .map(|(_, provider)| &**provider),
        }
    }

    /// Lets every provider go of what it holds for an account.
    pub fn forget(&self, account_id: &str) {
        self.password.forget(account_id);
        for (_, provider) in &self.signed_in {
            provider.forget(account_id);
        }
    }
}
