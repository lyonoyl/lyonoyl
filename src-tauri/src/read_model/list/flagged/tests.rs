use super::super::statements::Shape;
use super::super::{the_statement_behind, ViewQuery, ViewScope};
use super::*;
use crate::infrastructure::fake_provider::SeededIndex;

const INBOX: u64 = 1;
const ARCHIVE: u64 = 2;

fn folder(id: u64) -> FolderId {
    FolderId::new(id).expect("non-zero")
}

fn message(id: u64) -> MessageId {
    MessageId::new(id).expect("non-zero")
}

fn copy(id: u64, in_folder: u64) -> OperationTarget {
    OperationTarget::new(message(id), folder(in_folder))
}

/// An inbox and an archive, with nothing in them.
fn empty(name: &str) -> SeededIndex {
    let db = SeededIndex::with(name, folder(INBOX), 0);
    db.add_folder(ARCHIVE as i64, "Archive", FolderRole::Archive);
    db
}

fn list(db: &SeededIndex) -> ListReadModel {
    ListReadModel::spanning(vec![(1, db.pool.clone())], db.profile.clone())
}

fn messages_in(scope: ViewScope) -> ViewQuery {
    ViewQuery {
        scope,
        unread_only: false,
        as_conversations: false,
        keeping: None,
    }
}

fn conversations_in(scope: ViewScope) -> ViewQuery {
    ViewQuery {
        as_conversations: true,
        ..messages_in(scope)
    }
}

/// Every view that lists conversations.
fn every_conversation_view() -> [ViewQuery; 3] {
    [
        ViewScope::Account(1),
        ViewScope::Everything,
        ViewScope::Group(vec![1]),
    ]
    .map(conversations_in)
}

/// How each row of a view is marked, top to bottom: the message it shows, whether that one is
/// flagged, and whether another of its conversation is.
fn marks(list: &ListReadModel, query: &ViewQuery) -> Vec<(u64, bool, bool)> {
    list.get_view_window(query, 0, 50)
        .expect("window is readable")
        .rows
        .iter()
        .map(|row| (row.message_id.get(), row.flagged, row.others_flagged))
        .collect()
}

fn sorted(mut targets: Vec<OperationTarget>) -> Vec<(u64, u64)> {
    targets.sort_by_key(|target| (target.message, target.folder));
    targets
        .iter()
        .map(|target| (target.message.get(), target.folder.get()))
        .collect()
}

#[test]
fn a_row_is_flagged_by_the_copy_in_the_folder_it_stands_for() {
    // A message in two folders is two copies to a server, and a flag on the one in the archive is
    // not a flag on the one in the inbox: unflagging the inbox's row would change nothing.
    let db = empty("flagged-by-its-copy");
    for id in [11, 12, 13] {
        db.place_conversation(folder(INBOX), &[(id, id * 100)], id);
        db.what_a_message_says(id, "Lunch", "bring the quarterly numbers");
    }
    db.place_existing_message(ARCHIVE as i64, 9_011, 11);
    db.flagged_on_the_server(ARCHIVE, 11);
    db.flagged_on_the_server(INBOX, 12);

    let of_the_inbox = [(13, false, false), (12, true, false), (11, false, false)];
    for scope in [
        ViewScope::Folder(folder(INBOX)),
        ViewScope::Account(1),
        ViewScope::Everything,
        ViewScope::Looking("lunch".to_owned()),
    ] {
        for query in [
            messages_in(scope.clone()),
            conversations_in(scope.clone()),
            ViewQuery {
                unread_only: true,
                ..conversations_in(scope.clone())
            },
        ] {
            assert_eq!(marks(&list(&db), &query), of_the_inbox, "{query:?}");
        }
    }
    assert_eq!(
        marks(&list(&db), &messages_in(ViewScope::Folder(folder(ARCHIVE)))),
        [(11, true, false)]
    );
}

#[test]
fn a_message_a_folder_holds_twice_is_flagged_by_either_copy() {
    let db = empty("flagged-twice-held");
    db.place_conversation(folder(INBOX), &[(11, 1_000)], 11);
    db.flagged_on_the_server(INBOX, 11);
    db.a_second_copy_of(INBOX, 11);

    for query in [
        messages_in(ViewScope::Folder(folder(INBOX))),
        conversations_in(ViewScope::Everything),
    ] {
        assert_eq!(marks(&list(&db), &query), [(11, true, false)], "{query:?}");
    }
}

#[test]
fn a_flag_asked_for_shows_before_the_server_has_heard() {
    let db = empty("flag-asked-for");
    for id in [11, 12, 13] {
        db.place_conversation(folder(INBOX), &[(id, id * 100)], id);
    }
    db.flagged_on_the_server(INBOX, 11);
    db.asked_to_flag(11, INBOX, false);
    db.asked_to_flag(12, INBOX, true);
    // Asked of another folder's copy, which is not this one.
    db.asked_to_flag(13, ARCHIVE, true);

    let as_asked = [(13, false, false), (12, true, false), (11, false, false)];
    let as_the_index_has_it = [(13, false, false), (12, false, false), (11, true, false)];
    for query in [
        messages_in(ViewScope::Folder(folder(INBOX))),
        conversations_in(ViewScope::Everything),
    ] {
        assert_eq!(marks(&list(&db), &query), as_asked, "{query:?}");
    }

    db.everything_reached_the_server();
    for query in [
        messages_in(ViewScope::Folder(folder(INBOX))),
        conversations_in(ViewScope::Everything),
    ] {
        assert_eq!(
            marks(&list(&db), &query),
            as_the_index_has_it,
            "{query:?}: carried out, the index is the truth"
        );
    }
}

#[test]
fn a_message_on_its_way_takes_its_flag_with_it() {
    // Flagged where they were, and one flagged and one unflagged on the way: what each will be
    // once a pass reads it where it went, which is what the server does with a message it moves.
    let db = empty("flags-on-their-way");
    for id in [11, 12, 13, 14] {
        db.place_conversation(folder(INBOX), &[(id, id * 100)], id);
    }
    for id in [11, 12] {
        db.flagged_on_the_server(INBOX, id);
    }
    db.asked_to_flag(12, INBOX, false);
    db.asked_to_flag(13, INBOX, true);
    for id in [11, 12, 13, 14] {
        db.asked_to_file(id, INBOX, ARCHIVE);
    }

    let filed = messages_in(ViewScope::Folder(folder(ARCHIVE)));
    let as_they_arrive = [
        (14, false, false),
        (13, true, false),
        (12, false, false),
        (11, true, false),
    ];
    assert_eq!(marks(&list(&db), &filed), as_they_arrive);

    // And back into the inbox from an archive a pass has read them into.
    let db = empty("flags-on-their-way-back");
    for id in [11, 12] {
        db.place_conversation(folder(INBOX), &[(id, id * 100)], id);
        db.only_in(id as u64, ARCHIVE as i64);
    }
    db.flagged_on_the_server(ARCHIVE, 11);
    for id in [11, 12] {
        db.asked_back(id, ARCHIVE, INBOX);
    }

    for query in [
        messages_in(ViewScope::Folder(folder(INBOX))),
        messages_in(ViewScope::Everything),
        conversations_in(ViewScope::Everything),
    ] {
        assert_eq!(
            marks(&list(&db), &query),
            [(12, false, false), (11, true, false)],
            "{query:?}"
        );
    }
}

#[test]
fn a_conversation_is_marked_by_any_flagged_message_of_it_in_an_inbox() {
    // Four conversations, each showing its newer message: flagged in the older, in the newer, in
    // both, and only in a message that is in the archive.
    let db = empty("marked-by-any");
    db.place_conversation(folder(INBOX), &[(11, 100), (12, 4_000)], 11);
    db.place_conversation(folder(INBOX), &[(21, 200), (22, 3_000)], 21);
    db.place_conversation(folder(INBOX), &[(31, 300), (32, 2_000)], 31);
    db.place_conversation(folder(INBOX), &[(42, 1_000)], 41);
    db.place_message_outside_the_inbox(folder(ARCHIVE), 9_041, 41, 400, 41);
    for id in [11, 22, 31, 32] {
        db.flagged_on_the_server(INBOX, id);
    }
    db.flagged_on_the_server(ARCHIVE, 41);

    for query in every_conversation_view() {
        assert_eq!(
            marks(&list(&db), &query),
            [
                (12, false, true),
                (22, true, false),
                (32, true, true),
                (42, false, false),
            ],
            "{query:?}"
        );
    }

    // A list of messages marks each by itself, whatever else its conversation holds.
    assert_eq!(
        marks(&list(&db), &messages_in(ViewScope::Folder(folder(INBOX)))),
        [
            (12, false, false),
            (22, true, false),
            (32, true, false),
            (42, false, false),
            (31, true, false),
            (21, false, false),
            (11, true, false),
        ]
    );
}

#[test]
fn an_open_conversation_flags_each_message_by_itself() {
    let db = empty("open-and-flagged");
    db.place_conversation(folder(INBOX), &[(11, 100), (12, 200), (13, 300)], 11);
    db.place_message_outside_the_inbox(folder(ARCHIVE), 9_014, 14, 400, 11);
    db.flagged_on_the_server(INBOX, 11);
    db.flagged_on_the_server(ARCHIVE, 14);
    db.asked_to_flag(12, INBOX, true);

    let opened = list(&db).conversation_of(message(13)).expect("readable");

    assert_eq!(
        opened
            .iter()
            .map(|row| (row.message_id.get(), row.flagged, row.others_flagged))
            .collect::<Vec<_>>(),
        [
            (11, true, false),
            (12, true, false),
            (13, false, false),
            (14, true, false),
        ]
    );
}

/// What a person asks of the older message of a conversation, in the order they ask it.
#[derive(Debug, Clone, Copy)]
enum Ask {
    Flag,
    Unflag,
    Read,
    Archive,
    Inbox,
    Trash,
}

/// Everything that can be asked of the older message, and whether the conversation is marked for
/// it afterwards: while it is in the inbox, or on its way there, and flagged.
#[test]
fn what_is_asked_of_another_message_marks_the_conversations_row() {
    use Ask::*;

    for (at, (starts_in, flagged, asked, marked)) in [
        (INBOX, false, vec![Read], false),
        (INBOX, true, vec![Read], true),
        (INBOX, false, vec![Flag], true),
        (INBOX, true, vec![Unflag], false),
        (INBOX, true, vec![Archive], false),
        (INBOX, true, vec![Trash], false),
        (INBOX, false, vec![Flag, Archive], false),
        (INBOX, true, vec![Archive, Inbox], true),
        (INBOX, false, vec![Archive, Inbox], false),
        (INBOX, false, vec![Flag, Archive, Inbox], true),
        (INBOX, true, vec![Unflag, Archive, Inbox], false),
        (INBOX, false, vec![Archive, Inbox, Flag], true),
        (INBOX, true, vec![Archive, Inbox, Unflag], false),
        (ARCHIVE, true, vec![Read], false),
        (ARCHIVE, false, vec![Flag], false),
        (ARCHIVE, true, vec![Inbox], true),
        (ARCHIVE, false, vec![Inbox], false),
        (ARCHIVE, false, vec![Flag, Inbox], true),
        (ARCHIVE, true, vec![Unflag, Inbox], false),
        (ARCHIVE, false, vec![Inbox, Flag], true),
        (ARCHIVE, true, vec![Inbox, Unflag], false),
        (ARCHIVE, true, vec![Inbox, Archive], false),
    ]
    .into_iter()
    .enumerate()
    {
        let db = empty(&format!("asked-of-another-{at}"));
        db.place_conversation(folder(INBOX), &[(11, 1_000), (12, 2_000)], 11);
        if starts_in == ARCHIVE {
            db.only_in(11, ARCHIVE as i64);
        }
        if flagged {
            db.flagged_on_the_server(starts_in, 11);
        }

        let mut is_in = starts_in;
        for ask in &asked {
            match ask {
                Flag => db.asked_to_flag(11, is_in, true),
                Unflag => db.asked_to_flag(11, is_in, false),
                Read => db.asked_to_mark(11, is_in, true),
                Trash => db.asked_to_throw_away(11, is_in),
                Archive => db.asked_to_file(11, std::mem::replace(&mut is_in, ARCHIVE), ARCHIVE),
                Inbox => db.asked_to_file(11, std::mem::replace(&mut is_in, INBOX), INBOX),
            }
        }

        let case = format!("in {starts_in}, flagged {flagged}, asked {asked:?}");
        for query in every_conversation_view() {
            assert_eq!(
                marks(&list(&db), &query),
                [(12, false, marked)],
                "{case}: {query:?}"
            );
        }
        // And a press on the row acts on what the row says: on that message, or on nothing.
        assert_eq!(
            sorted(
                list(&db)
                    .flagged_under(&[copy(12, INBOX)])
                    .expect("readable")
            ),
            if marked { vec![(11, INBOX)] } else { vec![] },
            "{case}"
        );
    }
}

#[test]
fn the_message_a_row_shows_is_not_another_of_its_conversation() {
    // Flagged itself, with something asked of the older one: what is laid over the row is about the
    // others alone, or the row would stay marked once the message being read is unflagged.
    let db = empty("shown-and-not-another");
    db.place_conversation(folder(INBOX), &[(11, 1_000), (12, 2_000)], 11);
    db.flagged_on_the_server(INBOX, 12);
    db.asked_to_flag(11, INBOX, false);

    for query in every_conversation_view() {
        assert_eq!(marks(&list(&db), &query), [(12, true, false)], "{query:?}");
    }

    db.asked_to_flag(12, INBOX, false);
    for query in every_conversation_view() {
        assert_eq!(marks(&list(&db), &query), [(12, false, false)], "{query:?}");
    }
}

#[test]
fn a_flag_asked_of_a_copy_that_has_left_the_inbox_since_marks_nothing() {
    // Flagged here, and filed away on another device before the server heard: a pass has read it
    // out of the inbox while the instruction still waits.
    let db = empty("asked-of-a-copy-gone");
    db.place_conversation(folder(INBOX), &[(11, 1_000), (12, 2_000)], 11);
    db.asked_to_flag(11, INBOX, true);
    db.only_in(11, ARCHIVE as i64);

    for query in every_conversation_view() {
        assert_eq!(marks(&list(&db), &query), [(12, false, false)], "{query:?}");
    }
    assert_eq!(
        list(&db)
            .flagged_under(&[copy(12, INBOX)])
            .expect("readable"),
        []
    );
}

#[test]
fn a_message_taken_back_to_the_inbox_has_the_flag_of_the_copy_that_left() {
    // Filed away and taken back before any pass, with another copy of it flagged in the archive:
    // the one that comes back is the one that left the inbox, which is not flagged.
    let db = empty("taken-back-unflagged");
    db.place_conversation(folder(INBOX), &[(11, 1_000), (12, 2_000)], 11);
    db.place_existing_message(ARCHIVE as i64, 9_011, 11);
    db.flagged_on_the_server(ARCHIVE, 11);
    db.asked_to_file(11, INBOX, ARCHIVE);
    db.asked_back(11, ARCHIVE, INBOX);

    for query in every_conversation_view() {
        assert_eq!(marks(&list(&db), &query), [(12, false, false)], "{query:?}");
    }
    assert_eq!(
        list(&db)
            .flagged_under(&[copy(12, INBOX)])
            .expect("readable"),
        []
    );
}

#[test]
fn a_mark_reads_the_same_however_long_the_queue_is() {
    // What was asked is looked up by the conversations on the screen, or by the messages it is
    // about, whichever is fewer. Three conversations: flagged on the server in its older message,
    // flagged by what was asked, and not flagged.
    let db = empty("however-long-the-queue");
    db.place_conversation(folder(INBOX), &[(11, 100), (12, 9_000)], 11);
    db.place_conversation(folder(INBOX), &[(21, 200), (22, 8_000)], 21);
    db.place_conversation(folder(INBOX), &[(31, 300), (32, 7_000)], 31);
    for id in 51..=56 {
        db.place_conversation(folder(INBOX), &[(id, id * 100)], id);
    }
    db.flagged_on_the_server(INBOX, 11);
    db.asked_to_flag(21, INBOX, true);
    let marked = [(12, false, true), (22, false, true), (32, false, false)];

    for query in every_conversation_view() {
        assert_eq!(
            marks(&list(&db), &query)[..3],
            marked,
            "one asked: {query:?}"
        );
    }

    for id in 51..=56 {
        db.asked_to_flag(id, INBOX, true);
    }
    for query in every_conversation_view() {
        assert_eq!(
            marks(&list(&db), &query)[..3],
            marked,
            "seven asked: {query:?}"
        );
    }
}

#[test]
fn each_accounts_conversations_are_marked_from_its_own_file() {
    // Two accounts number their conversations and their messages alike, and one flagged in the one
    // says nothing about the other.
    let mine = (1u64 << 40) | 1;
    let theirs = (7u64 << 40) | 1;
    let ours = SeededIndex::with("marked-across-ours", folder(mine), 0);
    let others = SeededIndex::with("marked-across-theirs", folder(theirs), 0);
    ours.place_conversation(folder(mine), &[(11, 100), (12, 2_000)], 11);
    others.place_conversation(folder(theirs), &[(11, 100), (12, 1_000)], 11);
    ours.flagged_on_the_server(mine, 11);

    let list = ListReadModel::spanning(
        vec![(1, ours.pool.clone()), (7, others.pool.clone())],
        ours.profile.clone(),
    );
    let across = conversations_in(ViewScope::Everything);
    assert_eq!(
        marks(&list, &across),
        [(12, false, true), (12, false, false)]
    );

    ours.asked_to_flag(11, mine, false);
    ours.asked_to_flag(11, theirs, true);
    assert_eq!(
        marks(&list, &across),
        [(12, false, false), (12, false, true)]
    );
    assert_eq!(
        sorted(
            list.flagged_under(&[copy(12, mine), copy(12, theirs)])
                .expect("readable")
        ),
        [(11, theirs)]
    );

    // An account that will not answer takes its own rows and nobody else's marks.
    ours.stops_answering();
    let window = list.get_view_window(&across, 0, 50).expect("readable");
    assert_eq!(window.not_answering, [1]);
    assert_eq!(marks(&list, &across), [(12, false, true)]);
}

#[test]
fn unflagging_a_row_names_every_message_that_marks_it_and_no_other() {
    // A conversation showing message 19: itself flagged, and beside it one flagged on the server,
    // one not flagged, one unflagged since and one flagged since, one filed away since, and one
    // flagged in the archive alone. And another conversation, which nobody pressed.
    let db = empty("what-marks-a-row");
    db.place_conversation(
        folder(INBOX),
        &[
            (11, 1_000),
            (12, 2_000),
            (13, 3_000),
            (14, 4_000),
            (15, 5_000),
            (19, 9_000),
        ],
        11,
    );
    db.place_message_outside_the_inbox(folder(ARCHIVE), 9_016, 16, 6_000, 11);
    db.place_conversation(folder(INBOX), &[(21, 7_000), (22, 8_000)], 21);
    for id in [11, 13, 15, 19, 21, 22] {
        db.flagged_on_the_server(INBOX, id);
    }
    db.flagged_on_the_server(ARCHIVE, 16);
    db.asked_to_flag(13, INBOX, false);
    db.asked_to_flag(14, INBOX, true);
    db.asked_to_file(15, INBOX, ARCHIVE);

    let under = |rows: &[OperationTarget]| sorted(list(&db).flagged_under(rows).expect("readable"));

    assert_eq!(
        under(&[copy(19, INBOX)]),
        [(11, INBOX), (14, INBOX), (19, INBOX)]
    );
    assert_eq!(
        under(&[copy(19, INBOX), copy(22, INBOX)]),
        [
            (11, INBOX),
            (14, INBOX),
            (19, INBOX),
            (21, INBOX),
            (22, INBOX)
        ]
    );
    assert_eq!(under(&[]), []);
}

#[test]
fn a_row_on_its_way_out_is_unflagged_with_the_rest_of_its_conversation() {
    // The newest message was filed away a moment ago and its row still stands, flagged: a press on
    // it takes off the flag the row is drawn with.
    let db = empty("leaving-and-flagged");
    db.place_conversation(folder(INBOX), &[(11, 1_000), (12, 2_000)], 11);
    db.flagged_on_the_server(INBOX, 11);
    db.flagged_on_the_server(INBOX, 12);
    db.asked_to_file(12, INBOX, ARCHIVE);

    for query in every_conversation_view() {
        assert_eq!(marks(&list(&db), &query), [(12, true, true)], "{query:?}");
    }
    assert_eq!(
        sorted(
            list(&db)
                .flagged_under(&[copy(12, INBOX)])
                .expect("readable")
        ),
        [(11, INBOX), (12, INBOX)]
    );
}

#[test]
fn a_conversation_on_its_way_to_the_inbox_is_unflagged_there() {
    // Moved to the inbox and read there by no pass: its row stands there already, marked by the
    // flag it comes with.
    let db = empty("flagged-on-the-way-in");
    db.fill_folder(folder(ARCHIVE), 1, 2);
    db.flagged_on_the_server(ARCHIVE, 1);
    db.asked_to_file(1, ARCHIVE, INBOX);

    for query in every_conversation_view() {
        assert_eq!(marks(&list(&db), &query), [(1, true, false)], "{query:?}");
    }
    assert_eq!(
        sorted(
            list(&db)
                .flagged_under(&[copy(1, INBOX)])
                .expect("readable")
        ),
        [(1, INBOX)]
    );
}

#[test]
fn a_member_of_a_view_is_marked_as_its_row_is() {
    let db = empty("members-marked");
    db.place_conversation(folder(INBOX), &[(11, 100), (12, 3_000)], 11);
    db.place_conversation(folder(INBOX), &[(21, 200), (22, 2_000)], 21);
    db.place_conversation(folder(INBOX), &[(31, 1_000)], 31);
    db.flagged_on_the_server(INBOX, 11);
    db.asked_to_flag(22, INBOX, true);

    for query in every_conversation_view() {
        assert_eq!(
            list(&db)
                .members(&query)
                .expect("readable")
                .iter()
                .map(|one| (one.message.get(), one.flagged))
                .collect::<Vec<_>>(),
            [(12, true), (22, true), (31, false)],
            "{query:?}"
        );
    }
}

/// A flag is found by the message it is on, never by reading a folder.
///
/// It is asked for every row of a window and for every member of a view, so an index that answered
/// it by reading every copy in the folder would read the folder once for each row.
#[test]
fn a_flag_is_found_by_the_message_it_is_on() {
    let db = empty("flag-plan");
    let connection = db.pool.get().expect("connection");
    let (everything, account) = (
        conversations_in(ViewScope::Everything),
        conversations_in(ViewScope::Account(1)),
    );

    for (statement, of_conversations) in [
        (the_statement_behind(&account), true),
        (Shape::of(&everything).rows_for(3), true),
        (flagged_of(3), true),
        (
            the_statement_behind(&messages_in(ViewScope::Folder(folder(INBOX)))),
            false,
        ),
        (
            the_statement_behind(&messages_in(ViewScope::Account(1))),
            false,
        ),
    ] {
        let mut explained = connection
            .prepare(&format!("EXPLAIN QUERY PLAN {statement}"))
            .expect("prepares");
        let unbound: Vec<rusqlite::types::Value> = (0..explained.parameter_count())
            .map(|_| rusqlite::types::Value::Integer(1))
            .collect();
        let plan = explained
            .query_map(rusqlite::params_from_iter(unbound), |row| {
                row.get::<_, String>(3)
            })
            .expect("readable")
            .collect::<Result<Vec<_>, _>>()
            .expect("readable")
            .join(" | ");

        assert!(
            plan.contains("idx_placements_message (message_id=? AND folder_id=?)"),
            "{statement}\n{plan}"
        );
        assert_eq!(
            plan.contains("SEARCH o USING INDEX idx_messages_thread (thread_id=?)"),
            of_conversations,
            "{statement}\n{plan}"
        );
        assert!(
            !plan.contains("SCAN f") && !plan.contains("SCAN o"),
            "{statement}\n{plan}"
        );
    }
}
