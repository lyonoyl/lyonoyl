//! Emptying the queue: telling the server what a person asked for.
//!
//! The order here is the whole of the rule in one function. An instruction names a message and a
//! folder; where that message actually sits is looked up **now**, from what the last pass stored,
//! and used once. A position resolved yesterday, or written into the instruction when it was
//! asked for, would after a renumbering name a different message — and a `\Deleted` on the wrong
//! message is damage on the server, which nothing here can undo.
//!
//! A message that cannot be found is not resolved to the nearest one and not quietly dropped: the
//! instruction stops and is shown to the person, because only they can decide what it now means.

use crate::application::error::UseCaseError;
use crate::ports::mail_actions::{Acting, MailActionError, MailActions, Moving, ServerAction};
use crate::ports::op_log::{OperationId, OperationLog, OperationLogError, RecordedOperation};
use crate::ports::placement::{Placements, Position};
use lyonoyl_domain::folder::FolderRole;
use lyonoyl_domain::message::{Flags, FolderId};
use lyonoyl_domain::operation::{
    after_attempt, after_refusal, delete_mechanism, retry_after, when_the_message_cannot_be_found,
    Attempt, DeleteMechanism, OperationKind, OperationState, Stopped,
};

/// How many instructions one round carries out.
///
/// A round is a burst of requests to one server, and the queue is emptied a round at a time so a
/// morning of clicking does not become one enormous conversation that either finishes or fails
/// whole. Small enough to interleave with reading mail, large enough that a queue of a few dozen
/// clears in a pass or two.
pub const ROUND: usize = 20;

/// What one round did.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct Applied {
    pub carried_out: u32,
    /// Left for later: the server could not be reached, or would not do it now.
    pub deferred: u32,
    /// Stopped and shown to the person: it cannot be done at all.
    pub conflicted: u32,
    /// Refused and let go: a change of flags the server would not make, which leaves the message
    /// with the flags the server holds.
    pub let_go: u32,
    /// Of what was carried out, how many moved a message or took it away.
    ///
    /// The ones a pass has to read back: the index still has each of them where it was, and only
    /// the server can say what number it has where it went.
    pub relocated: u32,
    /// How many instructions this round was handed, which is how the caller knows whether there
    /// may be more behind them.
    pub handed: u32,
    /// The round stopped before the queue did: the server could not be reached, or stopped
    /// answering. What it had not come to yet was given back untouched, and there is no point
    /// asking again until something has changed.
    pub stopped_short: bool,
}

impl Applied {
    /// Whether there may be more due than one round carries, and it is worth another round now.
    pub fn more(&self) -> bool {
        !self.stopped_short && self.handed as usize >= ROUND
    }
}

/// What became of one instruction, as far as the queue is concerned.
#[derive(Debug, Clone, Copy)]
enum Answer {
    /// It was tried, and this is what it became.
    Became(OperationState, Option<Stopped>),
    /// The server refused it, `untouched` when it did none of it. What a refusal becomes is the
    /// domain's (`after_refusal`): a filing stops, and a change of flags is let go. A filing
    /// refused untouched the first time the server heard of it is written down as never told, so
    /// that asked again, a message gone from its folder is not taken for it carried out.
    Refused { untouched: bool },
    /// The server heard it and answered "not now", or stopped answering altogether. Written down
    /// as waiting, and nothing more is said to the server this round: whatever the reason, the
    /// next instruction would meet it too.
    NotNow,
    /// It was taken back between being handed out and being told. The server heard nothing, and
    /// there is nothing to write down.
    Withdrawn,
    /// The server could not be reached at all, so nothing was said about this one or any after it.
    Unreachable,
}

/// The conversation a round acts in, opened by the first instruction that needs one.
///
/// Opened late on purpose: a round whose every instruction is settled without the server — a
/// message that is not there any more, a folder that went — never connects at all.
type Conversation<'a> = Option<Box<dyn Acting + 'a>>;

/// What instructions are told to the server as, when several are told as one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Together {
    /// Removed for good.
    Erase,
    /// Moved to this folder, the server hearing of it for the first time.
    MoveTo(FolderId),
    /// Given this change of flags, however often the server heard of it before: told again, it
    /// changes nothing.
    Flags { add: Flags, remove: Flags },
}

/// What a telling of several says to the server: what they are told together as, with the folder
/// a move goes to looked up.
enum Telling {
    Erase,
    MoveTo(String),
    Flags { add: Flags, remove: Flags },
}

/// Where the message an instruction names sits now, or what the instruction is without asking the
/// server where.
enum Found {
    At(Position),
    Settled(Answer),
}

pub struct ApplyOperations<L, P, A>
where
    L: OperationLog,
    P: Placements,
    A: MailActions,
{
    operations: L,
    placements: P,
    actions: A,
}

impl<L, P, A> ApplyOperations<L, P, A>
where
    L: OperationLog,
    P: Placements,
    A: MailActions,
{
    pub fn new(operations: L, placements: P, actions: A) -> Self {
        Self {
            operations,
            placements,
            actions,
        }
    }

    /// `number` is what the index knows the account by, which is how a folder is found by what it
    /// is for.
    ///
    /// One round is up to [`ROUND`] instructions, asked for again until that many have been handed
    /// out or nothing more is due: the queue hands out only the first of each message's line, and
    /// what was behind one carried out a moment ago is due now, in the same round, down the same
    /// conversation.
    ///
    /// Messages removed for good from one folder are told together, at the first of them, and so are
    /// messages moved from one folder to one other the first time the server hears of it, and
    /// messages in one folder given the same change of flags; each of the others is written down at
    /// its own turn with the answer the server gave them all.
    pub fn execute(&self, account_id: &str, number: i64) -> Result<Applied, UseCaseError> {
        let mut applied = Applied::default();
        let mut conversation: Conversation<'_> = None;

        'round: while (applied.handed as usize) < ROUND {
            let batch = self
                .operations
                .due(account_id, ROUND - applied.handed as usize)?;
            if batch.is_empty() {
                break;
            }

            // Told together with one before them, and answered with it.
            let mut answered: Vec<(OperationId, Answer)> = Vec::new();
            // The server said "not now": nothing more is told this round, and what was not told
            // with the one it said it about is given back.
            let mut halted = false;
            let mut untold: Vec<OperationId> = Vec::new();

            for (at, waiting) in batch.iter().enumerate() {
                let ahead = answered
                    .iter()
                    .position(|(id, _)| *id == waiting.id)
                    .map(|found| answered.swap_remove(found).1);
                let answer = match ahead {
                    Some(answer) => answer,
                    None if halted => {
                        untold.push(waiting.id);
                        continue;
                    }
                    None => match self.together(number, waiting)? {
                        Some(how) => {
                            let rest = batch[at + 1..]
                                .iter()
                                .filter(|one| answered.iter().all(|(id, _)| *id != one.id));
                            let (answer, others) = self.tell_together(
                                account_id,
                                number,
                                waiting,
                                how,
                                rest,
                                &mut conversation,
                            )?;
                            answered.extend(others);
                            answer
                        }
                        None => self.carry_out(account_id, number, waiting, &mut conversation)?,
                    },
                };

                let (became, stopped) = match answer {
                    Answer::Withdrawn => {
                        applied.handed += 1;
                        continue;
                    }
                    // Nothing was said about this one or anything after it, so none of them is
                    // any further along — and none is counted against, or they would come back
                    // from a morning offline to an hour's wait each.
                    Answer::Unreachable => {
                        let untouched: Vec<_> = batch[at..].iter().map(|one| one.id).collect();
                        self.operations.release(&untouched)?;
                        applied.stopped_short = true;
                        break 'round;
                    }
                    Answer::NotNow => (OperationState::Pending, None),
                    Answer::Became(became, stopped) => (became, stopped),
                    Answer::Refused { .. } => match after_refusal(waiting.operation.kind) {
                        Some(became) => (became, Some(Stopped::TheServerRefused)),
                        // Nothing was written onto the message, so it keeps what the server
                        // holds. Gone with its account in the meantime, there is nothing left to
                        // let go, which is not a reason to stop the round.
                        None => {
                            applied.handed += 1;
                            applied.let_go += 1;
                            match self.operations.let_go(waiting.id) {
                                Ok(()) | Err(OperationLogError::ChangedUnderneath) => {}
                                Err(error) => return Err(error.into()),
                            }
                            continue;
                        }
                    },
                };

                applied.handed += 1;
                match became {
                    OperationState::Done => {
                        applied.carried_out += 1;
                        if !matches!(waiting.operation.kind, OperationKind::SetFlags { .. }) {
                            applied.relocated += 1;
                        }
                    }
                    OperationState::Conflicted => applied.conflicted += 1,
                    _ => applied.deferred += 1,
                }

                // Written down whatever happened. An instruction whose outcome is not recorded is
                // one the next round asks the server to do again.
                match self.operations.attempted(
                    waiting.id,
                    became,
                    stopped,
                    retry_after(waiting.attempts),
                ) {
                    Ok(()) => {
                        // Refused outright the first time the server heard of it: nothing of it
                        // was done. Told before, the earlier telling may have been carried out
                        // before its answer was lost, and it stays told.
                        if matches!(answer, Answer::Refused { untouched: true })
                            && !waiting.already_told
                        {
                            match self.operations.refused_untouched(waiting.id) {
                                Ok(()) | Err(OperationLogError::ChangedUnderneath) => {}
                                Err(error) => return Err(error.into()),
                            }
                        }
                    }
                    // Taken back while it was being decided about, or gone with its account.
                    // Nothing is left to say it on, and that is not a reason to stop the round.
                    Err(OperationLogError::ChangedUnderneath) => {}
                    Err(error) => return Err(error.into()),
                }

                halted |= matches!(answer, Answer::NotNow);
            }

            if halted {
                self.operations.release(&untold)?;
                applied.stopped_short = true;
                break 'round;
            }
        }

        Ok(applied)
    }

    /// What an instruction is told to the server with others as, if anything, decided against the
    /// account as it is now, as carrying it out decides.
    ///
    /// A move told before goes alone: it asks the destination for the copy the earlier telling may
    /// have left, and that question is about one message.
    fn together(
        &self,
        number: i64,
        waiting: &RecordedOperation,
    ) -> Result<Option<Together>, UseCaseError> {
        let going_to = match waiting.operation.kind {
            OperationKind::MoveTo { folder } => folder,
            OperationKind::Delete { intent } => {
                let trash = self.placements.folder_for(number, FolderRole::Trash)?;
                match delete_mechanism(intent, trash) {
                    Some(DeleteMechanism::MarkAndExpunge) => return Ok(Some(Together::Erase)),
                    Some(DeleteMechanism::MoveTo(folder)) => folder,
                    None => return Ok(None),
                }
            }
            OperationKind::SetFlags { add, remove } => {
                return Ok(Some(Together::Flags { add, remove }));
            }
        };

        Ok((!waiting.already_told).then_some(Together::MoveTo(going_to)))
    }

    /// Tells `first` together with every other in `rest` told the same way from the same mailbox,
    /// under the same generation: one command for all of them, rather than three or four for each.
    /// Answers with what `first` became and what each of the others did, which is the same answer
    /// for all that were told, but for a change of flags the index will not take onto one of them.
    ///
    /// Each is looked up now and used once, as one told alone is. One found nowhere, or in another
    /// mailbox, is left for its own turn: settled then as it would be alone, or told with the
    /// others in that mailbox.
    fn tell_together<'a, 'r>(
        &'a self,
        account_id: &str,
        number: i64,
        first: &RecordedOperation,
        how: Together,
        rest: impl Iterator<Item = &'r RecordedOperation>,
        conversation: &mut Conversation<'a>,
    ) -> Result<(Answer, Vec<(OperationId, Answer)>), UseCaseError> {
        let at = match self.found(account_id, number, first, conversation)? {
            Found::At(position) => position,
            Found::Settled(answer) => return Ok((answer, Vec::new())),
        };

        // A folder to move to that is no longer on this device stops the first as it would stop it
        // alone, and each of the others meets it at its own turn.
        let telling = match how {
            Together::Erase => Telling::Erase,
            Together::Flags { add, remove } => Telling::Flags { add, remove },
            Together::MoveTo(folder) => match self.placements.mailbox_of(folder)? {
                Some(destination) => Telling::MoveTo(destination),
                None => {
                    let stopped =
                        Answer::Became(OperationState::Conflicted, Some(Stopped::FolderIsNotThere));
                    return Ok((stopped, Vec::new()));
                }
            },
        };

        // None of the others goes ahead of an instruction about its own message that is left out of
        // this telling: a message marked read and then filed would be filed first, and the mark
        // sent after it to the folder it left.
        let mut left_out = Vec::new();
        let mut together = vec![(first.id, first.operation.target.folder, at.uid)];
        for one in rest {
            let message = one.operation.target.message;
            if !left_out.contains(&message) && self.together(number, one)? == Some(how) {
                if let Found::At(there) = self.found(account_id, number, one, conversation)? {
                    if there.mailbox == at.mailbox && there.uid_validity == at.uid_validity {
                        together.push((one.id, one.operation.target.folder, there.uid));
                        continue;
                    }
                }
            }
            left_out.push(message);
        }

        // The conversation before the notes that the server is being told, as for one alone. Not
        // reached, nothing is said about any of them, and the round gives them all back.
        let Some(acting) = self.reached(conversation) else {
            return Ok((Answer::Unreachable, Vec::new()));
        };

        // Each written down before the server hears anything; one taken back since it was handed
        // out is told nothing, and the rest go without it.
        let mut withdrawn = Vec::new();
        let mut uids = Vec::new();
        for (id, _, uid) in &together {
            match self.operations.about_to_tell(*id) {
                Ok(()) => uids.push(*uid),
                Err(OperationLogError::ChangedUnderneath) => withdrawn.push(*id),
                Err(error) => return Err(error.into()),
            }
        }

        // A server may refuse a `MOVE` of several part way through, the ones it moved gone from
        // where they were (RFC 6851, section 3.3). Refused untouched all the same: a pass finds those
        // where they went, and a refusal said to be part way would keep every one of them from
        // being taken back.
        let told = match uids.is_empty() {
            true => Answer::Withdrawn,
            false => heard(acting.carry_out(match &telling {
                Telling::Erase => ServerAction::Erase {
                    mailbox: &at.mailbox,
                    uids: &uids,
                    uid_validity: at.uid_validity,
                },
                Telling::MoveTo(destination) => ServerAction::MoveTo {
                    mailbox: &at.mailbox,
                    uid_validity: at.uid_validity,
                    destination,
                    moving: Moving::Together(&uids),
                },
                Telling::Flags { add, remove } => ServerAction::SetFlags {
                    mailbox: &at.mailbox,
                    uids: &uids,
                    uid_validity: at.uid_validity,
                    add: *add,
                    remove: *remove,
                },
            })),
        };

        // A change of flags the server took is written onto each copy now, before any of them is
        // written off, as for one told alone.
        let mut answers = Vec::with_capacity(together.len());
        for (id, folder, uid) in together {
            let answer = match (withdrawn.contains(&id), &telling) {
                (true, _) => Answer::Withdrawn,
                (false, Telling::Flags { add, remove }) => {
                    let copy = Position {
                        mailbox: at.mailbox.clone(),
                        uid,
                        uid_validity: at.uid_validity,
                    };
                    self.confirmed(folder, &copy, *add, *remove, told)
                }
                (false, _) => told,
            };
            answers.push((id, answer));
        }
        let (_, answer) = answers.remove(0);
        Ok((answer, answers))
    }

    /// What a change of flags the server was told became, once the index holds what it said `OK` to.
    ///
    /// What the server said `OK` to is what it now holds, so it is written onto the copy before the
    /// instruction is written off. The other order leaves a moment where neither the queue nor the
    /// index says the message was read.
    ///
    /// An index that will not take it leaves the instruction waiting: telling a server the same flag
    /// twice is harmless, and a flag the index never learns is one the next pass may never read
    /// again.
    fn confirmed(
        &self,
        folder: FolderId,
        copy: &Position,
        add: Flags,
        remove: Flags,
        told: Answer,
    ) -> Answer {
        match told {
            Answer::Became(OperationState::Done, _)
                if self
                    .placements
                    .confirmed_flags(folder, copy, add, remove)
                    .is_err() =>
            {
                Answer::Became(OperationState::Pending, None)
            }
            other => other,
        }
    }

    /// Resolves one instruction and tells the server, answering with what it has become.
    fn carry_out<'a>(
        &'a self,
        account_id: &str,
        number: i64,
        waiting: &RecordedOperation,
        conversation: &mut Conversation<'a>,
    ) -> Result<Answer, UseCaseError> {
        let target = waiting.operation.target;
        let position = match self.found(account_id, number, waiting, conversation)? {
            Found::At(position) => position,
            Found::Settled(answer) => return Ok(answer),
        };

        let Position {
            mailbox,
            uid,
            uid_validity,
        } = &position;

        match waiting.operation.kind {
            // Handed out, a change of flags goes with the others alike (`tell_together`); told alone,
            // it is the same telling for one.
            OperationKind::SetFlags { add, remove } => {
                let outcome = self.tell(
                    conversation,
                    waiting.id,
                    ServerAction::SetFlags {
                        mailbox,
                        uids: std::slice::from_ref(uid),
                        uid_validity: *uid_validity,
                        add,
                        remove,
                    },
                )?;

                Ok(self.confirmed(target.folder, &position, add, remove, outcome))
            }

            OperationKind::MoveTo { folder } => {
                let Some(destination) = self.placements.mailbox_of(folder)? else {
                    // The folder it was to be filed in is not on this device any more. Nothing to
                    // guess at: the person is shown it.
                    return Ok(Answer::Became(
                        OperationState::Conflicted,
                        Some(Stopped::FolderIsNotThere),
                    ));
                };

                // A move the server is hearing of for the first time goes with the others to the same
                // folder (`tell_together`); one that comes here was told before.
                let named = self.earlier_copy(waiting)?;
                self.tell(
                    conversation,
                    waiting.id,
                    ServerAction::MoveTo {
                        mailbox,
                        uid_validity: *uid_validity,
                        destination: &destination,
                        moving: Moving::Again {
                            uid: *uid,
                            earlier_copy_named: named.as_deref(),
                        },
                    },
                )
            }

            OperationKind::Delete { intent } => {
                let trash = self.placements.folder_for(number, FolderRole::Trash)?;

                // Decided against the account as it is now, not as it was when the person asked.
                // An account that has since lost its trash folder must not have "delete" quietly
                // become "delete for good".
                let Some(mechanism) = delete_mechanism(intent, trash) else {
                    return Ok(Answer::Became(
                        OperationState::Conflicted,
                        Some(Stopped::NowhereToKeepDeletedMail),
                    ));
                };

                match mechanism {
                    DeleteMechanism::MoveTo(folder) => {
                        let Some(destination) = self.placements.mailbox_of(folder)? else {
                            return Ok(Answer::Became(
                                OperationState::Conflicted,
                                Some(Stopped::FolderIsNotThere),
                            ));
                        };

                        let named = self.earlier_copy(waiting)?;
                        self.tell(
                            conversation,
                            waiting.id,
                            ServerAction::MoveTo {
                                mailbox,
                                uid_validity: *uid_validity,
                                destination: &destination,
                                moving: Moving::Again {
                                    uid: *uid,
                                    earlier_copy_named: named.as_deref(),
                                },
                            },
                        )
                    }
                    DeleteMechanism::MarkAndExpunge => self.tell(
                        conversation,
                        waiting.id,
                        ServerAction::Erase {
                            mailbox,
                            uids: std::slice::from_ref(uid),
                            uid_validity: *uid_validity,
                        },
                    ),
                }
            }
        }
    }

    /// Where the message an instruction names sits, looked up now, or what the instruction is when
    /// it sits nowhere this device knows of.
    fn found<'a>(
        &'a self,
        account_id: &str,
        number: i64,
        waiting: &RecordedOperation,
        conversation: &mut Conversation<'a>,
    ) -> Result<Found, UseCaseError> {
        let target = waiting.operation.target;

        // Looked up now, used once. This is the line the whole design is built around.
        let Some(position) = self
            .placements
            .where_it_sits(target.folder, target.message)?
        else {
            // Not where the instruction expects it, and what that means depends on whether the
            // server has already been told. Already told, of a folder this device still has: this
            // is what carrying it out looks like from here, and the run that stopped before writing
            // the outcome down is why nothing says so. Calling that a conflict tells a person their
            // instruction failed when it is the one thing that certainly happened.
            //
            // Of a folder gone from this device, it says nothing: the folder went with every copy
            // it held, whether or not the message had left it first.
            if waiting.already_told {
                if self.placements.mailbox_of(target.folder)?.is_some() {
                    return Ok(Found::Settled(Answer::Became(OperationState::Done, None)));
                }
                return Ok(Found::Settled(self.where_it_went(
                    number,
                    waiting,
                    conversation,
                )?));
            }

            // Never told, and this device moved it a moment ago: the server has it wherever the
            // earlier instruction sent it, and the index has not read that back yet. It waits for
            // the pass that does, which is what finding it again means. (Nothing still waiting
            // about the same message can be the reason: the queue hands out nothing behind it.)
            if self.operations.owes_a_read(account_id, target.message)? {
                return Ok(Found::Settled(Answer::Became(
                    OperationState::NeedsReresolve,
                    None,
                )));
            }

            // Never told, and nothing here moved it: somebody else did, and only a person can
            // decide what that means.
            return Ok(Found::Settled(Answer::Became(
                when_the_message_cannot_be_found(),
                Some(Stopped::MessageIsNotThere),
            )));
        };

        Ok(Found::At(position))
    }

    /// What became of an instruction told before, once the folder it was told about is gone from
    /// this device: deleted on the server, or renamed there with the message still in it if the
    /// telling never arrived.
    ///
    /// A move, and a delete that puts the message where deleted mail is kept, is looked for where it
    /// was going, by the name the message carries: found there, it is done. Not found, or not to be
    /// looked for, the person is shown it. Anything else has nowhere to be looked for, and the
    /// server was told.
    fn where_it_went<'a>(
        &'a self,
        number: i64,
        waiting: &RecordedOperation,
        conversation: &mut Conversation<'a>,
    ) -> Result<Answer, UseCaseError> {
        let destination = match waiting.operation.kind {
            OperationKind::MoveTo { folder } => Some(folder),
            OperationKind::Delete { intent } => {
                match delete_mechanism(
                    intent,
                    self.placements.folder_for(number, FolderRole::Trash)?,
                ) {
                    Some(DeleteMechanism::MoveTo(folder)) => Some(folder),
                    Some(DeleteMechanism::MarkAndExpunge) | None => None,
                }
            }
            OperationKind::SetFlags { .. } => None,
        };
        let Some(destination) = destination else {
            return Ok(Answer::Became(OperationState::Done, None));
        };

        let not_there =
            Answer::Became(OperationState::Conflicted, Some(Stopped::MessageIsNotThere));
        let (Some(mailbox), Some(named)) = (
            self.placements.mailbox_of(destination)?,
            self.placements.name_of(waiting.operation.target.message)?,
        ) else {
            return Ok(not_there);
        };

        let Some(acting) = self.reached(conversation) else {
            return Ok(Answer::Unreachable);
        };
        Ok(match acting.holds(&mailbox, &named) {
            Ok(true) => Answer::Became(OperationState::Done, None),
            Ok(false) | Err(MailActionError::Refused | MailActionError::RefusedPartWay) => {
                not_there
            }
            Err(MailActionError::NotNow | MailActionError::FolderRenumbered) => Answer::NotNow,
        })
    }

    /// The conversation this round acts in, reached the first time it is needed; nothing when the
    /// server cannot be reached.
    fn reached<'a, 'c>(
        &'a self,
        conversation: &'c mut Conversation<'a>,
    ) -> Option<&'c mut Box<dyn Acting + 'a>> {
        if conversation.is_none() {
            *conversation = Some(self.actions.reach().ok()?);
        }
        conversation.as_mut()
    }

    /// For a move the server was told of before, the name its copy would carry, which the server is
    /// asked for in the destination before a second copy is made. Nothing for one told for the
    /// first time: the destination has no copy of this move to find.
    fn earlier_copy(&self, waiting: &RecordedOperation) -> Result<Option<String>, UseCaseError> {
        if !waiting.already_told {
            return Ok(None);
        }

        Ok(self.placements.name_of(waiting.operation.target.message)?)
    }

    fn tell<'a>(
        &'a self,
        conversation: &mut Conversation<'a>,
        id: OperationId,
        action: ServerAction<'_>,
    ) -> Result<Answer, UseCaseError> {
        // The conversation before the note that the server is being told. Written down first, an
        // instruction the server never heard would count as sent — and something sent can no
        // longer be taken back or folded, so an undo pressed offline would have to wait for the
        // network to carry out the very thing it undoes.
        let Some(acting) = self.reached(conversation) else {
            return Ok(Answer::Unreachable);
        };

        // Written down before the server hears anything, and committed on its own. Recorded after
        // the telling it would say nothing about the run that stopped in between, which is the
        // only run it exists for.
        //
        // Refused when the instruction was taken back since it was handed out. The server is then
        // told nothing: the person undid it, and a server told anyway would carry it out.
        match self.operations.about_to_tell(id) {
            Ok(()) => {}
            Err(OperationLogError::ChangedUnderneath) => return Ok(Answer::Withdrawn),
            Err(error) => return Err(error.into()),
        }

        Ok(heard(acting.carry_out(action)))
    }
}

/// What the server's answer to a telling makes of the instruction told, or of each one told with it.
fn heard(answer: Result<(), MailActionError>) -> Answer {
    let outcome = match answer {
        Ok(()) => Attempt::Carried,
        Err(MailActionError::NotNow) => return Answer::NotNow,
        Err(MailActionError::Refused) => return Answer::Refused { untouched: true },
        // Refused once part of it was done—a move's copy stands where it was going—which is not
        // taken away as if nothing happened.
        Err(MailActionError::RefusedPartWay) => return Answer::Refused { untouched: false },
        // The address is stale, not the instruction. A pass over that folder rewrites what this
        // was resolved against, and the same instruction then addresses the message it was always
        // about. Showing a person a conflict here would be showing them ours.
        Err(MailActionError::FolderRenumbered) => Attempt::NotNow,
    };

    // No reason to give: "not now" is our problem rather than the person's, and "done" has nothing
    // to explain.
    Answer::Became(after_attempt(outcome), None)
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;
    use std::time::Duration;

    use super::*;
    use crate::ports::op_log::OperationId;
    use lyonoyl_domain::message::{Flags, FolderId, MessageId, Uid, UidValidity};
    use lyonoyl_domain::operation::{DeleteIntent, MailOperation, OperationTarget};

    fn folder(value: u64) -> FolderId {
        FolderId::new(value).expect("non-zero")
    }

    /// The generation every placement in these tests was taken under.
    fn generation() -> UidValidity {
        UidValidity::new(7).expect("non-zero")
    }

    fn target(message: u64, in_folder: u64) -> OperationTarget {
        OperationTarget::new(
            MessageId::new(message).expect("non-zero"),
            folder(in_folder),
        )
    }

    fn waiting(kind: OperationKind, attempts: u32) -> RecordedOperation {
        RecordedOperation {
            id: OperationId(1),
            operation: MailOperation::asked(target(1, 1), kind).expect("a change was asked for"),
            attempts,
            stopped: None,
            already_told: false,
        }
    }

    /// The same, for a queue holding several: each under a number of its own, about a message of
    /// its own.
    fn numbered(id: i64, kind: OperationKind) -> RecordedOperation {
        RecordedOperation {
            id: OperationId(id),
            operation: MailOperation::asked(target(id as u64, 1), kind)
                .expect("a change was asked for"),
            attempts: 0,
            stopped: None,
            already_told: false,
        }
    }

    /// One the server has already been told about, and whose outcome was never written down.
    fn already_told(kind: OperationKind) -> RecordedOperation {
        RecordedOperation {
            already_told: true,
            ..waiting(kind, 1)
        }
    }

    fn read() -> OperationKind {
        OperationKind::SetFlags {
            add: Flags::SEEN,
            remove: Flags::NONE,
        }
    }

    fn filed() -> OperationKind {
        OperationKind::MoveTo { folder: folder(2) }
    }

    fn thrown_away() -> OperationKind {
        OperationKind::Delete {
            intent: DeleteIntent::Permanently,
        }
    }

    /// One outcome as the queue was told about it.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    struct Outcome {
        id: OperationId,
        became: OperationState,
        stopped: Option<Stopped>,
        retry: Duration,
    }

    /// A queue holding whatever the test put in it, remembering every outcome written down.
    ///
    /// Each instruction is handed out once, as the real queue's hold makes sure of; what is in
    /// `behind` is handed out by the next asking, as the real queue hands out what waited behind
    /// an instruction carried out a moment ago.
    #[derive(Default)]
    struct Queue {
        holding: Mutex<Vec<RecordedOperation>>,
        behind: Mutex<Vec<RecordedOperation>>,
        released: Mutex<Vec<OperationId>>,
        written: Mutex<Vec<Outcome>>,
        asked_for: Mutex<Vec<usize>>,
        /// What happened and in what order, shared with the server fake so the order between the
        /// two can be asserted rather than assumed.
        happened: std::sync::Arc<Mutex<Vec<&'static str>>>,
        racing: bool,
        /// Whether something this device did to the message is still waiting to be read back.
        owes: bool,
        /// Whether the instruction was taken back after being handed out.
        withdrawn: bool,
        /// Which of several were taken back after being handed out.
        taken_back: Vec<OperationId>,
        /// What was written down as refused with nothing done.
        untouched: Mutex<Vec<OperationId>>,
        /// What was let go, refused.
        let_go_of: Mutex<Vec<OperationId>>,
    }

    impl Queue {
        fn holding(operations: Vec<RecordedOperation>) -> Self {
            Self {
                holding: Mutex::new(operations),
                ..Self::default()
            }
        }

        fn released(&self) -> Vec<OperationId> {
            self.released.lock().expect("test lock").clone()
        }

        fn written(&self) -> Vec<Outcome> {
            self.written.lock().expect("test lock").clone()
        }

        fn outcome(&self) -> Outcome {
            let written = self.written.lock().expect("test lock");
            assert_eq!(written.len(), 1, "expected exactly one outcome");
            written[0]
        }
    }

    impl OperationLog for Queue {
        fn stops(
            &self,
            _: &str,
        ) -> Result<Vec<crate::ports::op_log::Stop>, crate::ports::op_log::OperationLogError>
        {
            unreachable!("carrying out an instruction reads no folder")
        }

        fn clear_stops(
            &self,
            _: &[crate::ports::op_log::OperationId],
        ) -> Result<usize, crate::ports::op_log::OperationLogError> {
            unreachable!("carrying out an instruction reads no folder")
        }

        fn record_folded(
            &self,
            _: &[crate::ports::op_log::Asking],
            _: &crate::ports::op_log::Fold<'_>,
        ) -> Result<crate::ports::op_log::Written, OperationLogError> {
            unreachable!("nothing here writes a press")
        }

        fn cancel(
            &self,
            _account_id: &str,
            _target: OperationTarget,
        ) -> Result<usize, OperationLogError> {
            unreachable!("carrying something out does not take anything back")
        }

        fn try_again(
            &self,
            _account_id: &str,
            _target: OperationTarget,
        ) -> Result<usize, OperationLogError> {
            unreachable!("carrying something out does not put anything back")
        }

        fn give_up(
            &self,
            _account_id: &str,
            _target: OperationTarget,
        ) -> Result<usize, OperationLogError> {
            unreachable!("carrying something out gives nothing up")
        }

        fn due(
            &self,
            _account_id: &str,
            at_most: usize,
        ) -> Result<Vec<RecordedOperation>, OperationLogError> {
            self.asked_for.lock().expect("test lock").push(at_most);
            let handed = std::mem::take(&mut *self.holding.lock().expect("test lock"));
            if handed.is_empty() {
                return Ok(std::mem::take(&mut *self.behind.lock().expect("test lock")));
            }
            Ok(handed)
        }

        fn release(&self, ids: &[OperationId]) -> Result<(), OperationLogError> {
            self.released.lock().expect("test lock").extend(ids);
            Ok(())
        }

        fn refused_untouched(&self, id: OperationId) -> Result<(), OperationLogError> {
            self.happened.lock().expect("test lock").push("untouched");
            self.untouched.lock().expect("test lock").push(id);
            Ok(())
        }

        fn let_go(&self, id: OperationId) -> Result<(), OperationLogError> {
            self.happened.lock().expect("test lock").push("let go");
            self.let_go_of.lock().expect("test lock").push(id);
            Ok(())
        }

        fn about_to_tell(&self, id: OperationId) -> Result<(), OperationLogError> {
            if self.withdrawn || self.taken_back.contains(&id) {
                return Err(OperationLogError::ChangedUnderneath);
            }
            self.happened.lock().expect("test lock").push("warned");
            Ok(())
        }

        fn attempted(
            &self,
            id: OperationId,
            became: OperationState,
            stopped: Option<Stopped>,
            retry: Duration,
        ) -> Result<(), OperationLogError> {
            self.happened
                .lock()
                .expect("test lock")
                .push("written down");
            self.written.lock().expect("test lock").push(Outcome {
                id,
                became,
                stopped,
                retry,
            });

            match self.racing {
                true => Err(OperationLogError::ChangedUnderneath),
                false => Ok(()),
            }
        }

        fn settled_for(
            &self,
            _account_id: &str,
            _target: OperationTarget,
        ) -> Result<Option<RecordedOperation>, OperationLogError> {
            Ok(None)
        }

        fn outstanding_for(
            &self,
            _account_id: &str,
            _target: OperationTarget,
        ) -> Result<Vec<RecordedOperation>, OperationLogError> {
            unreachable!("carrying something out folds nothing")
        }

        fn record(
            &self,
            _account_id: &str,
            _replacing: &[OperationId],
            _operation: Option<MailOperation>,
        ) -> Result<u64, OperationLogError> {
            unreachable!("carrying something out asks for nothing")
        }

        fn folder_reset(
            &self,
            _account_id: &str,
            _folder: FolderId,
        ) -> Result<usize, OperationLogError> {
            unreachable!("carrying something out resets nothing")
        }

        fn folder_found(
            &self,
            _account_id: &str,
            _folder: FolderId,
        ) -> Result<usize, OperationLogError> {
            unreachable!("carrying something out reads no folder")
        }

        fn owed_a_read(
            &self,
            _account_id: &str,
        ) -> Result<Vec<crate::ports::op_log::OwedRead>, OperationLogError> {
            unreachable!("carrying something out reads nothing back")
        }

        fn read_back(&self, _ids: &[OperationId]) -> Result<usize, OperationLogError> {
            unreachable!("carrying something out reads nothing back")
        }

        fn owes_a_read(
            &self,
            _account_id: &str,
            _message: MessageId,
        ) -> Result<bool, OperationLogError> {
            Ok(self.owes)
        }

        fn still_named(
            &self,
            _account_id: &str,
        ) -> Result<Vec<lyonoyl_domain::message::MessageId>, OperationLogError> {
            unreachable!("carrying out an instruction does not sweep the index")
        }

        fn folders_gone(
            &self,
            _account_id: &str,
            _still_there: &[lyonoyl_domain::message::FolderId],
        ) -> Result<usize, OperationLogError> {
            unreachable!("carrying out an instruction reads no folder")
        }
    }

    /// What the index says about where things are.
    struct Index {
        sitting: Option<Position>,
        /// Where each message sits, by its number, when the test places them apart; a message it
        /// does not place sits nowhere.
        placed: Vec<(u64, Position)>,
        names: Vec<(u64, &'static str)>,
        /// The name the message carries in its `Message-ID`.
        named: Option<&'static str>,
        trash: Option<FolderId>,
        /// The flags written back, in the order they were, and on which copy.
        confirmed: Mutex<Vec<(FolderId, Uid, Flags, Flags)>>,
        /// Whether writing them back fails.
        will_not_take_it: bool,
        /// The same list the queue and the server write to, when a test watches the order.
        happened: std::sync::Arc<Mutex<Vec<&'static str>>>,
    }

    impl Default for Index {
        fn default() -> Self {
            Self {
                sitting: Some(Position {
                    mailbox: "INBOX".to_owned(),
                    uid: Uid::new(42).expect("non-zero"),
                    uid_validity: generation(),
                }),
                placed: Vec::new(),
                names: vec![(1, "INBOX"), (2, "Archive"), (4, "Trash")],
                named: Some("one@example.com"),
                trash: Some(folder(4)),
                confirmed: Mutex::new(Vec::new()),
                will_not_take_it: false,
                happened: std::sync::Arc::default(),
            }
        }
    }

    impl Placements for Index {
        fn where_it_sits(
            &self,
            _folder: FolderId,
            message: MessageId,
        ) -> Result<Option<Position>, crate::ports::placement::PlacementError> {
            if !self.placed.is_empty() {
                return Ok(self
                    .placed
                    .iter()
                    .find(|(placed, _)| *placed == message.get())
                    .map(|(_, at)| at.clone()));
            }
            Ok(self.sitting.clone())
        }

        fn mailbox_of(
            &self,
            folder: FolderId,
        ) -> Result<Option<String>, crate::ports::placement::PlacementError> {
            Ok(self
                .names
                .iter()
                .find(|(id, _)| *id == folder.get())
                .map(|(_, name)| (*name).to_owned()))
        }

        fn name_of(
            &self,
            _message: MessageId,
        ) -> Result<Option<String>, crate::ports::placement::PlacementError> {
            Ok(self.named.map(str::to_owned))
        }

        /// Not asked by what these tests drive: a press is what asks a folder's role.
        fn role_of(
            &self,
            _: i64,
            _: FolderId,
        ) -> Result<
            Option<lyonoyl_domain::folder::FolderRole>,
            crate::ports::placement::PlacementError,
        > {
            Ok(None)
        }

        fn folder_for(
            &self,
            _account: i64,
            role: FolderRole,
        ) -> Result<Option<FolderId>, crate::ports::placement::PlacementError> {
            Ok(match role {
                FolderRole::Trash => self.trash,
                _ => None,
            })
        }

        fn confirmed_flags(
            &self,
            folder: FolderId,
            at: &Position,
            add: Flags,
            remove: Flags,
        ) -> Result<bool, crate::ports::placement::PlacementError> {
            if self.will_not_take_it {
                return Err(crate::ports::placement::PlacementError::Unavailable);
            }
            self.happened
                .lock()
                .expect("test lock")
                .push("written back");
            self.confirmed
                .lock()
                .expect("test lock")
                .push((folder, at.uid, add, remove));
            Ok(true)
        }
    }

    /// A server that remembers what it was told, and answers as the test says.
    struct Server {
        told: Mutex<Vec<String>>,
        answer: Result<(), MailActionError>,
        /// The same list the queue writes to, when a test is watching the order.
        happened: std::sync::Arc<Mutex<Vec<&'static str>>>,
        /// How many conversations were opened with it.
        reached: Mutex<usize>,
        /// Whether a conversation can be opened at all.
        out_of_reach: bool,
        /// What it answers when asked whether a mailbox holds a message, and what it was asked.
        holding: Result<bool, MailActionError>,
        asked: Mutex<Vec<String>>,
        /// Answers given in turn, one a telling, before `answer` is given to the rest.
        in_turn: Mutex<std::collections::VecDeque<Result<(), MailActionError>>>,
        /// Each erase it was told, as the mailbox and the numbers it named.
        erased: Mutex<Vec<(String, Vec<u32>)>>,
        /// Each move it was told, as the mailbox, the destination and the numbers it named.
        moved: Mutex<Vec<(String, String, Vec<u32>)>>,
        /// Each change of flags it was told.
        marked: Mutex<Vec<Marking>>,
    }

    impl Default for Server {
        fn default() -> Self {
            Self {
                told: Mutex::new(Vec::new()),
                answer: Ok(()),
                happened: std::sync::Arc::default(),
                reached: Mutex::new(0),
                out_of_reach: false,
                holding: Ok(true),
                asked: Mutex::new(Vec::new()),
                in_turn: Mutex::default(),
                erased: Mutex::new(Vec::new()),
                moved: Mutex::new(Vec::new()),
                marked: Mutex::new(Vec::new()),
            }
        }
    }

    impl Server {
        fn answering(answer: Result<(), MailActionError>) -> Self {
            Self {
                answer,
                ..Self::default()
            }
        }

        fn told(&self) -> Vec<String> {
            self.told.lock().expect("test lock").clone()
        }

        fn reached(&self) -> usize {
            *self.reached.lock().expect("test lock")
        }

        fn asked(&self) -> Vec<String> {
            self.asked.lock().expect("test lock").clone()
        }

        fn erased(&self) -> Vec<(String, Vec<u32>)> {
            self.erased.lock().expect("test lock").clone()
        }

        fn moved(&self) -> Vec<(String, String, Vec<u32>)> {
            self.moved.lock().expect("test lock").clone()
        }

        fn marked(&self) -> Vec<Marking> {
            self.marked.lock().expect("test lock").clone()
        }
    }

    impl MailActions for Server {
        fn reach(&self) -> Result<Box<dyn Acting + '_>, MailActionError> {
            if self.out_of_reach {
                return Err(MailActionError::NotNow);
            }
            self.happened.lock().expect("test lock").push("reached");
            *self.reached.lock().expect("test lock") += 1;
            Ok(Box::new(Talking(self)))
        }
    }

    /// One conversation with the server above.
    struct Talking<'a>(&'a Server);

    impl Acting for Talking<'_> {
        fn carry_out(&mut self, action: ServerAction<'_>) -> Result<(), MailActionError> {
            self.0.happened.lock().expect("test lock").push("told");
            self.0
                .told
                .lock()
                .expect("test lock")
                .push(format!("{action:?}"));
            if let ServerAction::Erase { mailbox, uids, .. } = action {
                self.0.erased.lock().expect("test lock").push((
                    mailbox.to_owned(),
                    uids.iter().map(|uid| uid.get()).collect(),
                ));
            }
            if let ServerAction::MoveTo {
                mailbox,
                destination,
                moving,
                ..
            } = action
            {
                let numbers = match moving {
                    Moving::Together(uids) => uids.iter().map(|uid| uid.get()).collect(),
                    Moving::Again { uid, .. } => vec![uid.get()],
                };
                self.0.moved.lock().expect("test lock").push((
                    mailbox.to_owned(),
                    destination.to_owned(),
                    numbers,
                ));
            }
            if let ServerAction::SetFlags {
                mailbox,
                uids,
                add,
                remove,
                ..
            } = action
            {
                self.0.marked.lock().expect("test lock").push((
                    mailbox.to_owned(),
                    uids.iter().map(|uid| uid.get()).collect(),
                    add,
                    remove,
                ));
            }

            let next = self.0.in_turn.lock().expect("test lock").pop_front();
            next.unwrap_or(self.0.answer)
        }

        fn holds(&mut self, mailbox: &str, named: &str) -> Result<bool, MailActionError> {
            self.0
                .asked
                .lock()
                .expect("test lock")
                .push(format!("{mailbox} {named}"));

            self.0.holding
        }
    }

    fn round(queue: &Queue, index: &Index, server: &Server) -> Applied {
        ApplyOperations::new(queue, index, server)
            .execute("acc-1", 1)
            .expect("the round runs")
    }

    #[test]
    fn a_flag_reaches_the_server_at_the_position_looked_up_now() {
        let queue = Queue::holding(vec![waiting(read(), 0)]);
        let server = Server::default();

        let applied = round(&queue, &Index::default(), &server);

        assert_eq!(applied.carried_out, 1);
        assert_eq!(server.told().len(), 1);
        assert!(server.told()[0].contains("INBOX"), "{:?}", server.told());
        assert!(server.told()[0].contains("42"), "{:?}", server.told());
        assert_eq!(queue.outcome().became, OperationState::Done);
    }

    #[test]
    fn every_instruction_carries_the_generation_its_number_was_taken_under() {
        // A number on its own is not an address. What lets a server refuse to act on a folder that
        // has renumbered is being told which generation the number came from, and it can only be
        // told if the instruction carries it.
        for waiting_for in [
            waiting(read(), 0),
            waiting(filed(), 0),
            waiting(thrown_away(), 0),
        ] {
            let queue = Queue::holding(vec![waiting_for]);
            let server = Server::default();

            round(&queue, &Index::default(), &server);

            assert!(
                server.told()[0].contains("uid_validity"),
                "an instruction reached the server with no generation: {:?}",
                server.told()
            );
        }
    }

    #[test]
    fn a_folder_that_renumbered_is_asked_again_rather_than_shown_as_a_conflict() {
        // Ours to fix, not the person's to look at. The pass that reads the folder rewrites what
        // this was resolved against, and the same instruction then addresses the message it was
        // always about.
        let queue = Queue::holding(vec![waiting(read(), 0)]);
        let server = Server {
            answer: Err(MailActionError::FolderRenumbered),
            ..Server::default()
        };

        let applied = round(&queue, &Index::default(), &server);

        assert_eq!(applied.conflicted, 0, "a stale address is not a conflict");
        assert_eq!(queue.outcome().became, OperationState::Pending);
        assert_eq!(
            queue.outcome().stopped,
            None,
            "nothing to tell a person about an address of ours that went out of date"
        );
    }

    #[test]
    fn the_queue_hears_about_it_before_the_server_does() {
        // The whole of the mechanism is the order. Written after the telling it would say nothing
        // about the run that stopped in between, which is the only run it is for.
        let happened = std::sync::Arc::new(Mutex::new(Vec::new()));
        let queue = Queue {
            happened: happened.clone(),
            ..Queue::holding(vec![waiting(read(), 0)])
        };
        let server = Server {
            happened: happened.clone(),
            ..Server::default()
        };

        round(&queue, &Index::default(), &server);

        assert_eq!(
            *happened.lock().expect("test lock"),
            vec!["reached", "warned", "told", "written down"],
            "the server was told before anything was written down about it, or the instruction \
             was marked sent before there was anybody to send it to"
        );
    }

    #[test]
    fn one_the_server_already_heard_is_done_rather_than_a_conflict() {
        // The machine stopped between the server carrying it out and the outcome being written
        // down. The message is not where the instruction expects it because the instruction
        // worked, and telling the person it failed would be telling them the opposite of what
        // happened.
        let queue = Queue::holding(vec![already_told(read())]);
        let server = Server::default();
        let index = Index {
            sitting: None,
            ..Index::default()
        };

        let applied = round(&queue, &index, &server);

        assert_eq!(applied.conflicted, 0);
        assert_eq!(queue.outcome().became, OperationState::Done);
        assert_eq!(queue.outcome().stopped, None);
        assert!(
            server.told().is_empty(),
            "nothing needed telling: it had already been told"
        );
    }

    #[test]
    fn a_message_that_is_not_there_any_more_stops_and_is_shown() {
        // Never resolved to the nearest message, never dropped. It was there when somebody asked
        // and it is not there now, and only they can decide what that means.
        let queue = Queue::holding(vec![waiting(read(), 0)]);
        let server = Server::default();
        let index = Index {
            sitting: None,
            ..Index::default()
        };

        let applied = round(&queue, &index, &server);

        assert_eq!(applied.conflicted, 1);
        assert!(
            server.told().is_empty(),
            "the server was told about a message nobody could find"
        );
        assert_eq!(queue.outcome().became, OperationState::Conflicted);
    }

    #[test]
    fn filing_a_message_names_both_mailboxes() {
        let queue = Queue::holding(vec![waiting(
            OperationKind::MoveTo { folder: folder(2) },
            0,
        )]);
        let server = Server::default();

        round(&queue, &Index::default(), &server);

        assert!(server.told()[0].contains("INBOX"));
        assert!(server.told()[0].contains("Archive"), "{:?}", server.told());
    }

    #[test]
    fn a_destination_that_is_no_longer_here_stops_rather_than_guessing() {
        let queue = Queue::holding(vec![waiting(
            OperationKind::MoveTo { folder: folder(9) },
            0,
        )]);
        let server = Server::default();

        let applied = round(&queue, &Index::default(), &server);

        assert_eq!(applied.conflicted, 1);
        assert!(server.told().is_empty());
    }

    #[test]
    fn deleting_to_the_trash_is_carried_out_as_a_move_there() {
        let queue = Queue::holding(vec![waiting(
            OperationKind::Delete {
                intent: DeleteIntent::ToTrash,
            },
            0,
        )]);
        let server = Server::default();

        round(&queue, &Index::default(), &server);

        assert!(
            server.told()[0].starts_with("MoveTo"),
            "{:?}",
            server.told()
        );
        assert!(server.told()[0].contains("Trash"));
    }

    #[test]
    fn an_account_that_lost_its_trash_does_not_have_delete_become_permanent() {
        // The one case with no good answer, answered by stopping. A message somebody expected to
        // be able to get back must not quietly become one they cannot.
        let queue = Queue::holding(vec![waiting(
            OperationKind::Delete {
                intent: DeleteIntent::ToTrash,
            },
            0,
        )]);
        let server = Server::default();
        let index = Index {
            trash: None,
            ..Index::default()
        };

        let applied = round(&queue, &index, &server);

        assert_eq!(applied.conflicted, 1);
        assert!(
            server.told().is_empty(),
            "a message was erased when the person asked for the trash"
        );
    }

    #[test]
    fn deleting_for_good_is_carried_out_as_that_whatever_folders_exist() {
        let queue = Queue::holding(vec![waiting(
            OperationKind::Delete {
                intent: DeleteIntent::Permanently,
            },
            0,
        )]);
        let server = Server::default();

        round(&queue, &Index::default(), &server);

        assert!(server.told()[0].starts_with("Erase"), "{:?}", server.told());
    }

    #[test]
    fn a_server_that_could_not_be_reached_leaves_the_instruction_waiting() {
        let queue = Queue::holding(vec![waiting(read(), 0)]);
        let server = Server::answering(Err(MailActionError::NotNow));

        let applied = round(&queue, &Index::default(), &server);

        assert_eq!(applied.deferred, 1);
        assert_eq!(queue.outcome().became, OperationState::Pending);
    }

    #[test]
    fn a_server_that_refuses_outright_stops_the_instruction() {
        let queue = Queue::holding(vec![waiting(filed(), 0)]);
        let server = Server::answering(Err(MailActionError::Refused));

        let applied = round(&queue, &Index::default(), &server);

        assert_eq!(applied.conflicted, 1);
        assert_eq!(queue.outcome().became, OperationState::Conflicted);
    }

    #[test]
    fn a_change_of_flags_the_server_refused_is_let_go_and_the_round_goes_on() {
        // A stop on it would be one nothing clears: the message keeps what the server holds, and
        // the instruction behind it is told down the same conversation.
        for answer in [MailActionError::Refused, MailActionError::RefusedPartWay] {
            let happened = std::sync::Arc::new(Mutex::new(Vec::new()));
            let queue = Queue {
                happened: happened.clone(),
                ..Queue::holding(vec![numbered(1, read())])
            };
            *queue.behind.lock().expect("test lock") = vec![numbered(2, filed())];
            let server = Server {
                happened: happened.clone(),
                ..Server::answering(Err(answer))
            };

            let applied = round(&queue, &Index::default(), &server);

            assert_eq!(
                *queue.let_go_of.lock().expect("test lock"),
                vec![OperationId(1)],
                "{answer:?}"
            );
            assert_eq!(
                happened.lock().expect("test lock")[..6],
                ["reached", "warned", "told", "let go", "warned", "told"],
                "{answer:?}"
            );
            assert_eq!(
                queue.written().iter().map(|one| one.id).collect::<Vec<_>>(),
                vec![OperationId(2)],
                "nothing is written down about the one let go: {answer:?}"
            );
            assert_eq!(
                (applied.let_go, applied.conflicted, applied.handed),
                (1, 1, 2),
                "{answer:?}"
            );
            assert_eq!(server.reached(), 1, "{answer:?}");
        }
    }

    #[test]
    fn the_wait_grows_with_the_attempts_already_made() {
        // Otherwise a server that is down is asked every fifteen seconds for ever.
        let queue = Queue::holding(vec![waiting(read(), 3)]);
        let server = Server::answering(Err(MailActionError::NotNow));

        round(&queue, &Index::default(), &server);

        assert_eq!(queue.outcome().retry, retry_after(3));
        assert!(queue.outcome().retry > retry_after(0));
    }

    /// The four reasons, one test each: a table of boxed closures reads worse than what it saves.
    fn stopped_by(queue: &Queue, index: &Index, server: &Server) -> Option<Stopped> {
        round(queue, index, server);

        assert_eq!(queue.outcome().became, OperationState::Conflicted);
        queue.outcome().stopped
    }

    #[test]
    fn a_message_that_is_gone_says_that_rather_than_that_it_did_not_happen() {
        // Each reason leads somewhere different: look for the message, choose another folder, deal
        // with the trash you do not have, or take it up with the server. "It did not happen" leads
        // nowhere.
        let index = Index {
            sitting: None,
            ..Index::default()
        };

        assert_eq!(
            stopped_by(
                &Queue::holding(vec![waiting(read(), 0)]),
                &index,
                &Server::default()
            ),
            Some(Stopped::MessageIsNotThere)
        );
    }

    #[test]
    fn a_destination_that_is_gone_says_which_kind_of_gone() {
        let queue = Queue::holding(vec![waiting(
            OperationKind::MoveTo { folder: folder(9) },
            0,
        )]);

        assert_eq!(
            stopped_by(&queue, &Index::default(), &Server::default()),
            Some(Stopped::FolderIsNotThere)
        );
    }

    #[test]
    fn an_account_with_no_trash_says_so_in_those_words() {
        let queue = Queue::holding(vec![waiting(
            OperationKind::Delete {
                intent: DeleteIntent::ToTrash,
            },
            0,
        )]);
        let index = Index {
            trash: None,
            ..Index::default()
        };

        assert_eq!(
            stopped_by(&queue, &index, &Server::default()),
            Some(Stopped::NowhereToKeepDeletedMail)
        );
    }

    #[test]
    fn a_refusal_with_nothing_done_the_first_time_is_written_down_as_never_told() {
        // Asked again, a filing the server never heard of that finds its message gone has not
        // carried itself out: somebody else moved it. Written down after the stop, which is the
        // only order the log takes it in: before, the instruction is still on its way, and the
        // log refuses.
        let happened = std::sync::Arc::new(Mutex::new(Vec::new()));
        let queue = Queue {
            happened: happened.clone(),
            ..Queue::holding(vec![waiting(filed(), 0)])
        };
        let server = Server {
            happened: happened.clone(),
            ..Server::answering(Err(MailActionError::Refused))
        };

        round(&queue, &Index::default(), &server);

        assert_eq!(queue.outcome().became, OperationState::Conflicted);
        assert_eq!(queue.outcome().stopped, Some(Stopped::TheServerRefused));
        assert_eq!(
            *queue.untouched.lock().expect("test lock"),
            vec![OperationId(1)]
        );
        assert_eq!(
            *happened.lock().expect("test lock"),
            vec!["reached", "warned", "told", "written down", "untouched"]
        );
    }

    #[test]
    fn a_refusal_after_an_earlier_telling_stays_told() {
        // The earlier telling may have been carried out before its answer was lost.
        let queue = Queue::holding(vec![already_told(filed())]);

        round(
            &queue,
            &Index::default(),
            &Server::answering(Err(MailActionError::Refused)),
        );

        assert_eq!(queue.outcome().stopped, Some(Stopped::TheServerRefused));
        assert!(queue.untouched.lock().expect("test lock").is_empty());
    }

    #[test]
    fn a_refusal_part_way_is_the_server_saying_no_and_stays_told() {
        // A move's copy stands where it was going: taking it back must not say nothing happened.
        let queue = Queue::holding(vec![waiting(filed(), 0)]);

        round(
            &queue,
            &Index::default(),
            &Server::answering(Err(MailActionError::RefusedPartWay)),
        );

        assert_eq!(queue.outcome().became, OperationState::Conflicted);
        assert_eq!(queue.outcome().stopped, Some(Stopped::TheServerRefused));
        assert!(queue.untouched.lock().expect("test lock").is_empty());
    }

    #[test]
    fn a_move_told_before_names_the_copy_it_may_have_left() {
        // The earlier telling may have made its copy, its answer lost or the original refused
        // after it; the server is asked for it by the name the message carries before it copies a
        // second time. A move into the trash is a move.
        let to_trash = OperationKind::Delete {
            intent: DeleteIntent::ToTrash,
        };
        for kind in [filed(), to_trash] {
            let server = Server::default();

            round(
                &Queue::holding(vec![already_told(kind)]),
                &Index::default(),
                &server,
            );

            assert!(
                server.told()[0].contains(r#"earlier_copy_named: Some("one@example.com")"#),
                "{:?}",
                server.told()
            );
        }
    }

    #[test]
    fn a_move_told_for_the_first_time_has_no_copy_to_look_for() {
        let server = Server::default();
        let index = Index {
            named: Some("one@example.com"),
            ..Index::default()
        };

        round(&Queue::holding(vec![waiting(filed(), 0)]), &index, &server);

        assert!(
            server.told()[0].contains("moving: Together([Uid(42)])"),
            "{:?}",
            server.told()
        );
    }

    #[test]
    fn a_move_told_before_of_a_message_with_no_name_is_copied_again() {
        let server = Server::default();
        let index = Index {
            named: None,
            ..Index::default()
        };

        round(
            &Queue::holding(vec![already_told(filed())]),
            &index,
            &server,
        );

        assert!(
            server.told()[0].contains("earlier_copy_named: None"),
            "{:?}",
            server.told()
        );
    }

    #[test]
    fn a_server_saying_no_is_reported_as_the_server_saying_no() {
        assert_eq!(
            stopped_by(
                &Queue::holding(vec![waiting(filed(), 0)]),
                &Index::default(),
                &Server::answering(Err(MailActionError::Refused))
            ),
            Some(Stopped::TheServerRefused)
        );
    }

    #[test]
    fn what_happened_and_what_is_merely_waiting_carry_no_reason() {
        // A reason is for a person to act on. "Done" has nothing to explain, and "the server could
        // not be reached" is our problem rather than theirs.
        for (server, expected) in [
            (Server::default(), OperationState::Done),
            (
                Server::answering(Err(MailActionError::NotNow)),
                OperationState::Pending,
            ),
        ] {
            let queue = Queue::holding(vec![waiting(read(), 0)]);

            round(&queue, &Index::default(), &server);

            assert_eq!(queue.outcome().became, expected);
            assert_eq!(
                queue.outcome().stopped,
                None,
                "{expected:?} carried a reason"
            );
        }
    }

    #[test]
    fn one_round_is_a_burst_rather_than_the_whole_queue() {
        // A morning of clicking must not become one enormous conversation that either finishes or
        // fails whole.
        let queue = Queue::default();

        round(&queue, &Index::default(), &Server::default());

        assert_eq!(*queue.asked_for.lock().expect("test lock"), vec![ROUND]);
    }

    #[test]
    fn a_row_gone_by_the_time_its_outcome_is_written_does_not_stop_the_round() {
        // Its account was removed while the server was being told. What the server did stands;
        // there is simply no row left to say so on.
        let queue = Queue {
            racing: true,
            ..Queue::holding(vec![waiting(read(), 0)])
        };
        let server = Server::default();

        let applied = round(&queue, &Index::default(), &server);

        assert_eq!(applied.carried_out, 1);
    }

    #[test]
    fn a_flag_the_server_confirmed_is_written_onto_the_copy_before_it_is_written_off() {
        // Written off first, there would be a moment where neither the queue nor the index says
        // the message was read -- and a list drawn in that moment puts the dot back.
        let happened = std::sync::Arc::new(Mutex::new(Vec::new()));
        let queue = Queue {
            happened: happened.clone(),
            ..Queue::holding(vec![waiting(read(), 0)])
        };
        let index = Index {
            happened: happened.clone(),
            ..Index::default()
        };
        let server = Server {
            happened: happened.clone(),
            ..Server::default()
        };

        round(&queue, &index, &server);

        assert_eq!(
            *happened.lock().expect("test lock"),
            vec!["reached", "warned", "told", "written back", "written down"]
        );
        assert_eq!(
            *index.confirmed.lock().expect("test lock"),
            vec![(
                folder(1),
                Uid::new(42).expect("non-zero"),
                Flags::SEEN,
                Flags::NONE
            )],
            "on the copy it was set on, at the number it was sent to"
        );
        assert_eq!(queue.outcome().became, OperationState::Done);
    }

    #[test]
    fn nothing_the_server_did_not_confirm_is_written_back() {
        for answer in [
            Err(MailActionError::NotNow),
            Err(MailActionError::Refused),
            Err(MailActionError::RefusedPartWay),
            Err(MailActionError::FolderRenumbered),
        ] {
            let queue = Queue::holding(vec![waiting(read(), 0)]);
            let index = Index::default();

            round(&queue, &index, &Server::answering(answer));

            assert!(
                index.confirmed.lock().expect("test lock").is_empty(),
                "written back on {answer:?}"
            );
        }
    }

    #[test]
    fn a_flag_the_index_will_not_take_is_told_again_rather_than_forgotten() {
        // A flag the server holds and the index does not is a flag the next pass may never read
        // again: a server that tracks changes reports only what moved since last time.
        let queue = Queue::holding(vec![waiting(read(), 0)]);
        let index = Index {
            will_not_take_it: true,
            ..Index::default()
        };

        let applied = round(&queue, &index, &Server::default());

        assert_eq!(queue.outcome().became, OperationState::Pending);
        assert_eq!(queue.outcome().stopped, None);
        assert_eq!(applied.carried_out, 0);
    }

    #[test]
    fn a_move_is_not_written_back_and_is_counted_for_the_read_that_does() {
        let queue = Queue::holding(vec![waiting(filed(), 0), waiting(thrown_away(), 0)]);
        let index = Index::default();

        let applied = round(&queue, &index, &Server::default());

        assert!(index.confirmed.lock().expect("test lock").is_empty());
        assert_eq!(applied.relocated, 2);
        assert_eq!(applied.carried_out, 2);
    }

    #[test]
    fn a_flag_is_not_counted_as_moving_anything() {
        let queue = Queue::holding(vec![waiting(read(), 0)]);

        let applied = round(&queue, &Index::default(), &Server::default());

        assert_eq!(applied.relocated, 0);
    }

    #[test]
    fn an_instruction_taken_back_after_it_was_handed_out_is_not_told() {
        // The person undid it while the round was on its way to the server. Telling the server
        // anyway carries out the one thing they took back, and nothing would ever say so.
        let queue = Queue {
            withdrawn: true,
            ..Queue::holding(vec![waiting(filed(), 0)])
        };
        let server = Server::default();

        let applied = round(&queue, &Index::default(), &server);

        assert!(server.told().is_empty());
        assert!(queue.written.lock().expect("test lock").is_empty());
        assert_eq!(
            applied,
            Applied {
                handed: 1,
                ..Applied::default()
            }
        );
    }

    #[test]
    fn a_message_this_device_moved_a_moment_ago_is_waited_for_rather_than_stopped() {
        // Undo straight after archiving: the way back names the archive, and the index has not
        // read the message into it yet. Nobody else moved it, so there is nothing for a person to
        // look at -- it waits for the pass that reads it back.
        let queue = Queue {
            owes: true,
            ..Queue::holding(vec![waiting(filed(), 0)])
        };
        let server = Server::default();
        let index = Index {
            sitting: None,
            ..Index::default()
        };

        let applied = round(&queue, &index, &server);

        assert_eq!(queue.outcome().became, OperationState::NeedsReresolve);
        assert_eq!(queue.outcome().stopped, None);
        assert_eq!(applied.conflicted, 0);
        assert!(server.told().is_empty());
    }

    #[test]
    fn a_full_round_says_so() {
        let queue = Queue::holding(vec![waiting(read(), 0); ROUND]);

        let applied = round(&queue, &Index::default(), &Server::default());

        assert_eq!(applied.handed, ROUND as u32);
    }

    /// The index once a listing has taken away the folder an instruction was told about: the
    /// message is nowhere, and of the folders only the archive and the trash are left.
    fn its_folder_gone() -> Index {
        Index {
            sitting: None,
            names: vec![(2, "Archive"), (4, "Trash")],
            ..Index::default()
        }
    }

    #[test]
    fn a_move_told_from_a_folder_since_gone_is_done_once_it_is_found_where_it_was_going() {
        // Its answer was lost, and then the folder went: renamed on another device, say. Only
        // where it was going can say whether it arrived, asked by the name the message carries.
        for (kind, mailbox) in [
            (filed(), "Archive"),
            (
                OperationKind::Delete {
                    intent: DeleteIntent::ToTrash,
                },
                "Trash",
            ),
        ] {
            let queue = Queue::holding(vec![already_told(kind)]);
            let server = Server::default();

            round(&queue, &its_folder_gone(), &server);

            assert_eq!(queue.outcome().became, OperationState::Done, "{kind:?}");
            assert_eq!(server.asked(), vec![format!("{mailbox} one@example.com")]);
            assert!(server.told().is_empty(), "{:?}", server.told());
        }
    }

    #[test]
    fn a_move_told_from_a_folder_since_gone_and_not_found_where_it_was_going_is_shown() {
        // Not found, the message is still in the folder under its new name, or gone with it: the
        // move did not happen, and the person is told so rather than that it did.
        for holding in [
            Ok(false),
            Err(MailActionError::Refused),
            Err(MailActionError::RefusedPartWay),
        ] {
            let queue = Queue::holding(vec![already_told(filed())]);
            let server = Server {
                holding,
                ..Server::default()
            };

            round(&queue, &its_folder_gone(), &server);

            assert_eq!(
                queue.outcome().became,
                OperationState::Conflicted,
                "{holding:?}"
            );
            assert_eq!(queue.outcome().stopped, Some(Stopped::MessageIsNotThere));
        }
    }

    #[test]
    fn a_move_told_from_a_folder_since_gone_that_cannot_be_looked_for_is_shown_without_asking() {
        // No name to look for, or nowhere to look on this device: nothing can say it arrived.
        for index in [
            Index {
                named: None,
                ..its_folder_gone()
            },
            Index {
                names: vec![(4, "Trash")],
                ..its_folder_gone()
            },
        ] {
            let queue = Queue::holding(vec![already_told(filed())]);
            let server = Server::default();

            round(&queue, &index, &server);

            assert_eq!(queue.outcome().became, OperationState::Conflicted);
            assert_eq!(queue.outcome().stopped, Some(Stopped::MessageIsNotThere));
            assert!(server.asked().is_empty(), "{:?}", server.asked());
        }
    }

    #[test]
    fn a_move_told_from_a_folder_since_gone_waits_while_the_server_cannot_say() {
        let queue = Queue::holding(vec![already_told(filed())]);
        let server = Server {
            holding: Err(MailActionError::NotNow),
            ..Server::default()
        };

        let applied = round(&queue, &its_folder_gone(), &server);

        assert_eq!(queue.outcome().became, OperationState::Pending);
        assert!(applied.stopped_short);
    }

    #[test]
    fn what_was_told_from_a_folder_since_gone_with_nowhere_to_look_is_done_without_asking() {
        // A change of flags and a deletion for good went where the folder went: nothing is left to
        // look for, and the server was told.
        for kind in [read(), thrown_away()] {
            let queue = Queue::holding(vec![already_told(kind)]);
            let server = Server::default();

            round(&queue, &its_folder_gone(), &server);

            assert_eq!(queue.outcome().became, OperationState::Done, "{kind:?}");
            assert!(server.asked().is_empty(), "{:?}", server.asked());
        }
    }

    #[test]
    fn a_server_out_of_reach_is_told_nothing_and_nothing_is_counted_against_what_waits() {
        // Offline. Nothing may be marked sent -- something sent can no longer be taken back, and
        // an undo pressed now would have to wait for the network to carry out what it undoes --
        // and nothing may be charged an attempt, or a morning offline comes back as an hour's
        // wait on every change made in it.
        let happened = std::sync::Arc::new(Mutex::new(Vec::new()));
        let queue = Queue {
            happened: happened.clone(),
            ..Queue::holding(vec![numbered(1, filed()), numbered(2, read())])
        };
        let server = Server {
            out_of_reach: true,
            ..Server::default()
        };

        let applied = round(&queue, &Index::default(), &server);

        assert!(
            happened.lock().expect("test lock").is_empty(),
            "something was marked sent or written down: {:?}",
            happened.lock().expect("test lock")
        );
        assert!(queue.written().is_empty());
        assert_eq!(queue.released(), vec![OperationId(1), OperationId(2)]);
        assert!(applied.stopped_short);
        assert!(
            !applied.more(),
            "a server out of reach is not asked again at once"
        );
        assert_eq!(applied.handed, 0);
    }

    #[test]
    fn not_now_from_the_server_stops_the_round_and_gives_back_the_rest() {
        // The one that met it is charged its attempt. The rest were never said and are not.
        let queue = Queue::holding(vec![
            numbered(1, read()),
            numbered(2, filed()),
            numbered(3, thrown_away()),
        ]);
        let server = Server::answering(Err(MailActionError::NotNow));

        let applied = round(&queue, &Index::default(), &server);

        assert_eq!(server.told().len(), 1);
        assert_eq!(queue.outcome().id, OperationId(1));
        assert_eq!(queue.outcome().became, OperationState::Pending);
        assert_eq!(queue.released(), vec![OperationId(2), OperationId(3)]);
        assert!(applied.stopped_short);
    }

    #[test]
    fn a_whole_round_is_one_conversation() {
        let queue = Queue::holding(vec![
            numbered(1, read()),
            numbered(2, filed()),
            numbered(3, thrown_away()),
        ]);
        let server = Server::default();

        let applied = round(&queue, &Index::default(), &server);

        assert_eq!(applied.carried_out, 3);
        assert_eq!(server.told().len(), 3);
        assert_eq!(
            server.reached(),
            1,
            "a connection and a sign-in per message"
        );
    }

    #[test]
    fn a_round_settled_without_the_server_opens_no_conversation() {
        let queue = Queue::holding(vec![numbered(1, read()), numbered(2, filed())]);
        let server = Server::default();
        let index = Index {
            sitting: None,
            ..Index::default()
        };

        round(&queue, &index, &server);

        assert_eq!(server.reached(), 0);
    }

    #[test]
    fn what_waited_behind_an_instruction_carried_out_goes_in_the_same_round() {
        // Archive, then undo, both before the push went: the queue hands out the way back only
        // once the archiving is through, and asking again is how it goes now rather than a round
        // later.
        let queue = Queue {
            behind: Mutex::new(vec![numbered(2, read())]),
            ..Queue::holding(vec![numbered(1, filed())])
        };
        let server = Server::default();

        let applied = round(&queue, &Index::default(), &server);

        assert_eq!(applied.carried_out, 2);
        assert_eq!(server.reached(), 1);
        assert_eq!(
            *queue.asked_for.lock().expect("test lock"),
            vec![ROUND, ROUND - 1, ROUND - 2]
        );
    }

    #[test]
    fn a_full_round_says_there_may_be_more() {
        let queue = Queue::holding((1..=ROUND as i64).map(|id| numbered(id, read())).collect());

        let applied = round(&queue, &Index::default(), &Server::default());

        assert_eq!(applied.handed as usize, ROUND);
        assert!(applied.more());
    }

    /// An instruction to remove message `id` for good, from folder 1.
    fn erasing(id: i64) -> RecordedOperation {
        numbered(id, thrown_away())
    }

    /// Where a message sits: a mailbox and a number in it, under the generation of these tests.
    fn at(mailbox: &str, uid: u32) -> Position {
        Position {
            mailbox: mailbox.to_owned(),
            uid: Uid::new(uid).expect("non-zero"),
            uid_validity: generation(),
        }
    }

    fn placing(placed: Vec<(u64, Position)>) -> Index {
        Index {
            placed,
            ..Index::default()
        }
    }

    fn became(queue: &Queue) -> Vec<(i64, OperationState, Option<Stopped>)> {
        queue
            .written()
            .iter()
            .map(|outcome| (outcome.id.0, outcome.became, outcome.stopped))
            .collect()
    }

    #[test]
    fn messages_removed_for_good_from_one_folder_are_told_as_one() {
        // A trash emptied is one instruction a message. Told one at a time, each is four commands
        // to the server and back, and a server across the world takes seconds over every one.
        let queue = Queue::holding(vec![erasing(1), erasing(2), erasing(3)]);
        let index = placing(vec![
            (1, at("INBOX", 41)),
            (2, at("INBOX", 42)),
            (3, at("INBOX", 43)),
        ]);
        let server = Server::default();

        let applied = round(&queue, &index, &server);

        assert_eq!(
            server.erased(),
            vec![("INBOX".to_owned(), vec![41, 42, 43])]
        );
        assert_eq!(server.told().len(), 1, "{:?}", server.told());
        assert_eq!(
            became(&queue),
            vec![
                (1, OperationState::Done, None),
                (2, OperationState::Done, None),
                (3, OperationState::Done, None),
            ]
        );
        assert_eq!(applied.carried_out, 3);
        assert_eq!(applied.relocated, 3, "each is read back");
    }

    #[test]
    fn a_full_round_of_them_is_one_telling() {
        let queue = Queue::holding((1..=ROUND as i64).map(erasing).collect());
        let index = placing(
            (1..=ROUND as u64)
                .map(|message| (message, at("Trash", 100 + message as u32)))
                .collect(),
        );
        let server = Server::default();

        let applied = round(&queue, &index, &server);

        assert_eq!(
            server.erased(),
            vec![("Trash".to_owned(), (101..=100 + ROUND as u32).collect())]
        );
        assert_eq!(applied.carried_out as usize, ROUND);
    }

    #[test]
    fn each_folder_is_told_its_own() {
        let queue = Queue::holding(vec![erasing(1), erasing(2), erasing(3), erasing(4)]);
        let index = placing(vec![
            (1, at("INBOX", 41)),
            (2, at("Trash", 7)),
            (3, at("INBOX", 43)),
            (4, at("Trash", 8)),
        ]);
        let server = Server::default();

        round(&queue, &index, &server);

        assert_eq!(
            server.erased(),
            vec![
                ("INBOX".to_owned(), vec![41, 43]),
                ("Trash".to_owned(), vec![7, 8]),
            ]
        );
        assert_eq!(queue.written().len(), 4);
    }

    #[test]
    fn what_is_not_removed_for_good_is_told_on_its_own_and_its_number_named_by_no_erase() {
        // A message marked read between two thrown away sits in the same folder: its number in
        // the set would remove it for good.
        let queue = Queue::holding(vec![erasing(1), numbered(2, read()), erasing(3)]);
        let index = placing(vec![
            (1, at("INBOX", 41)),
            (2, at("INBOX", 42)),
            (3, at("INBOX", 43)),
        ]);
        let server = Server::default();

        round(&queue, &index, &server);

        assert_eq!(server.erased(), vec![("INBOX".to_owned(), vec![41, 43])]);
        assert_eq!(server.told().len(), 2);
        assert!(
            server.told()[1].starts_with("SetFlags"),
            "{:?}",
            server.told()
        );
        assert_eq!(queue.written().len(), 3);
    }

    #[test]
    fn a_folder_that_renumbered_between_two_of_them_is_not_told_them_together() {
        // A number taken under one generation names another message under the next.
        let renumbered = Position {
            uid_validity: UidValidity::new(8).expect("non-zero"),
            ..at("INBOX", 42)
        };
        let queue = Queue::holding(vec![erasing(1), erasing(2)]);
        let index = placing(vec![(1, at("INBOX", 41)), (2, renumbered)]);
        let server = Server::default();

        round(&queue, &index, &server);

        assert_eq!(
            server.erased(),
            vec![
                ("INBOX".to_owned(), vec![41]),
                ("INBOX".to_owned(), vec![42]),
            ]
        );
    }

    #[test]
    fn one_found_nowhere_stops_by_itself_and_the_rest_go_together() {
        let queue = Queue::holding(vec![erasing(1), erasing(2), erasing(3)]);
        let index = placing(vec![(1, at("INBOX", 41)), (3, at("INBOX", 43))]);
        let server = Server::default();

        round(&queue, &index, &server);

        assert_eq!(server.erased(), vec![("INBOX".to_owned(), vec![41, 43])]);
        assert_eq!(
            became(&queue),
            vec![
                (1, OperationState::Done, None),
                (
                    2,
                    when_the_message_cannot_be_found(),
                    Some(Stopped::MessageIsNotThere)
                ),
                (3, OperationState::Done, None),
            ]
        );
    }

    #[test]
    fn one_taken_back_since_it_was_handed_out_is_left_out_of_what_the_server_is_told() {
        let queue = Queue {
            taken_back: vec![OperationId(2)],
            ..Queue::holding(vec![erasing(1), erasing(2), erasing(3)])
        };
        let index = placing(vec![
            (1, at("INBOX", 41)),
            (2, at("INBOX", 42)),
            (3, at("INBOX", 43)),
        ]);
        let server = Server::default();

        let applied = round(&queue, &index, &server);

        assert_eq!(server.erased(), vec![("INBOX".to_owned(), vec![41, 43])]);
        assert_eq!(
            became(&queue),
            vec![
                (1, OperationState::Done, None),
                (3, OperationState::Done, None),
            ]
        );
        assert_eq!(applied.handed, 3);
    }

    #[test]
    fn all_of_them_taken_back_tells_the_server_nothing() {
        let queue = Queue {
            withdrawn: true,
            ..Queue::holding(vec![erasing(1), erasing(2)])
        };
        let index = placing(vec![(1, at("INBOX", 41)), (2, at("INBOX", 42))]);
        let server = Server::default();

        round(&queue, &index, &server);

        assert!(server.told().is_empty(), "{:?}", server.told());
        assert!(queue.written().is_empty());
    }

    #[test]
    fn a_mark_refused_stops_every_one_told_with_it_and_none_of_them_was_ever_told() {
        let queue = Queue::holding(vec![erasing(1), erasing(2)]);
        let index = placing(vec![(1, at("INBOX", 41)), (2, at("INBOX", 42))]);
        let server = Server::answering(Err(MailActionError::Refused));

        round(&queue, &index, &server);

        assert_eq!(
            became(&queue)
                .iter()
                .map(|(id, _, stopped)| (*id, *stopped))
                .collect::<Vec<_>>(),
            vec![
                (1, Some(Stopped::TheServerRefused)),
                (2, Some(Stopped::TheServerRefused)),
            ]
        );
        assert_eq!(
            *queue.untouched.lock().expect("test lock"),
            vec![OperationId(1), OperationId(2)]
        );
    }

    #[test]
    fn a_removal_refused_after_the_mark_leaves_every_one_told() {
        let queue = Queue::holding(vec![erasing(1), erasing(2)]);
        let index = placing(vec![(1, at("INBOX", 41)), (2, at("INBOX", 42))]);
        let server = Server::answering(Err(MailActionError::RefusedPartWay));

        round(&queue, &index, &server);

        assert_eq!(
            became(&queue)
                .iter()
                .map(|(id, _, stopped)| (*id, *stopped))
                .collect::<Vec<_>>(),
            vec![
                (1, Some(Stopped::TheServerRefused)),
                (2, Some(Stopped::TheServerRefused)),
            ]
        );
        assert!(
            queue.untouched.lock().expect("test lock").is_empty(),
            "marked deleted on the server, and said to have never happened"
        );
    }

    #[test]
    fn not_now_for_them_leaves_each_waiting_and_gives_back_what_was_not_told() {
        let queue = Queue::holding(vec![erasing(1), erasing(2), numbered(3, read())]);
        let index = placing(vec![
            (1, at("INBOX", 41)),
            (2, at("INBOX", 42)),
            (3, at("INBOX", 43)),
        ]);
        let server = Server::answering(Err(MailActionError::NotNow));

        let applied = round(&queue, &index, &server);

        assert_eq!(server.told().len(), 1);
        assert_eq!(
            queue
                .written()
                .iter()
                .map(|outcome| (outcome.id.0, outcome.became, outcome.retry))
                .collect::<Vec<_>>(),
            vec![
                (1, OperationState::Pending, retry_after(0)),
                (2, OperationState::Pending, retry_after(0)),
            ],
            "each heard the same answer, and waits as long"
        );
        assert_eq!(queue.released(), vec![OperationId(3)]);
        assert!(applied.stopped_short);
    }

    #[test]
    fn one_told_with_the_first_keeps_its_answer_when_one_between_them_meets_not_now() {
        // Told together and answered, the second is carried out whatever happens after.
        let queue = Queue::holding(vec![erasing(1), numbered(2, read()), erasing(3)]);
        let index = placing(vec![
            (1, at("INBOX", 41)),
            (2, at("INBOX", 42)),
            (3, at("INBOX", 43)),
        ]);
        let server = Server {
            in_turn: Mutex::new(vec![Ok(()), Err(MailActionError::NotNow)].into()),
            ..Server::default()
        };

        let applied = round(&queue, &index, &server);

        assert_eq!(
            became(&queue),
            vec![
                (1, OperationState::Done, None),
                (2, OperationState::Pending, None),
                (3, OperationState::Done, None),
            ]
        );
        assert!(queue.released().is_empty(), "{:?}", queue.released());
        assert!(applied.stopped_short);
    }

    #[test]
    fn a_server_out_of_reach_is_told_none_of_them_and_all_are_given_back() {
        let queue = Queue::holding(vec![erasing(1), erasing(2), erasing(3)]);
        let index = placing(vec![
            (1, at("INBOX", 41)),
            (2, at("INBOX", 42)),
            (3, at("INBOX", 43)),
        ]);
        let server = Server {
            out_of_reach: true,
            ..Server::default()
        };

        let applied = round(&queue, &index, &server);

        assert!(server.told().is_empty());
        assert!(queue.written().is_empty(), "counted against them");
        assert_eq!(
            queue.released(),
            vec![OperationId(1), OperationId(2), OperationId(3)]
        );
        assert!(applied.stopped_short);
    }

    /// An instruction to file message `id` from folder 1 into Archive.
    fn filing(id: i64) -> RecordedOperation {
        numbered(id, filed())
    }

    /// An instruction to delete message `id` from folder 1 into the trash.
    fn trashing(id: i64) -> RecordedOperation {
        numbered(
            id,
            OperationKind::Delete {
                intent: DeleteIntent::ToTrash,
            },
        )
    }

    /// Where messages 1 to `many` sit: INBOX, at 41 onwards.
    fn in_the_inbox(many: u64) -> Index {
        placing(
            (1..=many)
                .map(|message| (message, at("INBOX", 40 + message as u32)))
                .collect(),
        )
    }

    fn moved(mailbox: &str, destination: &str, uids: &[u32]) -> (String, String, Vec<u32>) {
        (mailbox.to_owned(), destination.to_owned(), uids.to_vec())
    }

    #[test]
    fn messages_moved_from_one_folder_to_one_other_are_told_as_one() {
        // A press over many is one instruction a message. Told one at a time, each is three
        // commands to the server and back, and a server across the world takes seconds over them.
        let queue = Queue::holding(vec![filing(1), filing(2), filing(3)]);
        let server = Server::default();

        let applied = round(&queue, &in_the_inbox(3), &server);

        assert_eq!(
            server.moved(),
            vec![moved("INBOX", "Archive", &[41, 42, 43])]
        );
        assert_eq!(server.told().len(), 1, "{:?}", server.told());
        assert_eq!(
            became(&queue),
            vec![
                (1, OperationState::Done, None),
                (2, OperationState::Done, None),
                (3, OperationState::Done, None),
            ]
        );
        assert_eq!(applied.carried_out, 3);
        assert_eq!(applied.relocated, 3, "each is read back");
    }

    #[test]
    fn messages_deleted_into_the_trash_are_told_as_one_move_there() {
        let queue = Queue::holding(vec![trashing(1), trashing(2), trashing(3)]);
        let server = Server::default();

        round(&queue, &in_the_inbox(3), &server);

        assert_eq!(server.moved(), vec![moved("INBOX", "Trash", &[41, 42, 43])]);
        assert!(
            server.erased().is_empty(),
            "a delete into the trash removed something for good: {:?}",
            server.erased()
        );
    }

    #[test]
    fn a_full_round_of_moves_is_one_telling() {
        let queue = Queue::holding((1..=ROUND as i64).map(filing).collect());
        let server = Server::default();

        let applied = round(&queue, &in_the_inbox(ROUND as u64), &server);

        let all: Vec<u32> = (41..=40 + ROUND as u32).collect();
        assert_eq!(server.moved(), vec![moved("INBOX", "Archive", &all)]);
        assert_eq!(applied.carried_out as usize, ROUND);
    }

    #[test]
    fn each_destination_is_told_its_own() {
        let queue = Queue::holding(vec![filing(1), trashing(2), filing(3), trashing(4)]);
        let server = Server::default();

        round(&queue, &in_the_inbox(4), &server);

        assert_eq!(
            server.moved(),
            vec![
                moved("INBOX", "Archive", &[41, 43]),
                moved("INBOX", "Trash", &[42, 44]),
            ]
        );
    }

    #[test]
    fn moves_from_two_folders_or_two_generations_are_not_told_together() {
        // A number names a message only in its own mailbox, and only under the generation it was
        // taken in.
        let renumbered = Position {
            uid_validity: UidValidity::new(8).expect("non-zero"),
            ..at("INBOX", 43)
        };
        let queue = Queue::holding(vec![filing(1), filing(2), filing(3)]);
        let index = placing(vec![
            (1, at("INBOX", 41)),
            (2, at("Sent", 42)),
            (3, renumbered),
        ]);
        let server = Server::default();

        round(&queue, &index, &server);

        assert_eq!(
            server.moved(),
            vec![
                moved("INBOX", "Archive", &[41]),
                moved("Sent", "Archive", &[42]),
                moved("INBOX", "Archive", &[43]),
            ]
        );
    }

    #[test]
    fn what_is_not_moved_there_is_told_on_its_own_and_its_number_named_by_no_move() {
        // A message removed for good, or marked read, between two filed sits in the same folder:
        // its number in the set would file it too, and a filed one's number in an erase would
        // remove it for good.
        let queue = Queue::holding(vec![
            filing(1),
            erasing(2),
            numbered(3, read()),
            filing(4),
            erasing(5),
        ]);
        let server = Server::default();

        round(&queue, &in_the_inbox(5), &server);

        assert_eq!(server.moved(), vec![moved("INBOX", "Archive", &[41, 44])]);
        assert_eq!(server.erased(), vec![("INBOX".to_owned(), vec![42, 45])]);
        assert_eq!(server.told().len(), 3, "{:?}", server.told());
        assert_eq!(queue.written().len(), 5);
    }

    #[test]
    fn a_move_told_before_goes_alone_and_asks_for_its_earlier_copy() {
        // What is asked before a second copy is made is about one message. In a set it would not be
        // asked, and a server without MOVE would copy the message again beside the copy an earlier
        // telling left.
        let told_before = RecordedOperation {
            already_told: true,
            ..filing(2)
        };
        let queue = Queue::holding(vec![filing(1), told_before, filing(3)]);
        let server = Server::default();

        round(&queue, &in_the_inbox(3), &server);

        assert_eq!(
            server.moved(),
            vec![
                moved("INBOX", "Archive", &[41, 43]),
                moved("INBOX", "Archive", &[42]),
            ]
        );
        assert!(
            server.told()[1]
                .contains(r#"Again { uid: Uid(42), earlier_copy_named: Some("one@example.com") }"#),
            "{:?}",
            server.told()
        );
    }

    #[test]
    fn a_move_does_not_go_ahead_of_an_earlier_instruction_about_its_message() {
        // Archived, then another marked read and archived: told with the first, the second message
        // would be filed before its mark, and the mark sent after it to the folder it left.
        let filed_after_its_mark = RecordedOperation {
            operation: numbered(2, filed()).operation,
            ..numbered(3, filed())
        };
        let queue = Queue::holding(vec![filing(1), numbered(2, read()), filed_after_its_mark]);
        let server = Server::default();

        round(&queue, &in_the_inbox(2), &server);

        assert_eq!(
            server.moved(),
            vec![
                moved("INBOX", "Archive", &[41]),
                moved("INBOX", "Archive", &[42]),
            ]
        );
        assert!(server.told()[1].contains("SetFlags"), "{:?}", server.told());
    }

    #[test]
    fn a_move_found_nowhere_stops_by_itself_and_the_rest_go_together() {
        let queue = Queue::holding(vec![filing(1), filing(2), filing(3)]);
        let index = placing(vec![(1, at("INBOX", 41)), (3, at("INBOX", 43))]);
        let server = Server::default();

        round(&queue, &index, &server);

        assert_eq!(server.moved(), vec![moved("INBOX", "Archive", &[41, 43])]);
        assert_eq!(
            became(&queue),
            vec![
                (1, OperationState::Done, None),
                (
                    2,
                    when_the_message_cannot_be_found(),
                    Some(Stopped::MessageIsNotThere)
                ),
                (3, OperationState::Done, None),
            ]
        );
    }

    #[test]
    fn a_move_taken_back_since_it_was_handed_out_is_left_out_of_what_the_server_is_told() {
        let queue = Queue {
            taken_back: vec![OperationId(2)],
            ..Queue::holding(vec![filing(1), filing(2), filing(3)])
        };
        let server = Server::default();

        round(&queue, &in_the_inbox(3), &server);

        assert_eq!(server.moved(), vec![moved("INBOX", "Archive", &[41, 43])]);
        assert_eq!(
            became(&queue),
            vec![
                (1, OperationState::Done, None),
                (3, OperationState::Done, None),
            ]
        );
    }

    #[test]
    fn moves_to_a_folder_no_longer_here_stop_and_the_server_is_told_nothing() {
        let gone = OperationKind::MoveTo { folder: folder(9) };
        let queue = Queue::holding(vec![numbered(1, gone), numbered(2, gone)]);
        let server = Server::default();

        round(&queue, &in_the_inbox(2), &server);

        assert!(server.told().is_empty(), "{:?}", server.told());
        assert_eq!(
            became(&queue),
            vec![
                (
                    1,
                    OperationState::Conflicted,
                    Some(Stopped::FolderIsNotThere)
                ),
                (
                    2,
                    OperationState::Conflicted,
                    Some(Stopped::FolderIsNotThere)
                ),
            ]
        );
    }

    #[test]
    fn a_move_refused_stops_every_one_told_with_it_and_none_of_them_was_ever_told() {
        let queue = Queue::holding(vec![filing(1), filing(2)]);
        let server = Server::answering(Err(MailActionError::Refused));

        round(&queue, &in_the_inbox(2), &server);

        assert_eq!(
            became(&queue)
                .iter()
                .map(|(id, _, stopped)| (*id, *stopped))
                .collect::<Vec<_>>(),
            vec![
                (1, Some(Stopped::TheServerRefused)),
                (2, Some(Stopped::TheServerRefused)),
            ]
        );
        assert_eq!(
            *queue.untouched.lock().expect("test lock"),
            vec![OperationId(1), OperationId(2)]
        );
    }

    #[test]
    fn a_move_refused_after_its_copies_leaves_every_one_told() {
        // Without MOVE the copies come first, and a removal refused after them leaves them where
        // the messages were going.
        let queue = Queue::holding(vec![filing(1), filing(2)]);
        let server = Server::answering(Err(MailActionError::RefusedPartWay));

        round(&queue, &in_the_inbox(2), &server);

        assert_eq!(
            became(&queue)
                .iter()
                .map(|(id, _, stopped)| (*id, *stopped))
                .collect::<Vec<_>>(),
            vec![
                (1, Some(Stopped::TheServerRefused)),
                (2, Some(Stopped::TheServerRefused)),
            ]
        );
        assert!(
            queue.untouched.lock().expect("test lock").is_empty(),
            "copied on the server, and said to have never happened"
        );
    }

    /// A change of flags as the server heard it: the mailbox, the numbers it named, and the flags
    /// added and taken away.
    type Marking = (String, Vec<u32>, Flags, Flags);

    fn unread() -> OperationKind {
        OperationKind::SetFlags {
            add: Flags::NONE,
            remove: Flags::SEEN,
        }
    }

    fn starred() -> OperationKind {
        OperationKind::SetFlags {
            add: Flags::FLAGGED,
            remove: Flags::NONE,
        }
    }

    /// An instruction to mark message `id` in folder 1 read.
    fn marking(id: i64) -> RecordedOperation {
        numbered(id, read())
    }

    fn marked(mailbox: &str, uids: &[u32], add: Flags) -> Marking {
        (mailbox.to_owned(), uids.to_vec(), add, Flags::NONE)
    }

    /// Message `number` in folder 1, marked read.
    fn read_on(number: u32) -> (FolderId, Uid, Flags, Flags) {
        (
            folder(1),
            Uid::new(number).expect("non-zero"),
            Flags::SEEN,
            Flags::NONE,
        )
    }

    #[test]
    fn messages_marked_alike_in_one_folder_are_told_as_one() {
        // A press over many is one instruction a message. Told one at a time, each opens the
        // folder again and is a command of its own, every one a trip to the server and back.
        let queue = Queue::holding(vec![marking(1), marking(2), marking(3)]);
        let server = Server::default();

        let applied = round(&queue, &in_the_inbox(3), &server);

        assert_eq!(
            server.marked(),
            vec![marked("INBOX", &[41, 42, 43], Flags::SEEN)]
        );
        assert_eq!(server.told().len(), 1, "{:?}", server.told());
        assert_eq!(
            became(&queue),
            vec![
                (1, OperationState::Done, None),
                (2, OperationState::Done, None),
                (3, OperationState::Done, None),
            ]
        );
        assert_eq!(applied.carried_out, 3);
        assert_eq!(applied.relocated, 0, "a flag moves nothing");
    }

    #[test]
    fn each_mark_the_server_took_is_written_onto_its_own_copy() {
        let queue = Queue::holding(vec![marking(1), marking(2), marking(3)]);
        let index = in_the_inbox(3);

        round(&queue, &index, &Server::default());

        assert_eq!(
            *index.confirmed.lock().expect("test lock"),
            vec![read_on(41), read_on(42), read_on(43)]
        );
    }

    #[test]
    fn marks_the_index_will_not_take_are_each_told_again_rather_than_forgotten() {
        let queue = Queue::holding(vec![marking(1), marking(2), marking(3)]);
        let index = Index {
            will_not_take_it: true,
            ..in_the_inbox(3)
        };

        let applied = round(&queue, &index, &Server::default());

        assert_eq!(
            became(&queue),
            vec![
                (1, OperationState::Pending, None),
                (2, OperationState::Pending, None),
                (3, OperationState::Pending, None),
            ]
        );
        assert_eq!(applied.carried_out, 0);
    }

    #[test]
    fn each_change_of_flags_is_told_its_own() {
        let queue = Queue::holding(vec![
            marking(1),
            numbered(2, starred()),
            marking(3),
            numbered(4, starred()),
        ]);
        let server = Server::default();

        round(&queue, &in_the_inbox(4), &server);

        assert_eq!(
            server.marked(),
            vec![
                marked("INBOX", &[41, 43], Flags::SEEN),
                marked("INBOX", &[42, 44], Flags::FLAGGED),
            ]
        );
    }

    #[test]
    fn marks_in_two_folders_or_two_generations_are_not_told_together() {
        let renumbered = Position {
            uid_validity: UidValidity::new(8).expect("non-zero"),
            ..at("INBOX", 43)
        };
        let queue = Queue::holding(vec![marking(1), marking(2), marking(3)]);
        let index = placing(vec![
            (1, at("INBOX", 41)),
            (2, at("Sent", 42)),
            (3, renumbered),
        ]);
        let server = Server::default();

        round(&queue, &index, &server);

        assert_eq!(
            server.marked(),
            vec![
                marked("INBOX", &[41], Flags::SEEN),
                marked("Sent", &[42], Flags::SEEN),
                marked("INBOX", &[43], Flags::SEEN),
            ]
        );
    }

    #[test]
    fn a_mark_told_before_goes_with_the_others() {
        // Told again, a change of flags changes nothing, so there is nothing to ask first.
        let told_before = RecordedOperation {
            already_told: true,
            ..marking(2)
        };
        let queue = Queue::holding(vec![marking(1), told_before, marking(3)]);
        let server = Server::default();

        round(&queue, &in_the_inbox(3), &server);

        assert_eq!(
            server.marked(),
            vec![marked("INBOX", &[41, 42, 43], Flags::SEEN)]
        );
    }

    #[test]
    fn what_is_not_marked_alike_is_told_on_its_own_and_its_number_named_by_no_mark() {
        let queue = Queue::holding(vec![marking(1), filing(2), erasing(3), marking(4)]);
        let server = Server::default();

        round(&queue, &in_the_inbox(4), &server);

        assert_eq!(
            server.marked(),
            vec![marked("INBOX", &[41, 44], Flags::SEEN)]
        );
        assert_eq!(server.moved(), vec![moved("INBOX", "Archive", &[42])]);
        assert_eq!(server.erased(), vec![("INBOX".to_owned(), vec![43])]);
    }

    #[test]
    fn a_mark_does_not_go_ahead_of_an_earlier_change_to_its_message() {
        // One read, then another unread and read again: told with the first, the last mark would
        // reach the server before the one it undoes, and the message would end unread.
        let read_again = RecordedOperation {
            operation: numbered(2, read()).operation,
            ..numbered(3, read())
        };
        let queue = Queue::holding(vec![marking(1), numbered(2, unread()), read_again]);
        let server = Server::default();

        round(&queue, &in_the_inbox(2), &server);

        assert_eq!(
            server.marked(),
            vec![
                marked("INBOX", &[41], Flags::SEEN),
                ("INBOX".to_owned(), vec![42], Flags::NONE, Flags::SEEN),
                marked("INBOX", &[42], Flags::SEEN),
            ]
        );
    }

    #[test]
    fn marks_refused_are_each_let_go_and_nothing_is_written_back() {
        let queue = Queue::holding(vec![marking(1), marking(2)]);
        let index = in_the_inbox(2);

        let applied = round(
            &queue,
            &index,
            &Server::answering(Err(MailActionError::Refused)),
        );

        assert_eq!(applied.let_go, 2);
        assert!(index.confirmed.lock().expect("test lock").is_empty());
    }
}
