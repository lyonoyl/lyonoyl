// Reached from the composition root once an account can be added.
#![allow(dead_code)]

use secrecy::SecretString;
use thiserror::Error;

use crate::ports::credential::Credential;
use lyonoyl_domain::account::MailAccount;
use lyonoyl_domain::sign_in::SignIn;

/// Where secrets live.
///
/// Passwords and refresh tokens never reach SQLite, a log line, an error message or a sync payload.
/// The database keeps a [`CredentialRef`], which names an entry in the store and is useless on its
/// own. The store is the system's own, or on a Linux desktop whose first start found none, a file
/// opened with a master password.

#[derive(Debug, Clone, Copy, Error, PartialEq, Eq)]
pub enum CredentialError {
    /// The store cannot be reached: the system's own locked, absent or refused, or a file of secrets
    /// closed or unwritable.
    #[error("the credential store is unavailable")]
    Unavailable,
    /// There is no entry under that name.
    #[error("no credential is stored under that name")]
    NotFound,
    /// Whoever issued what is stored no longer accepts it: an account signed in through a browser
    /// whose access was taken back, or has lapsed. Only signing in again puts it right.
    #[error("the stored credential is no longer accepted")]
    Refused,
    /// Whoever issues a fresh credential for what is stored could not be reached.
    #[error("the credential's issuer cannot be reached")]
    IssuerOffline,
    /// The account signs in a way this build was made without: what it keeps is here, and nothing
    /// here can make a credential of it.
    #[error("this build cannot sign in the way the account does")]
    NotOffered,
}

/// What a stored secret is for. Two secrets of one account never collide.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CredentialPurpose {
    /// The password used to read mail.
    ImapPassword,
    /// The password used to send mail, when the provider wants a separate one.
    SmtpPassword,
    /// The token that buys new access tokens.
    OAuthRefreshToken,
    /// The key the mail kept on this device is sealed under. Not an account's: one per
    /// installation, so a message stays readable after the account it arrived in is removed.
    MessageKey,
    /// The key the databases themselves are encrypted with. One per installation, and separate
    /// material from the one messages are sealed under: two things unlocked by one number is one
    /// number that cannot be changed for either.
    DatabaseKey,
}

impl CredentialPurpose {
    /// The text that goes into the entry name. Stored, so it must not be renamed.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::ImapPassword => "imap-password",
            Self::SmtpPassword => "smtp-password",
            Self::OAuthRefreshToken => "oauth-refresh-token",
            Self::MessageKey => "message-key",
            Self::DatabaseKey => "database-key",
        }
    }

    /// The secret an account that signs in so keeps: the password it was given, or what a sign-in
    /// through the browser left, which buys an access token whenever one is wanted.
    pub fn kept_for(sign_in: SignIn) -> Self {
        match sign_in {
            SignIn::Password => Self::ImapPassword,
            SignIn::Google => Self::OAuthRefreshToken,
        }
    }
}

/// Names one entry in the store. Carries no secret and is safe to store and to log.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CredentialRef {
    pub account_id: String,
    pub purpose: CredentialPurpose,
}

impl CredentialRef {
    pub fn new(account_id: impl Into<String>, purpose: CredentialPurpose) -> Self {
        Self {
            account_id: account_id.into(),
            purpose,
        }
    }
}

/// A store reached through a reference is still a store. Lets a wrapper — a cache, a decorator —
/// be handed to a use case without cloning what it holds.
impl<C: CredentialStore + ?Sized> CredentialStore for &C {
    fn save(
        &self,
        reference: &CredentialRef,
        secret: &SecretString,
    ) -> Result<(), CredentialError> {
        (**self).save(reference, secret)
    }

    fn read(&self, reference: &CredentialRef) -> Result<SecretString, CredentialError> {
        (**self).read(reference)
    }

    fn delete(&self, reference: &CredentialRef) -> Result<(), CredentialError> {
        (**self).delete(reference)
    }

    // Both passed on as well, and not left to the defaults below: a store reached through a
    // reference that answered with a password for an account signed in through a browser would
    // be asking for a secret that account never had.
    fn credential_for(&self, account: &MailAccount) -> Result<Credential, CredentialError> {
        (**self).credential_for(account)
    }

    fn let_go(&self, account: &MailAccount) -> Result<(), CredentialError> {
        (**self).let_go(account)
    }
}

/// Reading and writing secrets in the store this device keeps them in.
pub trait CredentialStore: Send + Sync {
    fn save(&self, reference: &CredentialRef, secret: &SecretString)
        -> Result<(), CredentialError>;

    fn read(&self, reference: &CredentialRef) -> Result<SecretString, CredentialError>;

    /// Removing an account removes its secrets. A missing entry is not a failure: the account is
    /// gone either way.
    fn delete(&self, reference: &CredentialRef) -> Result<(), CredentialError>;

    /// What an account's servers are sent, now.
    ///
    /// Asked by account rather than by the name of a secret, because which secret that is, and
    /// what is made of it, depends on how the account signs in. A store on its own answers for a
    /// password account and nothing else; the store this application runs on also knows every way
    /// of signing in it was built with, and answers an account signed in through a browser with an
    /// access token fresh enough to use.
    fn credential_for(&self, account: &MailAccount) -> Result<Credential, CredentialError> {
        let sign_in = account.summary().sign_in();
        if sign_in != SignIn::Password {
            return Err(CredentialError::NotFound);
        }
        let password = self.read(&CredentialRef::new(
            account.summary().id(),
            CredentialPurpose::kept_for(sign_in),
        ))?;
        Ok(Credential::password(password))
    }

    /// Lets go of what an account was granted by whoever issued its credential: what it keeps is
    /// taken out of the store, and then the grant is taken back where it was given.
    ///
    /// In that order, so a store that refuses — and answers so — has changed nothing, the grant
    /// included. A grant that cannot be taken back is not a refusal: once what it was given with is
    /// gone from here, nothing here can use it. A password has nobody to tell, and keeps what it
    /// keeps for the caller to take out.
    fn let_go(&self, _account: &MailAccount) -> Result<(), CredentialError> {
        Ok(())
    }
}
