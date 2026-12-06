//! How a pass reads its folders: one at a time on each conversation it reads over — its own, and
//! where there is room a few opened beside it — every one of them taking the next folder waiting.

use std::sync::{Mutex, MutexGuard, PoisonError};

use super::{
    inbox_changed, AccountPass, BackfillFolder, FetchBodies, OpenedBy, SpentOn, SyncAccount,
    SyncFolder,
};
use crate::ports::account_repository::AccountRepository;
use crate::ports::account_sync::AccountChanged;
use crate::ports::credential::Credential;
use crate::ports::credential_store::CredentialStore;
use crate::ports::mail_index::MailIndex;
use crate::ports::mail_provider::{MailPass, ProviderFactory};
use crate::ports::message_bodies::MessageBodies;
use crate::ports::op_log::OperationLog;
use crate::ports::progress::Progress;
use lyonoyl_domain::account::MailAccount;
use lyonoyl_domain::message::FolderId;

/// How many conversations a pass reads its folders over at most: its own, and three opened beside it
/// where there is room.
///
/// Every command on a conversation waits for its answer, so one conversation reads one folder at a
/// time. Over the development server held a tenth of a second away each way, a first pass over
/// eight folders took 5.6 s on one conversation, 2.6 s on four, and 2.2 s on eight, measured by
/// `first_passes_over_spent_numbers_on_a_slow_server` with this raised to eight for the last, and
/// each wrote the inbox down at 1.2 s: more conversations shorten only what follows the inbox. Not
/// more: a server counts one account's connections, the watch beside the pass is one more, and
/// Dovecot, unless told otherwise, lets one user hold ten from one address. A conversation the
/// server will not take is one fewer, and nothing else.
pub(super) const READING_AT_ONCE: usize = 4;

/// What the conversations reading one pass's folders share: the folders waiting, and what reading
/// them has found so far.
pub(super) struct FoldersToRead {
    /// The folders still to read, in order, each with whether it is being read again.
    pub(super) queue: Mutex<std::collections::VecDeque<(FolderId, bool)>>,
    pub(super) tally: Mutex<Tally>,
    /// The account's inbox, told of the moment it is written down.
    pub(super) inbox: Option<FolderId>,
    /// How many folders are told of with the inbox: every one the listing holds, where the window
    /// has not been told of any.
    pub(super) found: u32,
    /// When the pass began, which the moment the inbox is written down is counted from.
    pub(super) began_pass: std::time::Instant,
}

/// What reading one pass's folders found, put together across the conversations reading them.
#[derive(Default)]
pub(super) struct Tally {
    pub(super) pass: AccountPass,
    /// Folders read to their end, which is what settles a move whose both ends they are.
    pub(super) read_whole: Vec<FolderId>,
    pub(super) a_folder_failed: bool,
    pub(super) a_folder_stopped_short: bool,
    pub(super) spent: SpentOn,
    pub(super) opened: OpenedBy,
    /// How many conversations read folders: the pass's own, and those opened beside it.
    pub(super) readers: u32,
    /// What saying hello cost on the conversations beside the pass's own.
    pub(super) opening_beside: std::time::Duration,
}

/// Which conversation is reading: the pass's own, or one opened beside it.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Reader {
    /// The pass's own, which reads until no folder is left and has the last word on one that fails.
    Own,
    /// One opened beside it, which gives back a folder it could not read and reads no more.
    Beside,
}

/// What is behind `lock`, whether or not a thread panicked holding it: counts and lists, each left
/// whole by every change made to it.
pub(super) fn held<T>(lock: &Mutex<T>) -> MutexGuard<'_, T> {
    lock.lock().unwrap_or_else(PoisonError::into_inner)
}

impl<R, C, F, I, L, B, P> SyncAccount<R, C, F, I, L, B, P>
where
    R: AccountRepository,
    C: CredentialStore,
    F: ProviderFactory,
    I: MailIndex + Clone,
    L: OperationLog,
    B: MessageBodies + Clone,
    P: Progress,
{
    /// Opens a conversation beside the pass's own, where there is room for one, and reads folders on
    /// it until none is left.
    ///
    /// One the server will not take is one conversation fewer and nothing else: whatever it was
    /// turned away for, the pass's own is signed in, so a refusal here says nothing about the
    /// account's password.
    pub(super) fn read_beside(
        &self,
        account_id: &str,
        account: &MailAccount,
        credential: &Credential,
        reading: &FoldersToRead,
    ) {
        // Counted on this thread, where this conversation's sessions are opened and no other's.
        let (opened_before, opening_before) = self.providers.conversations();
        let beside = self.providers.alongside(account, credential);
        let opened = self.providers.conversations().0 - opened_before;

        if let Some(beside) = &beside {
            {
                let mut tally = held(&reading.tally);
                tally.readers += 1;
                // Opened to read folders, and counted with them.
                tally.opened.folders += opened;
            }
            self.read_folders(account_id, &**beside, Reader::Beside, reading, None);
        }

        // Whether or not the server took it, and with every session opened again after a failure.
        held(&reading.tally).opening_beside += self.providers.conversations().1 - opening_before;
    }

    /// Reads `taken`, if a folder was taken for it, and then the folders waiting in `reading`, one
    /// after another on `provider`'s conversation until none is left: what is new in each, one round
    /// further back, and one round of its messages read whole. On a conversation beside the pass's
    /// own, until one of them fails.
    pub(super) fn read_folders(
        &self,
        account_id: &str,
        provider: &dyn MailPass,
        reader: Reader,
        reading: &FoldersToRead,
        mut taken: Option<(FolderId, bool)>,
    ) {
        let mut clock = std::time::Instant::now();
        let took = |clock: &mut std::time::Instant| {
            let now = std::time::Instant::now();
            let spent = now - *clock;
            *clock = now;
            spent
        };

        // Counted on this thread, where this conversation's sessions are opened and no other's.
        let mut mark = self.providers.conversations().0;
        let since_mark = |mark: &mut u64| {
            let now = self.providers.conversations().0;
            let grew = now - *mark;
            *mark = now;
            grew
        };

        loop {
            // Taken, and the line let go of, in one statement: the conversations beside this one
            // take their folders while this one reads.
            let next = taken.take().or_else(|| held(&reading.queue).pop_front());
            let Some((folder, again)) = next else {
                break;
            };

            match SyncFolder::new(provider, self.index.clone()).execute(folder) {
                Ok(outcome) => {
                    let the_inbox = reading.inbox == Some(folder);
                    let mut tally = held(&reading.tally);

                    // Read to its end, or only as far as one window of new mail. A folder that
                    // stopped short may hold, past where it stopped, exactly the message another
                    // folder just gave up: filed into it a moment ago, it has the newest number
                    // there is.
                    match outcome.stopped_short {
                        false => tally.read_whole.push(folder),
                        true => tally.a_folder_stopped_short = true,
                    }
                    tally.pass.arrived += outcome.summary.added as u32;
                    tally.pass.updated += outcome.summary.updated as u32;
                    tally.pass.removed += outcome.summary.removed as u32;

                    // Only the inbox's unseen mail is news.
                    if the_inbox {
                        tally.pass.unseen_in_inbox += outcome.unseen_arrivals;
                    }

                    tally.opened.folders += since_mark(&mut mark);
                    drop(tally);

                    // The folder's UID space was thrown away and read again, so every position in
                    // it now names a different message. Anything waiting to be carried out there
                    // has to be found again before it is, and skipping that is how a deferred
                    // `\Deleted` lands on a stranger's message.
                    //
                    // A failure here is not a reason to abandon the pass — the mail is already
                    // applied — but it is a reason not to carry anything out, and the operations
                    // stay `pending` only until the next pass moves them.
                    if outcome.resynced {
                        let to_find_again = self
                            .operations
                            .folder_reset(account_id, folder)
                            .unwrap_or(0) as u32;
                        let mut tally = held(&reading.tally);
                        tally.pass.folders_reset += 1;
                        tally.pass.operations_to_reresolve += to_find_again;
                    } else if !outcome.stopped_short {
                        // A pass that read the folder to its end without throwing its numbering
                        // away has just written where every message is. That is what anything sent
                        // back to be found again was waiting for, and nothing else was ever going
                        // to say so. One that stopped short has not: let go now, an instruction
                        // about a message past where it stopped finds no message and stops.
                        let let_go = self
                            .operations
                            .folder_found(account_id, folder)
                            .unwrap_or(0) as u32;
                        held(&reading.tally).pass.operations_found += let_go;
                    }

                    // Said the moment the inbox is written down, before its older mail, its
                    // messages read whole and every other folder: mail a server has just said
                    // arrived is on screen when the inbox is written rather than when the pass
                    // ends.
                    if the_inbox {
                        held(&reading.tally).pass.inbox_written =
                            Some(reading.began_pass.elapsed());
                        self.progress.inbox_read(
                            account_id,
                            AccountChanged {
                                folders: reading.found,
                                ..inbox_changed(&outcome)
                            },
                        );
                    }
                }
                // A conversation beside the pass gives back a folder it could not read, and reads no
                // more: what failed may be the conversation rather than the folder, and one that
                // broke fails at once, so it would take folder after folder while the others read
                // theirs, twice each, and every one would be a folder that failed. Whichever
                // conversation is free reads it again, and only the pass's own says it failed.
                Err(_) if reader == Reader::Beside => {
                    let mut tally = held(&reading.tally);
                    if !again {
                        tally.pass.folders_read_again += 1;
                    }
                    tally.spent.folders += took(&mut clock);
                    tally.opened.folders += since_mark(&mut mark);
                    drop(tally);
                    held(&reading.queue).push_back((folder, true));
                    return;
                }
                Err(_) if !again => {
                    held(&reading.tally).pass.folders_read_again += 1;
                    held(&reading.queue).push_back((folder, true));
                    continue;
                }
                Err(_) => {
                    {
                        let mut tally = held(&reading.tally);
                        tally.pass.folders_failed += 1;
                        tally.a_folder_failed = true;
                    }
                    // A folder whose last pass stopped short has not been seen to its end, and
                    // failing now it is still unseen: what another device filed into it past the
                    // window may be what lost its last copy, and nothing is forgotten while it may
                    // be. Once, and said so in the index — a folder that then fails on every pass
                    // must not keep every message the account ever deleted.
                    if self
                        .index
                        .folder_state(folder)
                        .is_ok_and(|state| state.stopped_short)
                    {
                        held(&reading.tally).a_folder_stopped_short = true;
                        let _ = self.index.forget_it_stopped_short(folder);
                    }
                    // A folder this pass could not read is a folder it is finished with. Left
                    // uncounted, `folders_done` can never reach `folders`, and an account holding
                    // one mailbox its server refuses draws a bar that stops short of full and
                    // stays there for every round it ever runs.
                    self.progress.folder_read(account_id);
                    continue;
                }
            }

            // The forward pass ends here, and so does its share of the clock. Without this mark
            // every phase below is stamped with the one before it: the reading of whole messages
            // is recorded as backfill, and the bodies figure is about zero on every pass there is.
            let forward = took(&mut clock);

            // One round of older mail per folder per pass. Reading a whole mailbox in one go would
            // hold everything else for as long as the mailbox is large.
            let older = BackfillFolder::new(provider, self.index.clone()).execute(folder);
            let backfill = took(&mut clock);
            let opened_backfill = since_mark(&mut mark);

            // One round of reading messages whole. What the pass above brought is a description of
            // each message and its opening; this is the message. Last of the three because it is
            // the one nothing waits for: mail that has arrived is on the screen either way, and
            // this is what makes it open without a network and findable by what it says.
            let whole =
                FetchBodies::new(provider, self.index.clone(), self.bodies.clone()).execute(folder);
            let bodies = took(&mut clock);
            let opened_bodies = since_mark(&mut mark);

            {
                let mut tally = held(&reading.tally);
                tally.spent.folders += forward;
                match older {
                    Ok(round) => {
                        tally.pass.arrived += round.summary.added as u32;
                        if !round.complete {
                            tally.pass.folders_incomplete += 1;
                        }
                    }
                    Err(_) => tally.pass.folders_failed += 1,
                }
                tally.spent.backfill += backfill;
                tally.opened.backfill += opened_backfill;
                match whole {
                    Ok(round) => {
                        tally.pass.bodies_read += round.fetched;
                        // Counted too. A pass that tried fifty times and got nothing looked
                        // exactly like a pass that had nothing to try, and the two are opposite
                        // things: one is a quiet account, the other is fifty conversations with a
                        // server that ended in nothing.
                        tally.pass.bodies_failed += round.failed;
                        if !round.complete {
                            tally.pass.folders_incomplete += 1;
                        }
                    }
                    Err(_) => tally.pass.folders_failed += 1,
                }
                tally.spent.bodies += bodies;
                tally.opened.bodies += opened_bodies;
            }

            // One more done, said as it happens. Folders finish one after another while nine
            // accounts read at once, so this is the only thing in a round that moves steadily —
            // counted by mailbox, "how far" is nought for five seconds and then everything.
            self.progress.folder_read(account_id);
        }
    }
}
