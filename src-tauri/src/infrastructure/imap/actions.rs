//! The one place in this application that changes somebody else's mailbox.
//!
//! Everything here is addressed by UID, because a sequence number names whichever message is in
//! that position *right now* and a message expunged by another client a moment ago shifts every
//! number after it. The guard on the stream refuses the positional forms outright, so this is
//! belt and braces rather than a rule to remember.
//!
//! Removing a message for good is refused unless the server offers `UIDPLUS`. Without it the only
//! way to expunge is a bare `EXPUNGE`, which removes every message in the mailbox marked
//! `\Deleted` — including ones another client marked and has not finished with. Refusing to delete
//! is a thing a person can see and act on; deleting somebody else's mail is not. A move on a
//! server without `MOVE` is refused the same way, before the copy that would otherwise stand
//! beside an original nothing could remove. A move the server was told of before asks the
//! destination for its copy, by the name the message carries, before it copies a second time.
//!
//! A refusal says whether any of it was done. `Refused` is nothing done; `RefusedPartWay` is a
//! refusal that came after a step the server carried out — the copy of a move, the deleted mark of
//! an erase, the first of two flag changes — which a person taking the message back must not be
//! told never happened.
//!
//! Making, renaming and deleting a mailbox go from here too, each over a conversation of its own,
//! which the guard lets send those three and no other command that changes the server, and on which
//! none of the commands above may go out.

use async_imap::error::Error as ImapError;
use async_imap::imap_proto::{MailboxDatum, Outcome, Response, ResponseCode, Status};
use async_imap::types::{Capabilities, Capability};
use tokio::runtime::Handle;

use super::answer::opens_with;
use super::before_a_change::{divider_of, gone_or_refused, places_inside, still_the_one};
use super::open_session;
use crate::infrastructure::imap::read_only::ReadOnly;
use crate::infrastructure::imap::ImapAccount;
use crate::infrastructure::net::{Deadline, Silence, TransportPolicy, Waiting};
use crate::ports::credential::Credential;
use crate::ports::mail_actions::{
    Acting, Filing, FilingError, MailActionError, MailActions, MailboxChange, MailboxChangeError,
    MailboxChanged, MailboxChanges, MailboxServers, Moving, RefusedSearch, SentMail, ServerAction,
};
use crate::ports::mail_provider::MailProviderError;
use async_imap::types::NameAttribute;
use lyonoyl_domain::account::MailAccount;
use lyonoyl_domain::message::{Flags, Uid, UidValidity};
use lyonoyl_domain::outgoing::Outgoing;

/// Acts on one account's mailboxes, one conversation per round of instructions.
pub struct ImapMailActions {
    account: ImapAccount,
    policy: TransportPolicy,
    runtime: Handle,
}

impl ImapMailActions {
    pub fn new(account: ImapAccount, runtime: Handle) -> Result<Self, MailActionError> {
        Ok(Self {
            account,
            policy: TransportPolicy::new().map_err(|_| MailActionError::NotNow)?,
            runtime,
        })
    }
}

impl MailActions for ImapMailActions {
    fn reach(&self) -> Result<Box<dyn Acting + '_>, MailActionError> {
        let session = self.runtime.block_on(async {
            let stream = self
                .policy
                .connect_retrying(&self.account.endpoint)
                .await
                .map_err(|_| MailActionError::NotNow)?;

            // The one kind of connection that may send the four commands below. A pass opens the
            // other kind and may send none of them. The same deadline as a reading session:
            // nothing on an acting connection is defined to be silent, and a server that goes
            // quiet holding an instruction is the one case where waiting for ever is worst.
            let client = async_imap::Client::new(Deadline::over(
                ReadOnly::acting(stream),
                Silence::of(self.policy.read_timeout()),
            ));

            open_session(client, &self.account)
                .await
                .map_err(not_now_or_refused)
        })?;

        Ok(Box::new(ImapActing {
            runtime: &self.runtime,
            session: Some(session),
        }))
    }
}

/// One acting conversation, and the runtime its commands are run on.
struct ImapActing<'a, S>
where
    S: tokio::io::AsyncRead + tokio::io::AsyncWrite + Unpin + std::fmt::Debug + Send,
{
    runtime: &'a Handle,
    session: Option<async_imap::Session<S>>,
}

impl<S> Acting for ImapActing<'_, S>
where
    S: tokio::io::AsyncRead + tokio::io::AsyncWrite + Unpin + std::fmt::Debug + Send,
{
    fn carry_out(&mut self, action: ServerAction<'_>) -> Result<(), MailActionError> {
        let Some(session) = self.session.as_mut() else {
            return Err(MailActionError::NotNow);
        };

        let outcome = self.runtime.block_on(carry_out_on(session, action));
        self.closed_if_broken(&outcome);
        outcome
    }

    fn holds(&mut self, mailbox: &str, named: &str) -> Result<bool, MailActionError> {
        let Some(session) = self.session.as_mut() else {
            return Err(MailActionError::NotNow);
        };

        let outcome = self.runtime.block_on(holds_on(session, mailbox, named));
        self.closed_if_broken(&outcome);
        outcome
    }
}

impl<S> ImapActing<'_, S>
where
    S: tokio::io::AsyncRead + tokio::io::AsyncWrite + Unpin + std::fmt::Debug + Send,
{
    /// Closes a conversation that failed without an answer — dropped, or gone silent: it carries
    /// nothing further, since whatever is sent down it next is sent into nothing. Closed where it
    /// is, inside the runtime its connection belongs to.
    fn closed_if_broken<T>(&mut self, outcome: &Result<T, MailActionError>) {
        if matches!(outcome, Err(MailActionError::NotNow)) {
            if let Some(broken) = self.session.take() {
                self.runtime.block_on(async move { drop(broken) });
            }
        }
    }
}

impl<S> Drop for ImapActing<'_, S>
where
    S: tokio::io::AsyncRead + tokio::io::AsyncWrite + Unpin + std::fmt::Debug + Send,
{
    fn drop(&mut self) {
        // Ended with LOGOUT rather than CLOSE: on a mailbox opened for writing, CLOSE expunges
        // whatever is marked deleted, which is the one thing this file is careful about.
        if let Some(mut session) = self.session.take() {
            self.runtime.block_on(async move {
                let _ = session.logout().await;
            });
        }
    }
}

impl SentMail for ImapMailActions {
    fn file(
        &self,
        message_id: &str,
        message: &Outgoing,
        written_at: i64,
        refused_search: RefusedSearch,
    ) -> Result<Filing, FilingError> {
        // Written here, which is where writing a message belongs. One adapter asking another is
        // ordinary; a use case asking either is the boundary this crossed.
        let raw = crate::infrastructure::smtp::written(message_id, message, written_at);

        self.runtime.block_on(async {
            let stream = self
                .policy
                .connect_retrying(&self.account.endpoint)
                .await
                .map_err(|_| FilingError::FolderUnreachable)?;

            let client = async_imap::Client::new(Deadline::over(
                ReadOnly::acting(stream),
                Silence::of(self.policy.read_timeout()),
            ));

            // A sign-in refused is the account's, and the copy behind this one would meet it too.
            let session = open_session(client, &self.account)
                .await
                .map_err(|_| FilingError::FolderUnreachable)?;

            file_and_leave(session, message_id, &raw, refused_search).await
        })
    }
}

/// Puts a copy in the folder for sent mail on a session that is already open, and ends the
/// conversation.
///
/// Ended the polite way only where the conversation is known to be whole: a copy filed, found
/// there already, with nowhere to go or refused for good was answered to the end. A folder not
/// reached or a copy refused for now may be a conversation that broke, and one of those carries
/// nothing further, the same rule `carry_out` keeps: a sign-out written into it is a minute spent
/// waiting on a server that is not listening, on one still counting the bytes of a message that
/// stopped halfway, or on one that will not stop talking, which the deadline on the connection
/// never meets. Dropped instead, inside the runtime its connection belongs to. A server that said
/// "not now" in so many words loses a goodbye and nothing else.
pub(crate) async fn file_and_leave<S>(
    mut session: async_imap::Session<S>,
    message_id: &str,
    raw: &str,
    refused_search: RefusedSearch,
) -> Result<Filing, FilingError>
where
    S: tokio::io::AsyncRead + tokio::io::AsyncWrite + Unpin + std::fmt::Debug + Send,
{
    let outcome = file_on(&mut session, message_id, raw, refused_search).await;

    match outcome {
        Ok(_) | Err(FilingError::RefusedForGood) => {
            let _ = session.logout().await;
        }
        Err(FilingError::FolderUnreachable | FilingError::RefusedForNow) => drop(session),
    }

    outcome
}

/// Puts a copy in the folder for sent mail, on a session that is already open.
///
/// Which folder that is comes from the server rather than from anything stored here: `LIST` states
/// it with `\Sent`, and a server that states none has nowhere this device is willing to guess at.
/// Filing a message into a folder chosen by resemblance is how a copy of somebody's mail ends up
/// somewhere they did not put it.
///
/// Whether the copy is there already is asked before it is offered, on every try, and an answer to
/// that decides on every one of them. A refusal that names no copy and is not about the folder is
/// what `refused_search` makes it: heeded, nothing is added and the copy counts as refused for now;
/// passed over, the copy is offered as if the folder had been searched and found without it.
pub(crate) async fn file_on<S>(
    session: &mut async_imap::Session<S>,
    message_id: &str,
    raw: &str,
    refused_search: RefusedSearch,
) -> Result<Filing, FilingError>
where
    S: tokio::io::AsyncRead + tokio::io::AsyncWrite + Unpin + std::fmt::Debug + Send,
{
    let Some(mailbox) = where_sent_mail_goes(session).await? else {
        return Ok(Filing::Nowhere);
    };

    // A folder the server will not open is one no copy can be put in, the next one included.
    session
        .select(&mailbox)
        .await
        .map_err(|_| FilingError::FolderUnreachable)?;

    // Asked by the name this device gave the message before the first attempt to send it. A server
    // that files a sent message itself has already put this very message there, and adding another
    // would leave the person with two of everything they send.
    //
    // In one pair of angle brackets, as the header carries it. The outbox keeps the name with its
    // brackets, and wrapped in a second pair it is a name no message carries: the search finds
    // nothing, and a server that files its own copy is given a second one.
    let named = message_id
        .trim()
        .trim_start_matches('<')
        .trim_end_matches('>');
    match (already_there(session, named).await?, refused_search) {
        (Some(true), _) => return Ok(Filing::AlreadyThere),
        // A server that will not say whether it has the copy may have it.
        (None, RefusedSearch::Heeded) => return Err(FilingError::RefusedForNow),
        (Some(false), _) | (None, RefusedSearch::PassedOver) => {}
    }

    appended(session, &mailbox, raw).await?;

    Ok(Filing::Added)
}

/// The most lines an answer is read for, wherever this file reads one to its end itself.
///
/// An honest answer to one search, to one message added or to one change is its own line and a few
/// about the mailbox. The deadline on the connection measures silence, so a server that keeps
/// talking would hold the round for as long as it talks; past this many lines it is a conversation
/// that broke.
pub(crate) const LINES_AN_ANSWER_IS_READ_IN: usize = 1024;

/// Whether a message carrying the name `named` is in the mailbox open on the session, or nothing
/// when the server refuses to say.
///
/// Read to the line that ends the answer, rather than through the client library, which ends a
/// search at the command's own tagged line whatever that line says, and at a connection that
/// closed: a search the server refused, or one cut short, reads there as a folder without the
/// message, and a server that filed its own copy is given a second one. Here an answer cut short or
/// out of step is the folder not reached, and so is a refusal about the folder
/// ([`about_the_folder`]). Every other refusal is one and the same, `[CANNOT]` and a `BAD` among
/// them: it says the server will not search, and nothing about whether it would take the copy.
/// Taken for good, it would end the copy's filing with the copy never offered.
///
/// A message the server named before such a refusal is the copy found all the same. A search that
/// stops partway may leave out a message carrying the name, and the one it named carries it: taken
/// for a refusal, it is a copy the server said it has, offered a second time once the waits are
/// over.
async fn already_there<S>(
    session: &mut async_imap::Session<S>,
    named: &str,
) -> Result<Option<bool>, FilingError>
where
    S: tokio::io::AsyncRead + tokio::io::AsyncWrite + Unpin + std::fmt::Debug + Send,
{
    // Written as the mailbox is. The name is made on this device from the sender's domain, and a
    // quote or a backslash in that would end the string partway, leaving the rest of the name to be
    // read as more of the command. A name no line can carry is one no search can ask about, which
    // is about this copy alone.
    let named = quoted(&format!("<{named}>")).ok_or(FilingError::RefusedForNow)?;

    let asked = session
        .run_command(format!("UID SEARCH HEADER Message-ID {named}"))
        .await
        .map_err(|_| FilingError::FolderUnreachable)?;

    let mut found = false;
    for _ in 0..LINES_AN_ANSWER_IS_READ_IN {
        let Some(line) = session
            .read_response()
            .await
            .map_err(|_| FilingError::FolderUnreachable)?
        else {
            return Err(FilingError::FolderUnreachable);
        };

        match line.parsed() {
            Response::Done {
                tag,
                status,
                outcome: Outcome { code, information },
            } if tag == &asked => {
                return match status {
                    Status::Ok => Ok(Some(found)),
                    Status::No | Status::Bad
                        if about_the_folder(code.as_ref(), information.as_deref()) =>
                    {
                        Err(FilingError::FolderUnreachable)
                    }
                    Status::No | Status::Bad => Ok(found.then_some(true)),
                    _ => Err(FilingError::FolderUnreachable),
                };
            }
            Response::Data {
                status: Status::Bye,
                ..
            } => return Err(FilingError::FolderUnreachable),
            Response::MailboxData(MailboxDatum::Search(numbers)) => {
                found |= !numbers.is_empty();
            }
            _ => {}
        }
    }

    Err(FilingError::FolderUnreachable)
}

/// Adds `raw` to `mailbox`, marked read, and reads the answer to the line that ends it.
///
/// Sent here rather than by the client library, which reads one line after the command and gives
/// the message up on anything but the server's word to go on, keeping none of what that line said.
/// A server that knows how long a message is refuses one it will not take before a byte of it is
/// sent — too large, over quota — and there that refusal arrives as no refusal at all, with the
/// words that say which lost.
///
/// The first line the server begins decides whether the message follows, as it decides for the
/// guard on this connection, which passes the message unread after a `+` and only then: anything
/// else first is a server that will not have the message follow, or one this conversation has lost
/// step with, and the message is not sent.
///
/// Once the command is out, the server has been offered this copy, its size among it, and a
/// conversation that ends without answering — the server saying goodbye, the connection closing or
/// failing with the message partway, silence past the deadline, more lines than an answer takes —
/// is taken for its answer, for now. Some servers hang up on a message they will not take rather
/// than refuse it. Taken for the folder not reached, that copy would be the first asked about in
/// every round, uploaded whole each time, and every copy behind it would wait for good. Taken for
/// now, it is counted and bounded like any other refusal, and one the server kept after all is
/// found by the search a later try opens with. Where every later try meets a refusal of that search
/// that names no copy and is not about the folder, the one after the last wait offers the copy
/// again, and the server can keep it twice.
async fn appended<S>(
    session: &mut async_imap::Session<S>,
    mailbox: &str,
    raw: &str,
) -> Result<(), FilingError>
where
    S: tokio::io::AsyncRead + tokio::io::AsyncWrite + Unpin + std::fmt::Debug + Send,
{
    let mailbox = quoted(mailbox).ok_or(FilingError::FolderUnreachable)?;

    // Marked read: a copy of what this person has just written is not something to come back to,
    // and an unread count that goes up every time they send is a count that means nothing.
    let asked = session
        .run_command(format!("APPEND {mailbox} (\\Seen) {{{}}}", raw.len()))
        .await
        .map_err(|_| FilingError::FolderUnreachable)?;

    let mut sent = false;
    for _ in 0..LINES_AN_ANSWER_IS_READ_IN {
        let Some(line) = session
            .read_response()
            .await
            .map_err(|_| FilingError::RefusedForNow)?
        else {
            return Err(FilingError::RefusedForNow);
        };

        match line.parsed() {
            Response::Continue { .. } if !sent => {
                session
                    .run_command_untagged(raw)
                    .await
                    .map_err(|_| FilingError::RefusedForNow)?;
                sent = true;
            }
            Response::Done {
                tag,
                status,
                outcome: Outcome { code, information },
            } if tag == &asked => {
                return match status {
                    Status::Ok if sent => Ok(()),
                    Status::No | Status::Bad => {
                        Err(refusal_of_a_copy(code.as_ref(), information.as_deref()))
                    }
                    _ => Err(FilingError::FolderUnreachable),
                };
            }
            Response::Data {
                status: Status::Bye,
                ..
            } => return Err(FilingError::RefusedForNow),
            _ if !sent => return Err(FilingError::FolderUnreachable),
            _ => {}
        }
    }

    Err(FilingError::RefusedForNow)
}

/// A mailbox name written as a quoted string, the way the client library writes one, or nothing
/// for a name that a line cannot carry.
pub(super) fn quoted(name: &str) -> Option<String> {
    (!name.contains(['\r', '\n']))
        .then(|| format!("\"{}\"", name.replace('\\', "\\\\").replace('"', "\\\"")))
}

/// The codes a refusal of one copy, or of the search for it, opens with when it is about the folder
/// rather than the copy: not there (RFC 5530), or not this account's to add to. Every copy after it
/// meets the same.
const NOT_THIS_ACCOUNTS: [&str; 2] = ["[NONEXISTENT]", "[NOPERM]"];

/// The codes a refusal of one copy opens with when the server will never take it: too large for
/// it (RFC 7889, and RFC 4469 before it), or something it can never do (RFC 5530).
///
/// `[LIMIT]` is not one of them. RFC 5530 gives it to a limit of any kind, ones that pass among
/// them — signing in reads it as "not now" (`too_busy_for_us`, in `mod.rs`) — so it says nothing
/// about whether this copy will ever be taken. Taken for good, it would let every copy asked while
/// a passing limit lasts go with no copy anywhere its sender can find it.
const NEVER: [&str; 2] = ["[TOOBIG]", "[CANNOT]"];

/// What a refusal of one copy says about itself.
///
/// Told apart the way a reading pass tells its own refusals apart (`refusal_in`, in `answer.rs`):
/// by the code the server's words open with. A refusal about the folder is the folder not reached
/// ([`about_the_folder`]), one that says never is the copy refused for good, and the search asked
/// before the copy is offered is told apart by the first of those alone ([`already_there`]).
///
/// Everything else is taken for now: what says "later" — over quota, part of the server down, the
/// folder in use, the codes a reading pass takes for now — and what says nothing about until when:
/// a limit reached, a refusal with no code, a `BAD`, a code in neither list above. The two ways of
/// being wrong about one of those cost differently. Taken for good, a refusal that would have
/// passed ends the copy's filing, and its message goes with no copy anywhere its sender can find
/// it. Taken for now, one that never passes costs a few more requests, as many as the waits the
/// round gives a refused copy, before it is taken for good all the same.
fn refusal_of_a_copy(code: Option<&ResponseCode<'_>>, said: Option<&str>) -> FilingError {
    if about_the_folder(code, said) {
        return FilingError::FolderUnreachable;
    }

    match opens_with(said, &NEVER) {
        true => FilingError::RefusedForGood,
        false => FilingError::RefusedForNow,
    }
}

/// Whether a refusal is about the folder for sent mail rather than the copy asked about.
///
/// The one code the client library knows is `TRYCREATE`, which RFC 3501 gives an `APPEND` into a
/// mailbox that is not there; the others arrive as words ([`NOT_THIS_ACCOUNTS`]).
fn about_the_folder(code: Option<&ResponseCode<'_>>, said: Option<&str>) -> bool {
    matches!(code, Some(ResponseCode::TryCreate)) || opens_with(said, &NOT_THIS_ACCOUNTS)
}

/// The mailbox the server itself says holds sent mail, if it says.
///
/// Said by a whole listing and by nothing less. Read as whole, a listing cut short before the
/// folder is a server that named none, and the copy is written down as having nowhere to go and is
/// never filed — so one refused, left by the server or ended by the connection is a moment to come
/// back from.
async fn where_sent_mail_goes<S>(
    session: &mut async_imap::Session<S>,
) -> Result<Option<String>, FilingError>
where
    S: tokio::io::AsyncRead + tokio::io::AsyncWrite + Unpin + std::fmt::Debug + Send,
{
    let listed = super::answer::mailboxes_listed(session, super::answer::MOST_A_PASS_ANSWER_HOLDS)
        .await
        .map_err(|_| FilingError::FolderUnreachable)?;

    Ok(listed
        .into_iter()
        .find(|mailbox| {
            mailbox
                .attributes
                .iter()
                .any(|attribute| matches!(attribute, NameAttribute::Sent))
        })
        .map(|mailbox| mailbox.name))
}

/// Carries out one instruction on a session that is already open.
///
/// Free and generic over the stream so that a scripted server can drive it: what this sends is
/// asserted byte for byte in `transcript_tests`, which is the only way to see the difference
/// between a command that names a message and one that names a position.
pub(crate) async fn carry_out_on<S>(
    session: &mut async_imap::Session<S>,
    action: ServerAction<'_>,
) -> Result<(), MailActionError>
where
    S: tokio::io::AsyncRead + tokio::io::AsyncWrite + Unpin + std::fmt::Debug + Send,
{
    let (mailbox, addressed_under) = match action {
        ServerAction::SetFlags {
            mailbox,
            uid_validity,
            ..
        }
        | ServerAction::MoveTo {
            mailbox,
            uid_validity,
            ..
        }
        | ServerAction::Erase {
            mailbox,
            uid_validity,
            ..
        } => (mailbox, uid_validity),
    };

    opened_under(session, mailbox, addressed_under).await?;

    match action {
        ServerAction::SetFlags {
            uids, add, remove, ..
        } => {
            let set = each_by_its_number(uids);

            let added = named(add);
            if let Some(named) = &added {
                store(session, &set, &format!("+FLAGS.SILENT ({named})")).await?;
            }
            if let Some(named) = named(remove) {
                // After flags were added, a refusal leaves them added.
                store(session, &set, &format!("-FLAGS.SILENT ({named})"))
                    .await
                    .map_err(|error| {
                        if added.is_some() {
                            part_way(error)
                        } else {
                            error
                        }
                    })?;
            }

            Ok(())
        }

        ServerAction::MoveTo {
            destination,
            moving,
            ..
        } => {
            let (set, earlier_copy_named) = match moving {
                Moving::Together(uids) => (each_by_its_number(uids), None),
                Moving::Again {
                    uid,
                    earlier_copy_named,
                } => (uid.get().to_string(), earlier_copy_named),
            };

            // A server that offers MOVE does it as one step, which is the only way the message
            // is never in both places or in neither. Without it the three steps below are what
            // there is, and the copy comes first: a copy that fails leaves the original where
            // it was, while a delete that fails after a copy leaves two.
            let offered = offered_by(session).await?;
            if offered.has_str("MOVE") {
                return session
                    .uid_mv(&set, destination)
                    .await
                    .map_err(|error| refused_or_not_now(&error));
            }

            // Without UIDPLUS the original could never be removed by itself, so nothing is done
            // at all, rather than a copy left beside it.
            if !offered.has_str("UIDPLUS") {
                return Err(MailActionError::Refused);
            }

            // Told before, the move may have made its copy already: its answer lost, or the
            // original refused after it. A copy found there is not made a second time.
            let copied = match earlier_copy_named {
                Some(named) => {
                    copied_before(session, destination, named, mailbox, addressed_under).await?
                }
                None => false,
            };
            if !copied {
                session
                    .uid_copy(&set, destination)
                    .await
                    .map_err(|error| refused_or_not_now(&error))?;
            }

            // From here a refusal leaves the copy where it was going.
            mark_and_remove(session, &set).await.map_err(part_way)
        }

        // One mark and one removal, however many are named. Refused outright on a server without
        // `UIDPLUS`: see the note at the top of this file.
        ServerAction::Erase { uids, .. } => {
            if !offered_by(session).await?.has_str("UIDPLUS") {
                return Err(MailActionError::Refused);
            }
            mark_and_remove(session, &each_by_its_number(uids)).await
        }
    }
}

/// Opens `mailbox` for writing, in the generation the number was taken under or not at all.
///
/// A mailbox the server will not open is a mailbox nothing can be done in, and that is a refusal
/// rather than something to try again. One that renumbered has handed the same numbers to different
/// messages, so a UID from before it names somebody else's message—and everything after this is
/// addressed by UID.
///
/// An answer that states no generation at all is one cut short: every server states it when it
/// opens a mailbox (RFC 3501, RFC 9051), and the client library reads a connection that closed
/// partway through the answer as a mailbox that stated nothing. A conversation that broke, rather
/// than a folder that renumbered, and nothing more is sent down it.
async fn opened_under<S>(
    session: &mut async_imap::Session<S>,
    mailbox: &str,
    addressed_under: UidValidity,
) -> Result<(), MailActionError>
where
    S: tokio::io::AsyncRead + tokio::io::AsyncWrite + Unpin + std::fmt::Debug + Send,
{
    let opened = session
        .select(mailbox)
        .await
        .map_err(|error| refused_or_not_now(&error))?;

    match opened.uid_validity {
        Some(stated) if stated == addressed_under.get() => Ok(()),
        Some(_) => Err(MailActionError::FolderRenumbered),
        None => Err(MailActionError::NotNow),
    }
}

/// What the server says it can do, asked on the conversation as it stands.
///
/// The client library reads the answer to the command's tagged line without reading what that line
/// says, and takes a connection that closes partway for an answer naming whatever arrived first.
/// Neither is a server saying it cannot. The line that lists what a server can do names the version
/// of the protocol it speaks, and the library's parser refuses one that does not, so a list without
/// it is an answer in which no such line arrived: cut short, or not given. That, and an answer that
/// failed, is a conversation that broke: "not now", which ends the conversation rather than sending
/// the next command into it.
async fn offered_by<S>(
    session: &mut async_imap::Session<S>,
) -> Result<Capabilities, MailActionError>
where
    S: tokio::io::AsyncRead + tokio::io::AsyncWrite + Unpin + std::fmt::Debug + Send,
{
    let offered = session
        .capabilities()
        .await
        .map_err(|_| MailActionError::NotNow)?;

    match offered.has(&Capability::Imap4rev1) {
        true => Ok(offered),
        false => Err(MailActionError::NotNow),
    }
}

/// Whether `destination` holds a message carrying the name `named` already: the copy an earlier
/// telling of a move may have made, its answer lost or its original refused after it. `mailbox`,
/// which the move is from, is opened again afterwards, in the generation its number was taken
/// under.
///
/// A server that will not search, or a name no line can carry, is taken for no, and the message is
/// copied again: two copies are mail kept twice, and an original removed beside no copy is mail
/// lost. A search cut short or out of step is a conversation that broke.
async fn copied_before<S>(
    session: &mut async_imap::Session<S>,
    destination: &str,
    named: &str,
    mailbox: &str,
    addressed_under: UidValidity,
) -> Result<bool, MailActionError>
where
    S: tokio::io::AsyncRead + tokio::io::AsyncWrite + Unpin + std::fmt::Debug + Send,
{
    // Opened to be read: nothing in it is to change.
    session
        .examine(destination)
        .await
        .map_err(|error| refused_or_not_now(&error))?;

    let found = match already_there(session, named).await {
        Ok(Some(found)) => found,
        Ok(None) | Err(FilingError::RefusedForNow) => false,
        Err(_) => return Err(MailActionError::NotNow),
    };

    opened_under(session, mailbox, addressed_under).await?;
    Ok(found)
}

/// Whether `mailbox` holds a message carrying the name `named`, opened to be read.
///
/// Asked of a move told before whose own folder is gone from this device. A server that will not
/// open the mailbox or search it, or a name no line can carry, leaves what became of the move
/// untold, which is a refusal: the person is shown the move. A search cut short or out of step is a
/// conversation that broke.
pub(crate) async fn holds_on<S>(
    session: &mut async_imap::Session<S>,
    mailbox: &str,
    named: &str,
) -> Result<bool, MailActionError>
where
    S: tokio::io::AsyncRead + tokio::io::AsyncWrite + Unpin + std::fmt::Debug + Send,
{
    session
        .examine(mailbox)
        .await
        .map_err(|error| refused_or_not_now(&error))?;

    match already_there(session, named).await {
        Ok(Some(found)) => Ok(found),
        Ok(None) | Err(FilingError::RefusedForNow | FilingError::RefusedForGood) => {
            Err(MailActionError::Refused)
        }
        Err(FilingError::FolderUnreachable) => Err(MailActionError::NotNow),
    }
}

/// Messages named in one command, each by its own number and never as a range, which names
/// whatever lies between.
fn each_by_its_number(uids: &[Uid]) -> String {
    let named: Vec<String> = uids.iter().map(|uid| uid.get().to_string()).collect();
    named.join(",")
}

/// Marks the messages named deleted and removes them, on a server known to offer `UIDPLUS`.
///
/// A refusal of the mark leaves nothing done; a refusal of the removal leaves the mark.
async fn mark_and_remove<S>(
    session: &mut async_imap::Session<S>,
    set: &str,
) -> Result<(), MailActionError>
where
    S: tokio::io::AsyncRead + tokio::io::AsyncWrite + Unpin + std::fmt::Debug + Send,
{
    store(session, set, "+FLAGS.SILENT (\\Deleted)").await?;

    // What the answer names is of no interest: what was removed is what was named.
    {
        let _unread = session
            .uid_expunge(set)
            .await
            .map_err(|error| part_way(refused_or_not_now(&error)))?;
    }
    answered(session).await.map_err(part_way)
}

/// A refusal that came once a step of the work was done, which is not one with nothing done.
fn part_way(error: MailActionError) -> MailActionError {
    match error {
        MailActionError::Refused => MailActionError::RefusedPartWay,
        other => other,
    }
}

async fn store<S>(
    session: &mut async_imap::Session<S>,
    uid: &str,
    query: &str,
) -> Result<(), MailActionError>
where
    S: tokio::io::AsyncRead + tokio::io::AsyncWrite + Unpin + std::fmt::Debug + Send,
{
    // `.SILENT` asks the server to say nothing back, but a server is free to speak anyway, and the
    // command is not finished until it has stopped.
    {
        let _unread = session
            .uid_store(uid, query)
            .await
            .map_err(|error| refused_or_not_now(&error))?;
    }
    answered(session).await
}

/// The answer to the command just sent, read here to the line that ends it.
///
/// The client library sends `STORE` and `EXPUNGE` and hands back a reader of their answers, and
/// that reader stops at the command's tagged line whatever the line says: a refusal read through it
/// is the server saying it did the thing. So the library's reader is let go unread, and the lines
/// are read here instead. The tagged line read is the first one: a session here sends one command
/// at a time and reads each answer to its end.
async fn answered<S>(session: &mut async_imap::Session<S>) -> Result<(), MailActionError>
where
    S: tokio::io::AsyncRead + tokio::io::AsyncWrite + Unpin + std::fmt::Debug + Send,
{
    for _ in 0..LINES_AN_ANSWER_IS_READ_IN {
        let Some(line) = session
            .read_response()
            .await
            .map_err(|_| MailActionError::NotNow)?
        else {
            return Err(MailActionError::NotNow);
        };

        match line.parsed() {
            Response::Done { status, .. } => {
                return match status {
                    Status::Ok => Ok(()),
                    Status::No | Status::Bad => Err(MailActionError::Refused),
                    _ => Err(MailActionError::NotNow),
                };
            }
            Response::Data {
                status: Status::Bye,
                ..
            } => return Err(MailActionError::NotNow),
            _ => {}
        }
    }

    // A server that keeps talking past any honest answer: a conversation that broke.
    Err(MailActionError::NotNow)
}

/// The flag names a server understands, or nothing when there are none to name.
fn named(flags: Flags) -> Option<String> {
    let named: Vec<&str> = [
        (Flags::SEEN, "\\Seen"),
        (Flags::ANSWERED, "\\Answered"),
        (Flags::FLAGGED, "\\Flagged"),
        (Flags::DRAFT, "\\Draft"),
        (Flags::DELETED, "\\Deleted"),
    ]
    .into_iter()
    .filter(|(flag, _)| flags.contains(*flag))
    .map(|(_, name)| name)
    .collect();

    (!named.is_empty()).then(|| named.join(" "))
}

/// Whether a failure is worth trying again.
///
/// A refusal the server spelled out is not: asking a second time gets the same answer, and the
/// person is shown it instead. Everything else — a dropped connection, a timeout, a server being
/// restarted — is a moment rather than an answer.
/// What a refused sign-in means to an action waiting to be carried out.
///
/// A credential the server would not take is a refusal — trying again with the same one changes
/// nothing. Everything else is a moment to come back from.
fn not_now_or_refused(error: MailProviderError) -> MailActionError {
    match error {
        MailProviderError::Unauthorized => MailActionError::Refused,
        _ => MailActionError::NotNow,
    }
}

fn refused_or_not_now(error: &ImapError) -> MailActionError {
    match error {
        ImapError::No(_) | ImapError::Bad(_) => MailActionError::Refused,
        _ => MailActionError::NotNow,
    }
}

/// Where an account's mailboxes are changed: its own server, reached as its actions are.
pub struct ImapMailboxServers {
    runtime: Handle,
}

impl ImapMailboxServers {
    pub fn new(runtime: Handle) -> Self {
        Self { runtime }
    }
}

impl MailboxServers for ImapMailboxServers {
    fn of(
        &self,
        account: &MailAccount,
        credential: &Credential,
    ) -> Result<Box<dyn MailboxChanges>, MailboxChangeError> {
        Ok(Box::new(ImapMailboxChanges {
            account: crate::infrastructure::imap::imap_account(account, credential),
            policy: TransportPolicy::new().map_err(|_| MailboxChangeError::NotNow)?,
            runtime: self.runtime.clone(),
        }))
    }
}

/// Changes one account's mailboxes themselves, over a conversation of its own for each change.
///
/// Apart from [`ImapMailActions`], which acts on messages: the two open different connections, and
/// what changes about how one of them reaches the server does not change the other by accident.
pub struct ImapMailboxChanges {
    account: ImapAccount,
    policy: TransportPolicy,
    runtime: Handle,
}

impl MailboxChanges for ImapMailboxChanges {
    fn change(&self, change: MailboxChange<'_>) -> Result<MailboxChanged, MailboxChangeError> {
        self.runtime.block_on(async {
            // A person is waiting on this, so it goes as the probe of a server paused after a round
            // failed, rather than being refused without the server being asked.
            let stream = self
                .policy
                .connect_retrying_for(&self.account.endpoint, Waiting::Person)
                .await
                .map_err(|_| MailboxChangeError::NotNow)?;

            // The one kind of connection that may make, rename or delete a mailbox. It may send
            // nothing else that changes the server, and opens no mailbox. Opened for this change
            // and closed after it, under the same deadline every conversation has.
            let client = async_imap::Client::new(Deadline::over(
                ReadOnly::arranging(stream),
                Silence::of(self.policy.read_timeout()),
            ));

            let session =
                open_session(client, &self.account)
                    .await
                    .map_err(|error| match error {
                        MailProviderError::Unauthorized => MailboxChangeError::Unauthorized,
                        _ => MailboxChangeError::NotNow,
                    })?;

            change_and_leave(session, change).await
        })
    }
}

/// Makes, renames or deletes a mailbox on a session that is already open, and ends the
/// conversation.
///
/// Ended the polite way only where the conversation is known to be whole: a change made, or one
/// the server refused in so many words. A change the server could not be asked, or did not confirm,
/// may be a conversation that broke, and one of those carries nothing further, the rule filing
/// keeps (`file_and_leave`): a sign-out written into it is a minute spent waiting on a server that
/// is not listening, or on one that will not stop talking, which the deadline on the connection
/// never meets. Dropped instead, inside the runtime its connection belongs to. A server that said
/// "not now" in so many words loses a goodbye and nothing else.
pub(crate) async fn change_and_leave<S>(
    mut session: async_imap::Session<S>,
    change: MailboxChange<'_>,
) -> Result<MailboxChanged, MailboxChangeError>
where
    S: tokio::io::AsyncRead + tokio::io::AsyncWrite + Unpin + std::fmt::Debug + Send,
{
    let outcome = change_on(&mut session, change).await;

    match &outcome {
        Ok(_)
        | Err(
            MailboxChangeError::Taken
            | MailboxChangeError::NotThere
            | MailboxChangeError::HoldsOthers
            | MailboxChangeError::Replaced
            | MailboxChangeError::Unauthorized
            | MailboxChangeError::Refused,
        ) => {
            let _ = session.logout().await;
        }
        Err(MailboxChangeError::NotNow | MailboxChangeError::NotConfirmed) => drop(session),
    }

    outcome
}

/// Makes, renames or deletes a mailbox on a session that is already open.
///
/// Written out and read here rather than sent by the client library's own methods: those keep what
/// a refusal says only as text made for a developer, and what a refusal says decides what the
/// person is told — a name taken, a mailbox gone, a moment's matter. Generic over the stream so a
/// scripted server can drive it.
///
/// A mailbox this device read is asked which it is first: one made again under the same name since
/// is another, which the person has never been shown. A rename asks the character the server
/// divides names by, which the mailboxes inside go on under the new name with, and a deletion what
/// is inside (`before_a_change.rs`).
pub(crate) async fn change_on<S>(
    session: &mut async_imap::Session<S>,
    change: MailboxChange<'_>,
) -> Result<MailboxChanged, MailboxChangeError>
where
    S: tokio::io::AsyncRead + tokio::io::AsyncWrite + Unpin + std::fmt::Debug + Send,
{
    // A name a line cannot carry is one no server has, and nothing is sent for it. Nor for the
    // inbox, whatever it is spelled like: nothing here asks to change it, and this is the line
    // under that.
    let spelled = |name: &str| {
        if name.eq_ignore_ascii_case("INBOX") {
            return Err(MailboxChangeError::Refused);
        }
        quoted(name).ok_or(MailboxChangeError::Refused)
    };

    match change {
        MailboxChange::Make { name } => {
            sent(
                session,
                &format!("CREATE {}", spelled(name)?),
                Asked::Making,
            )
            .await?;
            Ok(MailboxChanged::default())
        }
        MailboxChange::Rename { from, to, as_read } => {
            let (old, new) = (spelled(from)?, spelled(to)?);
            if let Some(read) = as_read {
                still_the_one(session, &old, read).await?;
            }
            let divider = divider_of(session, from).await?;
            match sent(session, &format!("RENAME {old} {new}"), Asked::Renaming).await {
                Ok(()) => Ok(MailboxChanged { divider }),
                Err(MailboxChangeError::NotThere) => Err(gone_or_refused(session, from).await),
                Err(refused) => Err(refused),
            }
        }
        MailboxChange::Delete { name, as_read } => {
            let spelled_name = spelled(name)?;
            if let Some(read) = as_read {
                still_the_one(session, &spelled_name, read).await?;
            }
            for place in places_inside(session, name).await? {
                let line = format!(
                    "DELETE {}",
                    quoted(&place).ok_or(MailboxChangeError::Refused)?
                );
                match sent(session, &line, Asked::Deleting).await {
                    // Gone already: a server that keeps a place only over others takes it away
                    // with the last of them.
                    Ok(()) | Err(MailboxChangeError::NotThere) => {}
                    Err(refused) => return Err(refused),
                }
            }
            sent(session, &format!("DELETE {spelled_name}"), Asked::Deleting).await?;
            Ok(MailboxChanged::default())
        }
    }
}

/// Which change a line asks for, which decides what a refusal of it can mean.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Asked {
    Making,
    Renaming,
    Deleting,
}

/// Sends one change and reads the answer to the line that ends it.
///
/// Once the change is sent, an answer that does not come is a change the server may have made: it
/// is said so, rather than taken for a server that was never reached.
async fn sent<S>(
    session: &mut async_imap::Session<S>,
    command: &str,
    asked_for: Asked,
) -> Result<(), MailboxChangeError>
where
    S: tokio::io::AsyncRead + tokio::io::AsyncWrite + Unpin + std::fmt::Debug + Send,
{
    let asked = session
        .run_command(command)
        .await
        // Written or not as far as this side can tell, the line may have reached the server.
        .map_err(|_| MailboxChangeError::NotConfirmed)?;

    for _ in 0..LINES_AN_ANSWER_IS_READ_IN {
        let Some(line) = session
            .read_response()
            .await
            .map_err(|_| MailboxChangeError::NotConfirmed)?
        else {
            return Err(MailboxChangeError::NotConfirmed);
        };

        match line.parsed() {
            Response::Done {
                tag,
                status,
                outcome: Outcome { information, .. },
            } if tag == &asked => {
                return match status {
                    Status::Ok => Ok(()),
                    Status::No | Status::Bad => {
                        Err(refusal_of_a_change(information.as_deref(), asked_for))
                    }
                    _ => Err(MailboxChangeError::NotConfirmed),
                };
            }
            Response::Data {
                status: Status::Bye,
                ..
            } => return Err(MailboxChangeError::NotConfirmed),
            _ => {}
        }
    }

    // A server that keeps talking past any honest answer: a conversation that broke, with the
    // change already sent.
    Err(MailboxChangeError::NotConfirmed)
}

/// The code a refusal opens with when the name asked for is taken (RFC 5530).
const TAKEN: [&str; 1] = ["[ALREADYEXISTS]"];

/// The code a refusal of a deletion opens with when other mailboxes sit inside the one asked about
/// (RFC 9051): made inside it since it was listed, in the moment before the deletion was sent.
const HOLDS_OTHERS: [&str; 1] = ["[HASCHILDREN]"];

/// The code a refusal opens with when the mailbox the change is about is not there (RFC 5530).
pub(super) const NOT_THERE: [&str; 1] = ["[NONEXISTENT]"];

/// The codes a refusal opens with when it is a moment's matter: a part of the server down, or the
/// mailbox in use.
pub(super) const NOT_NOW: [&str; 2] = ["[UNAVAILABLE]", "[INUSE]"];

/// What a refusal of a change to a mailbox says about itself, by the code the server's words open
/// with, read for the change it refuses: a deletion names no name to be taken, only a deletion has
/// mailboxes inside the one it is about in its way, and a mailbox being made is none the server has
/// to be gone, so a code saying a mailbox is not there is about a name it will not make one under.
/// A refusal with no code, or one in none of the lists, is one asking again will not change: a name
/// the server cannot take, a change it does not permit. One for a moment is a change the server did
/// not make now, and the person is told to ask again in a moment as for one whose answer was lost.
fn refusal_of_a_change(said: Option<&str>, asked: Asked) -> MailboxChangeError {
    if asked != Asked::Deleting && opens_with(said, &TAKEN) {
        MailboxChangeError::Taken
    } else if asked == Asked::Deleting && opens_with(said, &HOLDS_OTHERS) {
        MailboxChangeError::HoldsOthers
    } else if asked != Asked::Making && opens_with(said, &NOT_THERE) {
        MailboxChangeError::NotThere
    } else if opens_with(said, &NOT_NOW) {
        MailboxChangeError::NotConfirmed
    } else {
        MailboxChangeError::Refused
    }
}
