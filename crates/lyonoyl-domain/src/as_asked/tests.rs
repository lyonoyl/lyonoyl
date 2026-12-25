use std::collections::BTreeMap;

use proptest::prelude::*;

use super::*;

fn message(id: u64) -> MessageId {
    MessageId::new(id).expect("non-zero")
}

fn folder(id: u64) -> FolderId {
    FolderId::new(id).expect("non-zero")
}

fn asked(on: u64, in_folder: u64, change: Change) -> Asked {
    Asked {
        message: message(on),
        folder: folder(in_folder),
        change,
    }
}

fn into(id: u64) -> Change {
    Change::Leaves {
        to: Some(folder(id)),
    }
}

fn read(seen: bool) -> Change {
    Change::Marked {
        seen: Some(seen),
        flagged: None,
    }
}

fn flag(flagged: bool) -> Change {
    Change::Marked {
        seen: None,
        flagged: Some(flagged),
    }
}

fn held(on: u64, in_folder: u64, unread: bool) -> Held {
    Held {
        message: message(on),
        folder: folder(in_folder),
        unread,
    }
}

fn inbox(id: FolderId) -> bool {
    id == folder(1)
}

#[test]
fn nothing_asked_is_nothing_to_lay_over() {
    let folded = AsAsked::of([]);

    assert!(folded.is_empty());
    assert_eq!(
        folded.counted(&[held(1, 1, true)], inbox),
        Counted::default()
    );
}

#[test]
fn the_later_word_wins() {
    let folded = AsAsked::of([
        asked(1, 1, read(true)),
        asked(1, 1, flag(false)),
        asked(1, 1, read(false)),
        asked(1, 1, flag(true)),
    ]);

    let copy = folded.copy(message(1), folder(1)).expect("asked about");
    assert_eq!(copy.seen, Some(false));
    assert_eq!(copy.flagged, Some(true));
}

#[test]
fn reading_a_message_and_flagging_it_leave_each_other_alone() {
    let read_then_flagged = AsAsked::of([asked(1, 1, read(true)), asked(1, 1, flag(true))]);
    let flagged_then_read = AsAsked::of([asked(1, 1, flag(true)), asked(1, 1, read(true))]);
    let said_as_one = AsAsked::of([asked(
        1,
        1,
        Change::Marked {
            seen: Some(true),
            flagged: Some(true),
        },
    )]);

    assert_eq!(read_then_flagged, flagged_then_read);
    assert_eq!(read_then_flagged, said_as_one);

    let only_flagged = AsAsked::of([asked(1, 1, flag(true))]);
    assert_eq!(
        only_flagged
            .copy(message(1), folder(1))
            .map(|one| (one.asked_seen(), one.asked_flagged())),
        Some((None, Some(true))),
        "whether it was read is still the server's to say"
    );
}

#[test]
fn a_mark_is_about_the_copy_it_names_and_no_other() {
    // A message sits in more than one folder, and a server keeps its marks per folder: reading
    // it in the inbox says nothing about the copy in the archive, and neither does flagging it.
    let folded = AsAsked::of([asked(1, 1, read(true)), asked(1, 1, flag(true))]);

    assert_eq!(folded.copy(message(1), folder(2)), None);
    assert_eq!(
        folded.counted(&[held(1, 1, true), held(1, 2, true)], inbox),
        Counted {
            folders: BTreeMap::from([(folder(1), (0, -1))]),
            inbox_unread: -1,
        }
    );
}

#[test]
fn a_message_flagged_moves_no_count() {
    // Flagged, unflagged, flagged on its way in and flagged where the index has nothing of it.
    let folded = AsAsked::of([
        asked(1, 1, flag(true)),
        asked(2, 1, flag(false)),
        asked(3, 2, flag(true)),
    ]);

    assert_eq!(
        folded.counted(&[held(1, 1, true), held(2, 1, false)], inbox),
        Counted::default()
    );
}

#[test]
fn a_message_opened_is_one_fewer_unread_in_its_folder_and_its_inbox() {
    let folded = AsAsked::of([asked(1, 1, read(true))]);

    assert_eq!(
        folded.counted(&[held(1, 1, true)], inbox),
        Counted {
            folders: BTreeMap::from([(folder(1), (0, -1))]),
            inbox_unread: -1,
        }
    );
}

#[test]
fn a_message_marked_unread_again_is_one_more() {
    let folded = AsAsked::of([asked(1, 1, read(false))]);

    assert_eq!(
        folded.counted(&[held(1, 1, false)], inbox),
        Counted {
            folders: BTreeMap::from([(folder(1), (0, 1))]),
            inbox_unread: 1,
        }
    );
}

#[test]
fn a_message_filed_away_leaves_one_folder_and_arrives_in_the_other() {
    let folded = AsAsked::of([asked(1, 1, into(2))]);

    assert!(folded
        .copy(message(1), folder(1))
        .is_some_and(|one| one.leaving));
    assert_eq!(folded.arriving_into(folder(2)), vec![message(1)]);
    assert_eq!(
        folded.counted(&[held(1, 1, true)], inbox),
        Counted {
            folders: BTreeMap::from([(folder(1), (-1, -1)), (folder(2), (1, 1))]),
            inbox_unread: -1,
        }
    );
}

#[test]
fn what_was_said_about_a_message_travels_with_it() {
    // Read in the inbox and then archived: it arrives in the archive read, which is what the
    // server does with a flag on a message it moves.
    let folded = AsAsked::of([asked(1, 1, read(true)), asked(1, 1, into(2))]);

    assert_eq!(
        folded
            .copy(message(1), folder(2))
            .map(|one| one.arrived_seen(true)),
        Some(true)
    );
    assert_eq!(
        folded.counted(&[held(1, 1, true)], inbox),
        Counted {
            folders: BTreeMap::from([(folder(1), (-1, -1)), (folder(2), (1, 0))]),
            inbox_unread: -1,
        }
    );
}

#[test]
fn a_flag_travels_with_the_message_it_is_on() {
    // Flagged, archived, sent on from there and brought back: flagged wherever it is on the way,
    // whatever the copy the index still has says.
    let flagged = |folded: &AsAsked, on: u64, in_folder: u64, came_flagged: bool| {
        folded
            .copy(message(on), folder(in_folder))
            .map(|one| one.arrived_flagged(came_flagged))
    };

    let archived = AsAsked::of([asked(1, 1, flag(true)), asked(1, 1, into(2))]);
    assert_eq!(flagged(&archived, 1, 2, false), Some(true));

    let sent_on = AsAsked::of([
        asked(1, 1, flag(true)),
        asked(1, 1, into(2)),
        asked(1, 2, into(3)),
    ]);
    assert_eq!(flagged(&sent_on, 1, 3, false), Some(true));

    let brought_back = AsAsked::of([
        asked(1, 1, flag(false)),
        asked(1, 1, into(2)),
        asked(1, 2, into(1)),
    ]);
    assert_eq!(flagged(&brought_back, 1, 1, true), Some(false));

    // Flagged in the archive on its way through, which is the last word on it.
    let changed_on_the_way = AsAsked::of([
        asked(1, 1, flag(true)),
        asked(1, 1, into(2)),
        asked(1, 2, flag(false)),
    ]);
    assert_eq!(flagged(&changed_on_the_way, 1, 2, true), Some(false));

    // Nobody said anything about its flag: it is as it was where it came from.
    let only_moved = AsAsked::of([asked(1, 1, read(true)), asked(1, 1, into(2))]);
    assert_eq!(flagged(&only_moved, 1, 2, true), Some(true));
    assert_eq!(flagged(&only_moved, 1, 2, false), Some(false));
}

#[test]
fn a_move_a_pass_has_read_in_is_counted_as_the_copy_it_read() {
    // Between a pass writing where the message now is and the move being settled, the index holds
    // it in the archive and no longer in the inbox, and the move is still laid over it. The copy
    // in the archive is the message itself: unread there, it is counted unread there.
    let folded = AsAsked::of([asked(1, 1, into(2))]);

    assert_eq!(
        folded.counted(&[held(1, 2, true)], inbox),
        Counted::default()
    );
}

#[test]
fn a_message_sent_back_where_it_was_is_where_it_was() {
    // Archived and then taken back: whatever the server has done so far, where the message ends
    // up is where it started, and no count has moved.
    let folded = AsAsked::of([asked(1, 1, into(2)), asked(1, 2, into(1))]);

    assert!(folded
        .copy(message(1), folder(1))
        .is_some_and(|one| !one.leaving));
    assert!(folded.arriving_into(folder(2)).is_empty());
    assert_eq!(
        folded.counted(&[held(1, 1, true)], inbox),
        Counted::default()
    );
}

#[test]
fn a_message_moved_twice_arrives_where_it_was_sent_last_from_where_the_index_has_it() {
    let folded = AsAsked::of([asked(1, 1, into(2)), asked(1, 2, into(3))]);

    assert!(folded.arriving_into(folder(2)).is_empty());
    assert_eq!(folded.arriving_into(folder(3)), vec![message(1)]);
    assert_eq!(
        folded
            .copy(message(1), folder(3))
            .and_then(|one| one.arriving)
            .map(|arriving| arriving.from),
        Some(folder(1))
    );
}

#[test]
fn every_copy_on_its_way_in_is_an_arrival_and_nothing_else_is() {
    // Filed away, taken back after a pass read the first move, filed twice, marked read and
    // flagged: the copy taken back goes home, the one filed twice goes where it was sent last, and
    // a mark sends nothing anywhere.
    let folded = AsAsked::of([
        asked(1, 2, into(1)),
        asked(2, 1, into(2)),
        asked(2, 2, into(3)),
        asked(3, 1, read(true)),
        asked(4, 1, flag(true)),
    ]);

    assert_eq!(
        folded.arrivals(),
        vec![(message(1), folder(1)), (message(2), folder(3))]
    );
}

#[test]
fn a_message_deleted_for_good_arrives_nowhere() {
    let folded = AsAsked::of([asked(1, 1, Change::Leaves { to: None })]);

    assert_eq!(
        folded.counted(&[held(1, 1, false)], inbox),
        Counted {
            folders: BTreeMap::from([(folder(1), (-1, 0))]),
            inbox_unread: 0,
        }
    );
}

#[test]
fn what_stopped_is_shown_and_changes_nothing_else() {
    let folded = AsAsked::of([asked(1, 1, Change::Stopped(Stopped::MessageIsNotThere))]);

    assert_eq!(
        folded.copy(message(1), folder(1)),
        Some(&Shown {
            stopped: Some(Stopped::MessageIsNotThere),
            ..Shown::default()
        })
    );
    assert_eq!(
        folded.counted(&[held(1, 1, true)], inbox),
        Counted::default()
    );
}

#[test]
fn a_message_filed_where_it_already_is_changes_nothing() {
    let folded = AsAsked::of([asked(1, 1, into(1))]);

    assert!(folded.is_empty());
}

#[test]
fn a_message_in_two_inboxes_is_one_unread_for_its_account() {
    // An account counts messages, not the copies of them.
    let folded = AsAsked::of([asked(1, 1, read(true))]);
    let two_inboxes = |id: FolderId| id == folder(1) || id == folder(2);

    assert_eq!(
        folded
            .counted(&[held(1, 1, true), held(1, 2, true)], two_inboxes)
            .inbox_unread,
        0,
        "still unread in the other inbox, so still one unread message"
    );
}

#[test]
fn a_count_never_goes_below_nothing() {
    assert_eq!(moved_by(0, -1), 0);
    assert_eq!(moved_by(3, -1), 2);
    assert_eq!(moved_by(3, 2), 5);
}

#[test]
fn what_an_instruction_does_is_read_off_what_it_is() {
    use crate::operation::DeleteIntent;

    let trash = Some(folder(9));
    let marking = |add: Flags, remove: Flags| {
        Change::of(
            OperationKind::SetFlags { add, remove },
            OperationState::Pending,
            None,
            trash,
        )
    };

    assert_eq!(marking(Flags::SEEN, Flags::NONE), Some(read(true)));
    assert_eq!(marking(Flags::NONE, Flags::SEEN), Some(read(false)));
    assert_eq!(marking(Flags::FLAGGED, Flags::NONE), Some(flag(true)));
    assert_eq!(marking(Flags::NONE, Flags::FLAGGED), Some(flag(false)));
    assert_eq!(
        marking(Flags::FLAGGED, Flags::SEEN),
        Some(Change::Marked {
            seen: Some(false),
            flagged: Some(true),
        }),
        "two presses waiting as one instruction say both"
    );
    assert_eq!(
        marking(Flags::ANSWERED, Flags::DRAFT),
        None,
        "a mark no view shows changes nothing a view shows"
    );
    assert_eq!(
        Change::of(
            OperationKind::SetFlags {
                add: Flags::NONE,
                remove: Flags::SEEN
            },
            OperationState::Done,
            None,
            trash
        ),
        Some(read(false)),
        "carried out and not read back is still shown"
    );
    assert_eq!(
        Change::of(
            OperationKind::Delete {
                intent: DeleteIntent::ToTrash
            },
            OperationState::Done,
            None,
            trash
        ),
        Some(Change::Leaves { to: trash })
    );
    assert_eq!(
        Change::of(
            OperationKind::Delete {
                intent: DeleteIntent::Permanently
            },
            OperationState::Pending,
            None,
            trash
        ),
        Some(Change::Leaves { to: None })
    );
    assert_eq!(
        Change::of(
            OperationKind::SetFlags {
                add: Flags::FLAGGED,
                remove: Flags::NONE
            },
            OperationState::Conflicted,
            None,
            trash
        ),
        Some(Change::Stopped(Stopped::TheServerRefused)),
        "a stop with no reason this build knows is the server refusing"
    );
}

/// What a person does to one message, before it is known which copy it is done to.
#[derive(Debug, Clone, Copy)]
enum Act {
    Seen(bool),
    Flag(bool),
    File(u64),
    Bin,
    Erase,
}

fn any_act() -> impl Strategy<Value = Act> {
    prop_oneof![
        any::<bool>().prop_map(Act::Seen),
        any::<bool>().prop_map(Act::Flag),
        (1u64..=TRASH).prop_map(Act::File),
        Just(Act::Bin),
        Just(Act::Erase),
    ]
}

/// The folder deleted mail goes to, in the generated accounts.
const TRASH: u64 = 4;

/// What a message's row says of it: unread, and flagged.
type Marks = (bool, bool);

/// Where each message is, and how it is marked there: one copy each.
type World = BTreeMap<u64, (u64, Marks)>;

/// What a folder shows, message by message, and how each is marked.
type Shows = BTreeMap<u64, BTreeMap<u64, Marks>>;

fn shows(world: &World) -> Shows {
    let mut by_folder: Shows = BTreeMap::new();
    for (message, (in_folder, marks)) in world {
        by_folder
            .entry(*in_folder)
            .or_default()
            .insert(*message, *marks);
    }
    by_folder
}

/// What a folder shows once the fold is laid over the index, the way a list reads it.
fn laid_over(index: &World, folded: &AsAsked) -> Shows {
    let mut by_folder: Shows = BTreeMap::new();

    for (id, (in_folder, (unread, flagged))) in index {
        let shown = folded.copy(message(*id), folder(*in_folder));
        if shown.is_some_and(|one| one.leaving) {
            continue;
        }
        let marks = match shown {
            Some(one) => (!one.arrived_seen(*unread), one.arrived_flagged(*flagged)),
            None => (*unread, *flagged),
        };
        by_folder.entry(*in_folder).or_default().insert(*id, marks);
    }

    for into in 1..=TRASH {
        for arriving in folded.arriving_into(folder(into)) {
            let (from, (from_unread, from_flagged)) = index[&arriving.get()];
            if from == into {
                continue;
            }
            let shown = folded
                .copy(arriving, folder(into))
                .expect("it is arriving, so it was asked about");
            by_folder.entry(into).or_default().insert(
                arriving.get(),
                (
                    !shown.arrived_seen(from_unread),
                    shown.arrived_flagged(from_flagged),
                ),
            );
        }
    }

    by_folder
}

/// The counts a sidebar shows: messages and unread per folder, and unread in the inbox.
fn counts(shows: &Shows) -> (BTreeMap<u64, (i64, i64)>, i64) {
    let folders = shows
        .iter()
        .map(|(id, messages)| {
            (
                *id,
                (
                    messages.len() as i64,
                    messages.values().filter(|(unread, _)| *unread).count() as i64,
                ),
            )
        })
        .filter(|(_, (total, _))| *total > 0)
        .collect();
    let inbox_unread = shows.get(&1).map_or(0, |inbox| {
        inbox.values().filter(|(unread, _)| *unread).count() as i64
    });
    (folders, inbox_unread)
}

proptest! {
    /// The whole promise, over any run of clicking: what the fold shows before the server has
    /// heard is what the server holds once it has, and a pass has read it back.
    ///
    /// A server is played here the way IMAP behaves — a mark set on one copy, a move carrying the
    /// marks with it, a delete going to the trash or away — and every instruction is asked of the
    /// copy the person is looking at when they ask. The list and the counts are then read the two
    /// ways and compared.
    #[test]
    fn the_fold_over_the_index_is_what_the_server_holds_afterwards(
        start in proptest::collection::btree_map(1u64..6, (1u64..=TRASH, any::<Marks>()), 1..5),
        clicks in proptest::collection::vec((1u64..6, any_act()), 0..12),
    ) {
        let index: World = start;
        let mut server = index.clone();
        let mut asked_for = Vec::new();

        for (id, act) in clicks {
            let Some(&(in_folder, (unread, flagged))) = server.get(&id) else {
                continue;
            };
            let change = match act {
                Act::Seen(seen) => {
                    server.insert(id, (in_folder, (!seen, flagged)));
                    read(seen)
                }
                Act::Flag(flagged) => {
                    server.insert(id, (in_folder, (unread, flagged)));
                    flag(flagged)
                }
                Act::File(_) | Act::Bin if to_of(act) == in_folder => continue,
                Act::File(_) | Act::Bin => {
                    server.insert(id, (to_of(act), (unread, flagged)));
                    Change::Leaves { to: Some(folder(to_of(act))) }
                }
                Act::Erase => {
                    server.remove(&id);
                    Change::Leaves { to: None }
                }
            };
            asked_for.push(asked(id, in_folder, change));
        }

        let folded = AsAsked::of(asked_for);
        prop_assert_eq!(laid_over(&index, &folded), shows(&server));

        // The counts, as the sidebar adds them to what the index counts.
        let (before, inbox_before) = counts(&shows(&index));
        let (truth, inbox_truth) = counts(&shows(&server));
        let held: Vec<Held> = index
            .iter()
            .map(|(id, (in_folder, (unread, _)))| held(*id, *in_folder, *unread))
            .collect();
        let moved = folded.counted(&held, inbox);

        let mut after = before.clone();
        for (id, (total, unread)) in moved.folders {
            let one = after.entry(id.get()).or_insert((0, 0));
            one.0 += total;
            one.1 += unread;
        }
        after.retain(|_, (total, _)| *total > 0);

        prop_assert_eq!(after, truth);
        prop_assert_eq!(inbox_before + moved.inbox_unread, inbox_truth);

        // And laid over an index a pass has already brought level with the server, before the
        // instructions are settled, it changes nothing: the list and the counts are the server's.
        prop_assert_eq!(laid_over(&server, &folded), shows(&server));
        let level: Vec<Held> = server
            .iter()
            .map(|(id, (in_folder, (unread, _)))| self::held(*id, *in_folder, *unread))
            .collect();
        let moved = folded.counted(&level, inbox);
        prop_assert!(
            moved.folders.is_empty() && moved.inbox_unread == 0,
            "laid over what it already holds, the fold moved {:?}",
            moved
        );
    }
}

fn to_of(act: Act) -> u64 {
    match act {
        Act::File(to) => to,
        _ => TRASH,
    }
}
