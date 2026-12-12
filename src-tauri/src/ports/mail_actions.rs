//! Telling the server to do something.
//!
//! The one port in the application that changes somebody else's mailbox. Everything above it deals
//! in messages and folders; what crosses here is already resolved to a position, and it is
//! resolved that late on purpose.
//!
//! The implementation is `infrastructure/imap/actions.rs`, and it is the one place in this
//! application that changes somebody else's mailbox. The gate in `scripts/checks/layering.sh`
//! refuses `STORE`, `MOVE`, `EXPUNGE` and `APPEND` everywhere except there.

use thiserror::Error;

use crate::ports::credential::Credential;
use lyonoyl_domain::account::MailAccount;
use lyonoyl_domain::message::{Flags, Uid, UidValidity};
use lyonoyl_domain::outgoing::Outgoing;

/// One thing to tell the server, already addressed.
///
/// Every one of them carries the generation of the mailbox its number was taken under. An
/// implementation opens the mailbox, reads the `UIDVALIDITY` the server states, and does nothing
/// at all unless the two agree: a folder that renumbered has handed the same numbers to different
/// messages, and acting on the old one acts on a message nobody asked about. The generation is
/// part of the address rather than a check a caller may remember to make.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ServerAction<'a> {
    /// Add and take away flags on the messages named, and nothing else.
    ///
    /// Several in one mailbox given the same change go as one command for what is added and one for
    /// what is taken away. Told one at a time, every message opens the folder again and is a command
    /// of its own, each a trip to the server and back: over a server a fifth of a second away,
    /// marking 150 read takes 68 s told so and 7.8 s told a round at a time
    /// (`marking_read_over_a_slow_server_alone_and_together` in `testing/accounts.rs`).
    SetFlags {
        mailbox: &'a str,
        /// At least one, each a message of its own.
        uids: &'a [Uid],
        uid_validity: UidValidity,
        add: Flags,
        remove: Flags,
    },
    MoveTo {
        mailbox: &'a str,
        uid_validity: UidValidity,
        destination: &'a str,
        moving: Moving<'a>,
    },
    /// Mark and expunge the messages named, and nothing else: for an account with nowhere to keep
    /// deleted mail, and only ever when the person asked for that plainly.
    ///
    /// Several in one mailbox go as one mark and one removal. Told one at a time, every message is
    /// four commands, each a trip to the server and back: over a server a fifth of a second away, a
    /// trash of 150 takes 129 s told so and 10.9 s told a round at a time
    /// (`erasing_over_a_slow_server_alone_and_together` in `testing/accounts.rs`).
    Erase {
        mailbox: &'a str,
        /// At least one, each a message of its own.
        uids: &'a [Uid],
        uid_validity: UidValidity,
    },
}

/// What a move takes: messages the server is hearing of for the first time, or one it was told of
/// before.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Moving<'a> {
    /// At least one, each a message of its own, none of them told before. Several from one mailbox
    /// to one destination go as one command: told one at a time, every message is three commands,
    /// each a trip to the server and back.
    Together(&'a [Uid]),
    /// One move the server was told of before, and the name the message carries in its
    /// `Message-ID`. The earlier telling may have left its copy in the destination—its answer lost,
    /// or the original refused after the copy—and the destination is asked for a message of that
    /// name before a second copy is made. Nothing for a message that carries no name, which is
    /// copied again: two copies are mail kept twice, and an original removed beside no copy is mail
    /// lost. Alone, because the question asked first is about this one message.
    Again {
        uid: Uid,
        earlier_copy_named: Option<&'a str>,
    },
}

#[derive(Debug, Error, Clone, Copy, PartialEq, Eq)]
pub enum MailActionError {
    /// The server could not be reached, or said "not now": a moment of network, a mailbox locked
    /// by another client, a server being restarted. Worth asking again later.
    #[error("the server could not be reached, or would not do it now")]
    NotNow,
    /// It cannot be done and asking again will not change that: the message is not there any more,
    /// the mailbox is gone, the server refused outright. Nothing of it was done.
    #[error("the server will not do it at all")]
    Refused,
    /// Refused once part of it was done, and asking again will not change that: a move made as a
    /// copy whose original the server would not then remove, which leaves the copy where it was
    /// going; a message marked deleted that the server would not remove; or flags added beside
    /// others the server would not then take away.
    #[error("the server did part of it and refused the rest")]
    RefusedPartWay,
    /// The mailbox states a different generation than the address was taken under, so nothing was
    /// done. Not the person's problem and not a refusal: the address is out of date, and the pass
    /// that reads the folder is what brings it up to date. Asking again after that works.
    ///
    #[error("the mailbox has renumbered since this was addressed")]
    FolderRenumbered,
}

/// What became of a copy this device tried to keep.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Filing {
    /// This device put it there.
    Added,
    /// The server had already put it there itself, so nothing was added.
    AlreadyThere,
    /// The account has no folder for sent mail that this device can find, so there is nowhere to
    /// put it. Not a failure: a message was still sent, and there is nothing to try again.
    Nowhere,
}

/// Why a copy was not kept.
///
/// Told apart by what it is about, because that is what decides the copies behind it. A failure
/// about the account is met by every copy after this one as well, so asking them is time spent
/// for nothing. A refusal is about this copy, and says nothing about the next: a message too large
/// says nothing about the short one sent after it.
#[derive(Debug, Error, Clone, Copy, PartialEq, Eq)]
pub enum FilingError {
    /// The folder for sent mail was not reached, and nothing was heard about this copy: the server
    /// could not be reached, refused the sign-in, would not list its folders or open that one, said
    /// the folder is not there or not this account's to add to, stopped answering before this copy
    /// was offered to it, or answered the search or the offer out of step with the conversation.
    #[error("the folder for sent mail could not be reached")]
    FolderUnreachable,
    /// The server refused this copy and said it may take it later — over quota, a part of it down,
    /// the folder in use — or said nothing about until when, a limit reached among them, or ended
    /// the conversation once the copy was offered to it rather than answer. Or it would not say
    /// whether the copy is there already, and the copy was not offered.
    #[error("the server refused this copy for now")]
    RefusedForNow,
    /// The server refused this copy and said it never will: too large for it, or something it can
    /// never do.
    #[error("the server will never take this copy")]
    RefusedForGood,
}

/// What filing a copy makes of a server that refuses to search the folder for sent mail for it.
///
/// The search is asked first either way, and an answer to it decides: a copy it names is not added
/// again, even where the server goes on to refuse the search. Only a refusal that names no copy is
/// decided here, and only one about this copy: a refusal that says the folder is not there or not
/// this account's to add to is the folder not reached, and so is a search cut short.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RefusedSearch {
    /// Nothing is added, and the copy counts as refused for now. A server that files sent mail
    /// itself and will not say whether it has may have put this very copy there.
    Heeded,
    /// The copy is offered all the same. A server that files its own copy may be given a second
    /// one, and so may one that kept a copy offered on an earlier try whose answer never came; kept
    /// back for as long as the server refuses the search, the copy is never filed at all.
    PassedOver,
}

/// Keeping a copy of a message this device has just sent.
///
/// Separate from the trait below because it is a different kind of thing: everything there names a
/// message that is already in a mailbox and changes it, and this adds one. It is also the only
/// place this application adds mail anywhere, which is why the guard on the stream names it
/// separately.
pub trait SentMail: Send + Sync {
    /// Puts a copy where the account keeps sent mail, unless one is already there.
    ///
    /// Whether one is there is asked by the name the message carries, which this device chose
    /// before the first attempt to send it. Servers differ on whether they file a sent message
    /// themselves, and the ones that do take a moment about it — so this is asked long enough
    /// afterwards that a server which files has finished. Nothing is added unless that question
    /// was answered, or `refused_search` passes a refusal of it over: a server that will not say
    /// whether a copy is there may have one.
    ///
    /// Takes the message rather than the text of it. Writing an RFC 5322 message is a thing an
    /// adapter does, and a port that asks for bytes is a port that decides who assembles them.
    fn file(
        &self,
        message_id: &str,
        message: &Outgoing,
        written_at: i64,
        refused_search: RefusedSearch,
    ) -> Result<Filing, FilingError>;
}

impl<S: SentMail + ?Sized> SentMail for &S {
    fn file(
        &self,
        message_id: &str,
        message: &Outgoing,
        written_at: i64,
        refused_search: RefusedSearch,
    ) -> Result<Filing, FilingError> {
        (**self).file(message_id, message, written_at, refused_search)
    }
}

/// One conversation with the server, opened to act in.
///
/// Every instruction of a round goes down the same one: a burst of changes is one connection and
/// one sign-in rather than one of each per message, which is the difference between a trash of a
/// thousand being emptied and a server refusing the account for asking too often.
///
/// Ended when it is dropped. An implementation ends it without expunging anything: on a mailbox
/// opened for writing, the polite way out of a mailbox also removes whatever is marked deleted.
pub trait Acting {
    fn carry_out(&mut self, action: ServerAction<'_>) -> Result<(), MailActionError>;

    /// Whether `mailbox` holds a message carrying the name `named` in its `Message-ID`: what a move
    /// told before became, asked where it was going once the folder it was told from is gone from
    /// this device. The mailbox is opened to be read, and nothing in it changes.
    fn holds(&mut self, mailbox: &str, named: &str) -> Result<bool, MailActionError>;
}

pub trait MailActions: Send + Sync {
    /// Reaches a conversation to act in: one opened now, the connection and the sign-in, or one kept
    /// open from the round before; and nothing of this round asked in it yet.
    ///
    /// Separate from carrying anything out because the two failures mean different things. A
    /// conversation that could not be opened has told the server nothing at all — no instruction
    /// is any further along, and none of them is written down as sent. One that failed after it
    /// was opened may have been heard.
    fn reach(&self) -> Result<Box<dyn Acting + '_>, MailActionError>;
}

impl<A: MailActions + ?Sized> MailActions for &A {
    fn reach(&self) -> Result<Box<dyn Acting + '_>, MailActionError> {
        (**self).reach()
    }
}

/// One change to an account's mailboxes themselves, addressed by the names the server spells them
/// with.
///
/// `as_read` is the `UIDVALIDITY` this device read the mailbox under, when it has read it. A
/// mailbox answering to the name under another is not the one the person sees: one made again
/// under the same name on another device, which this device has never shown them. It is neither
/// renamed nor deleted.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MailboxChange<'a> {
    /// A new mailbox under this name.
    Make { name: &'a str },
    /// The mailbox `from` goes on under the name `to`, with everything it holds.
    Rename {
        from: &'a str,
        to: &'a str,
        as_read: Option<UidValidity>,
    },
    /// The mailbox goes, and the server does what it does with what it held: most delete every
    /// message in it for good, and one that keeps a message wherever else it is filed keeps it
    /// there.
    Delete {
        name: &'a str,
        as_read: Option<UidValidity>,
    },
}

#[derive(Debug, Error, Clone, Copy, PartialEq, Eq)]
pub enum MailboxChangeError {
    /// Nothing of the change reached the server: it could not be reached, or the conversation
    /// broke before the change was sent. Asking again later is a different question.
    #[error("the server could not be reached")]
    NotNow,
    /// The server did not say the change was made: the answer to it was lost, or the server said
    /// it could not do it, or say which mailbox the name is, at that moment. What it holds now is
    /// the only way to know, and asking again in a moment is a way through.
    #[error("the server did not confirm the change")]
    NotConfirmed,
    /// The server has a mailbox under the name asked for already.
    #[error("the server has a mailbox of that name already")]
    Taken,
    /// The server has no mailbox under the name the change is about.
    #[error("the server has no mailbox of that name")]
    NotThere,
    /// Other mailboxes sit inside the one to be deleted, as the server lists them or says in
    /// refusing. None is deleted with another inside it, whatever the server would make of that.
    /// Nothing was changed, and deleting those first is a way through.
    #[error("other mailboxes sit inside the mailbox")]
    HoldsOthers,
    /// The mailbox under the name is another than the one this device read (see `as_read` above).
    /// Nothing was changed.
    #[error("the mailbox under that name is not the one this device read")]
    Replaced,
    /// The server would not take the account's password. Nothing was asked of it.
    #[error("the server refused the sign-in")]
    Unauthorized,
    /// The server will not do it, and asking again will not change that: not permitted, a name it
    /// cannot take, or a mailbox it will not say which mailbox it is. Nothing of it was done.
    #[error("the server will not do it")]
    Refused,
}

/// What the server said, in the course of a change it made, that this device records with it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MailboxChanged {
    /// For a rename, the character the server divides names by under the mailbox renamed, as it
    /// listed the mailbox before the change: the mailboxes inside it are those whose names go on
    /// from its name with it, and the server renames them with it (RFC 9051). Nothing for a server
    /// that divides no names there, and for a change that is not a rename.
    pub divider: Option<String>,
}

/// Making, renaming and deleting an account's mailboxes, each on a person's word.
///
/// Apart from [`MailActions`] because it is apart on the wire: a connection opened for these may
/// send the three commands that change the mailboxes and nothing else that changes the server, and
/// no other connection may send any of them. One conversation for each change: a person makes a
/// folder now and then, and a connection held between changes would be one the server counts for
/// nothing.
///
/// A deletion goes only when nothing the person could delete first is inside the mailbox: a
/// mailbox inside it is refused as [`MailboxChangeError::HoldsOthers`], and a place inside it that
/// holds nothing, which nobody is shown, goes before it.
pub trait MailboxChanges: Send + Sync {
    fn change(&self, change: MailboxChange<'_>) -> Result<MailboxChanged, MailboxChangeError>;
}

/// Where an account's mailboxes are changed: its own server.
pub trait MailboxServers: Send + Sync {
    fn of(
        &self,
        account: &MailAccount,
        credential: &Credential,
    ) -> Result<Box<dyn MailboxChanges>, MailboxChangeError>;
}
