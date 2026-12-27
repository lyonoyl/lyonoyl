//! Reading an account with the production adapters behind it.
//!
//! In the composition root because that is the only place allowed to name both a use case and the
//! adapters it runs on. The scheduler above it knows only the port.

use std::sync::Arc;

use crate::application::apply_operations::{Applied, ApplyOperations};
use crate::application::deliver_outbox::{DeliverOutbox, Delivered};
use crate::application::error::UseCaseError;
use crate::application::sync::SyncAccount;
use crate::application::watch::WatchAccount;
use crate::infrastructure::imap::conversation::KeptConversations;
use crate::infrastructure::sqlite::account_repository::SqliteAccountRepository;
use crate::infrastructure::sqlite::activity::SqliteAccountActivity;
use crate::infrastructure::sqlite::connection::SqlitePool;
use crate::infrastructure::sqlite::indexes::Indexes;
use crate::infrastructure::sqlite::mail_index::SqliteMailIndex;
use crate::infrastructure::sqlite::op_log::SqliteOperationLog;
use crate::infrastructure::sqlite::outbox::SqliteOutbox;
use crate::infrastructure::sqlite::placement::SqlitePlacements;
use crate::ports::account_repository::AccountRepository;
use crate::ports::account_sync::{
    AccountChanged, AccountPush, AccountSync, AccountSyncError, AccountWatch, Pushed, ReadBack,
    WatchEnded, Watermark,
};
use crate::ports::activity::{AccountActivity, WhyItStopped};
use crate::ports::credential_store::CredentialStore;
use crate::ports::journal::{Journal, Note, Value, Word};
use crate::ports::mail_actions::SentMail;
use crate::ports::mail_submission::MailSubmission;
use crate::ports::outbox::Outbox;

pub struct WorkspaceSync {
    profile: SqlitePool,
    /// Which file each account's mail is kept in.
    ///
    /// A resolver rather than a file, because a pass belongs to one account: every entry point
    /// below asks for the account's number before it asks for anything of the mail, so the file
    /// can be named rather than assumed.
    indexes: Indexes,
    runtime: tokio::runtime::Handle,
    credentials: crate::Credentials,
    /// The conversation a push's rounds are told in, kept from one round to the next.
    kept: Arc<KeptConversations>,
}

impl WorkspaceSync {
    pub fn new(
        profile: SqlitePool,
        indexes: Indexes,
        runtime: tokio::runtime::Handle,
        credentials: crate::Credentials,
    ) -> Arc<Self> {
        Arc::new(Self {
            profile,
            indexes,
            kept: KeptConversations::new(runtime.clone()),
            runtime,
            credentials,
        })
    }
}

impl WorkspaceSync {
    /// What the index knows the account by. Both a pass and a watch start from it.
    fn number_of(&self, account_id: &str) -> Result<i64, AccountSyncError> {
        crate::read_model::mailboxes::index_id_of(&self.profile, account_id)
            .map_err(|_| AccountSyncError::Failed)?
            .ok_or(AccountSyncError::Failed)
    }

    /// The file this account's mail is in.
    fn index_of(&self, number: i64) -> Result<SqlitePool, AccountSyncError> {
        self.indexes
            .of(number)
            .map_err(|_| AccountSyncError::Failed)
    }
}

impl WorkspaceSync {
    /// Tells the server what the person asked for, one round at a time.
    ///
    /// The only path in this application that changes a mailbox, and it starts here: an account,
    /// its credential, and a connection opened to act rather than to read — or the one the round
    /// before left in `kept`, which keeps this round's in turn.
    fn empty_the_queue(
        &self,
        account_id: &str,
        number: i64,
        kept: Option<&Arc<KeptConversations>>,
    ) -> Result<Applied, AccountSyncError> {
        let account = SqliteAccountRepository::new(self.profile.clone())
            .find(account_id)
            .map_err(|_| AccountSyncError::Failed)?
            .ok_or(AccountSyncError::Failed)?;

        let credential = self
            .credentials
            .credential_for(&account)
            .map_err(|_| AccountSyncError::Failed)?;

        let actions = super::mail_actions(&account, &credential, self.runtime.clone(), kept)
            .map_err(|_| AccountSyncError::Failed)?;

        ApplyOperations::new(
            SqliteOperationLog::new(self.profile.clone()),
            SqlitePlacements::new(self.index_of(number)?),
            actions,
        )
        .execute(account_id, number)
        .map_err(|_| AccountSyncError::Failed)
    }

    /// Hands over whatever the person has written and the server has not taken yet, and files a
    /// copy of what it took.
    ///
    /// An account nobody has given a sending server is not a failure and not a warning: mail
    /// arrives either way. A message written from it waits in the outbox, with no reason given, and
    /// once it is late the activity line counts it as on its way, until the account is given a
    /// sending server. Its round runs all the same, because a message sent before the server was
    /// taken away is still to be filed and let go.
    fn send_what_is_waiting(&self, account_id: &str) -> Result<Delivered, AccountSyncError> {
        self.the_outbox_of(account_id)?
            .execute(account_id)
            .map_err(|_| AccountSyncError::Failed)
    }

    /// Files the copies of what went out, once its server has had its moment, and nothing else.
    fn file_what_went_out(&self, account_id: &str) -> Result<Delivered, AccountSyncError> {
        self.the_outbox_of(account_id)?
            .file_copies(account_id)
            .map_err(|_| AccountSyncError::Failed)
    }

    /// The account's outbox with the servers it hands over to and files in.
    fn the_outbox_of(
        &self,
        account_id: &str,
    ) -> Result<
        DeliverOutbox<
            SqliteOutbox,
            impl MailSubmission,
            impl SentMail,
            crate::infrastructure::sqlite::drafts::SqliteDrafts,
        >,
        AccountSyncError,
    > {
        let account = SqliteAccountRepository::new(self.profile.clone())
            .find(account_id)
            .map_err(|_| AccountSyncError::Failed)?
            .ok_or(AccountSyncError::Failed)?;

        // The same credential the reading half uses: one password per account for reading and
        // sending, or one token, which Gmail takes for both.
        let credential = self
            .credentials
            .credential_for(&account)
            .map_err(|_| AccountSyncError::Failed)?;

        // The copy kept in the folder for sent mail goes over IMAP, on the same acting connection
        // the other changes use, with the same credential.
        let keeping = super::mail_actions(&account, &credential, self.runtime.clone(), None)
            .map_err(|_| AccountSyncError::Failed)?;

        let outbox = SqliteOutbox::new(self.profile.clone());
        let drafts = crate::infrastructure::sqlite::drafts::SqliteDrafts::new(self.profile.clone());

        Ok(match account.submission() {
            Some(submission) => DeliverOutbox::new(
                outbox,
                super::mail_submission(submission, credential, self.runtime.clone()),
                keeping,
                drafts,
            ),
            None => DeliverOutbox::with_no_sending_server(outbox, keeping, drafts),
        })
    }
}

/// Writes down what one round of the outbox did, in counts and nothing else, at the level somebody
/// turns on.
///
/// A sent message whose server will not take its copy is counted here with the rest, and nowhere
/// else. Every count in this line is about the messages a round dealt with, and a line about them
/// at a level every build writes is a record of when somebody sent mail, in a file the databases'
/// key does not cover.
fn wrote_down_a_round(journal: &dyn Journal, done: Delivered) {
    if journal.keeps(Note::Detail) && done != Delivered::default() {
        journal.write_down(
            Note::Detail,
            "outbox.worked",
            &[
                ("sent", Value::Count(u64::from(done.sent))),
                ("filed", Value::Count(u64::from(done.filed))),
                ("found", Value::Count(u64::from(done.found))),
                ("unfiled", Value::Count(u64::from(done.unfiled))),
                ("waiting", Value::Count(u64::from(done.waiting))),
                ("givenBack", Value::Count(u64::from(done.given_back))),
            ],
        );
    }
}

/// Which of the two doors behind "there was a problem storing mail on this device" was the one
/// that shut.
///
/// The sentence a person is given collapses them on purpose — there is one thing to do about
/// either. Somebody reading the log afterwards has two very different things to look at, and
/// without this the log names the failure and not the place.
fn said_which_door(door: Word) {
    let journal = crate::infrastructure::journal::journal();
    if journal.keeps(Note::Trouble) {
        journal.write_down(
            Note::Trouble,
            "sync.storage",
            &[("door", Value::Word(door))],
        );
    }
}

/// The same failure as the journal spells it.
///
/// Its own mapping rather than a second reading of the one below, because the two answer different
/// questions: the interface offers a person the smallest number of things to do, and the journal is
/// read by somebody working out which of them happened. `Other` on screen is eight failures here.
fn as_the_journal_says_it(why: &UseCaseError) -> Word {
    match why {
        UseCaseError::Offline => Word::TheNetworkWasNotThere,
        UseCaseError::Unauthorized
        | UseCaseError::CredentialsMissing
        | UseCaseError::CredentialsUnavailable => Word::TheSignInWasRefused,
        UseCaseError::StorageUnavailable => Word::TheDatabaseWasUnavailable,
        UseCaseError::StorageCorrupted => Word::TheDatabaseWasDamaged,
        _ => Word::SomethingNobodyExpected,
    }
}

/// A failure as somebody would describe it to themselves.
///
/// The failures underneath are more various than four, and collapsing them is deliberate: "the
/// server answered a FETCH in a way this build cannot use" is true and leads nowhere.
fn in_a_persons_terms(why: &UseCaseError) -> WhyItStopped {
    match why {
        UseCaseError::Offline => WhyItStopped::Offline,
        UseCaseError::Unauthorized
        | UseCaseError::CredentialsMissing
        | UseCaseError::CredentialsUnavailable => WhyItStopped::SignIn,
        UseCaseError::StorageUnavailable | UseCaseError::StorageCorrupted => WhyItStopped::Storage,
        _ => WhyItStopped::Other,
    }
}

/// Writes down how one pass over an account ended, whoever started it: a round, or a person pressing
/// refresh. The foot of the window counts the accounts whose last pass failed, and a pass that worked
/// answers "is this account current" whoever asked for it: written down by rounds alone, a refresh
/// that worked left the account counted until the next round came.
pub(crate) fn a_pass_ended(profile: &SqlitePool, account_id: &str, how: Result<(), &UseCaseError>) {
    let activity = SqliteAccountActivity::new(profile.clone());
    match how {
        // A pass that finished is the answer to "is this current", whatever the queue did: the
        // mail on screen is the mail on the server, and an instruction still waiting is a separate
        // sentence with its own count.
        Ok(()) => {
            let _ = activity.finished(account_id, seconds_now());
        }
        // Written down in terms a person can act on: wait, sign in again, or look at a database
        // that will not open. Recording it is not allowed to turn one failure into two, so a store
        // that will not take it is ignored here — the pass has already failed, and that is the
        // news. The sentence on screen and the line in the log say the same thing at once: a pass
        // that stops is the one thing a person sees and reports, and a journal silent about it is
        // read after the fact for nothing. No account and no address: the reason is a word from a
        // closed list.
        Err(why) => {
            let journal = crate::infrastructure::journal::journal();
            if journal.keeps(Note::Trouble) {
                journal.write_down(
                    Note::Trouble,
                    "sync.stopped",
                    &[("why", Value::Word(as_the_journal_says_it(why)))],
                );
            }
            let _ = activity.stopped(account_id, in_a_persons_terms(why));
        }
    }
}

/// Unix seconds, as everything stored in these two databases counts time.
fn seconds_now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|since| since.as_secs() as i64)
        .unwrap_or_default()
}

impl WorkspaceSync {
    /// One reading pass over the account: its mailboxes, then what is in them.
    ///
    /// Tells `progress` what it has got to while it runs: how far, which the foot of the window
    /// shows for what a person asked for, and the inbox once it is written down, which a read a
    /// server's word about new mail started passes on to the window at once. A round on the timer,
    /// and a push reading back what it moved, tell nobody.
    fn read(
        &self,
        account_id: &str,
        number: i64,
        progress: &dyn crate::ports::progress::Progress,
    ) -> Result<crate::application::sync::AccountPass, crate::application::error::UseCaseError>
    {
        // A file that will not open is the account's own failure, not the pass's: it is reported
        // the way a database that cannot be read is, rather than as a mailbox that answered nothing.
        let index = self.indexes.of(number).map_err(|_| {
            said_which_door(Word::TheIndexWouldNotOpen);
            crate::application::error::UseCaseError::StorageUnavailable
        })?;

        // The key the mail is sealed under, asked for once per pass rather than once per message:
        // on macOS every read of a keychain entry a build did not write raises a dialog.
        let sealing =
            crate::infrastructure::secure_storage::message_key::MessageKey::of_this_device(
                &self.credentials,
            )
            .map_err(|_| {
                said_which_door(Word::TheMessageKeyWasRefused);
                crate::application::error::UseCaseError::StorageUnavailable
            })?;

        SyncAccount::new(
            SqliteAccountRepository::new(self.profile.clone()),
            &self.credentials,
            super::mail_servers(self.runtime.clone()),
            SqliteMailIndex::new(index.clone()),
            SqliteOperationLog::new(self.profile.clone()),
            crate::infrastructure::sqlite::message_bodies::SqliteMessageBodies::new(index, sealing),
            progress,
        )
        .execute(account_id, number)
    }

    /// Tells the server what the person has done, and hands over what they wrote.
    ///
    /// Nothing is read here. A flag the server confirmed has already been written where every
    /// view reads it, and a move is read back by whoever called this, once they are done pushing:
    /// the number a message has where it went is the server's to give, and reading the whole
    /// account for it after every twenty instructions is fifty reads for one emptied trash.
    fn push_now(
        &self,
        account_id: &str,
        number: i64,
        kept: Option<&Arc<KeptConversations>>,
    ) -> (Applied, Delivered) {
        let began = std::time::Instant::now();

        let carried = self
            .empty_the_queue(account_id, number, kept)
            .unwrap_or_default();

        // After the instructions, and for the same reason they come first on the way out: they
        // were asked for first. A failure here is the outbox's own business — every message in it
        // says what became of it — and not a reason to call the push failed.
        //
        // Written down, though, in counts and nothing else: a message that did not arrive has to
        // be told apart from one that was never tried without opening the database by hand.
        let handed_over = match self.send_what_is_waiting(account_id) {
            Ok(done) => {
                wrote_down_a_round(&*crate::infrastructure::journal::journal(), done);
                done
            }
            Err(_) => {
                let journal = crate::infrastructure::journal::journal();
                if journal.keeps(Note::Trouble) {
                    journal.write_down(Note::Trouble, "outbox.stopped", &[]);
                }
                Delivered::default()
            }
        };

        // Counts and a clock, and nothing that names an account, a mailbox or a message.
        let journal = crate::infrastructure::journal::journal();
        if journal.keeps(Note::Detail) {
            journal.write_down(
                Note::Detail,
                "push.finished",
                &[
                    ("took", Value::Millis(began.elapsed().as_millis() as u64)),
                    ("carried", Value::Count(u64::from(carried.carried_out))),
                    ("deferred", Value::Count(u64::from(carried.deferred))),
                    ("conflicted", Value::Count(u64::from(carried.conflicted))),
                    ("letGo", Value::Count(u64::from(carried.let_go))),
                    ("relocated", Value::Count(u64::from(carried.relocated))),
                    (
                        "stoppedShort",
                        Value::Count(u64::from(carried.stopped_short)),
                    ),
                    ("sent", Value::Count(u64::from(handed_over.sent))),
                ],
            );
        }

        (carried, handed_over)
    }

    /// Reads the account back after pushes moved mail, so the index learns where it went.
    fn read_back_now(&self, account_id: &str, number: i64) -> Result<ReadBack, AccountSyncError> {
        let reading = std::time::Instant::now();
        let pass = self
            .read(account_id, number, &())
            .map_err(|_| AccountSyncError::Failed)?;

        // What was filed is let go once the account is read back: the list of sent mail shows the
        // server's copy from here on, and nothing of the message is kept on this device.
        let _ = SqliteOutbox::new(self.profile.clone()).forget_filed(account_id);

        let journal = crate::infrastructure::journal::journal();
        if journal.keeps(Note::Detail) {
            journal.write_down(
                Note::Detail,
                "push.readBack",
                &[
                    ("took", Value::Millis(reading.elapsed().as_millis() as u64)),
                    ("readBack", Value::Count(u64::from(pass.read_back))),
                    ("found", Value::Count(u64::from(pass.operations_found))),
                ],
            );
        }

        Ok(ReadBack {
            changed: pass.changed(),
            let_go: pass.operations_found,
        })
    }
}

/// What a push brought to an end that a list shows, with nothing read for it: a message handed
/// over, given back to the drafts or let go without its copy, and an instruction refused for good,
/// a change of flags let go or a filing stopped.
fn settled_by(carried: &Applied, delivered: &Delivered) -> u32 {
    carried.let_go + carried.conflicted + delivered.sent + delivered.given_back + delivered.unfiled
}

impl AccountPush for WorkspaceSync {
    fn push(&self, account_id: &str) -> Result<Pushed, AccountSyncError> {
        let number = self.number_of(account_id)?;
        let (carried, handed_over) = self.push_now(account_id, number, Some(&self.kept));

        Ok(Pushed {
            moved: carried.relocated > 0,
            more: carried.more(),
            sent: handed_over.sent > 0,
            settled: settled_by(&carried, &handed_over),
        })
    }

    fn hand_over(&self, account_id: &str) -> Result<Pushed, AccountSyncError> {
        let handed_over = self.send_what_is_waiting(account_id)?;

        Ok(Pushed {
            moved: false,
            more: false,
            sent: handed_over.sent > 0,
            settled: settled_by(&Applied::default(), &handed_over),
        })
    }

    fn file_copies(&self, account_id: &str) -> Result<Pushed, AccountSyncError> {
        let filed = self.file_what_went_out(account_id)?;
        wrote_down_a_round(&*crate::infrastructure::journal::journal(), filed);
        Ok(Pushed {
            moved: filed.filed + filed.found > 0,
            settled: settled_by(&Applied::default(), &filed),
            ..Pushed::default()
        })
    }

    fn read_back(&self, account_id: &str) -> Result<ReadBack, AccountSyncError> {
        let number = self.number_of(account_id)?;
        self.read_back_now(account_id, number)
    }

    fn hang_up(&self, account_id: &str) {
        self.kept.hang_up(account_id);
    }
}

impl AccountSync for WorkspaceSync {
    fn sync(&self, account_id: &str) -> Result<AccountChanged, AccountSyncError> {
        self.pass(account_id, &())
    }

    fn sync_telling(
        &self,
        account_id: &str,
        progress: &dyn crate::ports::progress::Progress,
    ) -> Result<AccountChanged, AccountSyncError> {
        self.pass(account_id, progress)
    }

    fn accounts(&self) -> Result<Vec<String>, AccountSyncError> {
        Ok(SqliteAccountRepository::new(self.profile.clone())
            .list()
            .map_err(|_| AccountSyncError::Failed)?
            .iter()
            .map(|account| account.id().to_owned())
            .collect())
    }
}

impl WorkspaceSync {
    /// One pass over one account, telling `progress` what it has got to as it goes: how far, for
    /// the round at launch, and the inbox once it is written down, for a read a server's word
    /// about new mail started. Nothing, for a round nobody is waiting on.
    fn pass(
        &self,
        account_id: &str,
        progress: &dyn crate::ports::progress::Progress,
    ) -> Result<AccountChanged, AccountSyncError> {
        let number = self.number_of(account_id)?;

        // What this pass costs, taken at both ends. Counts and a clock only -- no account, no
        // mailbox name, no address: the question this answers is "where did the time go", and
        // none of those help answer it.
        //
        // How many sessions it opened comes from the pass itself rather than from here, because
        // the answer has to be about this pass: counted across the process, nine accounts read
        // side by side each report the whole round.
        let began = std::time::Instant::now();

        let pass = match self.read(account_id, number, progress) {
            Ok(pass) => pass,
            // Written down before the failure is passed on.
            Err(why) => {
                a_pass_ended(&self.profile, account_id, Err(&why));
                self.refused_by_the_server(account_id, &why);
                return Err(for_the_schedule(&why));
            }
        };

        // After the pass, not before it: what an instruction needs is the freshest answer to
        // "where does this message sit", and that is what a pass has just written. A pass that
        // found a folder renumbered has also, by now, sent everything waiting in it back to be
        // found again — so nothing here can act on a position that stopped meaning what it did.
        //
        // The same push a person's change gets, so a round and a push cannot drift into telling a
        // server different things: what failed before is tried again here, after its wait.
        let reading_took = began.elapsed();
        crate::infrastructure::journal::wrote_down_a_pass(&pass, reading_took);

        // What was filed before this pass, the pass has read: its message is let go now, and not
        // by the push below, which reads nothing.
        let _ = SqliteOutbox::new(self.profile.clone()).forget_filed(account_id);
        // On a conversation of its own, signed out of when it is done: no round follows it to take
        // up a kept one, and what the pushes keep is theirs.
        let (carried, handed_over) = self.push_now(account_id, number, None);
        let mut settled = settled_by(&carried, &handed_over);

        // What that moved, read back at once rather than a round later — and so are copies just
        // filed in the folder for sent mail; and what was waiting for that read, carried out behind
        // it. Once each: a queue longer than a round is a push's work, and the push asked for when
        // it was written is doing it.
        let mut again = ReadBack::default();
        if carried.relocated > 0 || handed_over.filed + handed_over.found > 0 {
            if let Ok(read) = self.read_back_now(account_id, number) {
                again = read;
                if read.let_go > 0 {
                    let (carried, handed_over) = self.push_now(account_id, number, None);
                    settled += settled_by(&carried, &handed_over);
                }
            }
        }

        a_pass_ended(&self.profile, account_id, Ok(()));

        let read = pass.changed();
        Ok(AccountChanged {
            arrived: read.arrived + again.changed.arrived,
            updated: read.updated + again.changed.updated,
            removed: read.removed + again.changed.removed,
            folders: read.folders + again.changed.folders,
            bodies_read: read.bodies_read + again.changed.bodies_read,
            unseen_in_inbox: read.unseen_in_inbox + again.changed.unseen_in_inbox,
            settled,
        })
    }
}

impl AccountWatch for WorkspaceSync {
    fn watch(
        &self,
        account_id: &str,
        since: Option<&Watermark>,
    ) -> Result<WatchEnded, AccountSyncError> {
        let number = self.number_of(account_id)?;

        WatchAccount::new(
            SqliteAccountRepository::new(self.profile.clone()),
            &self.credentials,
            super::mail_servers(self.runtime.clone()),
            SqliteMailIndex::new(self.index_of(number)?),
        )
        .execute(account_id, number, since)
        .map_err(|why| {
            // Written down where the foot of the window and every build's journal read it, as a
            // pass writes it: a watch that heard the refusal first leaves the account to its wait,
            // and the window says to sign in again rather than nothing at all.
            if matches!(why, UseCaseError::Unauthorized) {
                a_pass_ended(&self.profile, account_id, Err(&why));
            }
            self.refused_by_the_server(account_id, &why);
            for_the_schedule(&why)
        })
    }
}

impl WorkspaceSync {
    /// A server that refused what it was sent is not sent it again: an access token held for the
    /// account is let go of, and the next attempt buys another — which a grant taken back refuses,
    /// and the person is asked to sign in again. A password has nothing held to let go of.
    fn refused_by_the_server(&self, account_id: &str, why: &UseCaseError) {
        if matches!(why, UseCaseError::Unauthorized) {
            self.credentials.forget_what_was_bought(account_id);
        }
    }
}

/// A failed pass or watch as the schedule needs it: whether the server refused the password, which
/// nothing on a timer may ask it again after, or anything else.
pub(crate) fn for_the_schedule(why: &UseCaseError) -> AccountSyncError {
    match why {
        UseCaseError::Unauthorized => AccountSyncError::SignInRefused,
        // Every other failure, named, so a new one is a decision rather than a default: none of
        // them is a password the server refused.
        UseCaseError::StorageUnavailable
        | UseCaseError::StorageCorrupted
        | UseCaseError::Offline
        | UseCaseError::ProviderProtocol
        | UseCaseError::NotOursToReplace
        | UseCaseError::Cancelled
        | UseCaseError::UnexpectedFolder
        | UseCaseError::StaleSyncBatch
        | UseCaseError::CredentialsUnavailable
        | UseCaseError::CredentialsMissing
        | UseCaseError::AccountAlreadyAdded
        | UseCaseError::SignInStopped
        | UseCaseError::SignInNotGiven
        | UseCaseError::SignInFailed
        | UseCaseError::NoBrowser
        | UseCaseError::SignedInAsAnother
        | UseCaseError::SignInNotOffered
        | UseCaseError::NoNumbersLeftForAnAccount
        | UseCaseError::UnknownAccount
        | UseCaseError::MailboxesNotKnownYet
        | UseCaseError::NoPlaceToSave
        | UseCaseError::FileNotWritten
        | UseCaseError::FileNotOpened
        | UseCaseError::OperationRaced
        | UseCaseError::NotOnThisDevice
        | UseCaseError::FolderCannotReceive
        | UseCaseError::NoArchive
        | UseCaseError::NoJunk
        | UseCaseError::NotInTheTrash
        | UseCaseError::MessageHasNoRecipients
        | UseCaseError::MessageIsTooLarge
        | UseCaseError::NotThisAccountsAddress
        | UseCaseError::MessageAlreadyWaiting
        | UseCaseError::NoRoomForDrafts
        | UseCaseError::GroupNameRequired
        | UseCaseError::GroupNameTooLong
        | UseCaseError::SignatureTooLong
        | UseCaseError::UnknownGroup
        | UseCaseError::NoSuchPart
        | UseCaseError::TooBusyToRead
        | UseCaseError::FolderNameRequired
        | UseCaseError::FolderNameTooLong
        | UseCaseError::FolderNameUnwritable
        | UseCaseError::FolderNameTaken
        | UseCaseError::UnknownFolder
        | UseCaseError::FolderNotTheirs
        | UseCaseError::MessagesStillLeaving
        | UseCaseError::FolderChangeRefused
        | UseCaseError::FolderNotThere
        | UseCaseError::FolderChangeNotConfirmed
        | UseCaseError::FolderHoldsFolders => AccountSyncError::Failed,
    }
}

#[cfg(test)]
mod for_the_schedule_tests {
    use super::*;

    #[test]
    fn a_refused_password_is_told_to_the_schedule_apart_from_every_other_failure() {
        assert_eq!(
            for_the_schedule(&UseCaseError::Unauthorized),
            AccountSyncError::SignInRefused
        );
        // Nothing reached the server for these, or the server is not to blame: a password that
        // cannot be read here, a network that is not there, a database that will not open.
        for other in [
            UseCaseError::CredentialsMissing,
            UseCaseError::CredentialsUnavailable,
            UseCaseError::Offline,
            UseCaseError::StorageUnavailable,
        ] {
            assert_eq!(for_the_schedule(&other), AccountSyncError::Failed);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::infrastructure::secure_storage::cache::CachedCredentials;
    use crate::infrastructure::secure_storage::database_key::DatabaseKey;
    use crate::infrastructure::secure_storage::master_password::MasterPasswordStore;
    use crate::infrastructure::secure_storage::SecretStore;
    use crate::infrastructure::sqlite::connection::open_profile;
    use crate::infrastructure::sqlite::migrations::migrate_profile;
    use crate::ports::credential_store::{CredentialPurpose, CredentialRef};
    use crate::ports::outbox::Outbox;
    use lyonoyl_domain::account::{Encryption, MailAccount, MailAccountSummary, ServerSettings};
    use lyonoyl_domain::outgoing::{EmailAddress, Outgoing, Subject};
    use secrecy::SecretString;

    /// Two accounts, the second already counted as not updating, as the foot of the window reads
    /// them.
    fn two_accounts_one_failing(name: &str) -> crate::infrastructure::fake_provider::SeededProfile {
        let profile = crate::infrastructure::fake_provider::SeededProfile::new(name);
        profile.add_account("acc-1", "zeta@example.com", 1);
        profile.add_account("acc-2", "kappa@example.net", 2);
        let activity = SqliteAccountActivity::new(profile.pool.clone());
        activity.finished("acc-1", 1_700_000_000).expect("written");
        activity
            .stopped("acc-2", WhyItStopped::Storage)
            .expect("written");
        profile
    }

    fn as_the_foot_reads_it(
        profile: &crate::infrastructure::fake_provider::SeededProfile,
    ) -> crate::read_model::activity::HowThingsAre {
        crate::read_model::activity::ActivityReadModel::new(profile.pool.clone())
            .how_things_are()
            .expect("readable")
    }

    #[test]
    fn a_pass_that_worked_takes_the_account_off_the_count_whoever_asked_for_it() {
        // Refresh after the keychain refused an account its key: the pass a person asked for read
        // the account, and the line went on counting it until the next round came.
        let profile = two_accounts_one_failing("pass-ended-worked");
        assert_eq!(as_the_foot_reads_it(&profile).not_updating.len(), 1);

        a_pass_ended(&profile.pool, "acc-2", Ok(()));

        let how = as_the_foot_reads_it(&profile);
        assert_eq!(how.not_updating.len(), 0);
        assert!(how.last_success_at.expect("a pass has finished") > 1_700_000_000);
    }

    #[test]
    fn a_pass_that_failed_counts_the_account_with_its_reason() {
        let profile = two_accounts_one_failing("pass-ended-failed");

        a_pass_ended(&profile.pool, "acc-1", Err(&UseCaseError::Offline));

        let how = as_the_foot_reads_it(&profile);
        assert_eq!(how.not_updating.len(), 2);
        // Both failing, so the line gives one reason for the whole of it, the first of theirs by
        // name: offline before storage.
        assert_eq!(how.stopped_by, Some(WhyItStopped::Offline));
        // When it last worked is kept: "not working" and "how old is what I see" are two sentences.
        assert_eq!(how.last_success_at, Some(1_700_000_000));
    }

    /// A folder of its own, taken away afterwards.
    struct Folder(std::path::PathBuf);

    impl Folder {
        fn new(name: &str) -> Self {
            let path = std::env::temp_dir().join(format!(
                "lyonoyl-workspace-{name}-{}-{}",
                std::process::id(),
                uuid::Uuid::new_v4().simple()
            ));
            std::fs::create_dir_all(&path).expect("a folder");
            Self(path)
        }
    }

    impl Drop for Folder {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    /// A server that takes the connection and never says a word. The pass waits for its greeting
    /// and writes nothing down, failure included, so the account's last finished pass is all the
    /// foot of the window has to go on: three rounds old, it is enough to count the account.
    #[test]
    fn an_account_whose_server_never_answers_is_not_updating_once_its_last_pass_is_three_rounds_old(
    ) {
        use std::sync::mpsc;
        use std::time::{Duration, Instant};

        let folder = Folder::new("never-answers");
        let path = folder.0.join("profile.sqlite3");
        let profile = open_profile(&path, &DatabaseKey::for_a_test()).expect("the profile opens");
        let mut connection = profile.get().expect("a connection");
        migrate_profile(&mut connection, &path.display().to_string()).expect("migrations run");
        drop(connection);

        let server = std::net::TcpListener::bind("127.0.0.1:0").expect("a port of its own");
        server.set_nonblocking(true).expect("asked without waiting");
        let port = server.local_addr().expect("bound").port();

        let account = MailAccount::new(
            MailAccountSummary::new("acc-1", "zeta@example.com", "", "imap")
                .expect("valid summary"),
            ServerSettings::new("127.0.0.1", port, Encryption::None).expect("valid server"),
            "zeta@example.com",
        )
        .expect("valid account");
        SqliteAccountRepository::new(profile.clone())
            .save(&account)
            .expect("the account is kept");

        let secrets = MasterPasswordStore::quick(folder.0.join("secrets"));
        secrets
            .choose(&SecretString::from("a master password".to_owned()))
            .expect("the file is made");
        let credentials = CachedCredentials::new(SecretStore::Master(Arc::new(secrets)));
        credentials
            .save(
                &CredentialRef::new("acc-1", CredentialPurpose::ImapPassword),
                &SecretString::from("lyonoyl".to_owned()),
            )
            .expect("the password is kept");

        // Added an hour ago and last read ten minutes ago, with the rounds running all that hour
        // and the machine awake: three rounds back is behind both.
        let now = seconds_now();
        profile
            .get()
            .expect("a connection")
            .execute(
                "UPDATE mail_accounts SET created_at = datetime(?1, 'unixepoch') WHERE id = 'acc-1'",
                [now - 3_600],
            )
            .expect("dated");
        SqliteAccountActivity::new(profile.clone())
            .finished("acc-1", now - 600)
            .expect("written");
        let late_before = crate::infrastructure::rounds::awake::late_before(Some(now - 3_600), now);
        let as_the_foot_reads_it = || {
            crate::read_model::activity::ActivityReadModel::new(profile.clone())
                .late_before(late_before)
                .how_things_are()
                .expect("readable")
        };

        let runtime = tokio::runtime::Builder::new_multi_thread()
            .enable_all()
            .build()
            .expect("a runtime");
        let sync = WorkspaceSync::new(
            profile.clone(),
            Indexes::under(&folder.0, profile.clone(), DatabaseKey::for_a_test()),
            runtime.handle().clone(),
            credentials,
        );
        let (ended, pass) = mpsc::channel();
        let reading = Arc::clone(&sync);
        std::thread::spawn(move || {
            let _ = ended.send(AccountSync::sync(&*reading, "acc-1").map(|_| ()));
        });

        // The pass connects, and is told nothing at all.
        let asked_at = Instant::now();
        let connection = loop {
            match server.accept() {
                Ok((connection, _)) => break connection,
                Err(why) if why.kind() == std::io::ErrorKind::WouldBlock => {
                    if let Ok(ended) = pass.try_recv() {
                        panic!("the pass ended before it reached the server: {ended:?}");
                    }
                    assert!(
                        asked_at.elapsed() < Duration::from_secs(10),
                        "the pass never reached the server"
                    );
                    std::thread::sleep(Duration::from_millis(10));
                }
                Err(why) => panic!("the server could not take the connection: {why}"),
            }
        };

        // While it waits, the account is counted, and with no reason: it is late, not failed.
        let how = as_the_foot_reads_it();
        assert_eq!(how.not_updating.len(), 1);
        assert_eq!(how.stopped_by, None);
        assert!(
            pass.try_recv().is_err(),
            "the pass ended while its server said nothing"
        );

        // The server goes away, and the pass ends as one whose server went away does.
        drop(connection);
        drop(server);
        let ended = pass
            .recv_timeout(Duration::from_secs(30))
            .expect("the pass ended once the server went away");
        assert!(ended.is_err());
        assert_eq!(
            as_the_foot_reads_it().stopped_by,
            Some(WhyItStopped::Offline)
        );
    }

    /// An account that reads and has nowhere to send from, holding a message a round took to hand
    /// over and never said what became of, and one still waiting to go.
    ///
    /// Its round hands nothing over, and that is all it leaves out. A round that stopped at the
    /// missing server would keep the message left unfinished in the outbox for good — everybody it
    /// went to, blind copies included — and never give it back to the drafts.
    #[test]
    fn an_account_with_no_sending_server_still_has_its_outbox_looked_after() {
        let folder = Folder::new("no-sending-server");
        let path = folder.0.join("profile.sqlite3");
        let profile = open_profile(&path, &DatabaseKey::for_a_test()).expect("the profile opens");
        let mut connection = profile.get().expect("a connection");
        migrate_profile(&mut connection, &path.display().to_string()).expect("migrations run");
        drop(connection);

        // A port nothing answers on: this round has nothing to file, and must not go looking.
        let account = MailAccount::new(
            MailAccountSummary::new("acc-1", "zeta@example.com", "", "imap")
                .expect("valid summary"),
            ServerSettings::new("127.0.0.1", 9, Encryption::None).expect("valid server"),
            "zeta@example.com",
        )
        .expect("valid account");
        SqliteAccountRepository::new(profile.clone())
            .save(&account)
            .expect("the account is kept");

        let secrets = MasterPasswordStore::quick(folder.0.join("secrets"));
        secrets
            .choose(&SecretString::from("a master password".to_owned()))
            .expect("the file is made");
        let credentials = CachedCredentials::new(SecretStore::Master(Arc::new(secrets)));
        credentials
            .save(
                &CredentialRef::new("acc-1", CredentialPurpose::ImapPassword),
                &SecretString::from("lyonoyl".to_owned()),
            )
            .expect("the password is kept");

        let outbox = SqliteOutbox::new(profile.clone());
        let message = Outgoing {
            files: Vec::new(),
            from: EmailAddress::parse("zeta@example.com").expect("valid"),
            from_name: None,
            to: vec![EmailAddress::parse("kappa@example.net").expect("valid")],
            cc: Vec::new(),
            bcc: vec![EmailAddress::parse("sigma@example.org").expect("valid")],
            subject: Subject::parse("").expect("empty is a subject"),
            body: String::new(),
            thread: Default::default(),
            original: None,
        };
        let row_of = |message_id: &str| -> i64 {
            outbox
                .queue("acc-1", message_id, &message)
                .expect("written down");
            profile
                .get()
                .expect("a connection")
                .query_row(
                    "SELECT id FROM outbox WHERE message_id = ?1",
                    [message_id],
                    |row| row.get(0),
                )
                .expect("readable")
        };
        let unfinished = row_of("<unfinished@example.com>");
        let waiting = row_of("<waiting@example.com>");
        outbox.claim(unfinished).expect("taken");

        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .expect("a runtime");
        let sync = WorkspaceSync::new(
            profile.clone(),
            Indexes::under(&folder.0, profile.clone(), DatabaseKey::for_a_test()),
            runtime.handle().clone(),
            credentials,
        );

        sync.send_what_is_waiting("acc-1").expect("the round runs");

        let left: Vec<(i64, String)> = {
            let connection = profile.get().expect("a connection");
            let mut statement = connection
                .prepare("SELECT id, state FROM outbox ORDER BY id")
                .expect("readable");
            let rows = statement
                .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))
                .expect("rows")
                .map(|row| row.expect("row"))
                .collect();
            rows
        };
        assert_eq!(
            left,
            vec![(waiting, "waiting".to_owned())],
            "a message left unfinished was kept, or one waiting was not left to wait"
        );
        let drafts: i64 = profile
            .get()
            .expect("a connection")
            .query_row("SELECT count(*) FROM drafts", [], |row| row.get(0))
            .expect("countable");
        assert_eq!(
            drafts, 1,
            "the message left unfinished is not in the drafts"
        );
    }

    /// A workspace whose one account reads from the development server under an address of its
    /// own, holding one message its server took and whose copy is not filed yet.
    ///
    /// The folder goes last, after everything that has a file open in it.
    struct SentHere {
        profile: SqlitePool,
        sync: Arc<WorkspaceSync>,
        /// The message's row in the outbox.
        id: i64,
        _runtime: tokio::runtime::Runtime,
        _folder: Folder,
    }

    impl SentHere {
        fn on_the_development_server(name: &str) -> Self {
            let folder = Folder::new(name);
            let path = folder.0.join("profile.sqlite3");
            let profile =
                open_profile(&path, &DatabaseKey::for_a_test()).expect("the profile opens");
            let mut connection = profile.get().expect("a connection");
            migrate_profile(&mut connection, &path.display().to_string()).expect("migrations run");
            drop(connection);

            // An address of its own on the development server, which takes any.
            let address = format!("{}@example.com", uuid::Uuid::new_v4().simple());
            let account = MailAccount::new(
                MailAccountSummary::new("acc-1", &address, "", "imap").expect("valid summary"),
                ServerSettings::new("127.0.0.1", 1143, Encryption::None).expect("valid server"),
                &address,
            )
            .expect("valid account");
            SqliteAccountRepository::new(profile.clone())
                .save(&account)
                .expect("the account is kept");

            let secrets = MasterPasswordStore::quick(folder.0.join("secrets"));
            secrets
                .choose(&SecretString::from("a master password".to_owned()))
                .expect("the file is made");
            let credentials = CachedCredentials::new(SecretStore::Master(Arc::new(secrets)));
            credentials
                .save(
                    &CredentialRef::new("acc-1", CredentialPurpose::ImapPassword),
                    &SecretString::from("lyonoyl".to_owned()),
                )
                .expect("the password is kept");

            let outbox = SqliteOutbox::new(profile.clone());
            let message = Outgoing {
                files: Vec::new(),
                from: EmailAddress::parse(&address).expect("valid"),
                from_name: None,
                to: vec![EmailAddress::parse("kappa@example.net").expect("valid")],
                cc: Vec::new(),
                bcc: Vec::new(),
                subject: Subject::parse("").expect("empty is a subject"),
                body: String::new(),
                thread: Default::default(),
                original: None,
            };
            outbox
                .queue("acc-1", "<read-back@example.com>", &message)
                .expect("written down");
            let id: i64 = profile
                .get()
                .expect("a connection")
                .query_row(
                    "SELECT id FROM outbox WHERE message_id = '<read-back@example.com>'",
                    [],
                    |row| row.get(0),
                )
                .expect("readable");
            outbox.claim(id).expect("taken");
            outbox.accepted(id).expect("taken by a server");

            let runtime = tokio::runtime::Builder::new_multi_thread()
                .enable_all()
                .build()
                .expect("a runtime");
            let sync = WorkspaceSync::new(
                profile.clone(),
                Indexes::under(&folder.0, profile.clone(), DatabaseKey::for_a_test()),
                runtime.handle().clone(),
                credentials,
            );

            Self {
                profile,
                sync,
                id,
                _runtime: runtime,
                _folder: folder,
            }
        }

        /// How many messages the outbox still holds.
        fn left(&self) -> i64 {
            self.profile
                .get()
                .expect("a connection")
                .query_row("SELECT count(*) FROM outbox", [], |row| row.get(0))
                .expect("countable")
        }
    }

    /// A message whose copy is filed stays on this device until the account is read back, and goes
    /// with that read: the list of sent mail shows it from its row until then, and nothing of it is
    /// kept after.
    #[test]
    fn a_filed_message_is_let_go_once_the_account_is_read_back() {
        if !crate::testing::dev_mail_server::answering() {
            eprintln!("the development mail server is not running; skipping");
            return;
        }
        let sent = SentHere::on_the_development_server("read-back-lets-go");
        SqliteOutbox::new(sent.profile.clone())
            .filed(sent.id)
            .expect("filed");

        AccountPush::read_back(&*sent.sync, "acc-1").expect("the account is read back");

        assert_eq!(
            sent.left(),
            0,
            "a filed message was kept after the account was read back"
        );
    }

    /// A password the server refuses reaches the schedule as such from a pass and from a watch, and
    /// a watch that hears it first writes it where the foot of the window reads it: the timer then
    /// leaves the account, and the window says to sign in again rather than nothing at all.
    #[test]
    fn a_refused_password_reaches_the_schedule_and_the_window_from_a_watch_and_from_a_pass() {
        if !crate::testing::dev_mail_server::answering() {
            eprintln!("the development mail server is not running; skipping");
            return;
        }
        let here = SentHere::on_the_development_server("refused-password");
        // A pass with the password that works first, so a watch knows the account's mailboxes.
        AccountSync::sync(&*here.sync, "acc-1").expect("the first pass reads the account");
        here.sync
            .credentials
            .save(
                &CredentialRef::new("acc-1", CredentialPurpose::ImapPassword),
                &SecretString::from("not-the-password".to_owned()),
            )
            .expect("the new password is kept");

        assert_eq!(
            AccountWatch::watch(&*here.sync, "acc-1", None).err(),
            Some(AccountSyncError::SignInRefused)
        );
        let how = crate::read_model::activity::ActivityReadModel::new(here.profile.clone())
            .how_things_are()
            .expect("readable");
        assert_eq!(how.not_updating.len(), 1);
        assert_eq!(how.stopped_by, Some(WhyItStopped::SignIn));

        assert_eq!(
            AccountSync::sync(&*here.sync, "acc-1").err(),
            Some(AccountSyncError::SignInRefused)
        );
    }

    /// A message filed by a push whose read back never came is let go by the next round, once its
    /// pass has read the account. Nothing else in that round reads the account back for it, so a
    /// round that left it would keep everybody it went to on this device until a push came.
    #[test]
    fn a_round_lets_go_of_what_was_filed_before_it_once_its_pass_has_read_the_account() {
        if !crate::testing::dev_mail_server::answering() {
            eprintln!("the development mail server is not running; skipping");
            return;
        }
        let sent = SentHere::on_the_development_server("round-lets-go-of-filed");
        SqliteOutbox::new(sent.profile.clone())
            .filed(sent.id)
            .expect("filed");

        AccountSync::sync(&*sent.sync, "acc-1").expect("the round runs");

        assert_eq!(
            sent.left(),
            0,
            "a message filed before the round was kept after its pass"
        );
    }

    /// A message a round gives back to the drafts is told, though nothing is read for it: the folder
    /// for sent mail loses its row and the drafts gain one, and a window never told goes on showing
    /// the message on its way.
    #[test]
    fn a_round_tells_of_a_message_it_gave_back_to_the_drafts() {
        if !crate::testing::dev_mail_server::answering() {
            eprintln!("the development mail server is not running; skipping");
            return;
        }
        let sent = SentHere::on_the_development_server("round-gives-back");
        // Taken and never answered for: a message a round left unfinished, which none tries again.
        sent.profile
            .get()
            .expect("a connection")
            .execute(
                "UPDATE outbox SET state = 'sending', accepted_at = NULL WHERE id = ?1",
                [sent.id],
            )
            .expect("left unfinished");

        let changed = AccountSync::sync(&*sent.sync, "acc-1").expect("the round runs");

        assert_eq!(sent.left(), 0, "the message stayed in the outbox");
        assert_eq!(changed.settled, 1, "the message given back was not told");
    }

    /// A push and a handing over alone tell of a message they gave back to the drafts, as a round
    /// does.
    #[test]
    fn a_push_and_a_handing_over_tell_of_a_message_they_gave_back() {
        if !crate::testing::dev_mail_server::answering() {
            eprintln!("the development mail server is not running; skipping");
            return;
        }
        for (name, by_a_push) in [("push-gives-back", true), ("hand-over-gives-back", false)] {
            let sent = SentHere::on_the_development_server(name);
            sent.profile
                .get()
                .expect("a connection")
                .execute(
                    "UPDATE outbox SET state = 'sending', accepted_at = NULL WHERE id = ?1",
                    [sent.id],
                )
                .expect("left unfinished");

            let pushed = match by_a_push {
                true => AccountPush::push(&*sent.sync, "acc-1"),
                false => AccountPush::hand_over(&*sent.sync, "acc-1"),
            }
            .expect("the outbox is handed over");

            assert_eq!(sent.left(), 0, "{name}: the message stayed in the outbox");
            assert_eq!(
                pushed.settled, 1,
                "{name}: the message given back was not told"
            );
        }
    }

    /// A round files the copy of a message its server took, and reads the account back before it
    /// ends, so the message goes from this device in the same round rather than the next.
    #[test]
    fn a_round_files_a_copy_and_lets_its_message_go_before_it_ends() {
        if !crate::testing::dev_mail_server::answering() {
            eprintln!("the development mail server is not running; skipping");
            return;
        }
        let sent = SentHere::on_the_development_server("round-files-and-lets-go");
        sent.profile
            .get()
            .expect("a connection")
            .execute("UPDATE outbox SET accepted_at = unixepoch() - 61", [])
            .expect("the clock moves on");

        AccountSync::sync(&*sent.sync, "acc-1").expect("the round runs");

        assert_eq!(
            sent.left(),
            0,
            "a message whose copy the round filed was kept after the round"
        );
    }

    /// What a journal set to one level was asked to keep.
    struct Written(
        std::sync::Mutex<Vec<(Note, &'static str, Vec<crate::ports::journal::Field>)>>,
        Note,
    );

    impl Written {
        fn set_to(level: Note) -> Self {
            Self(std::sync::Mutex::default(), level)
        }
    }

    impl Journal for Written {
        fn write_down(
            &self,
            note: Note,
            event: &'static str,
            fields: &[crate::ports::journal::Field],
        ) {
            self.0
                .lock()
                .expect("test lock")
                .push((note, event, fields.to_vec()));
        }

        fn keeps(&self, note: Note) -> bool {
            note.reaches(self.1)
        }
    }

    /// A sent message whose copy its server will not take is counted where somebody asked for
    /// detail, and nowhere else.
    ///
    /// A line about it at a level every build writes would say when somebody sent mail, near
    /// enough, in a file the databases' key does not cover — the record AGENTS.md section 6 keeps
    /// out of every build. Counted in the round's own line, as a number and nothing else.
    #[test]
    fn a_sent_message_whose_copy_its_server_will_not_take_is_counted_only_where_detail_is_kept() {
        let round = Delivered {
            filed: 1,
            unfiled: 2,
            ..Delivered::default()
        };

        let every_build = Written::set_to(Note::Worth);
        wrote_down_a_round(&every_build, round);
        assert_eq!(
            *every_build.0.lock().expect("test lock"),
            vec![],
            "a round that let messages go unfiled was written down at a level every build keeps"
        );

        let asked_for = Written::set_to(Note::Detail);
        wrote_down_a_round(&asked_for, round);
        assert_eq!(
            *asked_for.0.lock().expect("test lock"),
            vec![(
                Note::Detail,
                "outbox.worked",
                vec![
                    ("sent", Value::Count(0)),
                    ("filed", Value::Count(1)),
                    ("found", Value::Count(0)),
                    ("unfiled", Value::Count(2)),
                    ("waiting", Value::Count(0)),
                    ("givenBack", Value::Count(0)),
                ]
            )]
        );
    }

    /// The two databases stay apart in the log, and together on screen.
    ///
    /// This is the whole reason the journal has its own mapping. A person is offered one thing to
    /// do about either — look at a database that will not open — and somebody reading the log after
    /// the fact needs to know which of the two happened, because a database that could not be
    /// opened and one that opened damaged are different afternoons. Collapse them here and the log
    /// stops answering the only question it is opened for.
    #[test]
    fn the_journal_says_which_database_failure_it_was() {
        assert_eq!(
            as_the_journal_says_it(&UseCaseError::StorageUnavailable),
            Word::TheDatabaseWasUnavailable
        );
        assert_eq!(
            as_the_journal_says_it(&UseCaseError::StorageCorrupted),
            Word::TheDatabaseWasDamaged
        );

        // The same pair, as a person is offered them: one sentence, one thing to do.
        assert_eq!(
            in_a_persons_terms(&UseCaseError::StorageUnavailable),
            WhyItStopped::Storage
        );
        assert_eq!(
            in_a_persons_terms(&UseCaseError::StorageCorrupted),
            WhyItStopped::Storage
        );
    }

    /// Every stop reaches the log as a word, and none of them arrives as the catch-all by accident.
    #[test]
    fn what_a_push_settled_is_what_a_list_shows_and_nothing_else() {
        // Each count its own power of two, so a sum that takes one too many or one too few is
        // another number.
        let carried = Applied {
            carried_out: 1 << 0,
            deferred: 1 << 1,
            conflicted: 1 << 2,
            let_go: 1 << 3,
            relocated: 1 << 4,
            handed: 1 << 5,
            ..Applied::default()
        };
        let delivered = Delivered {
            given_back: 1 << 6,
            sent: 1 << 7,
            filed: 1 << 8,
            found: 1 << 9,
            unfiled: 1 << 10,
            waiting: 1 << 11,
        };

        assert_eq!(
            settled_by(&carried, &delivered),
            (1 << 2) + (1 << 3) + (1 << 6) + (1 << 7) + (1 << 10)
        );
    }

    #[test]
    fn each_reason_a_person_is_given_has_its_own_word() {
        for (why, said, written) in [
            (
                UseCaseError::Offline,
                WhyItStopped::Offline,
                Word::TheNetworkWasNotThere,
            ),
            (
                UseCaseError::Unauthorized,
                WhyItStopped::SignIn,
                Word::TheSignInWasRefused,
            ),
            (
                UseCaseError::CredentialsMissing,
                WhyItStopped::SignIn,
                Word::TheSignInWasRefused,
            ),
            (
                UseCaseError::CredentialsUnavailable,
                WhyItStopped::SignIn,
                Word::TheSignInWasRefused,
            ),
            (
                UseCaseError::ProviderProtocol,
                WhyItStopped::Other,
                Word::SomethingNobodyExpected,
            ),
        ] {
            assert_eq!(in_a_persons_terms(&why), said, "{why:?} on screen");
            assert_eq!(as_the_journal_says_it(&why), written, "{why:?} in the log");
        }
    }

    /// A workspace whose one account reads its own mailbox on the development server, holding one
    /// message a pass has read into the index, and an instruction to mark it read waiting.
    ///
    /// The folder goes last, after everything that has a file open in it.
    struct WaitingHere {
        sync: Arc<WorkspaceSync>,
        _runtime: tokio::runtime::Runtime,
        _folder: Folder,
    }

    impl WaitingHere {
        fn on_the_development_server(name: &str) -> Self {
            use crate::application::act_on_mail::ActOnMail;
            use lyonoyl_domain::message::{FolderId, MessageId};
            use lyonoyl_domain::operation::OperationTarget;

            let folder = Folder::new(name);
            let path = folder.0.join("profile.sqlite3");
            let profile =
                open_profile(&path, &DatabaseKey::for_a_test()).expect("the profile opens");
            let mut connection = profile.get().expect("a connection");
            migrate_profile(&mut connection, &path.display().to_string()).expect("migrations run");
            drop(connection);

            let address = crate::infrastructure::imap::corpus_mailbox::holding_nothing(name);
            crate::infrastructure::imap::corpus_mailbox::save_into(
                &address,
                "INBOX",
                "From: kappa@example.net\r\nTo: zeta@example.com\r\nSubject: Waiting\r\nMessage-ID: <waiting@example.com>\r\n\r\nsaid\r\n",
            );
            let account = MailAccount::new(
                MailAccountSummary::new("acc-1", &address, "", "imap").expect("valid summary"),
                ServerSettings::new("127.0.0.1", 1143, Encryption::None).expect("valid server"),
                &address,
            )
            .expect("valid account");
            SqliteAccountRepository::new(profile.clone())
                .save(&account)
                .expect("the account is kept");

            let secrets = MasterPasswordStore::quick(folder.0.join("secrets"));
            secrets
                .choose(&SecretString::from("a master password".to_owned()))
                .expect("the file is made");
            let credentials = CachedCredentials::new(SecretStore::Master(Arc::new(secrets)));
            credentials
                .save(
                    &CredentialRef::new("acc-1", CredentialPurpose::ImapPassword),
                    &SecretString::from("lyonoyl".to_owned()),
                )
                .expect("the password is kept");

            let runtime = tokio::runtime::Builder::new_multi_thread()
                .enable_all()
                .build()
                .expect("a runtime");
            let sync = WorkspaceSync::new(
                profile.clone(),
                Indexes::under(&folder.0, profile.clone(), DatabaseKey::for_a_test()),
                runtime.handle().clone(),
                credentials,
            );

            AccountSync::sync(&*sync, "acc-1").expect("the message is read into the index");
            let (message, inbox) = sync.placed();
            ActOnMail::new(SqliteOperationLog::new(profile.clone()))
                .set_read(
                    "acc-1",
                    OperationTarget::new(
                        MessageId::new(message as u64).expect("non-zero"),
                        FolderId::new(inbox as u64).expect("non-zero"),
                    ),
                    true,
                )
                .expect("written down");

            Self {
                sync,
                _runtime: runtime,
                _folder: folder,
            }
        }

        /// Whether the index holds the message read, which it does once the server has said so.
        fn read(&self) -> bool {
            let number = self
                .sync
                .number_of("acc-1")
                .expect("the account has a number");
            let flags: i64 = self
                .sync
                .index_of(number)
                .expect("its index")
                .get()
                .expect("a connection")
                .query_row("SELECT flags FROM message_placements", [], |row| row.get(0))
                .expect("the message is in the index");
            flags & 1 == 1
        }
    }

    impl WorkspaceSync {
        /// The one message in the account's index, and the folder it is placed in.
        fn placed(&self) -> (i64, i64) {
            let number = self.number_of("acc-1").expect("the account has a number");
            self.index_of(number)
                .expect("its index")
                .get()
                .expect("a connection")
                .query_row(
                    "SELECT message_id, folder_id FROM message_placements",
                    [],
                    |row| Ok((row.get(0)?, row.get(1)?)),
                )
                .expect("the message is in the index")
        }
    }

    /// A push keeps the conversation its round was told in for the round after it, and ends it when
    /// it hangs up.
    #[test]
    fn a_push_keeps_its_conversation_until_it_hangs_up() {
        if !crate::testing::dev_mail_server::answering() {
            eprintln!("the development mail server is not running; skipping");
            return;
        }
        let waiting = WaitingHere::on_the_development_server("workspace-push-keeps");

        AccountPush::push(&*waiting.sync, "acc-1").expect("the queue is pushed");
        assert!(waiting.read(), "the server was not told");
        assert!(waiting.sync.kept.holds("acc-1"));

        AccountPush::hang_up(&*waiting.sync, "acc-1");
        assert!(!waiting.sync.kept.holds("acc-1"));
    }

    /// A round's own push opens a conversation and signs out of it: no round follows it to take up a
    /// kept one, and one left kept would stay open beside every account until its next push.
    #[test]
    fn a_rounds_own_push_keeps_no_conversation() {
        if !crate::testing::dev_mail_server::answering() {
            eprintln!("the development mail server is not running; skipping");
            return;
        }
        let waiting = WaitingHere::on_the_development_server("workspace-round-keeps-none");

        AccountSync::sync(&*waiting.sync, "acc-1").expect("the round passes");
        assert!(waiting.read(), "the round's push did not tell the server");
        assert!(!waiting.sync.kept.holds("acc-1"));
    }
}
