//! Naming an account, against accounts kept in memory.

use std::sync::Mutex;

use lyonoyl_domain::account::{
    Encryption, MailAccount, MailAccountSummary, ServerSettings, Submission,
};
use lyonoyl_domain::sign_in::SignIn;

use super::*;
use crate::ports::account_repository::AccountRepositoryError;

/// Accounts kept in memory, and whether keeping one is refused.
struct Accounts {
    stored: Mutex<Vec<MailAccount>>,
    refusing: bool,
}

impl Accounts {
    fn holding(account: MailAccount) -> Self {
        Self {
            stored: Mutex::new(vec![account]),
            refusing: false,
        }
    }

    fn refusing(account: MailAccount) -> Self {
        Self {
            refusing: true,
            ..Self::holding(account)
        }
    }

    fn kept(&self) -> Vec<MailAccount> {
        self.stored.lock().expect("the lock").clone()
    }
}

impl AccountRepository for &Accounts {
    fn list(&self) -> Result<Vec<MailAccountSummary>, AccountRepositoryError> {
        unreachable!("naming an account lists none")
    }

    fn able_to_send(&self) -> Result<Vec<String>, AccountRepositoryError> {
        unreachable!("naming an account asks nobody who can send")
    }

    fn find(&self, account_id: &str) -> Result<Option<MailAccount>, AccountRepositoryError> {
        Ok(self
            .kept()
            .into_iter()
            .find(|account| account.summary().id() == account_id))
    }

    fn find_by_email(&self, _email: &str) -> Result<Option<String>, AccountRepositoryError> {
        unreachable!("an account is named by its identifier")
    }

    fn save(&self, account: &MailAccount) -> Result<(), AccountRepositoryError> {
        if self.refusing {
            return Err(AccountRepositoryError::Unavailable);
        }
        let mut stored = self.stored.lock().expect("the lock");
        stored.retain(|kept| kept.summary().id() != account.summary().id());
        stored.push(account.clone());
        Ok(())
    }

    fn delete(&self, _account_id: &str) -> Result<(), AccountRepositoryError> {
        unreachable!("naming an account removes none")
    }

    fn number_of(&self, _account_id: &str) -> Result<Option<i64>, AccountRepositoryError> {
        unreachable!("naming an account opens no mail file")
    }

    fn set_collapsed(
        &self,
        _account_id: &str,
        _collapsed: bool,
    ) -> Result<(), AccountRepositoryError> {
        unreachable!("naming an account folds nothing")
    }
}

/// Zeta's account, signing in the way given, able to send.
fn zetas(signs_in: SignIn) -> MailAccount {
    let summary = MailAccountSummary::new(
        "acc-0",
        "zeta@example.com",
        "Zeta Quorin",
        signs_in.stored(),
    )
    .expect("a valid account");
    let reading = ServerSettings::new("imap.example.com", 993, Encryption::Tls).expect("a server");
    let sending = Submission::new(
        ServerSettings::new("smtp.example.com", 465, Encryption::Tls).expect("a server"),
        "zeta@example.com",
    )
    .expect("a way to send");

    MailAccount::new(summary, reading, "zeta@example.com")
        .expect("a valid account")
        .sending_through(sending)
}

#[test]
fn the_names_typed_are_kept_without_the_spaces_around_them() {
    let accounts = Accounts::holding(zetas(SignIn::Password));

    let named = NameAccount::new(&accounts)
        .execute("acc-0", "  Zeta at Work \t", " Kappa Vandel ")
        .expect("named");

    assert_eq!(named.summary().display_name(), "Zeta at Work");
    assert_eq!(named.summary().sender_name(), "Kappa Vandel");
    // Kept as answered, and nothing but the names changed.
    assert_eq!(accounts.kept(), vec![named]);
    assert_eq!(
        accounts.kept(),
        vec![zetas(SignIn::Password)
            .named("Zeta at Work")
            .signing_as("Kappa Vandel")]
    );
}

#[test]
fn a_name_of_nothing_but_spaces_is_none() {
    let accounts = Accounts::holding(zetas(SignIn::Password));

    let named = NameAccount::new(&accounts)
        .execute("acc-0", " \t ", " \t ")
        .expect("named");

    assert_eq!(named.summary().display_name(), "");
    assert_eq!(named.summary().sender_name(), "");
    assert_eq!(accounts.kept()[0].summary().display_name(), "");
    assert_eq!(accounts.kept()[0].summary().sender_name(), "");
}

#[test]
fn the_name_a_mailbox_is_shown_by_never_becomes_the_one_its_mail_is_signed_with() {
    let accounts = Accounts::holding(zetas(SignIn::Password).signing_as("Zeta Quorin"));

    let named = NameAccount::new(&accounts)
        .execute("acc-0", "Zeta at Work", "")
        .expect("named");

    assert_eq!(named.summary().display_name(), "Zeta at Work");
    assert_eq!(
        named.summary().sender_name(),
        "",
        "the name it is shown by went out with its mail"
    );
}

#[test]
fn an_account_signed_in_through_the_browser_is_named_like_any_other() {
    // No password and no server: the use case is given neither, and needs neither.
    let accounts = Accounts::holding(zetas(SignIn::Google));

    let named = NameAccount::new(&accounts)
        .execute("acc-0", "Zeta at Work", "Kappa Vandel")
        .expect("named");

    assert_eq!(named.summary().display_name(), "Zeta at Work");
    assert_eq!(named.summary().sender_name(), "Kappa Vandel");
    assert_eq!(named.summary().sign_in(), SignIn::Google);
    assert_eq!(
        accounts.kept(),
        vec![zetas(SignIn::Google)
            .named("Zeta at Work")
            .signing_as("Kappa Vandel")]
    );
}

#[test]
fn an_account_that_is_not_here_is_not_named() {
    let accounts = Accounts::holding(zetas(SignIn::Password));

    let named = NameAccount::new(&accounts).execute("acc-9", "Zeta at Work", "Kappa Vandel");

    assert!(matches!(named, Err(UseCaseError::UnknownAccount)));
    assert_eq!(accounts.kept(), vec![zetas(SignIn::Password)]);
}

#[test]
fn names_that_cannot_be_kept_are_said_so_and_the_old_ones_stay() {
    let accounts = Accounts::refusing(zetas(SignIn::Password));

    let named = NameAccount::new(&accounts).execute("acc-0", "Zeta at Work", "Kappa Vandel");

    assert!(matches!(named, Err(UseCaseError::StorageUnavailable)));
    assert_eq!(accounts.kept(), vec![zetas(SignIn::Password)]);
}
