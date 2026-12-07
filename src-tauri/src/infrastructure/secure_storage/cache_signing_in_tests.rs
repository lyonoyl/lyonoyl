//! An account's credential made of what it keeps, through the provider of the way it signs in.

use std::sync::{Arc, Mutex};

use secrecy::{ExposeSecret, SecretString};

use super::cache::CachedCredentials;
use super::in_memory::InMemory;
use crate::infrastructure::imap::as_account_provider::ImapProviderAccount;
use crate::ports::account_provider::{
    AccountCapabilities, AccountProvider, AccountProviderError, AccountProviders,
};
use crate::ports::credential::Credential;
use crate::ports::credential_store::{
    CredentialError, CredentialPurpose, CredentialRef, CredentialStore,
};
use lyonoyl_domain::account::{Encryption, MailAccount, MailAccountSummary, ServerSettings};
use lyonoyl_domain::sign_in::SignIn;

/// A provider for accounts signed in through a browser that sells `access-` and what it was
/// given, or refuses as it is told to, and writes down what it is asked.
#[derive(Default)]
struct Selling {
    refusing: Mutex<Option<AccountProviderError>>,
    refusing_to_revoke: Mutex<bool>,
    forgotten: Mutex<Vec<String>>,
    revoked: Mutex<Vec<String>>,
}

impl AccountProvider for Selling {
    fn authenticate(
        &self,
        _account: &MailAccount,
        stored: &SecretString,
    ) -> Result<Credential, AccountProviderError> {
        match *self.refusing.lock().expect("the lock") {
            Some(why) => Err(why),
            None => Ok(Credential::AccessToken(SecretString::from(format!(
                "access-for-{}",
                stored.expose_secret()
            )))),
        }
    }

    fn refresh_credentials(
        &self,
        account: &MailAccount,
        stored: &SecretString,
    ) -> Result<Credential, AccountProviderError> {
        self.authenticate(account, stored)
    }

    fn revoke_credentials(
        &self,
        _account: &MailAccount,
        stored: &SecretString,
    ) -> Result<(), AccountProviderError> {
        if *self.refusing_to_revoke.lock().expect("the lock") {
            return Err(AccountProviderError::Offline);
        }
        self.revoked
            .lock()
            .expect("the lock")
            .push(stored.expose_secret().to_owned());
        Ok(())
    }

    fn forget(&self, account_id: &str) {
        self.forgotten
            .lock()
            .expect("the lock")
            .push(account_id.to_owned());
    }

    fn capabilities(&self) -> AccountCapabilities {
        AccountCapabilities::OF_A_SIGN_IN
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

fn keeping(store: &InMemory, id: &str, purpose: CredentialPurpose, secret: &str) {
    store
        .save(
            &CredentialRef::new(id, purpose),
            &SecretString::from(secret.to_owned()),
        )
        .expect("kept");
}

/// A set over `store` whose accounts signed in through a browser are sold their tokens by `selling`.
fn signing_in(store: &InMemory, selling: &Arc<Selling>) -> CachedCredentials<InMemory> {
    CachedCredentials::new(store.clone()).signing_in_through(
        AccountProviders::of_passwords(Arc::new(ImapProviderAccount))
            .signing_in(SignIn::Google, selling.clone()),
    )
}

fn the_token_of(account_id: &str) -> CredentialRef {
    CredentialRef::new(account_id, CredentialPurpose::OAuthRefreshToken)
}

fn shown(credential: Result<Credential, CredentialError>) -> String {
    match credential.expect("a credential") {
        Credential::Password(password) => format!("password {}", password.expose_secret()),
        Credential::AccessToken(token) => format!("token {}", token.expose_secret()),
    }
}

#[test]
fn a_password_account_is_sent_its_password_with_providers_or_without() {
    let store = InMemory::default();
    keeping(
        &store,
        "acc-1",
        CredentialPurpose::ImapPassword,
        "correct horse",
    );
    let account = an_account("acc-1", "imap");

    assert_eq!(
        shown(CachedCredentials::new(store.clone()).credential_for(&account)),
        "password correct horse"
    );
    assert_eq!(
        shown(signing_in(&store, &Arc::default()).credential_for(&account)),
        "password correct horse"
    );
}

#[test]
fn an_account_signed_in_through_a_browser_is_sent_a_token_bought_with_what_it_keeps() {
    let store = InMemory::default();
    keeping(
        &store,
        "acc-1",
        CredentialPurpose::OAuthRefreshToken,
        "refresh-0",
    );
    // A password under the same account is not what such an account sends.
    keeping(
        &store,
        "acc-1",
        CredentialPurpose::ImapPassword,
        "a stray password",
    );

    assert_eq!(
        shown(signing_in(&store, &Arc::default()).credential_for(&an_account("acc-1", "google"))),
        "token access-for-refresh-0"
    );
}

#[test]
fn an_account_signing_in_a_way_this_build_lacks_is_said_to_be_so() {
    let store = InMemory::default();
    keeping(
        &store,
        "acc-1",
        CredentialPurpose::OAuthRefreshToken,
        "refresh-0",
    );

    assert_eq!(
        CachedCredentials::new(store.clone())
            .credential_for(&an_account("acc-1", "google"))
            .map(|_| ()),
        Err(CredentialError::NotOffered)
    );
    // A build made without a client for Google is given no provider for it either.
    let without_google = CachedCredentials::new(store).signing_in_through(
        AccountProviders::of_passwords(Arc::new(ImapProviderAccount)),
    );
    assert_eq!(
        without_google
            .credential_for(&an_account("acc-1", "google"))
            .map(|_| ()),
        Err(CredentialError::NotOffered)
    );
}

#[test]
fn a_provider_that_will_not_sell_says_whether_to_sign_in_again_or_to_wait() {
    let store = InMemory::default();
    keeping(
        &store,
        "acc-1",
        CredentialPurpose::OAuthRefreshToken,
        "refresh-0",
    );
    let selling = Arc::new(Selling::default());
    let credentials = signing_in(&store, &selling);
    let account = an_account("acc-1", "google");

    *selling.refusing.lock().expect("the lock") = Some(AccountProviderError::Unusable);
    assert_eq!(
        credentials.credential_for(&account).map(|_| ()),
        Err(CredentialError::Refused)
    );
    *selling.refusing.lock().expect("the lock") = Some(AccountProviderError::Offline);
    assert_eq!(
        credentials.credential_for(&account).map(|_| ()),
        Err(CredentialError::IssuerOffline)
    );
}

#[test]
fn what_was_bought_with_a_secret_is_let_go_of_when_the_secret_changes_or_goes() {
    let store = InMemory::default();
    let selling = Arc::new(Selling::default());
    let credentials = signing_in(&store, &selling);
    let reference = CredentialRef::new("acc-1", CredentialPurpose::OAuthRefreshToken);

    credentials
        .save(&reference, &SecretString::from("refresh-1".to_owned()))
        .expect("kept");
    credentials.delete(&reference).expect("taken out");

    assert_eq!(
        *selling.forgotten.lock().expect("the lock"),
        ["acc-1", "acc-1"]
    );
}

#[test]
fn letting_an_account_go_takes_its_token_out_and_its_grant_back() {
    let store = InMemory::default();
    keeping(
        &store,
        "acc-1",
        CredentialPurpose::OAuthRefreshToken,
        "refresh-0",
    );
    let selling = Arc::new(Selling::default());
    let credentials = signing_in(&store, &selling);

    assert_eq!(credentials.let_go(&an_account("acc-1", "google")), Ok(()));

    assert_eq!(*selling.revoked.lock().expect("the lock"), ["refresh-0"]);
    assert_eq!(
        store.read(&the_token_of("acc-1")).map(|_| ()),
        Err(CredentialError::NotFound)
    );
}

#[test]
fn a_password_has_nobody_to_tell_and_keeps_what_it_keeps() {
    let store = InMemory::default();
    keeping(
        &store,
        "acc-2",
        CredentialPurpose::ImapPassword,
        "correct horse",
    );
    let selling = Arc::new(Selling::default());
    let credentials = signing_in(&store, &selling);

    assert_eq!(credentials.let_go(&an_account("acc-2", "imap")), Ok(()));
    // An account whose token is already gone has nothing to take back.
    assert_eq!(credentials.let_go(&an_account("acc-3", "google")), Ok(()));

    assert!(selling.revoked.lock().expect("the lock").is_empty());
    assert!(store.keeps(
        &CredentialRef::new("acc-2", CredentialPurpose::ImapPassword),
        &SecretString::from("correct horse".to_owned())
    ));
}

#[test]
fn a_grant_that_cannot_be_taken_back_is_not_a_refusal() {
    let store = InMemory::default();
    keeping(
        &store,
        "acc-1",
        CredentialPurpose::OAuthRefreshToken,
        "refresh-0",
    );
    let selling = Arc::new(Selling::default());
    *selling.refusing_to_revoke.lock().expect("the lock") = true;
    let credentials = signing_in(&store, &selling);

    assert_eq!(credentials.let_go(&an_account("acc-1", "google")), Ok(()));
    assert_eq!(
        store.read(&the_token_of("acc-1")).map(|_| ()),
        Err(CredentialError::NotFound)
    );
}

/// A store that will not take anything out.
struct Refusing(InMemory);

impl CredentialStore for Refusing {
    fn save(
        &self,
        reference: &CredentialRef,
        secret: &SecretString,
    ) -> Result<(), CredentialError> {
        self.0.save(reference, secret)
    }

    fn read(&self, reference: &CredentialRef) -> Result<SecretString, CredentialError> {
        self.0.read(reference)
    }

    fn delete(&self, _reference: &CredentialRef) -> Result<(), CredentialError> {
        Err(CredentialError::Unavailable)
    }
}

#[test]
fn a_token_the_store_will_not_let_go_of_keeps_its_grant() {
    let store = InMemory::default();
    keeping(
        &store,
        "acc-1",
        CredentialPurpose::OAuthRefreshToken,
        "refresh-0",
    );
    let selling = Arc::new(Selling::default());
    let credentials = CachedCredentials::new(Refusing(store)).signing_in_through(
        AccountProviders::of_passwords(Arc::new(ImapProviderAccount))
            .signing_in(SignIn::Google, selling.clone()),
    );

    assert_eq!(
        credentials.let_go(&an_account("acc-1", "google")),
        Err(CredentialError::Unavailable)
    );
    assert!(selling.revoked.lock().expect("the lock").is_empty());
}

#[test]
fn a_handle_sharing_the_set_signs_in_the_same_way() {
    let store = InMemory::default();
    keeping(
        &store,
        "acc-1",
        CredentialPurpose::OAuthRefreshToken,
        "refresh-0",
    );
    let held = signing_in(&store, &Arc::default());

    assert_eq!(
        shown(
            held.sharing(store)
                .credential_for(&an_account("acc-1", "google"))
        ),
        "token access-for-refresh-0"
    );
}
