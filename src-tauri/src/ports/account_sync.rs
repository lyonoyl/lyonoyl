use thiserror::Error;

pub use crate::ports::mail_provider::{WatchEnded, Watched, Watermark};

#[derive(Debug, Error, Clone, Copy, PartialEq, Eq)]
pub enum AccountSyncError {
    #[error("the account could not be synchronised")]
    Failed,
    /// The server refused the account's password. Nothing on a timer asks it again: a sign-in
    /// refused every thirty seconds is what gets an address shut out.
    #[error("the server refused the account's password")]
    SignInRefused,
}

/// What one pass over one account changed.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct AccountChanged {
    pub arrived: u32,
    pub updated: u32,
    pub removed: u32,
    /// Folders the pass made, took away, or gave another role. Counted because a first pass over an
    /// account brings folders and often no mail at all, and an account whose folders arrived
    /// without anybody being told is an account that sits empty in the sidebar until something else
    /// happens to it. Not every folder the pass found: every account would then have changed on
    /// every round, and the window would read its lists again for nothing.
    pub folders: u32,
    /// Messages read whole. Counted because what they say goes into the index as they are read,
    /// so a round that brought no mail at all still changed what a search answers — and an open
    /// search that is never told goes on showing the matches there were fifty messages ago.
    pub bodies_read: u32,
    /// Mail nobody has seen, that arrived in this account's inbox during this pass.
    ///
    /// Not the same as `arrived`, and the difference is the whole of what makes a notification
    /// bearable: a first pass over an account brings its whole mailbox and none of it is news, and
    /// mail read on another device arrives here already seen.
    pub unseen_in_inbox: u32,
    /// What this device asked of the server that came to an end with nothing read for it: a message
    /// handed over, given back to the drafts or let go without its copy, and an instruction refused
    /// for good, whose message shows again as the server holds it. Counted because each changes
    /// what a list shows, and a window never told goes on showing what was asked.
    pub settled: u32,
}

impl AccountChanged {
    /// Whether anything a person would notice happened.
    ///
    /// What decides if the interface is told. A pass over a quiet mailbox is the common case, and
    /// announcing it would redraw the list under the reader for nothing.
    pub fn is_anything(self) -> bool {
        self.arrived + self.updated + self.removed + self.folders + self.bodies_read + self.settled
            > 0
    }
}

/// Waiting for one account's server to say that something arrived.
///
/// Separate from reading, and optional: a server that cannot push says so, and the timer above
/// covers it. What a watch gives back is the fact that something happened, and whether mail arrived
/// with it — the pass that follows is the same pass a timer would have run.
pub trait AccountWatch: Send + Sync + 'static {
    /// `since` is where the account's last watch ended: mail that arrived after it is news to this
    /// one, however long nothing was listening in between.
    fn watch(
        &self,
        account_id: &str,
        since: Option<&Watermark>,
    ) -> Result<WatchEnded, AccountSyncError>;
}

/// Reading one account, whole: its mailboxes and what is in them.
///
/// The scheduler works in accounts rather than in folders. How an account is read — how many
/// folders, in what order, how far back — is decided below this port.
pub trait AccountSync: Send + Sync + 'static {
    fn sync(&self, account_id: &str) -> Result<AccountChanged, AccountSyncError>;

    /// The same pass, saying what it has got to as it goes: how far, for the round as the
    /// application starts, which the foot of the window shows, and the inbox once it is written
    /// down, for a read a server's word about new mail started. One with nothing to say reads the
    /// account as [`AccountSync::sync`] does.
    fn sync_telling(
        &self,
        account_id: &str,
        progress: &dyn crate::ports::progress::Progress,
    ) -> Result<AccountChanged, AccountSyncError> {
        let _ = progress;
        self.sync(account_id)
    }

    /// The accounts on this device, in the order they should be visited.
    fn accounts(&self) -> Result<Vec<String>, AccountSyncError>;
}

/// What one push did.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct Pushed {
    /// Whether the server moved or took away a message, which only reading the account brings
    /// into the index. A flag the server confirmed is already written where every view reads it.
    pub moved: bool,
    /// Whether there may be more waiting than one push carries.
    pub more: bool,
    /// Whether a message went out, so its copy is to be filed once the server has had its moment.
    pub sent: bool,
    /// What it brought to an end that a list shows, as [`AccountChanged::settled`] counts it.
    pub settled: u32,
}

/// What reading an account back after pushes found.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct ReadBack {
    pub changed: AccountChanged,
    /// Instructions that were waiting for exactly this read — a way back asked of where a message
    /// had just gone — and can be carried out now.
    pub let_go: u32,
}

/// Telling one account's server what a person has done, and nothing else.
///
/// Separate from reading, and much smaller: the queue and the outbox. Reading back what that moved
/// is its own step, taken once when a burst of pushes is over rather than once per push — a trash
/// of a thousand emptied twenty at a time would otherwise read the whole account fifty times.
pub trait AccountPush: Send + Sync + 'static {
    fn push(&self, account_id: &str) -> Result<Pushed, AccountSyncError>;

    /// Hands over what is waiting to be sent, and nothing else: no sign-in to the server mail is
    /// read from, whose password stands refused. The sending server gives each message its own
    /// answer, and the queue of instructions waits for the refusal to be lifted.
    fn hand_over(&self, account_id: &str) -> Result<Pushed, AccountSyncError>;

    /// Files the copies of what went out: `moved` when a copy is now in the folder for sent mail,
    /// which only reading the account brings into the index, and `settled` for each message let go
    /// with no copy, its server taking none.
    fn file_copies(&self, account_id: &str) -> Result<Pushed, AccountSyncError>;

    fn read_back(&self, account_id: &str) -> Result<ReadBack, AccountSyncError>;

    /// Ends the conversation the account's rounds were told in, which is kept open from one round
    /// to the next while they follow each other.
    fn hang_up(&self, account_id: &str);
}
