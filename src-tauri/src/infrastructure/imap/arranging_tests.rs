//! Making, renaming and deleting mailboxes on the development mail server, through the adapter the
//! application changes them with. What the server holds after each change is asked of it in a
//! listing of its own, rather than taken from the adapter's word.

use secrecy::SecretString;

use super::actions::ImapMailboxServers;
use super::corpus_mailbox::{generation_of, holding_nothing};
use super::{development_endpoint, ImapProviderFactory};
use crate::ports::credential::Credential;
use crate::ports::mail_actions::{
    MailboxChange, MailboxChangeError, MailboxChanged, MailboxChanges, MailboxServers,
};
use crate::ports::mail_provider::ProviderFactory;
use lyonoyl_domain::account::{Encryption, MailAccount, MailAccountSummary, ServerSettings};
use lyonoyl_domain::message::UidValidity;

/// Whether the development mail server is running. Its tests are skipped when it is not.
fn server_is_running() -> bool {
    crate::testing::dev_mail_server::answering()
}

/// One runtime for every test here, as the application has one.
fn runtime() -> &'static tokio::runtime::Runtime {
    static RUNTIME: std::sync::OnceLock<tokio::runtime::Runtime> = std::sync::OnceLock::new();
    RUNTIME.get_or_init(|| {
        tokio::runtime::Builder::new_multi_thread()
            .enable_all()
            .build()
            .expect("a runtime for the tests")
    })
}

fn account_of(address: &str) -> MailAccount {
    let endpoint = development_endpoint();

    MailAccount::new(
        MailAccountSummary::new("acc-arranging", address, "Test", "imap").expect("valid summary"),
        ServerSettings::new(endpoint.host, endpoint.port, Encryption::None).expect("valid server"),
        address,
    )
    .expect("valid account")
}

fn password(value: &str) -> Credential {
    Credential::password(SecretString::from(value.to_owned()))
}

/// What changes the mailboxes of `account`, signing in with `secret`.
fn changes_of(account: &MailAccount, secret: &str) -> Box<dyn MailboxChanges> {
    ImapMailboxServers::new(runtime().handle().clone())
        .of(account, &password(secret))
        .expect("the arranging connection builds")
}

/// The names the server lists for `account` now.
fn listed(account: &MailAccount) -> Vec<String> {
    ImapProviderFactory::new(runtime().handle().clone())
        .discovery(account, &password("lyonoyl"))
        .expect("the reading connection builds")
        .list_mailboxes()
        .expect("the server lists its mailboxes")
        .into_iter()
        .map(|mailbox| mailbox.name)
        .collect()
}

/// The generation the server gives `name` now, as a pass would have read it.
fn as_read(address: &str, name: &str) -> Option<UidValidity> {
    Some(generation_of(address, name).unwrap_or_else(|| panic!("{name} states no generation")))
}

#[test]
fn a_folder_is_made_renamed_with_what_is_inside_it_and_deleted_on_a_real_server() {
    if !server_is_running() {
        eprintln!("the development mail server is not running; skipping");
        return;
    }

    let address = holding_nothing("arranging-folders");
    let account = account_of(&address);
    let changes = changes_of(&account, "lyonoyl");

    // Made.
    assert_eq!(
        changes.change(MailboxChange::Make { name: "Projects" }),
        Ok(MailboxChanged::default())
    );
    assert!(listed(&account).contains(&"Projects".to_owned()));

    // Renamed as this device read it, saying what the server divides its names by.
    let renamed = changes
        .change(MailboxChange::Rename {
            from: "Projects",
            to: "Work",
            as_read: as_read(&address, "Projects"),
        })
        .expect("the folder is renamed");
    let divider = renamed.divider.expect("the server divides its names");
    let names = listed(&account);
    assert!(names.contains(&"Work".to_owned()), "{names:?}");
    assert!(!names.contains(&"Projects".to_owned()), "{names:?}");

    // A folder inside it goes on under the new name with it.
    let inside = format!("Work{divider}2026");
    assert_eq!(
        changes.change(MailboxChange::Make { name: &inside }),
        Ok(MailboxChanged::default())
    );
    changes
        .change(MailboxChange::Rename {
            from: "Work",
            to: "Jobs",
            as_read: as_read(&address, "Work"),
        })
        .expect("the folder is renamed with the one inside it");
    let moved = format!("Jobs{divider}2026");
    let names = listed(&account);
    assert!(names.contains(&"Jobs".to_owned()), "{names:?}");
    assert!(names.contains(&moved), "{names:?}");
    assert!(!names.contains(&inside), "{names:?}");

    // Not under a reading the server's mailbox of that name was never made in.
    let other = UidValidity::new(
        as_read(&address, "Jobs")
            .expect("a generation")
            .get()
            .wrapping_add(1)
            .max(1),
    )
    .expect("non-zero");
    assert_eq!(
        changes.change(MailboxChange::Rename {
            from: "Jobs",
            to: "Elsewhere",
            as_read: Some(other),
        }),
        Err(MailboxChangeError::Replaced)
    );
    assert_eq!(
        changes.change(MailboxChange::Delete {
            name: "Jobs",
            as_read: Some(other),
        }),
        Err(MailboxChangeError::Replaced)
    );

    // Not deleted with a folder inside it, nor with one below a place inside it.
    assert_eq!(
        changes.change(MailboxChange::Delete {
            name: "Jobs",
            as_read: as_read(&address, "Jobs"),
        }),
        Err(MailboxChangeError::HoldsOthers)
    );
    let deeper = format!("Jobs{divider}2027{divider}Q1");
    assert_eq!(
        changes.change(MailboxChange::Make { name: &deeper }),
        Ok(MailboxChanged::default())
    );
    for gone in [moved.as_str(), deeper.as_str()] {
        assert_eq!(
            changes.change(MailboxChange::Delete {
                name: "Jobs",
                as_read: None,
            }),
            Err(MailboxChangeError::HoldsOthers),
            "with {gone} still there"
        );
        assert_eq!(
            changes.change(MailboxChange::Delete {
                name: gone,
                as_read: as_read(&address, gone),
            }),
            Ok(MailboxChanged::default())
        );
    }

    // And deleted once nothing is inside it.
    assert_eq!(
        changes.change(MailboxChange::Delete {
            name: "Jobs",
            as_read: as_read(&address, "Jobs"),
        }),
        Ok(MailboxChanged::default())
    );
    let names = listed(&account);
    assert!(
        !names.iter().any(|name| name.starts_with("Jobs")),
        "{names:?}"
    );
    assert!(names.iter().any(|name| name == "INBOX"), "{names:?}");

    // Asked again, the server says it is gone, whichever change is asked of it.
    assert_eq!(
        changes.change(MailboxChange::Delete {
            name: "Jobs",
            as_read: None,
        }),
        Err(MailboxChangeError::NotThere)
    );
    assert_eq!(
        changes.change(MailboxChange::Rename {
            from: "Jobs",
            to: "Elsewhere",
            as_read: None,
        }),
        Err(MailboxChangeError::NotThere)
    );
}

#[test]
fn a_password_the_server_refuses_changes_no_mailbox() {
    if !server_is_running() {
        eprintln!("the development mail server is not running; skipping");
        return;
    }

    let address = holding_nothing("arranging-refused");
    let account = account_of(&address);

    assert_eq!(
        changes_of(&account, "not-the-password").change(MailboxChange::Make { name: "Projects" }),
        Err(MailboxChangeError::Unauthorized)
    );
    assert!(!listed(&account).contains(&"Projects".to_owned()));
}
