use std::collections::{HashMap, HashSet};
use std::sync::Mutex;

use super::*;
use crate::ports::op_log::{
    Fold, OperationId, OperationLogError, OwedRead, RecordedOperation, Written,
};
use crate::ports::placement::{PlacementError, Position};
use lyonoyl_domain::message::MessageId;
use lyonoyl_domain::operation::{OperationState, Stopped};

fn message(value: u64) -> MessageId {
    MessageId::new(value).expect("non-zero")
}

fn folder(value: u64) -> FolderId {
    FolderId::new(value).expect("non-zero")
}

fn target(message_id: u64, folder_id: u64) -> OperationTarget {
    OperationTarget::new(message(message_id), folder(folder_id))
}

/// Account "a", known to the index as 1: its inbox is 10, its archive 11, its trash 12, its drafts
/// 13, a folder of the person's own 14 and all its mail 15. Account "b", known as 2: its inbox is
/// 20 and it marks neither an archive nor all its mail. Account "c", known as 3, marks no archive
/// and keeps all its mail in 31, as Gmail does, with its inbox at 30.
fn of_a(message_id: u64, folder_id: u64) -> Chosen {
    Chosen {
        target: target(message_id, folder_id),
        owner: Some(Owner {
            id: "a".into(),
            number: 1,
        }),
    }
}

fn of_b(message_id: u64, folder_id: u64) -> Chosen {
    Chosen {
        target: target(message_id, folder_id),
        owner: Some(Owner {
            id: "b".into(),
            number: 2,
        }),
    }
}

fn of_c(message_id: u64, folder_id: u64) -> Chosen {
    Chosen {
        target: target(message_id, folder_id),
        owner: Some(Owner {
            id: "c".into(),
            number: 3,
        }),
    }
}

fn of_nobody(message_id: u64, folder_id: u64) -> Chosen {
    Chosen {
        target: target(message_id, folder_id),
        owner: None,
    }
}

/// One account's folders and what each is for, as its own index knows them.
struct Places(HashMap<FolderId, FolderRole>);

impl Placements for Places {
    fn where_it_sits(&self, _: FolderId, _: MessageId) -> Result<Option<Position>, PlacementError> {
        Ok(None)
    }

    fn mailbox_of(&self, _: FolderId) -> Result<Option<String>, PlacementError> {
        unreachable!("a press tells no server")
    }

    fn name_of(&self, _: MessageId) -> Result<Option<String>, PlacementError> {
        unreachable!("a press tells no server")
    }

    fn folder_for(&self, _: i64, role: FolderRole) -> Result<Option<FolderId>, PlacementError> {
        Ok(self
            .0
            .iter()
            .filter(|(_, is)| **is == role)
            .map(|(folder, _)| *folder)
            .min())
    }

    fn role_of(&self, _: i64, folder: FolderId) -> Result<Option<FolderRole>, PlacementError> {
        Ok(self.0.get(&folder).copied())
    }

    fn confirmed_flags(
        &self,
        _: FolderId,
        _: &Position,
        _: Flags,
        _: Flags,
    ) -> Result<bool, PlacementError> {
        unreachable!("a press tells no server")
    }
}

fn places() -> HashMap<i64, Places> {
    let keeping = |folders: &[(u64, FolderRole)]| {
        Places(
            folders
                .iter()
                .map(|(id, role)| (folder(*id), *role))
                .collect(),
        )
    };
    HashMap::from([
        (
            1,
            keeping(&[
                (10, FolderRole::Inbox),
                (11, FolderRole::Archive),
                (12, FolderRole::Trash),
                (13, FolderRole::Drafts),
                (14, FolderRole::Custom),
                (15, FolderRole::AllMail),
                (16, FolderRole::Junk),
                (17, FolderRole::Junk),
            ]),
        ),
        (2, keeping(&[(20, FolderRole::Inbox)])),
        (
            3,
            keeping(&[
                (30, FolderRole::Inbox),
                (31, FolderRole::AllMail),
                (32, FolderRole::Junk),
            ]),
        ),
    ])
}

/// One message's share of a press as the queue wrote it: the account, what its fold replaced, and
/// what it wrote in their place.
type Wrote = (String, Vec<OperationId>, Option<MailOperation>);

/// A queue that keeps what it is told, and can be told to refuse.
#[derive(Default)]
struct Queue {
    /// What is waiting, by account, as the write finds it.
    waiting: Mutex<Vec<(String, RecordedOperation)>>,
    /// What a read made before the write would have found: a moment that has passed by the time
    /// the press is written.
    before: Vec<(String, RecordedOperation)>,
    /// Every press written, one entry a write.
    written: Mutex<Vec<Vec<Wrote>>>,
    /// A write that fails outright.
    broken: bool,
    /// What a way back finds still waiting, and takes away.
    cancellable: HashSet<OperationTarget>,
    /// What fails when its way back is asked for.
    unreadable: HashSet<OperationTarget>,
}

impl Queue {
    fn writes(&self) -> Vec<Vec<Wrote>> {
        self.written.lock().expect("test lock").clone()
    }
}

impl OperationLog for Queue {
    fn stops(
        &self,
        _: &str,
    ) -> Result<Vec<crate::ports::op_log::Stop>, crate::ports::op_log::OperationLogError> {
        unreachable!("a press reads no folder")
    }

    fn clear_stops(
        &self,
        _: &[crate::ports::op_log::OperationId],
    ) -> Result<usize, crate::ports::op_log::OperationLogError> {
        unreachable!("a press reads no folder")
    }

    fn due(&self, _: &str, _: usize) -> Result<Vec<RecordedOperation>, OperationLogError> {
        unreachable!("a press carries nothing out")
    }

    fn attempted(
        &self,
        _: OperationId,
        _: OperationState,
        _: Option<Stopped>,
        _: std::time::Duration,
    ) -> Result<(), OperationLogError> {
        unreachable!("a press tells no server")
    }

    fn about_to_tell(&self, _: OperationId) -> Result<(), OperationLogError> {
        unreachable!("a press tells no server")
    }

    fn refused_untouched(&self, _: OperationId) -> Result<(), OperationLogError> {
        unreachable!("a press tells no server")
    }

    fn let_go(&self, _: OperationId) -> Result<(), OperationLogError> {
        unreachable!("a press tells no server")
    }

    fn release(&self, _: &[OperationId]) -> Result<(), OperationLogError> {
        unreachable!("a press hands nothing out")
    }

    fn cancel(&self, _: &str, target: OperationTarget) -> Result<usize, OperationLogError> {
        if self.unreadable.contains(&target) {
            return Err(OperationLogError::Unavailable);
        }
        Ok(usize::from(self.cancellable.contains(&target)))
    }

    fn try_again(&self, _: &str, _: OperationTarget) -> Result<usize, OperationLogError> {
        unreachable!("a press puts nothing back")
    }

    fn give_up(&self, _: &str, _: OperationTarget) -> Result<usize, OperationLogError> {
        unreachable!("nothing here stopped")
    }

    fn folder_reset(&self, _: &str, _: FolderId) -> Result<usize, OperationLogError> {
        unreachable!("a press resets no folder")
    }

    fn folder_found(&self, _: &str, _: FolderId) -> Result<usize, OperationLogError> {
        unreachable!("a press reads no folder")
    }

    fn outstanding_for(
        &self,
        account_id: &str,
        target: OperationTarget,
    ) -> Result<Vec<RecordedOperation>, OperationLogError> {
        Ok(self
            .before
            .iter()
            .filter(|(account, one)| account == account_id && one.operation.target == target)
            .map(|(_, one)| *one)
            .collect())
    }

    fn settled_for(
        &self,
        _: &str,
        _: OperationTarget,
    ) -> Result<Option<RecordedOperation>, OperationLogError> {
        Ok(None)
    }

    fn owed_a_read(&self, _: &str) -> Result<Vec<OwedRead>, OperationLogError> {
        unreachable!("a press reads nothing back")
    }

    fn read_back(&self, _: &[OperationId]) -> Result<usize, OperationLogError> {
        unreachable!("a press reads nothing back")
    }

    fn still_named(&self, _: &str) -> Result<Vec<MessageId>, OperationLogError> {
        unreachable!("a press names nothing")
    }

    fn folders_gone(&self, _: &str, _: &[FolderId]) -> Result<usize, OperationLogError> {
        unreachable!("a press removes no folder")
    }

    fn owes_a_read(&self, _: &str, _: MessageId) -> Result<bool, OperationLogError> {
        Ok(false)
    }

    fn record(
        &self,
        _: &str,
        _: &[OperationId],
        _: Option<MailOperation>,
    ) -> Result<u64, OperationLogError> {
        unreachable!("a press is written whole, never a message at a time")
    }

    fn record_folded(
        &self,
        asking: &[Asking],
        fold: &Fold<'_>,
    ) -> Result<Written, OperationLogError> {
        if self.broken {
            return Err(OperationLogError::Unavailable);
        }
        let waiting = self.waiting.lock().expect("test lock");
        let mut press = Vec::new();
        let mut wrote = Vec::new();
        for one in asking {
            let mine: Vec<RecordedOperation> = waiting
                .iter()
                .filter(|(account, recorded)| {
                    *account == one.account_id && recorded.operation.target == one.operation.target
                })
                .map(|(_, recorded)| *recorded)
                .collect();
            let (replacing, operation) = fold(&mine, one.operation);
            let writes = !replacing.is_empty() || operation.is_some();
            if writes {
                press.push((one.account_id.clone(), replacing, operation));
            }
            wrote.push(writes);
        }
        if press.is_empty() {
            return Ok(Written { wrote, stand: 0 });
        }
        let mut written = self.written.lock().expect("test lock");
        written.push(press);
        Ok(Written {
            wrote,
            stand: 40 + written.len() as u64,
        })
    }
}

fn acting(queue: &Queue) -> ActOnSeveral<&Queue, Places> {
    ActOnSeveral::new(queue, places())
}

/// What each recording of the one write says, as message, folder and kind.
fn said(queue: &Queue) -> Vec<(u64, u64, Option<OperationKind>)> {
    let writes = queue.writes();
    assert_eq!(writes.len(), 1, "a press is one write");
    writes[0]
        .iter()
        .map(|(_, _, operation)| {
            let operation = operation.expect("an instruction");
            (
                operation.target.message.get(),
                operation.target.folder.get(),
                Some(operation.kind),
            )
        })
        .collect()
}

#[test]
fn a_press_is_one_write_holding_every_message_with_each_account_told_once() {
    let queue = Queue::default();

    let pressed = acting(&queue)
        .press(
            &[of_a(1, 10), of_b(2, 20), of_a(3, 10)],
            Press::MarkRead(true),
        )
        .expect("written");

    assert_eq!(
        pressed.filed,
        vec![target(1, 10), target(2, 20), target(3, 10)]
    );
    assert_eq!(pressed.accounts, vec!["a".to_owned(), "b".to_owned()]);
    assert_eq!(pressed.stand, 41);
    let read = Some(OperationKind::SetFlags {
        add: Flags::SEEN,
        remove: Flags::NONE,
    });
    assert_eq!(
        said(&queue),
        vec![(1, 10, read), (2, 20, read), (3, 10, read)]
    );
    assert_eq!(
        queue.writes()[0]
            .iter()
            .map(|(account, _, _)| account.as_str())
            .collect::<Vec<_>>(),
        vec!["a", "b", "a"]
    );
}

#[test]
fn a_message_sent_twice_is_asked_about_once() {
    let queue = Queue::default();

    let pressed = acting(&queue)
        .press(&[of_a(1, 10), of_a(1, 10)], Press::MarkRead(true))
        .expect("written");

    assert_eq!(pressed.filed, vec![target(1, 10)]);
    assert_eq!(said(&queue).len(), 1);
}

#[test]
fn marking_read_adds_the_seen_flag_and_marking_unread_takes_it_away() {
    for (read, add, remove) in [
        (true, Flags::SEEN, Flags::NONE),
        (false, Flags::NONE, Flags::SEEN),
    ] {
        let queue = Queue::default();
        acting(&queue)
            .press(&[of_a(1, 10)], Press::MarkRead(read))
            .expect("written");

        assert_eq!(
            said(&queue),
            vec![(1, 10, Some(OperationKind::SetFlags { add, remove }))]
        );
    }
}

#[test]
fn flagging_adds_the_flag_and_unflagging_takes_it_away() {
    // On every account's messages at once, wherever each of them is: a flag is refused for no
    // folder, the trash and the drafts included.
    for (flagged, add, remove) in [
        (true, Flags::FLAGGED, Flags::NONE),
        (false, Flags::NONE, Flags::FLAGGED),
    ] {
        let queue = Queue::default();
        let pressed = acting(&queue)
            .press(
                &[of_a(1, 10), of_b(2, 20), of_a(3, 12), of_a(4, 13)],
                Press::Flag(flagged),
            )
            .expect("written");

        let kind = Some(OperationKind::SetFlags { add, remove });
        assert_eq!(
            said(&queue),
            vec![(1, 10, kind), (2, 20, kind), (3, 12, kind), (4, 13, kind)]
        );
        assert_eq!(pressed.filed.len(), 4);
        assert_eq!(pressed.accounts, vec!["a".to_owned(), "b".to_owned()]);
    }
}

#[test]
fn a_flag_is_folded_into_what_is_waiting_without_touching_whether_it_is_read() {
    // Marked read a moment ago and not told yet: one instruction says both. Flagged a moment ago
    // and unflagged now: the later word is the one the server is told.
    let marked = |id, message, add| {
        (
            "a".to_owned(),
            RecordedOperation {
                id: OperationId(id),
                operation: MailOperation {
                    target: target(message, 10),
                    kind: OperationKind::SetFlags {
                        add,
                        remove: Flags::NONE,
                    },
                    state: OperationState::Pending,
                },
                attempts: 0,
                stopped: None,
                already_told: false,
            },
        )
    };
    for (message, flagged, add, remove) in [
        (1, true, Flags::SEEN.with(Flags::FLAGGED), Flags::NONE),
        (1, false, Flags::SEEN, Flags::FLAGGED),
        (2, false, Flags::NONE, Flags::FLAGGED),
        (2, true, Flags::FLAGGED, Flags::NONE),
    ] {
        let queue = Queue {
            waiting: Mutex::new(vec![
                marked(7, 1, Flags::SEEN),
                marked(8, 2, Flags::FLAGGED),
            ]),
            ..Queue::default()
        };

        acting(&queue)
            .press(&[of_a(message, 10)], Press::Flag(flagged))
            .expect("written");

        let writes = queue.writes();
        let (_, replaced, operation) = &writes[0][0];
        assert_eq!(replaced, &[OperationId(message as i64 + 6)]);
        assert_eq!(
            operation.expect("an instruction").kind,
            OperationKind::SetFlags { add, remove },
            "message {message}, flagged {flagged}"
        );
    }
}

#[test]
fn a_press_holding_a_message_of_no_account_here_is_refused_whole() {
    let queue = Queue::default();

    let refused = acting(&queue)
        .press(&[of_a(1, 10), of_nobody(2, 30)], Press::MarkRead(true))
        .expect_err("refused");

    assert!(matches!(refused, UseCaseError::NotOnThisDevice));
    assert!(queue.writes().is_empty());
}

#[test]
fn an_archive_reaching_an_account_that_marks_no_archive_is_refused_whole() {
    let queue = Queue::default();

    let refused = acting(&queue)
        .press(&[of_a(1, 10), of_b(2, 20)], Press::Archive)
        .expect_err("refused");

    assert!(matches!(refused, UseCaseError::NoArchive));
    assert!(queue.writes().is_empty());
}

#[test]
fn an_account_that_marks_no_archive_archives_into_all_mail_as_gmail_does() {
    let queue = Queue::default();

    let pressed = acting(&queue)
        .press(&[of_c(1, 30)], Press::Archive)
        .expect("written");

    assert_eq!(pressed.filed, vec![target(1, 30)]);
    assert_eq!(
        said(&queue),
        vec![(1, 30, Some(OperationKind::MoveTo { folder: folder(31) }))]
    );
}

#[test]
fn an_account_that_marks_an_archive_archives_there_rather_than_into_all_mail() {
    let queue = Queue::default();

    acting(&queue)
        .press(&[of_a(1, 10), of_a(2, 15)], Press::Archive)
        .expect("written");

    assert_eq!(
        said(&queue),
        vec![
            (1, 10, Some(OperationKind::MoveTo { folder: folder(11) })),
            (2, 15, Some(OperationKind::MoveTo { folder: folder(11) })),
        ]
    );
}

#[test]
fn a_message_in_all_mail_of_an_account_that_marks_no_archive_is_archived_already() {
    let queue = Queue::default();

    let pressed = acting(&queue)
        .press(&[of_c(1, 31), of_c(2, 30)], Press::Archive)
        .expect("written");

    assert_eq!(pressed.filed, vec![target(2, 30)]);
    assert_eq!(
        said(&queue),
        vec![(2, 30, Some(OperationKind::MoveTo { folder: folder(31) }))]
    );
}

#[test]
fn junk_goes_into_the_folder_its_own_account_marks_for_it_from_wherever_it_is() {
    let queue = Queue::default();

    let pressed = acting(&queue)
        .press(&[of_a(1, 10), of_c(2, 30), of_a(3, 12)], Press::Junk(true))
        .expect("written");

    assert_eq!(
        pressed.filed,
        vec![target(1, 10), target(2, 30), target(3, 12)]
    );
    assert_eq!(
        said(&queue),
        vec![
            (1, 10, Some(OperationKind::MoveTo { folder: folder(16) })),
            (2, 30, Some(OperationKind::MoveTo { folder: folder(32) })),
            (3, 12, Some(OperationKind::MoveTo { folder: folder(16) })),
        ]
    );
}

#[test]
fn what_is_not_junk_goes_out_of_the_junk_folder_into_its_own_accounts_inbox() {
    let queue = Queue::default();

    let pressed = acting(&queue)
        .press(&[of_a(1, 16), of_c(2, 32)], Press::Junk(false))
        .expect("written");

    assert_eq!(pressed.filed, vec![target(1, 16), target(2, 32)]);
    assert_eq!(
        said(&queue),
        vec![
            (1, 16, Some(OperationKind::MoveTo { folder: folder(10) })),
            (2, 32, Some(OperationKind::MoveTo { folder: folder(30) })),
        ]
    );
}

#[test]
fn a_message_that_is_already_what_it_is_called_stays_where_it_is() {
    // Junk in any folder its server marks for it, of which an account can have two; and what is in
    // the archive was never junk, so calling it so does not bring it back to the inbox.
    let queue = Queue::default();
    let pressed = acting(&queue)
        .press(&[of_a(1, 16), of_a(2, 17), of_a(3, 10)], Press::Junk(true))
        .expect("written");
    assert_eq!(pressed.filed, vec![target(3, 10)]);

    let queue = Queue::default();
    let pressed = acting(&queue)
        .press(
            &[of_a(1, 11), of_a(2, 10), of_b(3, 20), of_a(4, 17)],
            Press::Junk(false),
        )
        .expect("an account that marks no folder for junk has none to take out of one");
    assert_eq!(pressed.filed, vec![target(4, 17)]);
    assert_eq!(
        said(&queue),
        vec![(4, 17, Some(OperationKind::MoveTo { folder: folder(10) }))]
    );
}

#[test]
fn junk_reaching_an_account_that_marks_no_folder_for_it_is_refused_whole() {
    let queue = Queue::default();

    let refused = acting(&queue)
        .press(&[of_a(1, 10), of_b(2, 20)], Press::Junk(true))
        .expect_err("refused");

    assert!(matches!(refused, UseCaseError::NoJunk));
    assert!(queue.writes().is_empty());
}

#[test]
fn what_is_not_junk_is_refused_where_its_account_has_no_inbox_to_take_it() {
    let queue = Queue::default();
    let no_inbox = Places(HashMap::from([(folder(16), FolderRole::Junk)]));

    let refused = ActOnSeveral::new(&queue, HashMap::from([(1, no_inbox)]))
        .press(&[of_a(1, 16)], Press::Junk(false))
        .expect_err("refused");

    assert!(matches!(refused, UseCaseError::NotOnThisDevice));
    assert!(queue.writes().is_empty());
}

#[test]
fn a_message_already_where_the_press_puts_it_is_not_filed_there_again() {
    let queue = Queue::default();
    let pressed = acting(&queue)
        .press(&[of_a(1, 10), of_a(2, 11)], Press::Archive)
        .expect("written");
    assert_eq!(pressed.filed, vec![target(1, 10)]);
    assert_eq!(
        said(&queue),
        vec![(1, 10, Some(OperationKind::MoveTo { folder: folder(11) }))]
    );

    let queue = Queue::default();
    let pressed = acting(&queue)
        .press(
            &[of_a(1, 12), of_a(2, 10)],
            Press::Delete(DeleteIntent::ToTrash),
        )
        .expect("written");
    assert_eq!(pressed.filed, vec![target(2, 10)]);

    let queue = Queue::default();
    let pressed = acting(&queue)
        .press(&[of_a(1, 14), of_a(2, 10)], Press::MoveTo(folder(14)))
        .expect("written");
    assert_eq!(pressed.filed, vec![target(2, 10)]);
}

#[test]
fn a_press_with_nothing_left_to_write_writes_nothing() {
    let queue = Queue::default();

    let pressed = acting(&queue)
        .press(&[of_a(1, 11), of_a(2, 11)], Press::Archive)
        .expect("nothing to do is not a refusal");

    assert_eq!(pressed, Pressed::default());
    assert!(queue.writes().is_empty());

    let pressed = acting(&queue)
        .press(&[], Press::MarkRead(true))
        .expect("nothing asked");
    assert_eq!(pressed, Pressed::default());
}

#[test]
fn messages_in_the_trash_are_thrown_away_for_good_when_that_is_asked() {
    let queue = Queue::default();

    let pressed = acting(&queue)
        .press(
            &[of_a(1, 12), of_a(2, 12)],
            Press::Delete(DeleteIntent::Permanently),
        )
        .expect("written");

    assert_eq!(pressed.filed, vec![target(1, 12), target(2, 12)]);
    let forever = Some(OperationKind::Delete {
        intent: DeleteIntent::Permanently,
    });
    assert_eq!(said(&queue), vec![(1, 12, forever), (2, 12, forever)]);
}

#[test]
fn nothing_outside_the_trash_is_thrown_away_for_good_and_the_press_is_refused_whole() {
    // A window that took the rows it held for the whole of a selection still growing would ask
    // this of mail in the inbox: nothing would bring it back.
    for outside in [of_a(2, 10), of_a(2, 11), of_a(2, 99), of_b(2, 20)] {
        let queue = Queue::default();

        let refused = acting(&queue)
            .press(
                &[of_a(1, 12), outside],
                Press::Delete(DeleteIntent::Permanently),
            )
            .expect_err("refused");

        assert!(
            matches!(refused, UseCaseError::NotInTheTrash),
            "{refused:?}"
        );
        assert!(queue.writes().is_empty());
    }
}

#[test]
fn into_the_trash_of_an_account_that_keeps_none_is_written_and_left_to_stop_when_it_is_told() {
    // Whether there is a trash is decided against the account when the server is told, which
    // stops it with a reason on its row rather than deleting it for good.
    let queue = Queue::default();

    let pressed = acting(&queue)
        .press(&[of_b(2, 20)], Press::Delete(DeleteIntent::ToTrash))
        .expect("written");

    assert_eq!(pressed.filed, vec![target(2, 20)]);
}

#[test]
fn a_move_is_refused_whole_into_another_accounts_folder_or_one_that_means_something_else() {
    let queue = Queue::default();
    let refused = acting(&queue)
        .press(&[of_a(1, 10), of_b(2, 20)], Press::MoveTo(folder(14)))
        .expect_err("folder 14 is not one of b's");
    assert!(matches!(refused, UseCaseError::NotOnThisDevice));

    let refused = acting(&queue)
        .press(&[of_a(1, 10)], Press::MoveTo(folder(13)))
        .expect_err("drafts take no filed mail");
    assert!(matches!(refused, UseCaseError::FolderCannotReceive));

    assert!(queue.writes().is_empty());
}

#[test]
fn what_is_waiting_about_a_message_is_folded_into_the_press() {
    let earlier = RecordedOperation {
        id: OperationId(7),
        operation: MailOperation {
            target: target(1, 10),
            kind: OperationKind::SetFlags {
                add: Flags::SEEN,
                remove: Flags::NONE,
            },
            state: OperationState::Pending,
        },
        attempts: 0,
        stopped: None,
        already_told: false,
    };
    let queue = Queue {
        waiting: Mutex::new(vec![("a".into(), earlier)]),
        ..Queue::default()
    };

    // Read a moment ago and unread now: the later word takes the earlier one's place, rather than
    // queueing behind it.
    let pressed = acting(&queue)
        .press(&[of_a(1, 10)], Press::MarkRead(false))
        .expect("written");

    assert_eq!(pressed.filed, vec![target(1, 10)]);
    assert_eq!(
        queue.writes(),
        vec![vec![(
            "a".to_owned(),
            vec![OperationId(7)],
            Some(MailOperation {
                target: target(1, 10),
                kind: OperationKind::SetFlags {
                    add: Flags::NONE,
                    remove: Flags::SEEN,
                },
                state: OperationState::Pending,
            }),
        )]]
    );
}

#[test]
fn a_press_is_folded_against_the_queue_as_the_write_finds_it() {
    // A read made before the write found a mark waiting that a push has told since: folded over,
    // that mark would be replaced while the server is already carrying it out.
    let told = RecordedOperation {
        id: OperationId(7),
        operation: MailOperation {
            target: target(1, 10),
            kind: OperationKind::SetFlags {
                add: Flags::SEEN,
                remove: Flags::NONE,
            },
            state: OperationState::Pending,
        },
        attempts: 0,
        stopped: None,
        already_told: false,
    };
    let queue = Queue {
        before: vec![("a".into(), told)],
        ..Queue::default()
    };

    acting(&queue)
        .press(&[of_a(1, 10)], Press::MarkRead(false))
        .expect("written");

    let writes = queue.writes();
    assert_eq!(writes.len(), 1);
    assert_eq!(
        writes[0][0].1,
        Vec::<OperationId>::new(),
        "nothing replaced"
    );
}

#[test]
fn a_press_the_queue_cannot_write_writes_none_of_it() {
    let queue = Queue {
        broken: true,
        ..Queue::default()
    };

    let refused = acting(&queue)
        .press(&[of_a(1, 10), of_a(2, 10)], Press::MarkRead(true))
        .expect_err("unwritable");

    assert!(matches!(refused, UseCaseError::StorageUnavailable));
    assert!(queue.writes().is_empty());
}

#[test]
fn taking_a_press_back_brings_back_what_can_come_and_skips_a_message_whose_account_has_gone() {
    let queue = Queue {
        cancellable: HashSet::from([target(1, 10), target(3, 20)]),
        ..Queue::default()
    };

    let together = acting(&queue)
        .take_back(&[
            of_a(1, 10),
            of_nobody(2, 30),
            of_b(3, 20),
            // Nothing can be done for this one: it is not waiting, and nothing settled is known.
            of_a(4, 10),
        ])
        .expect("taken back");

    assert_eq!(together.back, vec![target(1, 10), target(3, 20)]);
    assert_eq!(together.accounts, vec!["a".to_owned(), "b".to_owned()]);
}

#[test]
fn taking_a_press_back_stops_where_it_fails_and_says_what_came_back_before_it() {
    let queue = Queue {
        cancellable: HashSet::from([target(1, 10), target(3, 10)]),
        unreadable: HashSet::from([target(2, 10)]),
        ..Queue::default()
    };

    let together = acting(&queue)
        .take_back(&[of_a(1, 10), of_a(2, 10), of_a(3, 10)])
        .expect("what came back is the answer");

    assert_eq!(together.back, vec![target(1, 10)]);
    assert_eq!(together.accounts, vec!["a".to_owned()]);
}

#[test]
fn taking_a_press_back_that_fails_before_anything_came_back_is_refused() {
    let queue = Queue {
        cancellable: HashSet::from([target(3, 10)]),
        unreadable: HashSet::from([target(1, 10)]),
        ..Queue::default()
    };

    let refused = acting(&queue)
        .take_back(&[of_a(1, 10), of_a(3, 10)])
        .expect_err("refused");

    assert!(matches!(refused, UseCaseError::StorageUnavailable));
}
