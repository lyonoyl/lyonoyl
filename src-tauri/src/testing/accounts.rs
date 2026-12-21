//! Whole-stack check of adding an account: the real use case, the real IMAP adapter against the
//! development mail server, and the real SQLite profile.
//!
//! The credential store is the one part left as a fake. The real one writes to the system
//! keychain, which asks the person running the tests for permission and leaves entries behind.

use std::sync::Mutex;

use secrecy::SecretString;

use crate::application::accounts::{AddAccount, TestConnection};
use crate::infrastructure::imap::corpus_mailbox::{holding_the_corpus, save_into};
use crate::infrastructure::imap::{development_endpoint, ImapProviderFactory};
use crate::infrastructure::secure_storage::database_key::DatabaseKey;
use crate::infrastructure::sqlite::account_repository::SqliteAccountRepository;
use crate::infrastructure::sqlite::connection::{open_profile, SqlitePool};
use crate::infrastructure::sqlite::migrations::migrate_profile;
use crate::ports::account_repository::AccountRepository;
use crate::ports::credential::Credential;
use crate::ports::credential_store::{CredentialError, CredentialRef, CredentialStore};
use lyonoyl_domain::account::{Encryption, MailAccount, MailAccountSummary, ServerSettings};

/// Whether the development mail server is running. Its tests are skipped when it is not.
fn server_is_running() -> bool {
    crate::testing::dev_mail_server::answering()
}

struct Profile {
    dir: std::path::PathBuf,
    pool: SqlitePool,
}

impl Profile {
    fn new(name: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("lyonoyl-{name}-{}", std::process::id()));
        std::fs::remove_dir_all(&dir).ok();
        std::fs::create_dir_all(&dir).expect("a temporary directory");

        let path = dir.join("profile.sqlite3");
        let pool = open_profile(&path, &DatabaseKey::for_a_test()).expect("the profile opens");
        let mut connection = pool.get().expect("a connection");
        migrate_profile(&mut connection, &path.display().to_string()).expect("migrations run");
        drop(connection);

        Self { dir, pool }
    }
}

impl Drop for Profile {
    fn drop(&mut self) {
        std::fs::remove_dir_all(&self.dir).ok();
    }
}

/// Shared by handle so the test can read which accounts got a secret.
///
/// The secret itself is never unwrapped here: only the places allowed to send it may do that, and
/// what these tests need to know is that one was stored, under the right account.
#[derive(Default, Clone)]
struct FakeCredentials {
    stored: std::sync::Arc<Mutex<Vec<String>>>,
}

impl CredentialStore for FakeCredentials {
    fn save(
        &self,
        reference: &CredentialRef,
        _secret: &SecretString,
    ) -> Result<(), CredentialError> {
        self.stored
            .lock()
            .expect("test lock")
            .push(reference.account_id.clone());
        Ok(())
    }

    fn read(&self, _reference: &CredentialRef) -> Result<SecretString, CredentialError> {
        Err(CredentialError::NotFound)
    }

    fn delete(&self, reference: &CredentialRef) -> Result<(), CredentialError> {
        self.stored
            .lock()
            .expect("test lock")
            .retain(|account| account != &reference.account_id);
        Ok(())
    }
}

fn development_account(id: &str, address: &str) -> MailAccount {
    let endpoint = development_endpoint();

    MailAccount::new(
        MailAccountSummary::new(id, address, "Test", "imap").expect("valid summary"),
        ServerSettings::new(endpoint.host, endpoint.port, Encryption::None).expect("valid server"),
        address,
    )
    .expect("valid account")
}

fn runtime() -> &'static tokio::runtime::Runtime {
    static RUNTIME: std::sync::OnceLock<tokio::runtime::Runtime> = std::sync::OnceLock::new();
    RUNTIME.get_or_init(|| {
        tokio::runtime::Builder::new_multi_thread()
            .enable_all()
            .build()
            .expect("a runtime for the tests")
    })
}

fn factory() -> ImapProviderFactory {
    ImapProviderFactory::new(runtime().handle().clone())
}

#[test]
fn an_account_is_added_from_the_settings_a_person_would_type() {
    if !server_is_running() {
        eprintln!("the development mail server is not running; skipping");
        return;
    }

    let profile = Profile::new("add-account");
    let credentials = FakeCredentials::default();
    let account = development_account("acc-1", "test@lyonoyl.local");

    AddAccount::new(
        SqliteAccountRepository::new(profile.pool.clone()),
        credentials.clone(),
        factory(),
    )
    .execute(account, SecretString::from("lyonoyl".to_owned()))
    .expect("the server accepts the account");

    let stored = SqliteAccountRepository::new(profile.pool.clone())
        .list()
        .expect("the profile can be read");
    assert_eq!(stored.len(), 1);
    assert_eq!(stored[0].email(), "test@lyonoyl.local");

    let secrets = credentials.stored.lock().expect("test lock");
    assert_eq!(secrets.len(), 1, "the password is stored once");
    assert_eq!(secrets[0], "acc-1", "under the account it belongs to");
}

#[test]
fn a_password_the_server_refuses_leaves_the_profile_empty() {
    if !server_is_running() {
        eprintln!("the development mail server is not running; skipping");
        return;
    }

    let profile = Profile::new("refused-account");
    let credentials = FakeCredentials::default();

    AddAccount::new(
        SqliteAccountRepository::new(profile.pool.clone()),
        credentials.clone(),
        factory(),
    )
    .execute(
        development_account("acc-1", "test@lyonoyl.local"),
        SecretString::from("not-the-password".to_owned()),
    )
    .expect_err("the server refuses");

    assert!(
        SqliteAccountRepository::new(profile.pool.clone())
            .list()
            .expect("the profile can be read")
            .is_empty(),
        "an account that cannot sign in must not be stored"
    );
    assert!(
        credentials.stored.lock().expect("test lock").is_empty(),
        "and neither must its password"
    );
}

#[test]
fn the_mailboxes_of_a_real_server_become_the_folders_of_an_account() {
    if !server_is_running() {
        eprintln!("the development mail server is not running; skipping");
        return;
    }

    use crate::application::mailboxes::SyncMailboxes;
    use crate::infrastructure::fake_provider::SeededIndex;
    use crate::infrastructure::imap::ImapProviderFactory;
    use crate::infrastructure::sqlite::mail_index::SqliteMailIndex;
    use crate::ports::mail_provider::ProviderFactory;
    use lyonoyl_domain::folder::FolderRole;
    use lyonoyl_domain::message::FolderId;

    let index = SeededIndex::with("real-mailboxes", FolderId::new(1).expect("non-zero"), 0);
    let account = development_account("acc-1", "test@lyonoyl.local");

    let discovery = ImapProviderFactory::new(runtime().handle().clone())
        .discovery(
            &account,
            &Credential::password(SecretString::from("lyonoyl".to_owned())),
        )
        .expect("the provider builds");

    // Account 9: the seeded index already holds an INBOX for account 1, and this must not touch it.
    let recorded = SyncMailboxes::new(discovery, SqliteMailIndex::new(index.pool.clone()))
        .execute(9)
        .expect("the server lists its mailboxes");

    assert!(
        recorded.folders.len() >= 6,
        "the development server has an inbox and five special-use mailboxes: {:?}",
        recorded.folders
    );
    assert!(
        recorded.inbox.is_some(),
        "the inbox is recognised although no server marks it"
    );

    let roles: Vec<(String, i64)> = {
        let connection = index.pool.get().expect("connection");
        let mut statement = connection
            .prepare("SELECT name, role FROM folders WHERE account_id = 9 ORDER BY name")
            .expect("folders are readable");
        let rows = statement
            .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))
            .expect("rows")
            .map(|row| row.expect("row"))
            .collect();
        rows
    };

    let inbox_role = roles
        .iter()
        .find(|(name, _)| name.eq_ignore_ascii_case("INBOX"))
        .map(|(_, role)| FolderRole::from_stored(*role));
    assert_eq!(inbox_role, Some(FolderRole::Inbox));

    let stored: Vec<FolderRole> = roles
        .iter()
        .map(|(_, role)| FolderRole::from_stored(*role))
        .collect();
    for expected in [
        FolderRole::Sent,
        FolderRole::Drafts,
        FolderRole::Trash,
        FolderRole::Junk,
        FolderRole::Archive,
    ] {
        assert!(stored.contains(&expected), "missing role: {expected:?}");
    }

    // The first account's folders are untouched by a listing recorded against another account.
    let others: i64 = index
        .pool
        .get()
        .expect("connection")
        .query_row(
            "SELECT count(*) FROM folders WHERE account_id = 1",
            [],
            |row| row.get(0),
        )
        .expect("count is readable");
    assert_eq!(others, 1);
}

#[test]
fn a_pass_over_a_real_mailbox_brings_its_mail_into_the_index() {
    if !server_is_running() {
        eprintln!("the development mail server is not running; skipping");
        return;
    }

    use crate::application::mailboxes::SyncMailboxes;
    use crate::application::sync::SyncFolder;
    use crate::infrastructure::fake_provider::SeededIndex;
    use crate::infrastructure::imap::ImapProviderFactory;
    use crate::infrastructure::sqlite::mail_index::SqliteMailIndex;
    use crate::ports::mail_provider::ProviderFactory;
    use lyonoyl_domain::message::FolderId;

    // A mailbox of its own, holding the corpus. The development accounts hold whatever somebody
    // left in them, and on a server started fresh they hold nothing at all.
    let mailbox = holding_the_corpus("real-pass");

    let index = SeededIndex::with("real-pass", FolderId::new(1).expect("non-zero"), 0);
    let account = development_account("acc-1", &mailbox.address);
    let password = || SecretString::from("lyonoyl".to_owned());
    let factory = ImapProviderFactory::new(runtime().handle().clone());

    let discovery = factory
        .discovery(&account, &Credential::password(password()))
        .expect("the provider builds");
    let recorded = SyncMailboxes::new(discovery, SqliteMailIndex::new(index.pool.clone()))
        .execute(9)
        .expect("the server lists its mailboxes");
    let inbox = recorded.inbox.expect("the account has an inbox");

    let pass = |folder| {
        SyncFolder::new(
            factory
                .sync(&account, &Credential::password(password()))
                .expect("the provider builds"),
            SqliteMailIndex::new(index.pool.clone()),
        )
        .execute(folder)
    };

    let first = pass(inbox).expect("the first pass applies");
    assert_eq!(
        first.summary.added,
        mailbox.uids.len(),
        "every message in the mailbox arrives, and arrives once"
    );
    assert_eq!(first.summary.removed, 0, "a read-only pass deletes nothing");

    // A pass says how far down it looked. This mailbox is smaller than a first window and its
    // numbers start at the first UID — the fixture starts it over rather than let them climb — so
    // the pass looked all the way down and the folder is finished, without anyone asking for older
    // mail. A pass that does not say this leaves a folder that is never read again.
    {
        use crate::ports::mail_index::MailIndex;
        let state = SqliteMailIndex::new(index.pool.clone())
            .folder_state(inbox)
            .expect("state is readable");
        assert_eq!(
            state.window_floor,
            lyonoyl_domain::message::Uid::new(1).ok(),
            "the pass looked from the first UID"
        );
        assert!(
            state.history_complete,
            "and there is nothing older left to read"
        );
    }

    let stored: Vec<(Option<String>, Option<String>, i64)> = {
        let connection = index.pool.get().expect("connection");
        let mut statement = connection
            .prepare(
                "SELECT m.subject, m.sender, m.received_at
                 FROM message_placements p JOIN messages m ON m.id = p.message_id
                 WHERE p.folder_id = ?1",
            )
            .expect("messages are readable");
        statement
            .query_map([inbox.get() as i64], |row| {
                Ok((row.get(0)?, row.get(1)?, row.get(2)?))
            })
            .expect("rows")
            .map(|row| row.expect("row"))
            .collect()
    };

    assert_eq!(stored.len(), first.summary.added);
    assert!(
        stored.iter().all(|(_, _, received_at)| *received_at > 0),
        "every message has the arrival time the server gave it"
    );
    assert!(
        stored
            .iter()
            .any(|(subject, _, _)| subject.as_deref().is_some_and(|text| !text.is_empty())),
        "the corpus has subjects: {stored:?}"
    );
    assert!(
        !stored
            .iter()
            .any(|(subject, _, _)| subject.as_deref().is_some_and(|text| text.contains("=?"))),
        "a subject still MIME-encoded reached the index: {stored:?}"
    );

    // The opening of the message, which is what the list shows under the subject. Without this the
    // whole path from the server to that line is untested, and an empty area looks like a design.
    let previews: Vec<Option<String>> = {
        let connection = index.pool.get().expect("connection");
        let mut statement = connection
            .prepare(
                "SELECT m.preview FROM message_placements p JOIN messages m ON m.id = p.message_id
                 WHERE p.folder_id = ?1",
            )
            .expect("messages are readable");
        statement
            .query_map([inbox.get() as i64], |row| row.get(0))
            .expect("rows")
            .map(|row| row.expect("row"))
            .collect()
    };
    assert!(
        previews.iter().any(|preview| preview.is_some()),
        "not one message came back with its opening line: {previews:?}"
    );

    // The second pass is the one that catches the trap: `UID FETCH n:*` answers with the last
    // message of the folder when nothing is newer, and a pass that trusts it stores that message
    // again on every run.
    let second = pass(inbox).expect("the second pass applies");
    assert_eq!(
        second.summary.added, 0,
        "a pass with nothing new must add nothing"
    );
    assert_eq!(second.summary.removed, 0);
}

#[test]
fn one_provider_signs_in_once_for_the_listing_a_folder_and_a_message() {
    // What a server shutting this machine out counts is conversations: a pass holds one from its
    // listing to its last message.
    if !server_is_running() {
        eprintln!("the development mail server is not running; skipping");
        return;
    }

    use crate::application::mailboxes::SyncMailboxes;
    use crate::application::sync::SyncFolder;
    use crate::infrastructure::fake_provider::SeededIndex;
    use crate::infrastructure::sqlite::mail_index::SqliteMailIndex;
    use crate::ports::mail_provider::{MailPass, ProviderFactory};
    use lyonoyl_domain::message::FolderId;

    let mailbox = holding_the_corpus("one-session-a-pass");
    let index = SeededIndex::with("one-session-a-pass", FolderId::new(1).expect("non-zero"), 0);
    let account = development_account("acc-1", &mailbox.address);
    let factory = ImapProviderFactory::new(runtime().handle().clone());
    let before = factory.conversations().0;

    let for_the_pass = factory
        .pass(
            &account,
            &Credential::password(SecretString::from("lyonoyl".to_owned())),
        )
        .expect("the provider builds");
    let provider: &dyn MailPass = &*for_the_pass;

    let recorded = SyncMailboxes::new(provider, SqliteMailIndex::new(index.pool.clone()))
        .execute(9)
        .expect("the server lists its mailboxes");
    let inbox = recorded.inbox.expect("the account has an inbox");
    let read = SyncFolder::new(provider, SqliteMailIndex::new(index.pool.clone()))
        .execute(inbox)
        .expect("the inbox is read");
    assert_eq!(read.summary.added, mailbox.uids.len());
    let (name, _) = recorded
        .folders
        .iter()
        .find(|(_, folder)| *folder == inbox)
        .expect("the inbox is among the folders");
    let raw = provider
        .whole_message(name, mailbox.generation, mailbox.uids[0])
        .expect("a message read whole");
    assert!(!raw.is_empty());

    assert_eq!(
        factory.conversations().0 - before,
        1,
        "the listing, the inbox and a message whole on one session"
    );
}

#[test]
fn a_folder_whose_numbering_the_server_replaced_is_read_again_rather_than_left_empty() {
    if !server_is_running() {
        eprintln!("the development mail server is not running; skipping");
        return;
    }

    use crate::application::mailboxes::SyncMailboxes;
    use crate::application::sync::SyncFolder;
    use crate::infrastructure::fake_provider::SeededIndex;
    use crate::infrastructure::imap::ImapProviderFactory;
    use crate::infrastructure::sqlite::mail_index::SqliteMailIndex;
    use crate::ports::mail_provider::ProviderFactory;
    use lyonoyl_domain::message::FolderId;

    let mailbox = holding_the_corpus("resync");

    let index = SeededIndex::with("resync", FolderId::new(1).expect("non-zero"), 0);
    let account = development_account("acc-1", &mailbox.address);
    let password = || SecretString::from("lyonoyl".to_owned());
    let factory = ImapProviderFactory::new(runtime().handle().clone());

    let recorded = SyncMailboxes::new(
        factory
            .discovery(&account, &Credential::password(password()))
            .expect("the provider builds"),
        SqliteMailIndex::new(index.pool.clone()),
    )
    .execute(9)
    .expect("the server lists its mailboxes");
    let inbox = recorded.inbox.expect("the account has an inbox");

    let pass = |folder| {
        SyncFolder::new(
            factory
                .sync(&account, &Credential::password(password()))
                .expect("the provider builds"),
            SqliteMailIndex::new(index.pool.clone()),
        )
        .execute(folder)
    };

    let first = pass(inbox).expect("the first pass applies");
    assert_eq!(
        first.summary.added,
        mailbox.uids.len(),
        "the inbox has the corpus to read"
    );

    // What a server does when it renumbers a mailbox: a different generation, and every stored UID
    // now addresses nothing. The cursor is left as it was, which is the situation that matters —
    // it counts in a numbering that no longer exists.
    index
        .pool
        .get()
        .expect("connection")
        .execute(
            "UPDATE folders SET uid_validity = 7 WHERE id = ?1",
            [inbox.get() as i64],
        )
        .expect("the folder is renumbered");

    let after = pass(inbox).expect("the pass applies");

    assert!(after.resynced, "the pass must notice the renumbering");
    assert_eq!(
        after.summary.added, first.summary.added,
        "the folder must be read again, not emptied and left empty"
    );

    let placements: i64 = index
        .pool
        .get()
        .expect("connection")
        .query_row(
            "SELECT count(*) FROM message_placements WHERE folder_id = ?1",
            [inbox.get() as i64],
            |row| row.get(0),
        )
        .expect("count is readable");
    assert_eq!(
        placements as usize, first.summary.added,
        "every message is back in the folder"
    );
}

/// Runs `doveadm` inside the development server. The test drives the *server*, which is the only
/// way to see the client notice a change it did not make.
fn on_the_server(arguments: &[&str]) -> String {
    let output = std::process::Command::new("docker")
        .arg("exec")
        .arg("lyonoyl-mail-server")
        .arg("doveadm")
        .args(arguments)
        .output()
        .expect("docker is available");

    String::from_utf8_lossy(&output.stdout).into_owned()
}

/// The generation a mailbox on the development server is at right now.
///
/// Asked rather than assumed: everything addressed by UID is only addressed at all together with
/// the generation the number was counted in, and a test that made one up would be testing that the
/// application ignores it.
fn generation_of(address: &str, mailbox: &str) -> lyonoyl_domain::message::UidValidity {
    let said = on_the_server(&["mailbox", "status", "-u", address, "uidvalidity", mailbox]);
    let value: u32 = said
        .split_whitespace()
        .find_map(|word| word.strip_prefix("uidvalidity="))
        .unwrap_or_else(|| panic!("doveadm did not state a generation: {said}"))
        .parse()
        .expect("a generation is a number");

    lyonoyl_domain::message::UidValidity::new(value).expect("non-zero")
}

/// Puts one message into a mailbox and answers with its UID.
///
/// The lines are joined explicitly rather than written as one literal: a header block built with
/// escaped line continuations comes out folded into a single header, and the message then has no
/// subject at all. The check at the end is there because that mistake is invisible otherwise.
fn deliver(address: &str, subject: &str) -> u32 {
    deliver_saying(address, subject, "Body.")
}

/// How many times a message is delivered before one that never arrives whole fails the test.
const DELIVERY_TRIES: usize = 3;

/// The same, with a body somebody chose — for a test about what a message says rather than what it
/// is called.
///
/// What arrived is read back before it is handed over, and only the message the delivery made
/// counts: an older one under the same subject says nothing about it. The server runs in Docker's
/// virtual machine, and under a full run that machine can stop for a second or three — the server
/// logs its clock jumping forward — and a delivery made in such a stall came out with no subject at
/// all. So a delivery that did not arrive whole is taken away and made again, a few times at most.
/// What a test asserts never rests on it, and a fixture that is wrong fails every time.
fn deliver_saying(address: &str, subject: &str, body: &str) -> u32 {
    let message = [
        "From: Someone <someone@example.com>".to_owned(),
        format!("To: {address}"),
        format!("Subject: {subject}"),
        format!("Message-ID: <{subject}@example.com>"),
        "Date: Tue, 14 Nov 2023 22:13:20 +0000".to_owned(),
        String::new(),
        body.to_owned(),
        String::new(),
    ]
    .join("\r\n");
    let listed = || {
        on_the_server(&[
            "fetch",
            "-u",
            address,
            "uid hdr.subject",
            "mailbox",
            "INBOX",
            "ALL",
        ])
    };

    // The one a delivery made is the one with the highest UID, and higher than any before it: a
    // mailbox hands them out in order and never reuses them while its generation holds.
    let mut newest_before = newest(&listed()).map(|(uid, _)| uid);
    let mut listing = String::new();
    for _ in 0..DELIVERY_TRIES {
        save(address, &message);
        listing = listed();
        if let Some((uid, kept)) = newest(&listing).filter(|(uid, _)| Some(*uid) > newest_before) {
            if kept == subject {
                return uid;
            }
            // Arrived, but not whole: taken away, so that the next one is the newest again.
            on_the_server(&[
                "expunge",
                "-u",
                address,
                "mailbox",
                "INBOX",
                "uid",
                &uid.to_string(),
            ]);
            newest_before = Some(uid);
        }
    }

    panic!("the delivered message did not keep its subject, so the fixture is wrong: {listing}");
}

/// Hands one message to the server, the way a delivery does.
fn save(address: &str, message: &str) {
    save_into(address, "INBOX", message);
}

/// The newest message a listing names, by its UID, and the subject listed with it.
fn newest(listing: &str) -> Option<(u32, String)> {
    let mut listed: Vec<(u32, String)> = Vec::new();
    for line in listing.lines().map(str::trim) {
        if let Some(uid) = line
            .strip_prefix("uid:")
            .and_then(|value| value.trim().parse().ok())
        {
            listed.push((uid, String::new()));
        } else if let (Some(subject), Some(last)) =
            (line.strip_prefix("hdr.subject:"), listed.last_mut())
        {
            last.1 = subject.trim().to_owned();
        }
    }
    listed.into_iter().max_by_key(|(uid, _)| *uid)
}

/// What `doveadm fetch` prints, as it prints it: a message's fields a line each, and a line holding a
/// form feed between messages.
#[test]
fn the_newest_message_a_listing_names_is_the_one_with_the_highest_uid() {
    let listing = "uid: 7\nhdr.subject: older\n\x0c\nuid: 9\nhdr.subject: newest\n\x0c\nuid: 8\nhdr.subject: between\n";
    assert_eq!(newest(listing), Some((9, "newest".to_owned())));

    // A message that came out with no subject is still the newest, and says so.
    assert_eq!(
        newest("uid: 236\nhdr.subject: \n"),
        Some((236, String::new()))
    );
    assert_eq!(newest(""), None);
}

/// Removes anything an earlier run of this test left behind, so failures do not pile up in the
/// development mailbox.
///
/// Matched on the subject, and also on its absence: a run that failed between delivering a message
/// and checking it leaves one with no subject at all, and nothing else in the corpus is like that.
fn remove_leftovers(address: &str) {
    // Every subject these tests deliver, not only this test's own: two of them run at once, and
    // each is as able to tidy up after the other as after itself. A prefix missing from this list
    // is mail nobody clears, accumulating in a mailbox the next run then reads.
    let prefixes = ["acting-", "audit-", "condstore-", "vanish-"];
    let listing = on_the_server(&[
        "fetch",
        "-u",
        address,
        "uid hdr.subject",
        "mailbox",
        "INBOX",
        "ALL",
    ]);

    let mut uid = None;
    for line in listing.lines() {
        let line = line.trim();
        if let Some(value) = line.strip_prefix("uid:") {
            uid = value.trim().parse::<u32>().ok();
        } else if let Some(found) = line.strip_prefix("hdr.subject:") {
            let subject = found.trim();
            if subject.is_empty() || prefixes.iter().any(|start| subject.starts_with(start)) {
                if let Some(uid) = uid {
                    on_the_server(&[
                        "expunge",
                        "-u",
                        address,
                        "mailbox",
                        "INBOX",
                        "UID",
                        &uid.to_string(),
                    ]);
                }
            }
        }
    }
}

#[test]
fn a_folder_follows_the_server_when_someone_else_changes_it() {
    if !server_is_running() {
        eprintln!("the development mail server is not running; skipping");
        return;
    }

    use crate::application::mailboxes::SyncMailboxes;
    use crate::application::sync::SyncFolder;
    use crate::infrastructure::fake_provider::SeededIndex;
    use crate::infrastructure::imap::ImapProviderFactory;
    use crate::infrastructure::sqlite::mail_index::SqliteMailIndex;
    use crate::ports::mail_provider::ProviderFactory;
    use lyonoyl_domain::message::FolderId;

    // Its own mailbox on the development server. A test that delivers and expunges must not share
    // one with a test that counts what is there.
    let address = "flags-test@lyonoyl.local";
    remove_leftovers(address);
    let subject = format!("audit-{}", std::process::id());
    let uid = deliver(address, &subject);

    let index = SeededIndex::with("audit", FolderId::new(1).expect("non-zero"), 0);
    let account = development_account("acc-1", address);
    let password = || SecretString::from("lyonoyl".to_owned());
    let factory = ImapProviderFactory::new(runtime().handle().clone());

    let recorded = SyncMailboxes::new(
        factory
            .discovery(&account, &Credential::password(password()))
            .expect("the provider builds"),
        SqliteMailIndex::new(index.pool.clone()),
    )
    .execute(9)
    .expect("the server lists its mailboxes");
    let inbox = recorded.inbox.expect("the account has an inbox");

    let pass = |folder| {
        SyncFolder::new(
            factory
                .sync(&account, &Credential::password(password()))
                .expect("the provider builds"),
            SqliteMailIndex::new(index.pool.clone()),
        )
        .execute(folder)
    };

    pass(inbox).expect("the first pass applies");

    let flags_of_delivered = || -> Option<i64> {
        index
            .pool
            .get()
            .expect("connection")
            .query_row(
                "SELECT p.flags
                 FROM message_placements p JOIN messages m ON m.id = p.message_id
                 WHERE p.folder_id = ?1 AND p.uid = ?2",
                (inbox.get() as i64, i64::from(uid)),
                |row| row.get(0),
            )
            .ok()
    };

    let before = flags_of_delivered().expect("the delivered message is stored");
    assert_eq!(before & 1, 0, "it arrives unread");

    // Someone reads it in another client.
    on_the_server(&[
        "flags",
        "add",
        "-u",
        address,
        "\\Seen",
        "mailbox",
        "INBOX",
        "UID",
        &uid.to_string(),
    ]);

    let second = pass(inbox).expect("the second pass applies");
    assert!(
        second.summary.updated > 0,
        "a flag changed on the server must reach the index"
    );
    assert_eq!(
        flags_of_delivered().expect("still stored") & 1,
        1,
        "the message is read here too now"
    );

    // And then they delete it.
    on_the_server(&[
        "expunge",
        "-u",
        address,
        "mailbox",
        "INBOX",
        "UID",
        &uid.to_string(),
    ]);

    let third = pass(inbox).expect("the third pass applies");
    assert_eq!(
        third.summary.removed, 1,
        "a message gone from the server goes from here"
    );
    assert_eq!(
        flags_of_delivered(),
        None,
        "and nothing of it is left behind"
    );
}

/// A pass reads the messages whole, so they are here and findable by what they say.
///
/// Against a real server, because the thing being proved is that a whole message comes back and
/// what came back is the message: a fake that hands over the same bytes it was given proves the
/// plumbing and nothing about the mail.
#[test]
fn a_pass_reads_the_messages_whole_and_what_they_say_becomes_findable() {
    if !server_is_running() {
        eprintln!("the development mail server is not running; skipping");
        return;
    }

    use crate::application::mailboxes::SyncMailboxes;
    use crate::application::sync::{FetchBodies, SyncFolder};
    use crate::infrastructure::fake_provider::SeededIndex;
    use crate::infrastructure::imap::ImapProviderFactory;
    use crate::infrastructure::secure_storage::message_key::MessageKey;
    use crate::infrastructure::sqlite::mail_index::SqliteMailIndex;
    use crate::infrastructure::sqlite::message_bodies::SqliteMessageBodies;
    use crate::ports::mail_provider::ProviderFactory;
    use lyonoyl_domain::message::FolderId;

    let address = a_mailbox_of_its_own("wholemail");
    let address = address.as_str();
    // A word past the opening. A pass keeps 320 characters of what a message says, so a word
    // inside those is one the index already had — and a test about reading the message whole has
    // to put its word where only the whole message reaches.
    let far_down = format!(
        "{} The lighthouse keeper sends regards.",
        "Filler that goes on for a while so the opening is used up. ".repeat(10)
    );
    deliver_saying(address, "A note", &far_down);

    let index = SeededIndex::with("wholemail", FolderId::new(1).expect("non-zero"), 0);
    let account = development_account("acc-1", address);
    let password = || SecretString::from("lyonoyl".to_owned());
    let factory = ImapProviderFactory::new(runtime().handle().clone());
    let store = || SqliteMailIndex::new(index.pool.clone());

    let recorded = SyncMailboxes::new(
        factory
            .discovery(&account, &Credential::password(password()))
            .expect("the provider builds"),
        store(),
    )
    .execute(9)
    .expect("the server lists its mailboxes");
    let inbox = recorded.inbox.expect("the account has an inbox");

    SyncFolder::new(
        factory
            .sync(&account, &Credential::password(password()))
            .expect("builds"),
        store(),
    )
    .execute(inbox)
    .expect("the forward pass applies");

    let bodies = SqliteMessageBodies::new(
        index.pool.clone(),
        MessageKey::from(&[9u8; 32]).expect("a key of the right size"),
    );

    let found = |word: &str| -> i64 {
        index
            .pool
            .get()
            .expect("connection")
            .query_row(
                "SELECT count(*) FROM message_search WHERE message_search MATCH ?1",
                [lyonoyl_domain::search::asked_for(word).expect("something typed")],
                |row| row.get(0),
            )
            .expect("readable")
    };

    assert_eq!(
        found("lighthouse"),
        0,
        "the opening already carried the word, so reading the message whole proves nothing"
    );

    let round = FetchBodies::new(
        factory
            .reading(&account, &Credential::password(password()))
            .expect("builds"),
        store(),
        bodies,
    )
    .execute(inbox)
    .expect("the round runs");

    assert!(round.fetched >= 1, "nothing was read whole: {round:?}");
    assert_eq!(round.failed, 0, "{round:?}");
    assert_eq!(
        found("lighthouse"),
        1,
        "a word from the body of a message this device now holds does not find it"
    );

    // Asked again, there is nothing left to read: what was fetched is not fetched twice.
    let again = FetchBodies::new(
        factory
            .reading(&account, &Credential::password(password()))
            .expect("builds"),
        store(),
        SqliteMessageBodies::new(
            index.pool.clone(),
            MessageKey::from(&[9u8; 32]).expect("a key of the right size"),
        ),
    )
    .execute(inbox)
    .expect("the second round runs");
    assert_eq!(again.fetched, 0, "{again:?}");
    assert!(again.complete, "{again:?}");
}

#[test]
fn reading_further_back_brings_in_what_the_first_pass_left_behind() {
    if !server_is_running() {
        eprintln!("the development mail server is not running; skipping");
        return;
    }

    use crate::application::mailboxes::SyncMailboxes;
    use crate::application::sync::{BackfillFolder, SyncFolder};
    use crate::infrastructure::fake_provider::SeededIndex;
    use crate::infrastructure::imap::ImapProviderFactory;
    use crate::infrastructure::sqlite::mail_index::SqliteMailIndex;
    use crate::ports::mail_index::MailIndex;
    use crate::ports::mail_provider::ProviderFactory;
    use lyonoyl_domain::message::{FolderId, Uid};

    // A mailbox of its own, delivered into here. Sharing one with the development accounts made
    // this test a hostage to whatever somebody had clicked in the running application: a message
    // archived there took the fixture's messages with it, and the test then failed for a reason
    // that had nothing to do with reading further back.
    let address = a_mailbox_of_its_own("backfill");
    let address = address.as_str();
    for at in 0..5 {
        deliver(address, &format!("backfill-{at}"));
    }

    let index = SeededIndex::with("backfill", FolderId::new(1).expect("non-zero"), 0);
    let account = development_account("acc-1", address);
    let password = || SecretString::from("lyonoyl".to_owned());
    let factory = ImapProviderFactory::new(runtime().handle().clone());
    let store = || SqliteMailIndex::new(index.pool.clone());

    let recorded = SyncMailboxes::new(
        factory
            .discovery(&account, &Credential::password(password()))
            .expect("the provider builds"),
        store(),
    )
    .execute(9)
    .expect("the server lists its mailboxes");
    let inbox = recorded.inbox.expect("the account has an inbox");

    let forward = SyncFolder::new(
        factory
            .sync(&account, &Credential::password(password()))
            .expect("builds"),
        store(),
    )
    .execute(inbox)
    .expect("the forward pass applies");
    assert!(
        forward.summary.added >= 3,
        "the fixture needs a few messages to leave behind: {forward:?}"
    );

    let placements = |index: &SeededIndex| -> i64 {
        index
            .pool
            .get()
            .expect("connection")
            .query_row(
                "SELECT count(*) FROM message_placements WHERE folder_id = ?1",
                [inbox.get() as i64],
                |row| row.get(0),
            )
            .expect("count is readable")
    };
    let whole_mailbox = placements(&index);

    // The numbers a mailbox hands out keep climbing, so nothing here may name one. The floor is
    // the third message this mailbox actually holds, whatever it is called.
    let floor: i64 = {
        let connection = index.pool.get().expect("connection");
        let mut statement = connection
            .prepare(
                "SELECT uid FROM message_placements
                 WHERE folder_id = ?1 ORDER BY uid ASC LIMIT 3",
            )
            .expect("uids are readable");
        let uids: Vec<i64> = statement
            .query_map([inbox.get() as i64], |row| row.get(0))
            .expect("uids")
            .map(|uid| uid.expect("uid"))
            .collect();
        uids[2]
    };

    // The development mailbox is smaller than a first pass window, so the pass above already read
    // all of it. This puts the folder where a large mailbox would be: read from the floor upwards,
    // and knowing nothing below it.
    {
        let connection = index.pool.get().expect("connection");
        connection
            .execute(
                "DELETE FROM message_placements WHERE folder_id = ?1 AND uid < ?2",
                rusqlite::params![inbox.get() as i64, floor],
            )
            .expect("the rows below the floor are dropped");
        connection
            .execute(
                "UPDATE folders
                 SET sync_window_floor_uid = ?2, full_history_synced = 0
                 WHERE id = ?1",
                rusqlite::params![inbox.get() as i64, floor],
            )
            .expect("the folder is put where a large mailbox would be");
    }

    let shortened = placements(&index);
    assert!(
        shortened < whole_mailbox,
        "the fixture must actually leave something behind"
    );

    let cursor_before = store()
        .folder_state(inbox)
        .expect("state is readable")
        .cursor;

    // Round after round until it says it has reached the beginning, which is what a pass does: one
    // round per pass, every two minutes, until the folder is read to its first message.
    //
    // A round walks down 500 UIDs at a time, so how many rounds this takes is decided by the
    // number the mailbox's oldest message happens to carry — and that number climbs every time this
    // fixture empties the mailbox and delivers into it again. Asserting that one round reaches the
    // beginning is asserting that the server's counter has not yet passed five hundred, which is a
    // fact about the server rather than about reading further back.
    let backfill = || {
        BackfillFolder::new(
            factory
                .sync(&account, &Credential::password(password()))
                .expect("builds"),
            store(),
        )
        .execute(inbox)
        .expect("the round applies")
    };

    let mut brought_back = 0_i64;
    let mut rounds = 0;
    let round = loop {
        let round = backfill();
        brought_back += round.summary.added as i64;
        rounds += 1;

        if round.complete {
            break round;
        }

        assert!(
            rounds < 200,
            "the walk down never reached the beginning: {rounds} rounds, \
             {brought_back} messages brought back"
        );
    };
    assert_eq!(
        brought_back,
        whole_mailbox - shortened,
        "the rounds bring back exactly what was below the floor and nothing else"
    );
    assert!(
        round.complete,
        "and the walk down reached the first message"
    );

    let state = store().folder_state(inbox).expect("state is readable");
    assert_eq!(
        state.cursor, cursor_before,
        "reading backwards must not move the forward position"
    );
    assert!(state.history_complete);
    // One, not the lowest number this mailbox happens to hold: the floor says how far down has
    // been read, and a folder read to its beginning has been read down to the first number there
    // could ever have been.
    assert_eq!(state.window_floor, Uid::new(1).ok());
    assert_eq!(placements(&index), whole_mailbox);

    // A second round has nothing to do and must not ask the server for anything.
    let again = BackfillFolder::new(
        factory
            .sync(&account, &Credential::password(password()))
            .expect("builds"),
        store(),
    )
    .execute(inbox)
    .expect("there is nothing left");
    assert_eq!(again.summary.added, 0);
    assert!(again.complete);
}

#[test]
fn a_flag_changed_outside_the_window_still_reaches_the_index() {
    if !server_is_running() {
        eprintln!("the development mail server is not running; skipping");
        return;
    }

    use crate::application::mailboxes::SyncMailboxes;
    use crate::application::sync::SyncFolder;
    use crate::infrastructure::fake_provider::SeededIndex;
    use crate::infrastructure::imap::ImapProviderFactory;
    use crate::infrastructure::sqlite::mail_index::SqliteMailIndex;
    use crate::ports::mail_provider::ProviderFactory;
    use lyonoyl_domain::message::FolderId;

    let address = "condstore-test@lyonoyl.local";
    remove_leftovers(address);
    let subject = format!("condstore-{}", std::process::id());
    let uid = deliver(address, &subject);

    let index = SeededIndex::with("condstore", FolderId::new(1).expect("non-zero"), 0);
    let account = development_account("acc-1", address);
    let password = || SecretString::from("lyonoyl".to_owned());
    let factory = ImapProviderFactory::new(runtime().handle().clone());
    let store = || SqliteMailIndex::new(index.pool.clone());

    let recorded = SyncMailboxes::new(
        factory
            .discovery(&account, &Credential::password(password()))
            .expect("the provider builds"),
        store(),
    )
    .execute(9)
    .expect("the server lists its mailboxes");
    let inbox = recorded.inbox.expect("the account has an inbox");

    let pass = || {
        SyncFolder::new(
            factory
                .sync(&account, &Credential::password(password()))
                .expect("builds"),
            store(),
        )
        .execute(inbox)
    };

    pass().expect("the first pass applies");

    // Put the message out of reach of the window a pass lists. A pass looks at the newest five
    // hundred UIDs it holds, so the folder is given one far above this message — which is the
    // situation on any mailbox of thousands, where the flag of an older message can only be found
    // by asking the server what changed.
    let far_above = i64::from(uid) + 600;
    let stored_message: i64 = index
        .pool
        .get()
        .expect("connection")
        .query_row(
            "SELECT message_id FROM message_placements WHERE folder_id = ?1 LIMIT 1",
            [inbox.get() as i64],
            |row| row.get(0),
        )
        .expect("the folder holds something");
    index.place_existing_message(inbox.get() as i64, far_above, stored_message);

    let flags_of = || -> Option<i64> {
        index
            .pool
            .get()
            .expect("connection")
            .query_row(
                "SELECT p.flags
                 FROM message_placements p JOIN messages m ON m.id = p.message_id
                 WHERE p.folder_id = ?1 AND p.uid = ?2",
                (inbox.get() as i64, i64::from(uid)),
                |row| row.get(0),
            )
            .ok()
    };
    assert_eq!(flags_of().expect("stored") & 1, 0, "it arrives unread");

    // Someone reads it in another client.
    on_the_server(&[
        "flags",
        "add",
        "-u",
        address,
        "\\Seen",
        "mailbox",
        "INBOX",
        "UID",
        &uid.to_string(),
    ]);

    let second = pass().expect("the second pass applies");

    assert!(
        second.summary.updated > 0,
        "a server that keeps modification sequences can be asked what changed anywhere in the \
         folder; without that this flag is only found by listing the part of it a pass looks at"
    );
    assert_eq!(flags_of().expect("still stored") & 1, 1);

    on_the_server(&[
        "expunge",
        "-u",
        address,
        "mailbox",
        "INBOX",
        "UID",
        &uid.to_string(),
    ]);
}

#[test]
fn a_message_removed_outside_the_window_goes_from_here_too() {
    if !server_is_running() {
        eprintln!("the development mail server is not running; skipping");
        return;
    }

    use crate::application::mailboxes::SyncMailboxes;
    use crate::application::sync::SyncFolder;
    use crate::infrastructure::fake_provider::SeededIndex;
    use crate::infrastructure::imap::ImapProviderFactory;
    use crate::infrastructure::sqlite::mail_index::SqliteMailIndex;
    use crate::ports::mail_provider::ProviderFactory;
    use lyonoyl_domain::message::FolderId;

    let address = "vanish-test@lyonoyl.local";
    remove_leftovers(address);
    let subject = format!("vanish-{}", std::process::id());
    let uid = deliver(address, &subject);
    let keep = deliver(address, &format!("{subject}-keep"));

    let index = SeededIndex::with("vanish", FolderId::new(1).expect("non-zero"), 0);
    let account = development_account("acc-1", address);
    let password = || SecretString::from("lyonoyl".to_owned());
    let factory = ImapProviderFactory::new(runtime().handle().clone());
    let store = || SqliteMailIndex::new(index.pool.clone());

    let recorded = SyncMailboxes::new(
        factory
            .discovery(&account, &Credential::password(password()))
            .expect("the provider builds"),
        store(),
    )
    .execute(9)
    .expect("the server lists its mailboxes");
    let inbox = recorded.inbox.expect("the account has an inbox");

    let pass = || {
        SyncFolder::new(
            factory
                .sync(&account, &Credential::password(password()))
                .expect("builds"),
            store(),
        )
        .execute(inbox)
    };

    pass().expect("the first pass applies");

    let holds = |uid: u32| -> bool {
        index
            .pool
            .get()
            .expect("connection")
            .query_row(
                "SELECT count(*) FROM message_placements WHERE folder_id = ?1 AND uid = ?2",
                (inbox.get() as i64, i64::from(uid)),
                |row| row.get::<_, i64>(0),
            )
            .expect("count is readable")
            > 0
    };
    assert!(holds(uid) && holds(keep), "both arrived");

    // Put the older one out of reach of the window a pass would look at, the way a mailbox of
    // thousands does. Only the count the server states when the mailbox is opened can reveal it.
    index.place_existing_message(
        inbox.get() as i64,
        i64::from(keep) + 900,
        index
            .pool
            .get()
            .expect("connection")
            .query_row(
                "SELECT message_id FROM message_placements WHERE folder_id = ?1 AND uid = ?2",
                (inbox.get() as i64, i64::from(keep)),
                |row| row.get::<_, i64>(0),
            )
            .expect("the message is there"),
    );

    on_the_server(&[
        "expunge",
        "-u",
        address,
        "mailbox",
        "INBOX",
        "UID",
        &uid.to_string(),
    ]);

    pass().expect("the second pass applies");

    assert!(
        !holds(uid),
        "a message the server no longer has must not stay here"
    );
    assert!(holds(keep), "and the one it still has must stay");

    on_the_server(&[
        "expunge",
        "-u",
        address,
        "mailbox",
        "INBOX",
        "UID",
        &keep.to_string(),
    ]);
}

#[test]
fn the_check_button_reports_what_the_development_server_holds() {
    if !server_is_running() {
        eprintln!("the development mail server is not running; skipping");
        return;
    }

    let found = TestConnection::new(factory())
        .execute(
            &development_account("acc-1", "test@lyonoyl.local"),
            &SecretString::from("lyonoyl".to_owned()),
        )
        .expect("the server answers");

    assert!(found >= 6, "inbox and the special-use mailboxes: {found}");
}

#[test]
fn a_second_account_on_the_same_server_is_stored_beside_the_first() {
    if !server_is_running() {
        eprintln!("the development mail server is not running; skipping");
        return;
    }

    let profile = Profile::new("two-accounts");
    let credentials = FakeCredentials::default();
    let password = || SecretString::from("lyonoyl".to_owned());

    for (id, address) in [
        ("acc-1", "zeta@first-domain.test"),
        ("acc-2", "kappa@second-domain.test"),
    ] {
        AddAccount::new(
            SqliteAccountRepository::new(profile.pool.clone()),
            credentials.clone(),
            factory(),
        )
        .execute(development_account(id, address), password())
        .expect("the server accepts the account");
    }

    let stored = SqliteAccountRepository::new(profile.pool.clone())
        .list()
        .expect("the profile can be read");
    assert_eq!(stored.len(), 2, "two addresses, two accounts");
    assert_eq!(
        credentials.stored.lock().expect("test lock").len(),
        2,
        "each with its own password"
    );
}

/// A mailbox for one test and nobody else, emptied before it starts.
///
/// The server takes any address with the same password, so a mailbox each costs nothing — and it
/// settles the one thing that cannot be shared. These tests *remove* mail: one that empties a
/// mailbox another test is reading fails that other test, at a different moment every run, for a
/// reason nobody can find from the failure.
///
/// One per test rather than one for the pair, because two tests are as able to do this to each
/// other as to anybody else.
#[cfg(test)]
fn a_mailbox_of_its_own(test: &str) -> String {
    let address = format!("{test}@lyonoyl.local");
    on_the_server(&["expunge", "-u", &address, "mailbox", "INBOX", "all"]);

    address
}

/// How many times a test asks for a conversation before a server that never answers fails it.
const CONVERSATION_TRIES: usize = 3;

/// A conversation with the server, for a test whose question is what happens once one is open.
///
/// Opening it is not what such a test asks about. The server runs in Docker's virtual machine, and
/// under a full run that machine can stop for a second or three, and `reach` then answers `NotNow`,
/// as it should. So the test asks again, a second apart and a few times at most; a server that
/// never answers still fails it, and one that refuses fails it at once.
fn a_conversation(
    actions: &dyn crate::ports::mail_actions::MailActions,
) -> Box<dyn crate::ports::mail_actions::Acting + '_> {
    use crate::ports::mail_actions::MailActionError;

    for _ in 1..CONVERSATION_TRIES {
        match actions.reach() {
            Ok(acting) => return acting,
            Err(MailActionError::NotNow) => std::thread::sleep(std::time::Duration::from_secs(1)),
            Err(refused) => panic!("a conversation opens: {refused:?}"),
        }
    }
    actions.reach().expect("a conversation opens")
}

/// Marking a message read on a real server, and seeing the server say so afterwards.
///
/// Everything up to here was proved against a scripted server, which answers whatever the script
/// says. This is the first thing that changes somebody's mailbox for real, so it is worth watching
/// a real one change: the flag is set through the same path the application uses — an acting
/// connection, past the guard, through the adapter — and read back by asking the server itself.
#[test]
fn a_flag_set_through_the_acting_path_is_there_when_the_server_is_asked() {
    if !server_is_running() {
        eprintln!("the development mail server is not running; skipping");
        return;
    }

    use crate::infrastructure::imap::conversation::ImapMailActions;
    use crate::infrastructure::imap::imap_account;
    use crate::ports::mail_actions::ServerAction;
    use lyonoyl_domain::message::{Flags, Uid};

    let address = a_mailbox_of_its_own("acting-flags");
    let address = address.as_str();

    let uid = deliver(address, "acting-flag");
    let account = development_account("acc-1", address);
    let actions = ImapMailActions::new(
        imap_account(
            &account,
            &Credential::password(SecretString::from("lyonoyl".to_owned())),
        ),
        runtime().handle().clone(),
    )
    .expect("the acting adapter builds");

    let seen_now = || {
        on_the_server(&[
            "fetch",
            "-u",
            address,
            "flags",
            "mailbox",
            "INBOX",
            "uid",
            &uid.to_string(),
        ])
    };

    assert!(
        !seen_now().contains("\\Seen"),
        "the message arrived already read: {}",
        seen_now()
    );

    // One conversation for both, as a round has: the second command goes down the same one.
    let mut acting = a_conversation(&actions);

    acting
        .carry_out(ServerAction::SetFlags {
            mailbox: "INBOX",
            uids: &[Uid::new(uid).expect("non-zero")],
            uid_validity: generation_of(address, "INBOX"),
            add: Flags::SEEN,
            remove: Flags::NONE,
        })
        .expect("the server marks it read");

    assert!(
        seen_now().contains("\\Seen"),
        "the server did not mark it read: {}",
        seen_now()
    );

    // And back again, because taking a flag away is its own command and its own mistake.
    acting
        .carry_out(ServerAction::SetFlags {
            mailbox: "INBOX",
            uids: &[Uid::new(uid).expect("non-zero")],
            uid_validity: generation_of(address, "INBOX"),
            add: Flags::NONE,
            remove: Flags::SEEN,
        })
        .expect("the server marks it unread");

    assert!(
        !seen_now().contains("\\Seen"),
        "the server did not take the flag away: {}",
        seen_now()
    );
}

/// Erasing one message on a real server, and the other one still being there.
///
/// The guarantee `UID EXPUNGE` gives, watched rather than argued: two messages, one of them marked
/// deleted and removed, and the second untouched. On a server without `UIDPLUS` the only expunge
/// available would have taken both — which is why this application refuses to delete there at all.
#[test]
fn erasing_a_message_on_a_real_server_takes_that_one_and_leaves_the_other() {
    if !server_is_running() {
        eprintln!("the development mail server is not running; skipping");
        return;
    }

    use crate::infrastructure::imap::conversation::ImapMailActions;
    use crate::infrastructure::imap::imap_account;
    use crate::ports::mail_actions::ServerAction;
    use lyonoyl_domain::message::Uid;

    let address = a_mailbox_of_its_own("acting-erase");
    let address = address.as_str();

    let going = deliver(address, "acting-erase-going");
    let staying = deliver(address, "acting-erase-staying");

    // Marked deleted by somebody else and not finished with — another client mid-work, a phone
    // that has not synchronised yet. A bare `EXPUNGE` would take this one too, and it is the whole
    // reason this application will not send one.
    on_the_server(&[
        "flags",
        "add",
        "-u",
        address,
        "\\Deleted",
        "mailbox",
        "INBOX",
        "uid",
        &staying.to_string(),
    ]);

    let account = development_account("acc-1", address);
    let actions = ImapMailActions::new(
        imap_account(
            &account,
            &Credential::password(SecretString::from("lyonoyl".to_owned())),
        ),
        runtime().handle().clone(),
    )
    .expect("the acting adapter builds");

    let subjects = || on_the_server(&["fetch", "-u", address, "hdr.subject", "mailbox", "INBOX"]);

    assert!(subjects().contains("acting-erase-going"));
    assert!(subjects().contains("acting-erase-staying"));

    a_conversation(&actions)
        .carry_out(ServerAction::Erase {
            mailbox: "INBOX",
            uids: &[Uid::new(going).expect("non-zero")],
            uid_validity: generation_of(address, "INBOX"),
        })
        .expect("the server removes it");

    let left = subjects();

    assert!(
        !left.contains("acting-erase-going"),
        "the message named is still there: {left}"
    );
    assert!(
        left.contains("acting-erase-staying"),
        "a message marked deleted by somebody else went with it: {left}"
    );
    remove_leftovers(address);
}

/// Erasing several messages at once on a real server, and the ones not named still being there.
///
/// One mark and one removal name every message the trash emptied: the set must take exactly those.
/// Beside them, a message nobody named and one another client marked deleted and has not finished
/// with, which a bare `EXPUNGE` would take too.
#[test]
fn erasing_several_on_a_real_server_takes_those_and_leaves_the_rest() {
    if !server_is_running() {
        eprintln!("the development mail server is not running; skipping");
        return;
    }

    use crate::infrastructure::imap::conversation::ImapMailActions;
    use crate::infrastructure::imap::imap_account;
    use crate::ports::mail_actions::ServerAction;
    use lyonoyl_domain::message::Uid;

    let address = a_mailbox_of_its_own("acting-erase-several");
    let address = address.as_str();

    let first = deliver(address, "erase-several-first");
    let unnamed = deliver(address, "erase-several-unnamed");
    let second = deliver(address, "erase-several-second");
    let marked = deliver(address, "erase-several-marked");
    let third = deliver(address, "erase-several-third");
    // Numbered between named ones: a range from the first to the third would take both.
    assert!(
        first < unnamed && unnamed < second && second < marked && marked < third,
        "delivered in order: {first} {unnamed} {second} {marked} {third}"
    );

    on_the_server(&[
        "flags",
        "add",
        "-u",
        address,
        "\\Deleted",
        "mailbox",
        "INBOX",
        "uid",
        &marked.to_string(),
    ]);

    let account = development_account("acc-1", address);
    let actions = ImapMailActions::new(
        imap_account(
            &account,
            &Credential::password(SecretString::from("lyonoyl".to_owned())),
        ),
        runtime().handle().clone(),
    )
    .expect("the acting adapter builds");

    let subjects = || on_the_server(&["fetch", "-u", address, "hdr.subject", "mailbox", "INBOX"]);
    let named: Vec<Uid> = [first, second, third]
        .into_iter()
        .map(|uid| Uid::new(uid).expect("non-zero"))
        .collect();

    a_conversation(&actions)
        .carry_out(ServerAction::Erase {
            mailbox: "INBOX",
            uids: &named,
            uid_validity: generation_of(address, "INBOX"),
        })
        .expect("the server removes them");

    let left = subjects();

    for gone in [
        "erase-several-first",
        "erase-several-second",
        "erase-several-third",
    ] {
        assert!(!left.contains(gone), "{gone} is still there: {left}");
    }
    assert!(
        left.contains("erase-several-unnamed"),
        "a message nobody named went with them: {left}"
    );
    assert!(
        left.contains("erase-several-marked"),
        "a message marked deleted by somebody else went with them: {left}"
    );
    remove_leftovers(address);
}

/// Several marked read at once on a real server: the messages named, each by its own number, are
/// read, and a message numbered between them is not.
#[test]
fn marking_several_read_on_a_real_server_marks_those_and_leaves_the_rest() {
    if !server_is_running() {
        eprintln!("the development mail server is not running; skipping");
        return;
    }

    use crate::infrastructure::imap::conversation::ImapMailActions;
    use crate::infrastructure::imap::imap_account;
    use crate::ports::mail_actions::ServerAction;
    use lyonoyl_domain::message::{Flags, Uid};

    let address = a_mailbox_of_its_own("acting-mark-several");
    let address = address.as_str();

    let first = deliver(address, "mark-several-first");
    let unnamed = deliver(address, "mark-several-unnamed");
    let second = deliver(address, "mark-several-second");
    let third = deliver(address, "mark-several-third");
    // Numbered between named ones: a range from the first to the third would take it.
    assert!(
        first < unnamed && unnamed < second && second < third,
        "delivered in order: {first} {unnamed} {second} {third}"
    );

    let account = development_account("acc-1", address);
    let actions = ImapMailActions::new(
        imap_account(
            &account,
            &Credential::password(SecretString::from("lyonoyl".to_owned())),
        ),
        runtime().handle().clone(),
    )
    .expect("the acting adapter builds");
    let named: Vec<Uid> = [first, second, third]
        .into_iter()
        .map(|uid| Uid::new(uid).expect("non-zero"))
        .collect();

    a_conversation(&actions)
        .carry_out(ServerAction::SetFlags {
            mailbox: "INBOX",
            uids: &named,
            uid_validity: generation_of(address, "INBOX"),
            add: Flags::SEEN,
            remove: Flags::NONE,
        })
        .expect("the server marks them read");

    let flags_of = |uid: u32| {
        on_the_server(&[
            "fetch",
            "-u",
            address,
            "flags",
            "mailbox",
            "INBOX",
            "uid",
            &uid.to_string(),
        ])
    };
    for marked in [first, second, third] {
        let flags = flags_of(marked);
        assert!(flags.contains("\\Seen"), "{marked} is not read: {flags}");
    }
    let between = flags_of(unnamed);
    assert!(
        !between.contains("\\Seen"),
        "a message nobody named was marked with them: {between}"
    );
    remove_leftovers(address);
}

/// Several filed at once on a real server: the messages named, each by its own number, go where
/// they were sent, and a message numbered between them stays where it was.
#[test]
fn moving_several_on_a_real_server_takes_those_and_leaves_the_rest() {
    if !server_is_running() {
        eprintln!("the development mail server is not running; skipping");
        return;
    }

    use crate::infrastructure::imap::conversation::ImapMailActions;
    use crate::infrastructure::imap::imap_account;
    use crate::ports::mail_actions::{Moving, ServerAction};
    use lyonoyl_domain::message::Uid;

    let address = a_mailbox_of_its_own("acting-move-several");
    let address = address.as_str();
    on_the_server(&["mailbox", "create", "-u", address, "Filed-together"]);
    on_the_server(&["expunge", "-u", address, "mailbox", "Filed-together", "all"]);

    let first = deliver(address, "move-several-first");
    let unnamed = deliver(address, "move-several-unnamed");
    let second = deliver(address, "move-several-second");
    let third = deliver(address, "move-several-third");
    // Numbered between named ones: a range from the first to the third would take it.
    assert!(
        first < unnamed && unnamed < second && second < third,
        "delivered in order: {first} {unnamed} {second} {third}"
    );

    let account = development_account("acc-1", address);
    let actions = ImapMailActions::new(
        imap_account(
            &account,
            &Credential::password(SecretString::from("lyonoyl".to_owned())),
        ),
        runtime().handle().clone(),
    )
    .expect("the acting adapter builds");
    let named: Vec<Uid> = [first, second, third]
        .into_iter()
        .map(|uid| Uid::new(uid).expect("non-zero"))
        .collect();

    a_conversation(&actions)
        .carry_out(ServerAction::MoveTo {
            mailbox: "INBOX",
            uid_validity: generation_of(address, "INBOX"),
            destination: "Filed-together",
            moving: Moving::Together(&named),
        })
        .expect("the server moves them");

    let subjects_in =
        |mailbox: &str| on_the_server(&["fetch", "-u", address, "hdr.subject", "mailbox", mailbox]);
    let left = subjects_in("INBOX");
    let arrived = subjects_in("Filed-together");

    for went in [
        "move-several-first",
        "move-several-second",
        "move-several-third",
    ] {
        assert!(!left.contains(went), "{went} is still in the inbox: {left}");
        assert!(arrived.contains(went), "{went} did not arrive: {arrived}");
    }
    assert!(
        left.contains("move-several-unnamed") && !arrived.contains("move-several-unnamed"),
        "a message nobody named went with them: {left} / {arrived}"
    );
    remove_leftovers(address);
}

/// The whole path a click takes: written down, told to the server, and gone from the folder it left.
///
/// The third part is what this is for. The instruction reached the server and the index went on
/// saying the message was in the inbox, so archiving looked like a click that did nothing — which
/// is exactly what it looked like to the person who reported it.
#[test]
fn a_message_filed_away_stops_being_shown_in_the_folder_it_left() {
    if !server_is_running() {
        eprintln!("the development mail server is not running; skipping");
        return;
    }

    use crate::application::act_on_mail::ActOnMail;
    use crate::application::apply_operations::ApplyOperations;
    use crate::application::mailboxes::SyncMailboxes;
    use crate::application::sync::SyncFolder;
    use crate::infrastructure::fake_provider::SeededIndex;
    use crate::infrastructure::imap::conversation::ImapMailActions;
    use crate::infrastructure::imap::{imap_account, ImapProviderFactory};
    use crate::infrastructure::sqlite::mail_index::SqliteMailIndex;
    use crate::infrastructure::sqlite::op_log::SqliteOperationLog;
    use crate::infrastructure::sqlite::placement::SqlitePlacements;
    use crate::ports::mail_provider::ProviderFactory;
    use lyonoyl_domain::folder::FolderRole;
    use lyonoyl_domain::message::{FolderId, MessageId};
    use lyonoyl_domain::operation::OperationTarget;

    let address = a_mailbox_of_its_own("filing-away");
    deliver(&address, "to-be-filed");

    let index = SeededIndex::with("filing-away", FolderId::new(1).expect("non-zero"), 0);
    let profile = Profile::new("filing-away");
    let account = development_account("acc-1", &address);
    let password = || SecretString::from("lyonoyl".to_owned());
    let factory = ImapProviderFactory::new(runtime().handle().clone());

    AddAccount::new(
        SqliteAccountRepository::new(profile.pool.clone()),
        FakeCredentials::default(),
        ImapProviderFactory::new(runtime().handle().clone()),
    )
    .execute(account.clone(), password())
    .expect("the server accepts the account");

    let number: i64 = profile
        .pool
        .get()
        .expect("connection")
        .query_row(
            "SELECT index_id FROM mail_accounts WHERE id = 'acc-1'",
            [],
            |row| row.get(0),
        )
        .expect("the account knows its number");

    let recorded = SyncMailboxes::new(
        factory
            .discovery(&account, &Credential::password(password()))
            .expect("the provider builds"),
        SqliteMailIndex::new(index.pool.clone()),
    )
    .execute(number)
    .expect("the server lists its mailboxes");
    let inbox = recorded.inbox.expect("the account has an inbox");

    let pass = || {
        SyncFolder::new(
            factory
                .sync(&account, &Credential::password(password()))
                .expect("the provider builds"),
            SqliteMailIndex::new(index.pool.clone()),
        )
        .execute(inbox)
        .expect("the pass applies")
    };

    pass();

    let held_by = |folder: FolderId| -> i64 {
        index
            .pool
            .get()
            .expect("connection")
            .query_row(
                "SELECT count(*) FROM message_placements WHERE folder_id = ?1",
                [folder.get() as i64],
                |row| row.get(0),
            )
            .expect("placements are readable")
    };

    assert_eq!(held_by(inbox), 1, "the delivered message is in the inbox");

    let (message, archive): (i64, i64) = {
        let connection = index.pool.get().expect("connection");
        (
            connection
                .query_row(
                    "SELECT message_id FROM message_placements WHERE folder_id = ?1",
                    [inbox.get() as i64],
                    |row| row.get(0),
                )
                .expect("the message is placed"),
            connection
                .query_row(
                    "SELECT id FROM folders WHERE account_id = ?1 AND role = ?2",
                    rusqlite::params![number, FolderRole::Archive.stored()],
                    |row| row.get(0),
                )
                .expect("the account has an archive"),
        )
    };

    let target = OperationTarget::new(MessageId::new(message as u64).expect("non-zero"), inbox);

    ActOnMail::new(SqliteOperationLog::new(profile.pool.clone()))
        .move_to(
            "acc-1",
            target,
            FolderId::new(archive as u64).expect("non-zero"),
        )
        .expect("the instruction is written down");

    assert_eq!(
        held_by(inbox),
        1,
        "writing it down alone changes nothing about where the message sits"
    );

    let applied = ApplyOperations::new(
        SqliteOperationLog::new(profile.pool.clone()),
        SqlitePlacements::new(index.pool.clone()),
        ImapMailActions::new(
            imap_account(&account, &Credential::password(password())),
            runtime().handle().clone(),
        )
        .expect("the acting adapter builds"),
    )
    .execute("acc-1", number)
    .expect("the queue empties");

    assert_eq!(applied.carried_out, 1, "the server was told");

    // The pass that follows the instruction, which is what a round now runs. Without it the index
    // still says the message is in the inbox and the list goes on showing it.
    pass();

    assert_eq!(
        held_by(inbox),
        0,
        "the message is still shown in the folder it was filed out of"
    );
}

/// A password store that hands back the development password, for a pass that reads it itself.
#[derive(Clone)]
struct DevelopmentPassword;

impl CredentialStore for DevelopmentPassword {
    fn save(&self, _: &CredentialRef, _: &SecretString) -> Result<(), CredentialError> {
        Ok(())
    }

    fn read(&self, _: &CredentialRef) -> Result<SecretString, CredentialError> {
        Ok(SecretString::from("lyonoyl".to_owned()))
    }

    fn delete(&self, _: &CredentialRef) -> Result<(), CredentialError> {
        Ok(())
    }
}

/// One account on the development server, added and read once, with a message in its inbox.
struct Pushing {
    address: String,
    index: crate::infrastructure::fake_provider::SeededIndex,
    profile: Profile,
    account: MailAccount,
    number: i64,
}

impl Pushing {
    fn with_one_message(name: &str, subject: &str) -> Self {
        let address = a_mailbox_of_its_own(name);
        for filed_into in ["Archive", "Trash"] {
            on_the_server(&["expunge", "-u", &address, "mailbox", filed_into, "all"]);
        }
        deliver(&address, subject);

        let index = crate::infrastructure::fake_provider::SeededIndex::with(
            name,
            lyonoyl_domain::message::FolderId::new(1).expect("non-zero"),
            0,
        );
        let profile = Profile::new(name);
        let account = development_account("acc-1", &address);

        AddAccount::new(
            SqliteAccountRepository::new(profile.pool.clone()),
            FakeCredentials::default(),
            factory(),
        )
        .execute(account.clone(), SecretString::from("lyonoyl".to_owned()))
        .expect("the server accepts the account");

        let number: i64 = profile
            .pool
            .get()
            .expect("connection")
            .query_row(
                "SELECT index_id FROM mail_accounts WHERE id = 'acc-1'",
                [],
                |row| row.get(0),
            )
            .expect("the account knows its number");

        let pushing = Self {
            address,
            index,
            profile,
            account,
            number,
        };
        pushing.read_the_account();
        pushing
    }

    /// The whole pass a round runs, reading back what the server carried out.
    fn read_the_account(&self) -> crate::application::sync::AccountPass {
        use crate::application::sync::SyncAccount;
        use crate::infrastructure::secure_storage::message_key::MessageKey;
        use crate::infrastructure::sqlite::mail_index::SqliteMailIndex;
        use crate::infrastructure::sqlite::message_bodies::SqliteMessageBodies;
        use crate::infrastructure::sqlite::op_log::SqliteOperationLog;

        SyncAccount::new(
            SqliteAccountRepository::new(self.profile.pool.clone()),
            DevelopmentPassword,
            factory(),
            SqliteMailIndex::new(self.index.pool.clone()),
            SqliteOperationLog::new(self.profile.pool.clone()),
            SqliteMessageBodies::new(
                self.index.pool.clone(),
                MessageKey::from(&[7; 32]).expect("a key"),
            ),
            (),
        )
        .execute("acc-1", self.number)
        .expect("the account is read")
    }

    /// What a push does before it reads anything: the queue, told to the server.
    fn push(&self) -> crate::application::apply_operations::Applied {
        use crate::application::apply_operations::ApplyOperations;
        use crate::infrastructure::imap::conversation::ImapMailActions;
        use crate::infrastructure::imap::imap_account;
        use crate::infrastructure::sqlite::op_log::SqliteOperationLog;
        use crate::infrastructure::sqlite::placement::SqlitePlacements;

        ApplyOperations::new(
            SqliteOperationLog::new(self.profile.pool.clone()),
            SqlitePlacements::new(self.index.pool.clone()),
            ImapMailActions::new(
                imap_account(
                    &self.account,
                    &Credential::password(SecretString::from("lyonoyl".to_owned())),
                ),
                runtime().handle().clone(),
            )
            .expect("the acting adapter builds"),
        )
        .execute("acc-1", self.number)
        .expect("the queue empties")
    }

    fn folder(
        &self,
        role: lyonoyl_domain::folder::FolderRole,
    ) -> lyonoyl_domain::message::FolderId {
        let id: i64 = self
            .index
            .pool
            .get()
            .expect("connection")
            .query_row(
                "SELECT id FROM folders WHERE account_id = ?1 AND role = ?2",
                rusqlite::params![self.number, role.stored()],
                |row| row.get(0),
            )
            .expect("the account has the folder");
        lyonoyl_domain::message::FolderId::new(id as u64).expect("non-zero")
    }

    /// The one message, and the flags of its copy in a folder, if it has one there.
    fn in_folder(&self, folder: lyonoyl_domain::message::FolderId) -> Option<(i64, i64)> {
        self.index
            .pool
            .get()
            .expect("connection")
            .query_row(
                "SELECT message_id, flags FROM message_placements WHERE folder_id = ?1",
                [folder.get() as i64],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .ok()
    }

    fn sidebar(&self) -> Vec<crate::read_model::mailboxes::AccountNode> {
        crate::read_model::mailboxes::MailboxReadModel::new(
            self.profile.pool.clone(),
            self.index.pool.clone(),
        )
        .tree()
        .expect("the sidebar is readable")
    }

    fn on_the_server(&self, mailbox: &str) -> String {
        on_the_server(&[
            "fetch",
            "-u",
            &self.address,
            "flags hdr.subject",
            "mailbox",
            mailbox,
            "ALL",
        ])
    }

    /// What the inbox shows and what All inboxes shows, each as the subjects of its rows in the
    /// order it shows them and the length it says it has, asked as the window asks.
    fn standing(&self) -> [(Vec<String>, u32); 2] {
        self.read_as(|row| row.subject.clone().unwrap_or_default())
    }

    /// The rows each of the same two views draws as mail on its way in.
    fn on_its_way(&self) -> [Vec<String>; 2] {
        self.read_as(|row| row.subject.clone().filter(|_| row.arriving))
            .map(|(rows, _)| rows.into_iter().flatten().collect())
    }

    fn read_as<T>(
        &self,
        each: impl Fn(&crate::read_model::list::ListRow) -> T,
    ) -> [(Vec<T>, u32); 2] {
        use crate::read_model::list::{ListReadModel, ViewQuery, ViewScope};
        use lyonoyl_domain::folder::FolderRole;

        let shown = |scope| {
            let window = ListReadModel::spanning(
                vec![(self.number, self.index.pool.clone())],
                self.profile.pool.clone(),
            )
            .get_view_window(
                &ViewQuery {
                    scope,
                    unread_only: false,
                    as_conversations: true,
                    keeping: None,
                },
                0,
                50,
            )
            .expect("the list is readable");
            (window.rows.iter().map(&each).collect(), window.total)
        };

        [
            shown(ViewScope::Folder(self.folder(FolderRole::Inbox))),
            shown(ViewScope::Everything),
        ]
    }
}

/// Three messages in an inbox of their own, a second apart and read into a profile of their own,
/// and the one in the middle, which is the one deleted and taken back: where it stands then says
/// whether it came back where it was.
///
/// A second apart because a server dates a copy to the second and a copy it moves keeps its date,
/// while its number is new: a message sharing its second with another would come back ahead of it.
fn three_in_an_inbox(name: &str) -> (Pushing, lyonoyl_domain::operation::OperationTarget) {
    use lyonoyl_domain::folder::FolderRole;
    use lyonoyl_domain::message::MessageId;
    use lyonoyl_domain::operation::OperationTarget;

    let pushing = Pushing::with_one_message(name, &format!("{name}-oldest"));
    for which in ["middle", "newest"] {
        std::thread::sleep(std::time::Duration::from_millis(1_100));
        deliver(&pushing.address, &format!("{name}-{which}"));
    }
    pushing.read_the_account();

    let middle: i64 = pushing
        .index
        .pool
        .get()
        .expect("connection")
        .query_row(
            "SELECT id FROM messages WHERE subject = ?1",
            [format!("{name}-middle")],
            |row| row.get(0),
        )
        .expect("the one in the middle is in the index");
    let target = OperationTarget::new(
        MessageId::new(middle as u64).expect("non-zero"),
        pushing.folder(FolderRole::Inbox),
    );

    (pushing, target)
}

/// Where a message deleted and taken back stands before it was deleted, after the fixture is
/// checked to have put it in the middle of both lists.
fn in_the_middle(pushing: &Pushing, name: &str) -> [(Vec<String>, u32); 2] {
    let before = pushing.standing();
    let expected = (
        ["newest", "middle", "oldest"]
            .map(|which| format!("{name}-{which}"))
            .to_vec(),
        3,
    );
    assert_eq!(
        before,
        [expected.clone(), expected],
        "the fixture puts it between the other two, in the inbox and in All inboxes"
    );
    before
}

/// Opening a message: counted read everywhere at once, told to the server by one push, and written
/// into the index by the server's own answer — with no pass over the mailbox at all.
///
/// The flag is one command, and the server's `OK` to it is all the index needs: no pass over the
/// account is waited for before every count agrees.
#[test]
fn a_message_opened_is_read_on_the_server_after_one_push_and_no_pass() {
    if !server_is_running() {
        eprintln!("the development mail server is not running; skipping");
        return;
    }

    use crate::application::act_on_mail::ActOnMail;
    use crate::infrastructure::sqlite::op_log::SqliteOperationLog;
    use lyonoyl_domain::folder::FolderRole;
    use lyonoyl_domain::message::MessageId;
    use lyonoyl_domain::operation::OperationTarget;

    let pushing = Pushing::with_one_message("pushed-read", "pushed-read");
    let inbox = pushing.folder(FolderRole::Inbox);
    let (message, flags) = pushing.in_folder(inbox).expect("the message is in");
    assert_eq!(flags & 1, 0, "it arrives unread");
    assert_eq!(pushing.sidebar()[0].unread, 1);

    ActOnMail::new(SqliteOperationLog::new(pushing.profile.pool.clone()))
        .set_read(
            "acc-1",
            OperationTarget::new(MessageId::new(message as u64).expect("non-zero"), inbox),
            true,
        )
        .expect("written down");

    assert_eq!(
        pushing.sidebar()[0].unread,
        0,
        "counted read the moment it is written down, before any server has heard"
    );

    let applied = pushing.push();

    assert_eq!(applied.carried_out, 1, "the server was told");
    assert_eq!(
        applied.relocated, 0,
        "and nothing moved, so nothing asks for the account to be read"
    );
    assert_eq!(
        pushing.in_folder(inbox).map(|(_, flags)| flags & 1),
        Some(1),
        "the index holds what the server said, with no pass having run"
    );
    assert!(
        pushing.on_the_server("INBOX").contains("\\Seen"),
        "the server holds it: {}",
        pushing.on_the_server("INBOX")
    );
    assert_eq!(pushing.sidebar()[0].unread, 0, "and it stays read");
}

/// Archiving a message and taking it back before any pass has read it into the archive.
///
/// The way back names the archive, where the index does not have the message yet. Refused there,
/// it would tell the person their undo came too late; stopped once sent, it would show them a
/// conflict about their own undo.
#[test]
fn a_message_archived_and_taken_back_at_once_ends_up_home_with_nothing_stopped() {
    if !server_is_running() {
        eprintln!("the development mail server is not running; skipping");
        return;
    }

    use crate::application::act_on_mail::ActOnMail;
    use crate::application::take_back::{TakeBack, TakenBack};
    use crate::infrastructure::sqlite::op_log::SqliteOperationLog;
    use crate::infrastructure::sqlite::placement::SqlitePlacements;
    use lyonoyl_domain::folder::FolderRole;
    use lyonoyl_domain::message::MessageId;
    use lyonoyl_domain::operation::OperationTarget;

    let pushing = Pushing::with_one_message("pushed-back", "pushed-back");
    let inbox = pushing.folder(FolderRole::Inbox);
    let archive = pushing.folder(FolderRole::Archive);
    let (message, _) = pushing.in_folder(inbox).expect("the message is in");
    let target = OperationTarget::new(MessageId::new(message as u64).expect("non-zero"), inbox);
    let queue = || SqliteOperationLog::new(pushing.profile.pool.clone());

    ActOnMail::new(queue())
        .move_to("acc-1", target, archive)
        .expect("written down");
    assert_eq!(pushing.push().relocated, 1, "the server moved it");
    assert!(
        pushing.in_folder(archive).is_none(),
        "and no pass has read it into the archive"
    );

    assert_eq!(
        TakeBack::new(queue(), SqlitePlacements::new(pushing.index.pool.clone()))
            .execute("acc-1", pushing.number, target)
            .expect("asked"),
        TakenBack::AskedFor,
        "the way back is not refused for want of a read"
    );

    let waiting = pushing.push();
    assert_eq!(waiting.conflicted, 0, "nothing is shown as stopped");

    // The read a push runs after a move, which finds the message in the archive and puts the way
    // back in the queue again.
    let read = pushing.read_the_account();
    assert_eq!(read.read_back, 1, "the move is read back");
    assert!(read.operations_found > 0, "and the way back is found");

    assert_eq!(
        pushing.push().relocated,
        1,
        "the way back reached the server"
    );
    pushing.read_the_account();

    assert!(
        pushing.in_folder(inbox).is_some(),
        "the message is home in the index"
    );
    assert!(pushing.in_folder(archive).is_none());
    assert!(
        pushing.on_the_server("INBOX").contains("pushed-back"),
        "and on the server: {}",
        pushing.on_the_server("INBOX")
    );
    let stopped: i64 = pushing
        .profile
        .pool
        .get()
        .expect("connection")
        .query_row(
            "SELECT count(*) FROM op_log WHERE state = 'conflicted'",
            [],
            |row| row.get(0),
        )
        .expect("readable");
    assert_eq!(stopped, 0);
}

/// Deleting a message, the server moving it to the trash and a pass reading that, and then taking
/// it back.
///
/// The way back is a second move, out of the trash, and until a pass reads it into the inbox the
/// index has the message in the trash alone. In between it must stand where it stood: drawn first
/// in the inbox as mail on its way, or left out of All inboxes, it came back and a few seconds
/// later went from where it had been.
#[test]
fn a_message_taken_back_once_its_delete_is_read_comes_back_where_it_was() {
    if !server_is_running() {
        eprintln!("the development mail server is not running; skipping");
        return;
    }

    use crate::application::act_on_mail::ActOnMail;
    use crate::application::take_back::{TakeBack, TakenBack};
    use crate::infrastructure::sqlite::op_log::SqliteOperationLog;
    use crate::infrastructure::sqlite::placement::SqlitePlacements;
    use lyonoyl_domain::operation::DeleteIntent;

    let name = "back-once-read";
    let (pushing, middle) = three_in_an_inbox(name);
    let before = in_the_middle(&pushing, name);
    let queue = || SqliteOperationLog::new(pushing.profile.pool.clone());

    ActOnMail::new(queue())
        .delete("acc-1", middle, DeleteIntent::ToTrash)
        .expect("written down");
    assert_eq!(pushing.push().relocated, 1, "the server moved it");
    pushing.read_the_account();
    assert!(
        pushing
            .on_the_server("Trash")
            .contains("back-once-read-middle"),
        "into the trash: {}",
        pushing.on_the_server("Trash")
    );
    assert_eq!(
        pushing.standing()[0].1,
        2,
        "and a pass read it out of the inbox"
    );

    assert_eq!(
        TakeBack::new(queue(), SqlitePlacements::new(pushing.index.pool.clone()))
            .execute("acc-1", pushing.number, middle)
            .expect("asked"),
        TakenBack::AskedFor
    );
    assert_eq!(
        pushing.standing(),
        before,
        "it comes back where it was the moment it is taken back"
    );
    let middle_on_its_way = || [0, 1].map(|_| vec!["back-once-read-middle".to_owned()]);
    assert_eq!(
        pushing.on_its_way(),
        middle_on_its_way(),
        "as mail on its way home"
    );

    assert_eq!(
        pushing.push().relocated,
        1,
        "the way back reached the server"
    );
    assert_eq!(
        pushing.standing(),
        before,
        "and stays there while no pass has read it home"
    );
    assert_eq!(pushing.on_its_way(), middle_on_its_way());

    pushing.read_the_account();
    assert_eq!(pushing.standing(), before, "and once one has");
    assert_eq!(
        pushing.on_its_way(),
        [Vec::<String>::new(), Vec::new()],
        "home, and drawn as any other mail"
    );
    assert!(
        pushing
            .on_the_server("INBOX")
            .contains("back-once-read-middle"),
        "home on the server too: {}",
        pushing.on_the_server("INBOX")
    );
}

/// The same, taken back before any pass has read the delete: the pass that does takes the message
/// out of the inbox while the way back still waits to learn its number in the trash.
#[test]
fn a_message_taken_back_before_its_delete_is_read_stays_where_it_was() {
    if !server_is_running() {
        eprintln!("the development mail server is not running; skipping");
        return;
    }

    use crate::application::act_on_mail::ActOnMail;
    use crate::application::take_back::{TakeBack, TakenBack};
    use crate::infrastructure::sqlite::op_log::SqliteOperationLog;
    use crate::infrastructure::sqlite::placement::SqlitePlacements;
    use lyonoyl_domain::operation::DeleteIntent;

    let name = "back-before-read";
    let (pushing, middle) = three_in_an_inbox(name);
    let before = in_the_middle(&pushing, name);
    let queue = || SqliteOperationLog::new(pushing.profile.pool.clone());

    ActOnMail::new(queue())
        .delete("acc-1", middle, DeleteIntent::ToTrash)
        .expect("written down");
    assert_eq!(pushing.push().relocated, 1, "the server moved it");

    assert_eq!(
        TakeBack::new(queue(), SqlitePlacements::new(pushing.index.pool.clone()))
            .execute("acc-1", pushing.number, middle)
            .expect("asked"),
        TakenBack::AskedFor
    );
    assert_eq!(
        pushing.standing(),
        before,
        "it comes back where it was the moment it is taken back"
    );
    let middle_on_its_way = || [0, 1].map(|_| vec!["back-before-read-middle".to_owned()]);
    assert_eq!(
        pushing.on_its_way(),
        middle_on_its_way(),
        "as mail on its way home, though the index still has it there"
    );

    assert_eq!(
        pushing.push().conflicted,
        0,
        "the way back waits for its number in the trash, and is not stopped"
    );
    let read = pushing.read_the_account();
    assert_eq!(read.read_back, 1, "the delete is read back");
    assert!(read.operations_found > 0, "and the way back is found");
    assert_eq!(
        pushing.standing(),
        before,
        "and stays there once a pass has read it out of the inbox"
    );
    assert_eq!(pushing.on_its_way(), middle_on_its_way());

    assert_eq!(
        pushing.push().relocated,
        1,
        "the way back reached the server"
    );
    assert_eq!(
        pushing.standing(),
        before,
        "and while no pass has read it home"
    );
    assert_eq!(pushing.on_its_way(), middle_on_its_way());

    pushing.read_the_account();
    assert_eq!(pushing.standing(), before, "and once one has");
    assert_eq!(
        pushing.on_its_way(),
        [Vec::<String>::new(), Vec::new()],
        "home, and drawn as any other mail"
    );
}

/// A message with nothing in it but what tells it apart, as a delivery would hand it over.
fn a_message(subject: &str) -> String {
    [
        "From: Someone <someone@example.com>".to_owned(),
        "To: someone@example.org".to_owned(),
        format!("Subject: {subject}"),
        format!("Message-ID: <{subject}@example.com>"),
        "Date: Tue, 14 Nov 2023 22:13:20 +0000".to_owned(),
        String::new(),
        "Body.".to_owned(),
        String::new(),
    ]
    .join("\r\n")
}

/// The account on the development server at `address`, added to a profile of its own and read once
/// from nothing over `servers`, with how many messages each of its folders then holds, by name.
fn read_from_nothing<F: crate::ports::mail_provider::ProviderFactory>(
    name: &str,
    address: &str,
    servers: F,
) -> (crate::application::sync::AccountPass, Held) {
    read_from_nothing_at(name, development_account("acc-1", address), servers)
}

/// The same, for an account whose server is wherever `account` says.
fn read_from_nothing_at<F: crate::ports::mail_provider::ProviderFactory>(
    name: &str,
    account: MailAccount,
    servers: F,
) -> (crate::application::sync::AccountPass, Held) {
    let (mut passes, held) = passes_from_nothing(name, account, servers, 1);
    (passes.remove(0).0, held)
}

/// Passes over one account, each with how long it took.
type Passes = Vec<(crate::application::sync::AccountPass, std::time::Duration)>;

/// What an account's index holds, folder by folder: its name, how many messages are in it, and
/// whether it has been read as far back as it goes.
type Held = Vec<(String, i64, bool)>;

/// The same, read `passes` times one after another.
fn passes_from_nothing<F: crate::ports::mail_provider::ProviderFactory>(
    name: &str,
    account: MailAccount,
    servers: F,
    passes: usize,
) -> (Passes, Held) {
    use crate::application::sync::SyncAccount;
    use crate::infrastructure::fake_provider::SeededIndex;
    use crate::infrastructure::secure_storage::message_key::MessageKey;
    use crate::infrastructure::sqlite::mail_index::SqliteMailIndex;
    use crate::infrastructure::sqlite::message_bodies::SqliteMessageBodies;
    use crate::infrastructure::sqlite::op_log::SqliteOperationLog;

    let index = SeededIndex::with(
        name,
        lyonoyl_domain::message::FolderId::new(1).expect("non-zero"),
        0,
    );
    let profile = Profile::new(name);
    AddAccount::new(
        SqliteAccountRepository::new(profile.pool.clone()),
        FakeCredentials::default(),
        factory(),
    )
    .execute(account, SecretString::from("lyonoyl".to_owned()))
    .expect("the server accepts the account");
    let number: i64 = profile
        .pool
        .get()
        .expect("connection")
        .query_row(
            "SELECT index_id FROM mail_accounts WHERE id = 'acc-1'",
            [],
            |row| row.get(0),
        )
        .expect("the account knows its number");

    let reading = SyncAccount::new(
        SqliteAccountRepository::new(profile.pool.clone()),
        DevelopmentPassword,
        servers,
        SqliteMailIndex::new(index.pool.clone()),
        SqliteOperationLog::new(profile.pool.clone()),
        SqliteMessageBodies::new(
            index.pool.clone(),
            MessageKey::from(&[7; 32]).expect("a key"),
        ),
        (),
    );
    let read: Vec<_> = (0..passes)
        .map(|_| {
            let began = std::time::Instant::now();
            let pass = reading
                .execute("acc-1", number)
                .expect("the account is read");
            (pass, began.elapsed())
        })
        .collect();

    let connection = index.pool.get().expect("connection");
    let mut asking = connection
        .prepare(
            "SELECT f.name, count(p.folder_id), f.full_history_synced FROM folders f
             LEFT JOIN message_placements p ON p.folder_id = f.id
             GROUP BY f.id ORDER BY f.name",
        )
        .expect("a question the index answers");
    let held = asking
        .query_map([], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))
        .expect("answered")
        .collect::<Result<Held, _>>()
        .expect("every row reads");

    (read, held)
}

/// Has the server give `mailbox` no number below `next` from now on, as numbers spent on mail that
/// has since left it would.
fn spend_numbers(address: &str, mailbox: &str, next: u32) {
    let next = next.to_string();
    on_the_server(&[
        "mailbox",
        "update",
        "-u",
        address,
        "--min-next-uid",
        &next,
        mailbox,
    ]);
    let said = on_the_server(&["mailbox", "status", "-u", address, "uidnext", mailbox]);
    assert_eq!(
        said.trim(),
        format!("{mailbox} uidnext={next}"),
        "the server spent the numbers"
    );
}

/// A pass over an account where nothing happened since the last one changes nothing the window is
/// told of: not its mail, and not its folders, which it lists again on every pass.
#[test]
fn a_pass_after_one_that_read_everything_changes_nothing() {
    if !server_is_running() {
        eprintln!("the development mail server is not running; skipping");
        return;
    }

    let address = crate::infrastructure::imap::corpus_mailbox::holding_nothing("quiet-second-pass");
    on_the_server(&["mailbox", "create", "-u", &address, "Kept"]);
    save_into(&address, "Kept", &a_message("quiet-second-pass-only"));

    let (passes, _) = passes_from_nothing(
        "quiet-second-pass",
        development_account("acc-1", &address),
        factory(),
        2,
    );
    let (first, second) = (passes[0].0, passes[1].0);

    assert!(
        first.folders > 1,
        "the first pass missed a folder: {first:?}"
    );
    // The index this starts from holds the inbox already, as it was.
    assert_eq!(
        first.folders_changed,
        first.folders - 1,
        "a folder was not new to the first pass, or the inbox it had was"
    );
    assert_eq!(first.arrived, 1);
    assert_eq!(
        second.folders, first.folders,
        "the second pass did not list the folders again"
    );
    assert_eq!(
        (
            second.folders_changed,
            second.arrived,
            second.updated,
            second.removed,
            second.forgotten,
            second.bodies_read,
        ),
        (0, 0, 0, 0, 0, 0),
        "the second pass changed something: {second:?}"
    );
}

/// Numbers a folder has spent on mail that has since left it cost a first pass nothing: it reads all
/// of a folder of a few messages and finishes one holding none, rather than leaving either to the
/// reading further back, five hundred numbers a pass.
#[test]
fn a_first_pass_reads_all_of_a_small_folder_whatever_numbers_it_spent() {
    if !server_is_running() {
        eprintln!("the development mail server is not running; skipping");
        return;
    }

    let address = crate::infrastructure::imap::corpus_mailbox::holding_nothing("spent-numbers");
    on_the_server(&["mailbox", "create", "-u", &address, "Kept"]);
    on_the_server(&["mailbox", "create", "-u", &address, "Emptied"]);
    save_into(&address, "Kept", &a_message("spent-numbers-first"));
    save_into(&address, "Kept", &a_message("spent-numbers-second"));
    spend_numbers(&address, "Kept", 5_000);
    save_into(&address, "Kept", &a_message("spent-numbers-newest"));
    spend_numbers(&address, "Emptied", 5_000);

    let (pass, held) = read_from_nothing("spent-numbers", &address, factory());

    assert!(
        held.contains(&("Kept".to_owned(), 3, true)),
        "every message arrived with the first pass: {held:?}"
    );
    assert!(held.contains(&("Emptied".to_owned(), 0, true)));
    assert_eq!(pass.folders_failed, 0);
    assert!(
        held.iter()
            .all(|(_, _, as_far_back_as_it_goes)| *as_far_back_as_it_goes),
        "a folder was left to be read further back: {held:?}"
    );
}

/// What reading folders side by side is for is time, and what it must not cost is mail: a pass with
/// room for conversations beside its own writes down, folder by folder, what a pass reading every
/// folder on one conversation writes down, and gives back every place it took.
#[test]
fn a_pass_with_room_reads_its_folders_side_by_side_and_writes_down_what_one_conversation_does() {
    if !server_is_running() {
        eprintln!("the development mail server is not running; skipping");
        return;
    }

    use crate::infrastructure::imap::ImapProviderFactory;

    let address =
        crate::infrastructure::imap::corpus_mailbox::holding_nothing("readers-side-by-side");
    for (mailbox, holding) in [
        ("INBOX", 3),
        ("Projects", 2),
        ("Receipts", 2),
        ("Travel", 1),
        ("Family", 2),
        ("Notes", 1),
    ] {
        if mailbox != "INBOX" {
            on_the_server(&["mailbox", "create", "-u", &address, mailbox]);
        }
        for one in 0..holding {
            save_into(&address, mailbox, &a_message(&format!("{mailbox}-{one}")));
        }
    }

    let (alone, alone_holds) = read_from_nothing("readers-alone", &address, factory());
    let room = std::sync::Arc::new(tokio::sync::Semaphore::new(16));
    let (side_by_side, side_by_side_holds) = read_from_nothing(
        "readers-beside",
        &address,
        ImapProviderFactory::for_a_refresh(runtime().handle().clone())
            .with_room(std::sync::Arc::clone(&room)),
    );

    assert!(
        alone_holds
            .iter()
            .any(|(name, held, _)| name == "Projects" && *held == 2),
        "the mailbox holds what the test put there: {alone_holds:?}"
    );
    assert_eq!(
        alone.readers, 1,
        "servers with no room open nothing beside a pass"
    );
    assert!(
        side_by_side.readers > 1,
        "no conversation was opened beside the pass: {side_by_side:?}"
    );
    assert_eq!(side_by_side.folders_failed, 0);
    assert_eq!(
        side_by_side_holds, alone_holds,
        "folder by folder, what the two ways of reading wrote down"
    );
    assert_eq!(side_by_side.arrived, alone.arrived);
    assert_eq!(
        room.available_permits(),
        16,
        "every place taken beside the pass is given back when it ends"
    );
}

/// A conversation beside a pass is open when it is handed over, and holds its place among the
/// connections every reading shares for exactly as long as it lasts.
#[test]
fn a_conversation_beside_a_pass_holds_a_place_for_as_long_as_it_lasts() {
    if !server_is_running() {
        eprintln!("the development mail server is not running; skipping");
        return;
    }

    use crate::infrastructure::imap::{sessions_opened_here, ImapProviderFactory};
    use crate::ports::mail_provider::ProviderFactory;

    let address =
        crate::infrastructure::imap::corpus_mailbox::holding_nothing("beside-holds-a-place");
    let room = std::sync::Arc::new(tokio::sync::Semaphore::new(2));
    let servers = ImapProviderFactory::for_a_refresh(runtime().handle().clone())
        .with_room(std::sync::Arc::clone(&room));

    let beside = servers
        .alongside(
            &development_account("acc-1", &address),
            &Credential::password(SecretString::from("lyonoyl".to_owned())),
        )
        .expect("a place is free and the server takes the conversation");
    assert_eq!(room.available_permits(), 1);

    let (opened, _) = sessions_opened_here();
    beside.list_mailboxes().expect("the server answers");
    assert_eq!(
        sessions_opened_here().0,
        opened,
        "it was open when it was handed over, and asking it opened nothing more"
    );

    drop(beside);
    assert_eq!(room.available_permits(), 2);
}

/// One the server will not sign in is never handed over, and the place it took goes back.
#[test]
fn a_conversation_the_server_will_not_sign_in_gives_its_place_back() {
    if !server_is_running() {
        eprintln!("the development mail server is not running; skipping");
        return;
    }

    use crate::infrastructure::imap::ImapProviderFactory;
    use crate::ports::mail_provider::ProviderFactory;

    let address = crate::infrastructure::imap::corpus_mailbox::holding_nothing("beside-refused");
    let room = std::sync::Arc::new(tokio::sync::Semaphore::new(1));
    let servers = ImapProviderFactory::for_a_refresh(runtime().handle().clone())
        .with_room(std::sync::Arc::clone(&room));

    let refused = servers.alongside(
        &development_account("acc-1", &address),
        &Credential::password(SecretString::from("not the password".to_owned())),
    );

    assert!(refused.is_none());
    assert_eq!(room.available_permits(), 1);
}

/// With no place free, or no places at all, nothing is opened: not a connection, not a hello.
#[test]
fn no_conversation_is_opened_beside_a_pass_without_a_place_free() {
    use crate::infrastructure::imap::{sessions_opened_here, ImapProviderFactory};
    use crate::ports::mail_provider::ProviderFactory;

    let account = development_account("acc-1", "nobody@lyonoyl.local");
    let credential = Credential::password(SecretString::from("lyonoyl".to_owned()));
    let (opened, _) = sessions_opened_here();

    let full = ImapProviderFactory::for_a_refresh(runtime().handle().clone())
        .with_room(std::sync::Arc::new(tokio::sync::Semaphore::new(0)));
    assert!(full.alongside(&account, &credential).is_none());
    assert!(factory().alongside(&account, &credential).is_none());
    assert_eq!(sessions_opened_here().0, opened);
}

/// The development server as one farther away: everything either side says arrives `delay` after it
/// was said, as over a network to a server across the world, and nothing else changes. Answers with
/// the port it listens on.
fn farther_away(delay: std::time::Duration) -> u16 {
    relayed(delay).0
}

/// The same, answering as well with how many connections have been made through it so far.
fn relayed(delay: std::time::Duration) -> (u16, std::sync::Arc<std::sync::atomic::AtomicUsize>) {
    let listener = runtime()
        .block_on(tokio::net::TcpListener::bind("127.0.0.1:0"))
        .expect("a port to listen on");
    let port = listener.local_addr().expect("a port").port();
    let endpoint = development_endpoint();
    let made = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let counted = std::sync::Arc::clone(&made);

    runtime().spawn(async move {
        while let Ok((near, _)) = listener.accept().await {
            counted.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            let (host, port) = (endpoint.host.clone(), endpoint.port);
            tokio::spawn(async move {
                let Ok(far) = tokio::net::TcpStream::connect((host.as_str(), port)).await else {
                    return;
                };
                let (near_reads, near_writes) = near.into_split();
                let (far_reads, far_writes) = far.into_split();
                tokio::spawn(late(near_reads, far_writes, delay));
                tokio::spawn(late(far_reads, near_writes, delay));
            });
        }
    });

    (port, made)
}

/// Carries what one side says to the other, each piece `delay` after it was said.
async fn late(
    mut from: tokio::net::tcp::OwnedReadHalf,
    mut to: tokio::net::tcp::OwnedWriteHalf,
    delay: std::time::Duration,
) {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};

    let (said, mut to_carry) =
        tokio::sync::mpsc::unbounded_channel::<(tokio::time::Instant, Vec<u8>)>();
    let carrying = tokio::spawn(async move {
        while let Some((due, piece)) = to_carry.recv().await {
            tokio::time::sleep_until(due).await;
            if to.write_all(&piece).await.is_err() {
                return;
            }
        }
        let _ = to.shutdown().await;
    });

    let mut piece = vec![0; 64 * 1024];
    while let Ok(read @ 1..) = from.read(&mut piece).await {
        if said
            .send((tokio::time::Instant::now() + delay, piece[..read].to_vec()))
            .is_err()
        {
            break;
        }
    }
    drop(said);
    let _ = carrying.await;
}

/// How long a first pass takes over a server a fifth of a second away for every command, the way a
/// large provider answered one when it was measured, on one conversation and with room beside it.
///
/// A measurement rather than a check, so it runs only when asked for: `cargo test -p lyonoyl --lib
/// -- --ignored --nocapture first_pass_over_a_slow_server`.
#[test]
#[ignore = "a measurement of about half a minute, run by hand"]
fn first_pass_over_a_slow_server_on_one_conversation_and_beside_it() {
    if !server_is_running() {
        eprintln!("the development mail server is not running; skipping");
        return;
    }

    use crate::infrastructure::imap::ImapProviderFactory;

    let address = crate::infrastructure::imap::corpus_mailbox::holding_nothing("slow-first-pass");
    for (mailbox, holding) in [
        ("INBOX", 3),
        ("Projects", 1),
        ("Receipts", 1),
        ("Travel", 1),
        ("Family", 1),
    ] {
        if mailbox != "INBOX" {
            on_the_server(&["mailbox", "create", "-u", &address, mailbox]);
        }
        for one in 0..holding {
            save_into(
                &address,
                mailbox,
                &a_message(&format!("slow-{mailbox}-{one}")),
            );
        }
    }

    let port = farther_away(std::time::Duration::from_millis(100));
    let account = || {
        MailAccount::new(
            MailAccountSummary::new("acc-1", &address, "Test", "imap").expect("valid summary"),
            ServerSettings::new("127.0.0.1", port, Encryption::None).expect("valid server"),
            &address,
        )
        .expect("valid account")
    };

    let began = std::time::Instant::now();
    let (alone, alone_holds) = read_from_nothing_at("slow-alone", account(), factory());
    let alone_took = began.elapsed();

    let began = std::time::Instant::now();
    let (beside, beside_holds) = read_from_nothing_at(
        "slow-beside",
        account(),
        ImapProviderFactory::for_a_refresh(runtime().handle().clone())
            .with_room(std::sync::Arc::new(tokio::sync::Semaphore::new(16))),
    );
    let beside_took = began.elapsed();

    eprintln!(
        "{} folders; one conversation: {alone_took:?} ({:?} saying hello); {} side by side: \
         {beside_took:?} ({:?} saying hello, added up)",
        alone.folders, alone.opening_took, beside.readers, beside.opening_took
    );
    assert_eq!(beside_holds, alone_holds);
    assert!(
        beside_took * 3 < alone_took * 2,
        "side by side took {beside_took:?} against {alone_took:?} on one conversation"
    );
}

/// How long the first two passes take over a mailbox shaped like a large provider's, on a server a
/// fifth of a second away for every command: eight folders, a few messages, and more numbers spent
/// in each than a first pass's window, on one conversation and with room beside it.
///
/// A measurement rather than a check, so it runs only when asked for: `cargo test -p lyonoyl --lib
/// -- --ignored --nocapture first_passes_over_spent_numbers`.
#[test]
#[ignore = "a measurement of about a minute, run by hand"]
fn first_passes_over_spent_numbers_on_a_slow_server() {
    if !server_is_running() {
        eprintln!("the development mail server is not running; skipping");
        return;
    }

    use crate::infrastructure::imap::ImapProviderFactory;

    let address =
        crate::infrastructure::imap::corpus_mailbox::holding_nothing("slow-spent-numbers");
    for (mailbox, old, new) in [
        ("INBOX", 3, 4),
        ("Sent", 0, 2),
        ("Archive", 5, 4),
        ("Drafts", 0, 0),
        ("Junk", 0, 0),
        ("Trash", 0, 0),
        ("Starred", 0, 0),
        ("Important", 0, 0),
    ] {
        if ["Starred", "Important"].contains(&mailbox) {
            on_the_server(&["mailbox", "create", "-u", &address, mailbox]);
        }
        for one in 0..old {
            save_into(
                &address,
                mailbox,
                &a_message(&format!("spent-{mailbox}-old-{one}")),
            );
        }
        spend_numbers(&address, mailbox, 1_200);
        for one in 0..new {
            save_into(
                &address,
                mailbox,
                &a_message(&format!("spent-{mailbox}-new-{one}")),
            );
        }
    }

    let port = farther_away(std::time::Duration::from_millis(100));
    let account = || {
        MailAccount::new(
            MailAccountSummary::new("acc-1", &address, "Test", "imap").expect("valid summary"),
            ServerSettings::new("127.0.0.1", port, Encryption::None).expect("valid server"),
            &address,
        )
        .expect("valid account")
    };
    let told = |how: &str, passes: &Passes, held: &Held| {
        for (at, (pass, took)) in passes.iter().enumerate() {
            eprintln!(
                "{how}, pass {}: {took:?}, {} arrived, reading further back {:?}, inbox written at \
                 {:?}",
                at + 1,
                pass.arrived,
                pass.spent.backfill,
                pass.inbox_written,
            );
        }
        let short = held.iter().filter(|(_, _, whole)| !whole).count();
        eprintln!("{how}: {short} folders still to read further back after the passes");
    };

    let (alone, alone_held) = passes_from_nothing("slow-spent-alone", account(), factory(), 2);
    told("one conversation", &alone, &alone_held);
    let (beside, beside_held) = passes_from_nothing(
        "slow-spent-beside",
        account(),
        ImapProviderFactory::for_a_refresh(runtime().handle().clone())
            .with_room(std::sync::Arc::new(tokio::sync::Semaphore::new(16))),
        2,
    );
    told("side by side", &beside, &beside_held);

    assert_eq!(beside_held, alone_held);
}

/// How long emptying a trash of nine and of a hundred and fifty takes over a server a fifth of a
/// second away for every command, the way a large provider answered when it was measured: each
/// message told alone, and the messages of a round told together.
///
/// A conversation for each of the queue's rounds, as a round on its own opens one. A measurement rather than
/// a check, so it runs only when asked for: `cargo test -p lyonoyl --lib -- --ignored --nocapture
/// erasing_over_a_slow_server`.
#[test]
#[ignore = "a measurement of about three minutes, run by hand"]
fn erasing_over_a_slow_server_alone_and_together() {
    if !server_is_running() {
        eprintln!("the development mail server is not running; skipping");
        return;
    }

    let port = farther_away(std::time::Duration::from_millis(100));
    for many in [9, 150] {
        let alone = erased_far_away(port, many, 1);
        let together = erased_far_away(port, many, crate::application::apply_operations::ROUND);
        eprintln!(
            "{many} messages: each told alone {alone:?}, a round's told together {together:?}"
        );
        assert!(
            together * 3 < alone,
            "together took {together:?} against {alone:?} alone"
        );
    }
}

/// Fills a mailbox of its own with `many` messages, erases every one of them over the server on
/// `port`, `at_once` to a telling, and answers how long the erasing took.
fn erased_far_away(port: u16, many: usize, at_once: usize) -> std::time::Duration {
    use crate::application::apply_operations::ROUND;
    use crate::infrastructure::imap::conversation::ImapMailActions;
    use crate::infrastructure::imap::imap_account;
    use crate::ports::mail_actions::ServerAction;
    use lyonoyl_domain::message::Uid;

    let address = crate::infrastructure::imap::corpus_mailbox::holding_nothing(&format!(
        "slow-erase-{many}-{at_once}"
    ));
    for one in 0..many {
        save_into(&address, "INBOX", &a_message(&format!("slow-erase-{one}")));
    }
    let numbers = || on_the_server(&["fetch", "-u", &address, "uid", "mailbox", "INBOX"]);
    let uids: Vec<Uid> = numbers()
        .lines()
        .filter_map(|line| line.strip_prefix("uid: "))
        .map(|uid| Uid::new(uid.trim().parse().expect("a number")).expect("non-zero"))
        .collect();
    assert_eq!(uids.len(), many, "every message saved");

    let account = MailAccount::new(
        MailAccountSummary::new("acc-1", &address, "Test", "imap").expect("valid summary"),
        ServerSettings::new("127.0.0.1", port, Encryption::None).expect("valid server"),
        &address,
    )
    .expect("valid account");
    let actions = ImapMailActions::new(
        imap_account(
            &account,
            &Credential::password(SecretString::from("lyonoyl".to_owned())),
        ),
        runtime().handle().clone(),
    )
    .expect("the acting adapter builds");
    let uid_validity = generation_of(&address, "INBOX");

    let began = std::time::Instant::now();
    for round in uids.chunks(ROUND) {
        let mut conversation = a_conversation(&actions);
        for telling in round.chunks(at_once) {
            conversation
                .carry_out(ServerAction::Erase {
                    mailbox: "INBOX",
                    uids: telling,
                    uid_validity,
                })
                .expect("the server removes them");
        }
    }
    let took = began.elapsed();

    let left = numbers();
    assert!(left.trim().is_empty(), "left behind: {left}");
    took
}

/// How long filing nine and a hundred and fifty takes over a server a fifth of a second away for
/// every command: each message told alone, and the messages of a round told together. Deleting into
/// the trash is the same move.
///
/// A conversation for each of the queue's rounds, as a round on its own opens one. A measurement rather than
/// a check, so it runs only when asked for: `cargo test -p lyonoyl --lib -- --ignored --nocapture
/// moving_over_a_slow_server`.
#[test]
#[ignore = "a measurement of about two minutes, run by hand"]
fn moving_over_a_slow_server_alone_and_together() {
    if !server_is_running() {
        eprintln!("the development mail server is not running; skipping");
        return;
    }

    let port = farther_away(std::time::Duration::from_millis(100));
    for many in [9, 150] {
        let alone = moved_far_away(port, many, 1, false);
        let together = moved_far_away(
            port,
            many,
            crate::application::apply_operations::ROUND,
            false,
        );
        eprintln!(
            "{many} messages: each told alone {alone:?}, a round's told together {together:?}"
        );
        assert!(
            together * 3 < alone,
            "together took {together:?} against {alone:?} alone"
        );
    }
}

/// Fills a mailbox of its own with `many` messages, files every one of them into another folder
/// over the server on `port`, `at_once` to a telling, and answers how long the filing took.
fn moved_far_away(port: u16, many: usize, at_once: usize, kept: bool) -> std::time::Duration {
    use crate::application::apply_operations::ROUND;
    use crate::infrastructure::imap::conversation::{ImapMailActions, KeptConversations};
    use crate::infrastructure::imap::imap_account;
    use crate::ports::mail_actions::{Moving, ServerAction};
    use lyonoyl_domain::message::Uid;

    let address = crate::infrastructure::imap::corpus_mailbox::holding_nothing(&format!(
        "slow-move-{many}-{at_once}"
    ));
    on_the_server(&["mailbox", "create", "-u", &address, "Filed"]);
    on_the_server(&["expunge", "-u", &address, "mailbox", "Filed", "all"]);
    for one in 0..many {
        save_into(&address, "INBOX", &a_message(&format!("slow-move-{one}")));
    }
    let numbers =
        |mailbox: &str| on_the_server(&["fetch", "-u", &address, "uid", "mailbox", mailbox]);
    let uids: Vec<Uid> = numbers("INBOX")
        .lines()
        .filter_map(|line| line.strip_prefix("uid: "))
        .map(|uid| Uid::new(uid.trim().parse().expect("a number")).expect("non-zero"))
        .collect();
    assert_eq!(uids.len(), many, "every message saved");

    let account = MailAccount::new(
        MailAccountSummary::new("acc-1", &address, "Test", "imap").expect("valid summary"),
        ServerSettings::new("127.0.0.1", port, Encryption::None).expect("valid server"),
        &address,
    )
    .expect("valid account");
    // Built anew for each round, as a push builds it.
    let conversations = KeptConversations::new(runtime().handle().clone());
    let acting = || {
        let actions = ImapMailActions::new(
            imap_account(
                &account,
                &Credential::password(SecretString::from("lyonoyl".to_owned())),
            ),
            runtime().handle().clone(),
        )
        .expect("the acting adapter builds");
        match kept {
            true => actions.kept_in(&conversations, "acc-1"),
            false => actions,
        }
    };
    let uid_validity = generation_of(&address, "INBOX");

    let began = std::time::Instant::now();
    for round in uids.chunks(ROUND) {
        let actions = acting();
        let mut conversation = a_conversation(&actions);
        for telling in round.chunks(at_once) {
            conversation
                .carry_out(ServerAction::MoveTo {
                    mailbox: "INBOX",
                    uid_validity,
                    destination: "Filed",
                    moving: Moving::Together(telling),
                })
                .expect("the server moves them");
        }
    }
    conversations.hang_up("acc-1");
    let took = began.elapsed();

    let left = numbers("INBOX");
    assert!(left.trim().is_empty(), "left behind: {left}");
    let arrived = numbers("Filed");
    assert_eq!(
        arrived
            .lines()
            .filter(|line| line.starts_with("uid: "))
            .count(),
        many,
        "every one arrived: {arrived}"
    );
    took
}

/// How long marking nine and a hundred and fifty read takes over a server a fifth of a second away
/// for every command: each message told alone, and the messages of a round told together.
///
/// A conversation for each of the queue's rounds, as a round on its own opens one. A measurement rather than
/// a check, so it runs only when asked for: `cargo test -p lyonoyl --lib -- --ignored --nocapture
/// marking_read_over_a_slow_server`.
#[test]
#[ignore = "a measurement of about a minute and a half, run by hand"]
fn marking_read_over_a_slow_server_alone_and_together() {
    if !server_is_running() {
        eprintln!("the development mail server is not running; skipping");
        return;
    }

    let port = farther_away(std::time::Duration::from_millis(100));
    for many in [9, 150] {
        let alone = marked_far_away(port, many, 1, false);
        let together = marked_far_away(
            port,
            many,
            crate::application::apply_operations::ROUND,
            false,
        );
        eprintln!(
            "{many} messages: each told alone {alone:?}, a round's told together {together:?}"
        );
        assert!(
            together * 3 < alone,
            "together took {together:?} against {alone:?} alone"
        );
    }
}

/// Fills a mailbox of its own with `many` unread messages, marks every one of them read over the
/// server on `port`, `at_once` to a telling, and answers how long the marking took.
fn marked_far_away(port: u16, many: usize, at_once: usize, kept: bool) -> std::time::Duration {
    use crate::application::apply_operations::ROUND;
    use crate::infrastructure::imap::conversation::{ImapMailActions, KeptConversations};
    use crate::infrastructure::imap::imap_account;
    use crate::ports::mail_actions::ServerAction;
    use lyonoyl_domain::message::{Flags, Uid};

    let address = crate::infrastructure::imap::corpus_mailbox::holding_nothing(&format!(
        "slow-mark-{many}-{at_once}"
    ));
    for one in 0..many {
        save_into(&address, "INBOX", &a_message(&format!("slow-mark-{one}")));
    }
    let numbers = on_the_server(&["fetch", "-u", &address, "uid", "mailbox", "INBOX"]);
    let uids: Vec<Uid> = numbers
        .lines()
        .filter_map(|line| line.strip_prefix("uid: "))
        .map(|uid| Uid::new(uid.trim().parse().expect("a number")).expect("non-zero"))
        .collect();
    assert_eq!(uids.len(), many, "every message saved");
    let unread = || on_the_server(&["search", "-u", &address, "mailbox", "INBOX", "UNSEEN"]);
    assert_eq!(unread().lines().count(), many, "every message saved unread");

    let account = MailAccount::new(
        MailAccountSummary::new("acc-1", &address, "Test", "imap").expect("valid summary"),
        ServerSettings::new("127.0.0.1", port, Encryption::None).expect("valid server"),
        &address,
    )
    .expect("valid account");
    // Built anew for each round, as a push builds it.
    let conversations = KeptConversations::new(runtime().handle().clone());
    let acting = || {
        let actions = ImapMailActions::new(
            imap_account(
                &account,
                &Credential::password(SecretString::from("lyonoyl".to_owned())),
            ),
            runtime().handle().clone(),
        )
        .expect("the acting adapter builds");
        match kept {
            true => actions.kept_in(&conversations, "acc-1"),
            false => actions,
        }
    };
    let uid_validity = generation_of(&address, "INBOX");

    let began = std::time::Instant::now();
    for round in uids.chunks(ROUND) {
        let actions = acting();
        let mut conversation = a_conversation(&actions);
        for telling in round.chunks(at_once) {
            conversation
                .carry_out(ServerAction::SetFlags {
                    mailbox: "INBOX",
                    uids: telling,
                    uid_validity,
                    add: Flags::SEEN,
                    remove: Flags::NONE,
                })
                .expect("the server marks them read");
        }
    }
    conversations.hang_up("acc-1");
    let took = began.elapsed();

    let left = unread();
    assert!(left.trim().is_empty(), "left unread: {left}");
    took
}

/// How long marking a hundred and fifty read and filing a hundred and fifty take over a server a
/// fifth of a second away for every command, the messages of a round told together: a conversation
/// for each round, and one kept from each round to the next, as a push keeps it.
///
/// The relay delays what is said and nothing else, and the development server speaks without
/// encryption, so what keeping saves here is a round's greeting, sign-in and sign-out, less the
/// question asked of a kept conversation before it is taken up. Over a network a connection and its
/// encryption are more round trips still, which keeping saves as well. A measurement rather than a
/// check, so it runs only when asked for: `cargo test -p lyonoyl --lib -- --ignored --nocapture
/// in_one_conversation`.
#[test]
#[ignore = "a measurement of about a minute, run by hand"]
fn marking_and_filing_over_a_slow_server_in_one_conversation() {
    if !server_is_running() {
        eprintln!("the development mail server is not running; skipping");
        return;
    }

    let port = farther_away(std::time::Duration::from_millis(100));
    let round = crate::application::apply_operations::ROUND;
    let marked_apart = marked_far_away(port, 150, round, false);
    let marked_kept = marked_far_away(port, 150, round, true);
    let moved_apart = moved_far_away(port, 150, round, false);
    let moved_kept = moved_far_away(port, 150, round, true);
    eprintln!(
        "150 marked read: a conversation for each round {marked_apart:?}, one kept {marked_kept:?}"
    );
    eprintln!("150 filed: a conversation for each round {moved_apart:?}, one kept {moved_kept:?}");
    assert!(
        marked_kept < marked_apart,
        "kept took {marked_kept:?} against {marked_apart:?}"
    );
    assert!(
        moved_kept < moved_apart,
        "kept took {moved_kept:?} against {moved_apart:?}"
    );
}

/// An account of its own on the development server holding `many` unread messages: its address,
/// and the numbers the messages have in its inbox.
fn unread_in_a_mailbox_of_its_own(
    test: &str,
    many: usize,
) -> (String, Vec<lyonoyl_domain::message::Uid>) {
    use lyonoyl_domain::message::Uid;

    let address = crate::infrastructure::imap::corpus_mailbox::holding_nothing(test);
    for one in 0..many {
        save_into(&address, "INBOX", &a_message(&format!("{test}-{one}")));
    }
    let uids: Vec<Uid> = on_the_server(&["fetch", "-u", &address, "uid", "mailbox", "INBOX"])
        .lines()
        .filter_map(|line| line.strip_prefix("uid: "))
        .map(|uid| Uid::new(uid.trim().parse().expect("a number")).expect("non-zero"))
        .collect();
    assert_eq!(uids.len(), many, "every message saved");
    (address, uids)
}

/// What is still unread in the inbox at `address`, as the server says.
fn unread_at(address: &str) -> String {
    on_the_server(&["search", "-u", address, "mailbox", "INBOX", "UNSEEN"])
}

/// The acting adapter for the account at `address` over the server on `port`, its conversation kept
/// in `kept` for the account called `acc-1`: built anew for each round, as a push builds it.
fn kept_acting_for(
    address: &str,
    port: u16,
    kept: &std::sync::Arc<crate::infrastructure::imap::conversation::KeptConversations>,
) -> crate::infrastructure::imap::conversation::ImapMailActions {
    let account = MailAccount::new(
        MailAccountSummary::new("acc-1", address, "Test", "imap").expect("valid summary"),
        ServerSettings::new("127.0.0.1", port, Encryption::None).expect("valid server"),
        address,
    )
    .expect("valid account");

    crate::infrastructure::imap::conversation::ImapMailActions::new(
        crate::infrastructure::imap::imap_account(
            &account,
            &Credential::password(SecretString::from("lyonoyl".to_owned())),
        ),
        runtime().handle().clone(),
    )
    .expect("the acting adapter builds")
    .kept_in(kept, "acc-1")
}

/// One round: the message numbered `uid` marked read in the inbox, in the conversation the adapter
/// reaches.
fn a_round_marking_read(
    actions: &crate::infrastructure::imap::conversation::ImapMailActions,
    uid: lyonoyl_domain::message::Uid,
    uid_validity: lyonoyl_domain::message::UidValidity,
) -> Result<(), crate::ports::mail_actions::MailActionError> {
    use crate::ports::mail_actions::ServerAction;
    use lyonoyl_domain::message::Flags;

    a_conversation(actions).carry_out(ServerAction::SetFlags {
        mailbox: "INBOX",
        uids: &[uid],
        uid_validity,
        add: Flags::SEEN,
        remove: Flags::NONE,
    })
}

/// Waits, a few seconds at most, until the development server holds a conversation signed in as
/// `address`, or holds none, as `held` says; and fails the test if it does not come to that.
fn until_the_server_holds_one_for(address: &str, held: bool) {
    for _ in 0..50 {
        if on_the_server(&["who", address]).contains(address) == held {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    match held {
        true => panic!("the server holds no conversation for {address}"),
        false => panic!("the server still holds a conversation for {address}"),
    }
}

/// Three rounds a moment apart, each through an adapter built for it as a push builds them, told in
/// one conversation: one connection and one sign-in for the three, and the conversation still open
/// on the server for a round after them.
#[test]
fn rounds_whose_conversation_is_kept_are_told_in_one() {
    if !server_is_running() {
        eprintln!("the development mail server is not running; skipping");
        return;
    }

    let (port, made) = relayed(std::time::Duration::ZERO);
    let (address, uids) = unread_in_a_mailbox_of_its_own("kept-rounds", 3);
    let uid_validity = generation_of(&address, "INBOX");
    let kept = crate::infrastructure::imap::conversation::KeptConversations::new(
        runtime().handle().clone(),
    );

    for uid in &uids {
        let actions = kept_acting_for(&address, port, &kept);
        a_round_marking_read(&actions, *uid, uid_validity).expect("the server marks it read");
    }

    assert_eq!(made.load(std::sync::atomic::Ordering::SeqCst), 1);
    assert!(
        unread_at(&address).trim().is_empty(),
        "left unread: {}",
        unread_at(&address)
    );
    assert!(kept.holds("acc-1"));
    until_the_server_holds_one_for(&address, true);
}

/// A conversation hung up is ended on the server, and the round after it opens one of its own.
#[test]
fn a_round_after_the_hang_up_opens_a_conversation_of_its_own() {
    if !server_is_running() {
        eprintln!("the development mail server is not running; skipping");
        return;
    }

    let (port, made) = relayed(std::time::Duration::ZERO);
    let (address, uids) = unread_in_a_mailbox_of_its_own("kept-hung-up", 2);
    let uid_validity = generation_of(&address, "INBOX");
    let kept = crate::infrastructure::imap::conversation::KeptConversations::new(
        runtime().handle().clone(),
    );

    a_round_marking_read(
        &kept_acting_for(&address, port, &kept),
        uids[0],
        uid_validity,
    )
    .expect("the server marks the first read");
    kept.hang_up("acc-1");
    assert!(!kept.holds("acc-1"));
    until_the_server_holds_one_for(&address, false);

    a_round_marking_read(
        &kept_acting_for(&address, port, &kept),
        uids[1],
        uid_validity,
    )
    .expect("the server marks the second read");
    assert_eq!(made.load(std::sync::atomic::Ordering::SeqCst), 2);
    assert!(
        unread_at(&address).trim().is_empty(),
        "left unread: {}",
        unread_at(&address)
    );
}

/// A conversation the server ended between two rounds is not taken up: the round after it opens one
/// of its own and carries out its instruction, rather than sending it down a closed conversation to
/// be put off.
#[test]
fn a_kept_conversation_the_server_ended_is_not_taken_up() {
    if !server_is_running() {
        eprintln!("the development mail server is not running; skipping");
        return;
    }

    let (port, made) = relayed(std::time::Duration::ZERO);
    let (address, uids) = unread_in_a_mailbox_of_its_own("kept-ended", 2);
    let uid_validity = generation_of(&address, "INBOX");
    let kept = crate::infrastructure::imap::conversation::KeptConversations::new(
        runtime().handle().clone(),
    );

    a_round_marking_read(
        &kept_acting_for(&address, port, &kept),
        uids[0],
        uid_validity,
    )
    .expect("the server marks the first read");
    until_the_server_holds_one_for(&address, true);
    on_the_server(&["kick", &address]);
    until_the_server_holds_one_for(&address, false);

    a_round_marking_read(
        &kept_acting_for(&address, port, &kept),
        uids[1],
        uid_validity,
    )
    .expect("carried out in a conversation of its own");
    assert_eq!(made.load(std::sync::atomic::Ordering::SeqCst), 2);
    assert!(
        unread_at(&address).trim().is_empty(),
        "left unread: {}",
        unread_at(&address)
    );
}

/// A conversation is taken up only by a round that would open one to the same server: one kept from
/// before an account's server changed is not where the account's next round goes.
#[test]
fn a_kept_conversation_is_not_taken_up_for_another_server() {
    if !server_is_running() {
        eprintln!("the development mail server is not running; skipping");
        return;
    }

    let (before, _) = relayed(std::time::Duration::ZERO);
    let (after, made_after) = relayed(std::time::Duration::ZERO);
    let (address, uids) = unread_in_a_mailbox_of_its_own("kept-other-server", 2);
    let uid_validity = generation_of(&address, "INBOX");
    let kept = crate::infrastructure::imap::conversation::KeptConversations::new(
        runtime().handle().clone(),
    );

    a_round_marking_read(
        &kept_acting_for(&address, before, &kept),
        uids[0],
        uid_validity,
    )
    .expect("the server marks the first read");
    a_round_marking_read(
        &kept_acting_for(&address, after, &kept),
        uids[1],
        uid_validity,
    )
    .expect("the server marks the second read");

    assert_eq!(made_after.load(std::sync::atomic::Ordering::SeqCst), 1);
    assert!(
        unread_at(&address).trim().is_empty(),
        "left unread: {}",
        unread_at(&address)
    );
}

/// Nor is it taken up under another name: a round signed in as one mailbox carries out what was asked
/// of another in the wrong mailbox, by numbers that name other messages there.
#[test]
fn a_kept_conversation_is_not_taken_up_under_another_name() {
    if !server_is_running() {
        eprintln!("the development mail server is not running; skipping");
        return;
    }

    let (port, made) = relayed(std::time::Duration::ZERO);
    let (first, first_uids) = unread_in_a_mailbox_of_its_own("kept-first-name", 1);
    let (second, second_uids) = unread_in_a_mailbox_of_its_own("kept-second-name", 1);
    let kept = crate::infrastructure::imap::conversation::KeptConversations::new(
        runtime().handle().clone(),
    );

    a_round_marking_read(
        &kept_acting_for(&first, port, &kept),
        first_uids[0],
        generation_of(&first, "INBOX"),
    )
    .expect("the server marks the first mailbox's read");
    a_round_marking_read(
        &kept_acting_for(&second, port, &kept),
        second_uids[0],
        generation_of(&second, "INBOX"),
    )
    .expect("the server marks the second mailbox's read");

    assert_eq!(made.load(std::sync::atomic::Ordering::SeqCst), 2);
    assert!(
        unread_at(&second).trim().is_empty(),
        "left unread: {}",
        unread_at(&second)
    );
}
