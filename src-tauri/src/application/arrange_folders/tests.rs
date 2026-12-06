use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

use secrecy::SecretString;

use super::*;
use crate::ports::account_repository::AccountRepositoryError;
use crate::ports::credential::Credential;
use crate::ports::credential_store::CredentialError;
use crate::ports::credential_store::CredentialRef;
use crate::ports::mail_actions::{MailboxChangeError, MailboxChanged};
use crate::ports::mail_index::MailIndexError;
use crate::ports::op_log::OperationLogError;
use lyonoyl_domain::account::{Encryption, MailAccount, MailAccountSummary, ServerSettings};
use lyonoyl_domain::folder::FolderRole;
use lyonoyl_domain::message::UidValidity;

/// The two accounts every test has, by the identifier the application uses and the number the
/// index knows each by.
const ZETA: (&str, i64) = ("acc-zeta", 1);
const KAPPA: (&str, i64) = ("acc-kappa", 2);

struct Accounts;

impl AccountRepository for Accounts {
    fn list(
        &self,
    ) -> Result<Vec<lyonoyl_domain::account::MailAccountSummary>, AccountRepositoryError> {
        Ok(Vec::new())
    }
    fn able_to_send(&self) -> Result<Vec<String>, AccountRepositoryError> {
        Ok(Vec::new())
    }
    fn find(&self, account_id: &str) -> Result<Option<MailAccount>, AccountRepositoryError> {
        Ok([ZETA, KAPPA]
            .iter()
            .find(|(id, _)| *id == account_id)
            .map(|(id, _)| {
                MailAccount::new(
                    MailAccountSummary::new(*id, "zeta@example.com", "Zeta Quorin", "imap")
                        .expect("a summary"),
                    ServerSettings::new("imap.example.com", 993, Encryption::Tls)
                        .expect("settings"),
                    "zeta@example.com",
                )
                .expect("an account")
            }))
    }
    fn find_by_email(&self, _email: &str) -> Result<Option<String>, AccountRepositoryError> {
        Ok(None)
    }
    fn save(&self, _account: &MailAccount) -> Result<(), AccountRepositoryError> {
        Ok(())
    }
    fn delete(&self, _account_id: &str) -> Result<(), AccountRepositoryError> {
        Ok(())
    }
    fn number_of(&self, account_id: &str) -> Result<Option<i64>, AccountRepositoryError> {
        Ok([ZETA, KAPPA]
            .iter()
            .find(|(id, _)| *id == account_id)
            .map(|(_, number)| *number))
    }
    fn set_collapsed(&self, _id: &str, _collapsed: bool) -> Result<(), AccountRepositoryError> {
        Ok(())
    }
}

#[derive(Default)]
struct Credentials {
    missing: bool,
}

impl CredentialStore for Credentials {
    fn save(&self, _r: &CredentialRef, _s: &SecretString) -> Result<(), CredentialError> {
        Ok(())
    }
    fn read(&self, _r: &CredentialRef) -> Result<SecretString, CredentialError> {
        match self.missing {
            true => Err(CredentialError::NotFound),
            false => Ok(SecretString::from("lyonoyl".to_owned())),
        }
    }
    fn delete(&self, _r: &CredentialRef) -> Result<(), CredentialError> {
        Ok(())
    }
}

/// One change as the server was told it, with the names it was given.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Told {
    Make(String),
    Rename(String, String),
    Delete(String),
}

/// The account's server: what it was told, which reading of the folder each change named, how
/// many times it was reached, and what it answers.
#[derive(Clone)]
struct Server {
    told: Arc<Mutex<Vec<Told>>>,
    as_read: Arc<Mutex<Vec<Option<UidValidity>>>>,
    reached: Arc<Mutex<u32>>,
    answer: Result<(), MailboxChangeError>,
    /// The character it divides names by, which a rename it made says.
    divider: Option<String>,
}

impl Server {
    fn answering(answer: Result<(), MailboxChangeError>) -> Self {
        Self {
            told: Arc::default(),
            as_read: Arc::default(),
            reached: Arc::default(),
            answer,
            divider: None,
        }
    }

    /// One that makes every change, and divides its names by `divider`.
    fn dividing_by(divider: &str) -> Self {
        Self {
            divider: Some(divider.to_owned()),
            ..Self::answering(Ok(()))
        }
    }

    fn told(&self) -> Vec<Told> {
        self.told.lock().expect("told").clone()
    }

    fn as_read(&self) -> Vec<Option<UidValidity>> {
        self.as_read.lock().expect("as read").clone()
    }

    fn reached(&self) -> u32 {
        *self.reached.lock().expect("reached")
    }
}

impl MailboxChanges for Server {
    fn change(&self, change: MailboxChange<'_>) -> Result<MailboxChanged, MailboxChangeError> {
        let renaming = matches!(change, MailboxChange::Rename { .. });
        let told = match change {
            MailboxChange::Make { name } => Told::Make(name.to_owned()),
            MailboxChange::Rename { from, to, as_read } => {
                self.as_read.lock().expect("as read").push(as_read);
                Told::Rename(from.to_owned(), to.to_owned())
            }
            MailboxChange::Delete { name, as_read } => {
                self.as_read.lock().expect("as read").push(as_read);
                Told::Delete(name.to_owned())
            }
        };
        self.told.lock().expect("told").push(told);
        self.answer.map(|()| MailboxChanged {
            divider: self.divider.clone().filter(|_| renaming),
        })
    }
}

impl MailboxServers for Server {
    fn of(
        &self,
        _account: &MailAccount,
        _credential: &Credential,
    ) -> Result<Box<dyn MailboxChanges>, MailboxChangeError> {
        *self.reached.lock().expect("reached") += 1;
        Ok(Box::new(self.clone()))
    }
}

/// The reading this device has of the folder its person made in the first account.
fn work_as_read() -> UidValidity {
    UidValidity::new(7).expect("non-zero")
}

/// The folders this device has recorded, by identifier, and whether writing to it fails.
#[derive(Clone, Default)]
struct Folders {
    held: Arc<Mutex<BTreeMap<u64, KnownFolder>>>,
    writes_fail: bool,
}

impl Folders {
    /// Every account's inbox and sent mail, and one folder each that its person made: the first
    /// account's read already, the second's not yet.
    fn of_both_accounts() -> Self {
        let folders = Self::default();
        for (id, account, name, role, as_read) in [
            (11, 1, "INBOX", FolderRole::Inbox, None),
            (12, 1, "Sent", FolderRole::Sent, None),
            (13, 1, "Work", FolderRole::Custom, Some(work_as_read())),
            (21, 2, "INBOX", FolderRole::Inbox, None),
            (23, 2, "Travel", FolderRole::Custom, None),
        ] {
            folders.held.lock().expect("held").insert(
                id,
                KnownFolder {
                    account,
                    name: name.to_owned(),
                    role,
                    uid_validity: as_read,
                },
            );
        }
        folders
    }

    /// The same folders, on a device that cannot write anything down at the moment.
    fn that_cannot_be_written() -> Self {
        Self {
            writes_fail: true,
            ..Self::of_both_accounts()
        }
    }

    fn name_of(&self, folder: u64) -> Option<String> {
        self.held
            .lock()
            .expect("held")
            .get(&folder)
            .map(|known| known.name.clone())
    }

    fn of_account(&self, account: i64) -> Vec<String> {
        self.held
            .lock()
            .expect("held")
            .values()
            .filter(|known| known.account == account)
            .map(|known| known.name.clone())
            .collect()
    }

    fn written(&self) -> Result<(), MailIndexError> {
        match self.writes_fail {
            true => Err(MailIndexError::Unavailable),
            false => Ok(()),
        }
    }
}

impl KnownFolders for Folders {
    fn known(&self, folder: FolderId) -> Result<Option<KnownFolder>, MailIndexError> {
        Ok(self.held.lock().expect("held").get(&folder.get()).cloned())
    }
    fn named(&self, account: i64, name: &str) -> Result<Option<FolderId>, MailIndexError> {
        Ok(self
            .held
            .lock()
            .expect("held")
            .iter()
            .find(|(_, known)| known.account == account && known.name == name)
            .map(|(id, _)| FolderId::new(*id).expect("an identifier")))
    }
    fn made(&self, account: i64, name: &str) -> Result<FolderId, MailIndexError> {
        self.written()?;
        let mut held = self.held.lock().expect("held");
        let id = held.keys().max().copied().unwrap_or(0) + 1;
        held.insert(
            id,
            KnownFolder {
                account,
                name: name.to_owned(),
                role: FolderRole::Custom,
                uid_validity: None,
            },
        );
        Ok(FolderId::new(id).expect("an identifier"))
    }
    fn renamed(
        &self,
        folder: FolderId,
        name: &str,
        divider: Option<&str>,
    ) -> Result<(), MailIndexError> {
        self.written()?;
        let mut held = self.held.lock().expect("held");
        let Some((account, old)) = held
            .get(&folder.get())
            .map(|known| (known.account, known.name.clone()))
        else {
            return Ok(());
        };
        for (id, known) in held.iter_mut() {
            let inside = divider.and_then(|divider| {
                known
                    .name
                    .strip_prefix(&format!("{old}{divider}"))
                    .map(|rest| format!("{name}{divider}{rest}"))
            });
            if *id == folder.get() {
                known.name = name.to_owned();
            } else if let Some(renamed) = inside.filter(|_| known.account == account) {
                known.name = renamed;
            }
        }
        Ok(())
    }
    fn removed(&self, folder: FolderId) -> Result<(), MailIndexError> {
        self.written()?;
        self.held.lock().expect("held").remove(&folder.get());
        Ok(())
    }
}

/// The filings written down and not carried out yet, by account and the folder they leave, and
/// the folders whose filings were told to go at the next push.
#[derive(Clone, Default)]
struct Queue {
    leaving: Vec<(&'static str, u64)>,
    hurried: Arc<Mutex<Vec<(String, u64)>>>,
}

impl Queue {
    fn leaving(leaving: Vec<(&'static str, u64)>) -> Self {
        Self {
            leaving,
            ..Self::default()
        }
    }

    fn hurried(&self) -> Vec<(String, u64)> {
        self.hurried.lock().expect("hurried").clone()
    }
}

impl WaitingToLeave for Queue {
    fn waiting_to_leave(
        &self,
        account_id: &str,
        folder: FolderId,
    ) -> Result<bool, OperationLogError> {
        Ok(self
            .leaving
            .iter()
            .any(|(account, leaving)| *account == account_id && *leaving == folder.get()))
    }

    fn hurry(&self, account_id: &str, folder: FolderId) -> Result<(), OperationLogError> {
        self.hurried
            .lock()
            .expect("hurried")
            .push((account_id.to_owned(), folder.get()));
        Ok(())
    }
}

fn folder(id: u64) -> FolderId {
    FolderId::new(id).expect("an identifier")
}

fn arranging(
    server: &Server,
    folders: &Folders,
    queue: Queue,
) -> ArrangeFolders<Accounts, Credentials, Server, Folders, Queue> {
    ArrangeFolders::new(
        Accounts,
        Credentials::default(),
        server.clone(),
        folders.clone(),
        queue,
    )
}

/// What a change came to, in a word the tests compare.
fn what(outcome: Result<(), UseCaseError>) -> &'static str {
    match outcome {
        Ok(()) => "done",
        Err(UseCaseError::FolderNameTaken) => "taken",
        Err(UseCaseError::Offline) => "not reached",
        Err(UseCaseError::FolderChangeNotConfirmed) => "not confirmed",
        Err(UseCaseError::FolderNotThere) => "not there",
        Err(UseCaseError::Unauthorized) => "password refused",
        Err(UseCaseError::FolderChangeRefused) => "refused",
        Err(UseCaseError::FolderHoldsFolders) => "holds folders",
        Err(_) => "something else",
    }
}

#[test]
fn a_folder_is_made_on_the_server_under_its_wire_spelling_and_then_recorded() {
    let server = Server::answering(Ok(()));
    let folders = Folders::of_both_accounts();

    arranging(&server, &folders, Queue::default())
        .make(ZETA.0, "  Проекты ")
        .expect("the folder is made");

    assert_eq!(
        server.told(),
        vec![Told::Make("&BB8EQAQ+BDUEOgRCBEs-".to_owned())]
    );
    assert_eq!(
        folders.of_account(ZETA.1),
        vec!["INBOX", "Sent", "Work", "&BB8EQAQ+BDUEOgRCBEs-"],
        "recorded under the name the server answers to"
    );
    assert_eq!(
        folders.of_account(KAPPA.1),
        vec!["INBOX", "Travel"],
        "the other account is untouched"
    );
}

#[test]
fn a_name_with_nothing_in_it_is_refused_before_the_server_is_reached() {
    let server = Server::answering(Ok(()));
    let folders = Folders::of_both_accounts();

    let refused = arranging(&server, &folders, Queue::default()).make(ZETA.0, "   ");

    assert!(matches!(refused, Err(UseCaseError::FolderNameRequired)));
    assert_eq!(server.reached(), 0);
}

#[test]
fn a_name_the_account_has_a_folder_under_is_refused_before_the_server_is_reached() {
    let server = Server::answering(Ok(()));
    let folders = Folders::of_both_accounts();

    for taken in ["Work", "inbox", " INBOX "] {
        let refused = arranging(&server, &folders, Queue::default()).make(ZETA.0, taken);
        assert!(
            matches!(refused, Err(UseCaseError::FolderNameTaken)),
            "{taken:?} was not refused: {refused:?}"
        );
    }
    assert_eq!(server.reached(), 0);
}

#[test]
fn a_name_another_account_has_a_folder_under_is_free() {
    let server = Server::answering(Ok(()));
    let folders = Folders::of_both_accounts();

    arranging(&server, &folders, Queue::default())
        .make(ZETA.0, "Travel")
        .expect("another account's folder takes no name from this one");

    assert_eq!(server.told(), vec![Told::Make("Travel".to_owned())]);
}

#[test]
fn a_folder_the_server_would_not_make_is_recorded_nowhere() {
    for (answer, expected) in [
        (MailboxChangeError::Taken, "taken"),
        (MailboxChangeError::NotNow, "not reached"),
        (MailboxChangeError::NotConfirmed, "not confirmed"),
        (MailboxChangeError::Unauthorized, "password refused"),
        (MailboxChangeError::Refused, "refused"),
    ] {
        let server = Server::answering(Err(answer));
        let folders = Folders::of_both_accounts();

        let refused = arranging(&server, &folders, Queue::default()).make(ZETA.0, "Projects");

        assert_eq!(what(refused), expected, "{answer:?} was said wrong");
        assert_eq!(
            folders.of_account(ZETA.1),
            vec!["INBOX", "Sent", "Work"],
            "{answer:?} left a folder recorded"
        );
    }
}

#[test]
fn a_folder_the_server_made_is_made_though_this_device_could_not_write_it_down() {
    // Said otherwise, the person is told nothing happened about a folder their server has, and
    // making it again is refused as a name taken. The next pass lists it and records it.
    let server = Server::answering(Ok(()));
    let folders = Folders::that_cannot_be_written();

    let made = arranging(&server, &folders, Queue::default()).make(ZETA.0, "Projects");

    assert_eq!(what(made), "done");
    assert_eq!(server.told(), vec![Told::Make("Projects".to_owned())]);
}

#[test]
fn an_account_this_device_does_not_have_is_refused() {
    let server = Server::answering(Ok(()));
    let folders = Folders::of_both_accounts();

    let refused = arranging(&server, &folders, Queue::default()).make("acc-gone", "Projects");

    assert!(matches!(refused, Err(UseCaseError::UnknownAccount)));
    assert_eq!(server.reached(), 0);
}

#[test]
fn a_password_that_cannot_be_read_reaches_no_server() {
    let server = Server::answering(Ok(()));
    let folders = Folders::of_both_accounts();

    let refused = ArrangeFolders::new(
        Accounts,
        Credentials { missing: true },
        server.clone(),
        folders.clone(),
        Queue::default(),
    )
    .make(ZETA.0, "Projects");

    assert!(matches!(refused, Err(UseCaseError::CredentialsMissing)));
    assert_eq!(server.reached(), 0);
    assert_eq!(folders.of_account(ZETA.1), vec!["INBOX", "Sent", "Work"]);
}

#[test]
fn a_folder_is_renamed_on_the_server_and_keeps_its_identifier_here() {
    let server = Server::answering(Ok(()));
    let folders = Folders::of_both_accounts();

    arranging(&server, &folders, Queue::default())
        .rename(ZETA.0, folder(13), "Работа")
        .expect("the folder is renamed");

    assert_eq!(
        server.told(),
        vec![Told::Rename(
            "Work".to_owned(),
            "&BCAEMAQxBD4EQgQw-".to_owned()
        )]
    );
    assert_eq!(folders.name_of(13), Some("&BCAEMAQxBD4EQgQw-".to_owned()));
}

#[test]
fn a_name_changed_only_in_its_case_goes_to_the_server() {
    let server = Server::answering(Ok(()));
    let folders = Folders::of_both_accounts();

    arranging(&server, &folders, Queue::default())
        .rename(ZETA.0, folder(13), "WORK")
        .expect("the folder is renamed");

    assert_eq!(
        server.told(),
        vec![Told::Rename("Work".to_owned(), "WORK".to_owned())]
    );
}

#[test]
fn the_name_a_folder_has_already_is_nothing_to_do() {
    let server = Server::answering(Ok(()));
    let folders = Folders::of_both_accounts();

    arranging(&server, &folders, Queue::default())
        .rename(ZETA.0, folder(13), " Work ")
        .expect("nothing to do");

    assert_eq!(server.reached(), 0);
}

#[test]
fn a_rename_into_a_name_the_account_has_is_refused_before_the_server_is_reached() {
    let server = Server::answering(Ok(()));
    let folders = Folders::of_both_accounts();

    for taken in ["Sent", "Inbox"] {
        let refused =
            arranging(&server, &folders, Queue::default()).rename(ZETA.0, folder(13), taken);
        assert!(
            matches!(refused, Err(UseCaseError::FolderNameTaken)),
            "{taken:?} was not refused: {refused:?}"
        );
    }
    assert_eq!(server.reached(), 0);
    assert_eq!(folders.name_of(13), Some("Work".to_owned()));
}

#[test]
fn the_inbox_and_a_folder_the_server_marks_are_never_renamed_or_deleted() {
    let server = Server::answering(Ok(()));
    let folders = Folders::of_both_accounts();

    for marked in [11, 12] {
        let renamed =
            arranging(&server, &folders, Queue::default()).rename(ZETA.0, folder(marked), "Mine");
        let deleted = arranging(&server, &folders, Queue::default()).delete(ZETA.0, folder(marked));

        assert!(matches!(renamed, Err(UseCaseError::FolderNotTheirs)));
        assert!(matches!(deleted, Err(UseCaseError::FolderNotTheirs)));
    }
    assert_eq!(server.reached(), 0);
    assert_eq!(folders.of_account(ZETA.1), vec!["INBOX", "Sent", "Work"]);
}

#[test]
fn another_accounts_folder_is_neither_renamed_nor_deleted_through_this_one() {
    let server = Server::answering(Ok(()));
    let folders = Folders::of_both_accounts();

    let renamed = arranging(&server, &folders, Queue::default()).rename(ZETA.0, folder(23), "Mine");
    let deleted = arranging(&server, &folders, Queue::default()).delete(ZETA.0, folder(23));

    assert!(matches!(renamed, Err(UseCaseError::UnknownFolder)));
    assert!(matches!(deleted, Err(UseCaseError::UnknownFolder)));
    assert_eq!(server.reached(), 0);
    assert_eq!(folders.of_account(KAPPA.1), vec!["INBOX", "Travel"]);
}

#[test]
fn a_folder_this_device_no_longer_has_is_said_to_be_gone_from_the_server() {
    // A pass found it gone a moment ago, while its panel was open.
    let server = Server::answering(Ok(()));
    let folders = Folders::of_both_accounts();

    let refused = arranging(&server, &folders, Queue::default()).rename(ZETA.0, folder(99), "Mine");

    assert_eq!(what(refused), "not there");
    assert_eq!(server.reached(), 0);
}

#[test]
fn a_rename_the_server_did_not_carry_out_leaves_the_name_as_it_was() {
    for (answer, expected) in [
        (MailboxChangeError::NotThere, "not there"),
        (MailboxChangeError::Replaced, "not there"),
        (MailboxChangeError::Refused, "refused"),
        (MailboxChangeError::Taken, "taken"),
        (MailboxChangeError::NotNow, "not reached"),
        (MailboxChangeError::NotConfirmed, "not confirmed"),
        (MailboxChangeError::Unauthorized, "password refused"),
    ] {
        let server = Server::answering(Err(answer));
        let folders = Folders::of_both_accounts();

        let refused =
            arranging(&server, &folders, Queue::default()).rename(ZETA.0, folder(13), "Jobs");

        assert_eq!(what(refused), expected, "{answer:?} was said wrong");
        assert_eq!(
            folders.name_of(13),
            Some("Work".to_owned()),
            "{answer:?} renamed it here"
        );
    }
}

#[test]
fn a_folder_the_server_renamed_is_renamed_though_this_device_could_not_write_it_down() {
    let server = Server::answering(Ok(()));
    let folders = Folders::that_cannot_be_written();

    let renamed = arranging(&server, &folders, Queue::default()).rename(ZETA.0, folder(13), "Jobs");

    assert_eq!(what(renamed), "done");
    assert_eq!(
        server.told(),
        vec![Told::Rename("Work".to_owned(), "Jobs".to_owned())]
    );
}

#[test]
fn a_rename_and_a_deletion_name_the_reading_this_device_has_of_the_folder() {
    // The server is asked which mailbox the name is before either: one made again under it since
    // this device read it is another.
    let server = Server::answering(Ok(()));
    let folders = Folders::of_both_accounts();

    arranging(&server, &folders, Queue::default())
        .rename(ZETA.0, folder(13), "Jobs")
        .expect("renamed");
    arranging(&server, &folders, Queue::default())
        .delete(ZETA.0, folder(13))
        .expect("deleted");

    assert_eq!(server.as_read(), vec![Some(work_as_read()); 2]);
}

#[test]
fn a_folder_this_device_has_never_read_is_changed_without_a_reading_to_name() {
    let server = Server::answering(Ok(()));
    let folders = Folders::of_both_accounts();

    arranging(&server, &folders, Queue::default())
        .rename(KAPPA.0, folder(23), "Trips")
        .expect("renamed");

    assert_eq!(server.as_read(), vec![None]);
}

#[test]
fn a_folder_is_deleted_on_the_server_by_its_own_name_and_then_forgotten_here() {
    let server = Server::answering(Ok(()));
    let folders = Folders::of_both_accounts();

    arranging(&server, &folders, Queue::default())
        .delete(ZETA.0, folder(13))
        .expect("the folder is deleted");

    assert_eq!(server.told(), vec![Told::Delete("Work".to_owned())]);
    assert_eq!(folders.of_account(ZETA.1), vec!["INBOX", "Sent"]);
}

#[test]
fn a_folder_the_server_has_no_longer_under_its_name_is_refused_and_left_to_the_pass() {
    // Deleted on another device, or renamed there: the server answers the same, and a renamed one
    // is still there with its mail. The next pass, which the window asks for, shows which.
    let server = Server::answering(Err(MailboxChangeError::NotThere));
    let folders = Folders::of_both_accounts();

    let refused = arranging(&server, &folders, Queue::default()).delete(ZETA.0, folder(13));

    assert!(
        matches!(refused, Err(UseCaseError::FolderNotThere)),
        "{refused:?}"
    );
    assert_eq!(folders.of_account(ZETA.1), vec!["INBOX", "Sent", "Work"]);
}

#[test]
fn a_folder_a_message_is_still_leaving_is_not_deleted_and_the_message_goes_at_the_next_push() {
    let server = Server::answering(Ok(()));
    let folders = Folders::of_both_accounts();
    let queue = Queue::leaving(vec![(ZETA.0, 13)]);

    let refused = arranging(&server, &folders, queue.clone()).delete(ZETA.0, folder(13));

    assert!(matches!(refused, Err(UseCaseError::MessagesStillLeaving)));
    assert_eq!(
        server.reached(),
        0,
        "the server was told before the message left"
    );
    assert_eq!(folders.of_account(ZETA.1), vec!["INBOX", "Sent", "Work"]);
    assert_eq!(queue.hurried(), vec![(ZETA.0.to_owned(), 13)]);
}

#[test]
fn a_message_leaving_another_folder_holds_no_deletion_back() {
    let server = Server::answering(Ok(()));
    let folders = Folders::of_both_accounts();
    let queue = Queue::leaving(vec![(ZETA.0, 11), (KAPPA.0, 13)]);

    arranging(&server, &folders, queue.clone())
        .delete(ZETA.0, folder(13))
        .expect("nothing is leaving this folder of this account");

    assert_eq!(server.told(), vec![Told::Delete("Work".to_owned())]);
    assert_eq!(queue.hurried(), Vec::new(), "nothing had to hurry");
}

#[test]
fn a_deletion_the_server_did_not_carry_out_keeps_the_folder_here() {
    for (answer, expected) in [
        (MailboxChangeError::Refused, "refused"),
        (MailboxChangeError::HoldsOthers, "holds folders"),
        (MailboxChangeError::Replaced, "not there"),
        (MailboxChangeError::NotNow, "not reached"),
        (MailboxChangeError::NotConfirmed, "not confirmed"),
        (MailboxChangeError::Unauthorized, "password refused"),
    ] {
        let server = Server::answering(Err(answer));
        let folders = Folders::of_both_accounts();

        let refused = arranging(&server, &folders, Queue::default()).delete(ZETA.0, folder(13));

        assert_eq!(what(refused), expected, "{answer:?} was said wrong");
        assert_eq!(
            folders.of_account(ZETA.1),
            vec!["INBOX", "Sent", "Work"],
            "{answer:?} forgot the folder here"
        );
    }
}

#[test]
fn a_folder_the_server_deleted_is_deleted_though_this_device_could_not_write_it_down() {
    // Said otherwise, the person is told the folder is still there when its mail is gone for good.
    let server = Server::answering(Ok(()));
    let folders = Folders::that_cannot_be_written();

    let deleted = arranging(&server, &folders, Queue::default()).delete(ZETA.0, folder(13));

    assert_eq!(what(deleted), "done");
    assert_eq!(server.told(), vec![Told::Delete("Work".to_owned())]);
}

#[test]
fn a_folder_this_device_no_longer_has_is_said_to_be_gone_rather_than_deleted() {
    // A pass found it gone a moment ago: deleted on the server, or renamed there and still holding
    // every message in it under its new name. Neither is a deletion the person made.
    let server = Server::answering(Ok(()));
    let folders = Folders::of_both_accounts();

    let refused = arranging(&server, &folders, Queue::default()).delete(ZETA.0, folder(99));

    assert_eq!(what(refused), "not there");
    assert_eq!(server.reached(), 0);
}

/// The first account's folders with others inside `Work`, on a server that divides names by `/`,
/// beside folders whose names only begin as its name does, and a folder of the second account
/// spelled as one inside it.
fn work_with_folders_inside() -> Folders {
    let folders = Folders::of_both_accounts();
    for (id, account, name) in [
        (14, 1, "Work/2026"),
        (15, 1, "Work/2026/May"),
        (16, 1, "Workshop"),
        (17, 1, "Work.old"),
        (24, 2, "Work/2026"),
    ] {
        folders.held.lock().expect("held").insert(
            id,
            KnownFolder {
                account,
                name: name.to_owned(),
                role: FolderRole::Custom,
                uid_validity: None,
            },
        );
    }
    folders
}

#[test]
fn the_folders_inside_a_renamed_folder_go_on_under_its_new_name() {
    // The server renames them with it, so the sidebar shows them where they are now, each keeping
    // what it holds, rather than under a name the server no longer has until a pass reads them anew.
    let server = Server::dividing_by("/");
    let folders = work_with_folders_inside();

    arranging(&server, &folders, Queue::default())
        .rename(ZETA.0, folder(13), "Jobs")
        .expect("the folder is renamed");

    for (id, name) in [
        (13, "Jobs"),
        (14, "Jobs/2026"),
        (15, "Jobs/2026/May"),
        (16, "Workshop"),
        (17, "Work.old"),
        (24, "Work/2026"),
    ] {
        assert_eq!(folders.name_of(id).as_deref(), Some(name), "folder {id}");
    }
}

#[test]
fn a_server_that_divides_no_names_renames_the_folder_alone() {
    let server = Server::answering(Ok(()));
    let folders = work_with_folders_inside();

    arranging(&server, &folders, Queue::default())
        .rename(ZETA.0, folder(13), "Jobs")
        .expect("the folder is renamed");

    assert_eq!(folders.name_of(13).as_deref(), Some("Jobs"));
    assert_eq!(folders.name_of(14).as_deref(), Some("Work/2026"));
}
