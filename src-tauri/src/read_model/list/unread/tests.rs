use super::super::ViewScope;
use super::*;
use crate::infrastructure::fake_provider::SeededIndex;
use lyonoyl_domain::folder::FolderRole;
use lyonoyl_domain::message::FolderId;

const INBOX: u64 = 1;
const ARCHIVE: u64 = 2;

const DOWN: bool = false;
const UP: bool = true;

fn folder(id: u64) -> FolderId {
    FolderId::new(id).expect("non-zero")
}

fn message(id: u64) -> MessageId {
    MessageId::new(id).expect("non-zero")
}

/// An inbox as it is drawn from the top: each conversation with its messages oldest first, all of
/// them read but the ones `unread` names, and an archive with nothing in it.
fn an_inbox(name: &str, rows: &[&[i64]], unread: &[u64]) -> SeededIndex {
    let db = SeededIndex::with(name, folder(INBOX), 0);
    db.add_folder(ARCHIVE as i64, "Archive", FolderRole::Archive);
    for (above, conversation) in rows.iter().enumerate() {
        let day = (rows.len() - above) as i64 * 1_000;
        let arrivals: Vec<(i64, i64)> = (day..)
            .zip(*conversation)
            .map(|(at, id)| (*id, at))
            .collect();
        db.place_conversation(folder(INBOX), &arrivals, conversation[0]);
    }
    db.only_these_are_unread(unread);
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

/// Reading a message on its row.
fn on(row: u32, reading: u64) -> StoodAt {
    StoodAt {
        row,
        reading: Some(message(reading)),
        inside: false,
    }
}

/// Reading a message inside the conversation open under its row.
fn inside(row: u32, reading: u64) -> StoodAt {
    StoodAt {
        inside: true,
        ..on(row, reading)
    }
}

/// On a row with nothing read.
fn reading_nothing(row: u32) -> StoodAt {
    StoodAt {
        row,
        reading: None,
        inside: false,
    }
}

/// What the search answers: the row, the message, and whether it is inside the conversation.
fn found(
    list: &ListReadModel,
    query: &ViewQuery,
    from: StoodAt,
    up: bool,
) -> Option<(u32, u64, bool)> {
    list.next_unread(query, from, up)
        .expect("the view is readable")
        .map(|next| (next.row, next.message.get(), next.inside.is_some()))
}

#[test]
fn the_next_unread_message_is_the_first_one_that_way() {
    let db = an_inbox(
        "next-that-way",
        &[&[11], &[12], &[13], &[14], &[15]],
        &[12, 14],
    );

    for scope in [
        ViewScope::Folder(folder(INBOX)),
        ViewScope::Account(1),
        ViewScope::Everything,
        ViewScope::Group(vec![1]),
    ] {
        for query in [messages_in(scope.clone()), conversations_in(scope.clone())] {
            let list = list(&db);
            for (from, up, next) in [
                (on(0, 11), DOWN, Some((1, 12, false))),
                (on(1, 12), DOWN, Some((3, 14, false))),
                (on(3, 14), DOWN, None),
                (on(4, 15), DOWN, None),
                (on(4, 15), UP, Some((3, 14, false))),
                (on(3, 14), UP, Some((1, 12, false))),
                (on(1, 12), UP, None),
                (on(0, 11), UP, None),
                // Nothing read: the row itself is looked at, whichever way.
                (reading_nothing(1), DOWN, Some((1, 12, false))),
                (reading_nothing(3), UP, Some((3, 14, false))),
                (reading_nothing(2), DOWN, Some((3, 14, false))),
                (reading_nothing(2), UP, Some((1, 12, false))),
            ] {
                assert_eq!(
                    found(&list, &query, from, up),
                    next,
                    "{query:?}: from {from:?}, up {up}"
                );
            }
        }
    }
}

#[test]
fn a_view_with_nothing_unread_or_nothing_at_all_answers_with_nothing() {
    let read = an_inbox("nothing-unread", &[&[11], &[12]], &[]);
    let empty = an_inbox("nothing-at-all", &[], &[]);

    for query in [
        messages_in(ViewScope::Folder(folder(INBOX))),
        conversations_in(ViewScope::Everything),
        // Punctuation alone, which asks the search for nothing.
        conversations_in(ViewScope::Looking("...".to_owned())),
    ] {
        for up in [DOWN, UP] {
            for from in [reading_nothing(0), on(0, 12), reading_nothing(7)] {
                assert_eq!(found(&list(&read), &query, from, up), None, "{query:?}");
                assert_eq!(found(&list(&empty), &query, from, up), None, "{query:?}");
            }
        }
    }
}

/// Every message of a picture, in the order the way down reaches them, or the way up.
///
/// Down: the one a row shows, then the rest of its conversation, oldest first. Up, the other way
/// round, so whoever turns back passes the same ones in reverse.
fn in_order(rows: &[&[i64]], up: bool) -> Vec<u64> {
    let mut order: Vec<u64> = rows
        .iter()
        .flat_map(|conversation| {
            let (newest, older) = conversation.split_last().expect("a message");
            std::iter::once(newest).chain(older).map(|id| *id as u64)
        })
        .collect();
    if up {
        order.reverse();
    }
    order
}

#[test]
fn going_through_a_view_reads_every_unread_message_of_it_once() {
    // Every way five messages in three conversations can be read and unread, gone through from the
    // top and from the bottom, each message found being read here before the next is asked for. The
    // oldest message of the middle one was fetched after the one that answers it, so the numbers
    // say nothing of the order.
    let rows: [&[i64]; 3] = [&[11], &[22, 21, 23], &[31]];
    let db = an_inbox("gone-through", &rows, &[]);
    let query = conversations_in(ViewScope::Everything);

    for chosen in 0u32..1 << 5 {
        let unread: Vec<u64> = [11, 21, 22, 23, 31]
            .into_iter()
            .enumerate()
            .filter(|(at, _)| chosen & (1 << at) != 0)
            .map(|(_, id)| id)
            .collect();
        db.only_these_are_unread(&unread);

        for up in [DOWN, UP] {
            let mut read = Vec::new();
            let mut from = reading_nothing(if up { 2 } else { 0 });
            while let Some((row, id, is_inside)) = found(&list(&db), &query, from, up) {
                assert!(
                    read.len() < 5,
                    "{unread:?}, up {up}: went round in {read:?}"
                );
                read.push(id);
                db.asked_to_mark(id, INBOX, true);
                from = if is_inside {
                    inside(row, id)
                } else {
                    on(row, id)
                };
            }
            db.everything_reached_the_server();

            let expected: Vec<u64> = in_order(&rows, up)
                .into_iter()
                .filter(|id| unread.contains(id))
                .collect();
            assert_eq!(read, expected, "up {up}");
        }
    }
}

#[test]
fn an_unread_message_inside_a_conversation_is_named_with_that_conversation() {
    let db = an_inbox("named-inside", &[&[11], &[21, 22, 23]], &[21]);

    for query in every_conversation_view() {
        assert_eq!(
            list(&db)
                .next_unread(&query, on(0, 11), DOWN)
                .expect("readable"),
            Some(NextUnread {
                row: 1,
                message: message(21),
                inside: Some(message(21)),
            }),
            "{query:?}"
        );
    }
}

#[test]
fn somebody_inside_a_conversation_goes_on_through_it() {
    // Every message of the middle conversation is unread but the one being read, the newest too,
    // whose line stands under the one being read and whose row stands above it.
    let rows: [&[i64]; 3] = [&[11], &[21, 22, 23, 24], &[31]];
    let db = an_inbox("inside-it", &rows, &[11, 21, 23, 24, 31]);

    for query in every_conversation_view() {
        let list = list(&db);
        for (from, up, next) in [
            (inside(1, 22), DOWN, Some((1, 23, true))),
            (inside(1, 23), DOWN, Some((1, 24, true))),
            (inside(1, 24), DOWN, Some((2, 31, false))),
            (inside(1, 22), UP, Some((1, 21, true))),
            (inside(1, 21), UP, Some((1, 24, false))),
            // On its line, the newest is being read, and so its row is behind it on the way up.
            (inside(1, 24), UP, Some((1, 23, true))),
            // On its row, the conversation is under it, and nothing of it is above.
            (on(1, 24), DOWN, Some((1, 21, true))),
            (on(1, 24), UP, Some((0, 11, false))),
        ] {
            assert_eq!(
                found(&list, &query, from, up),
                next,
                "{query:?}: from {from:?}, up {up}"
            );
        }
    }
}

#[test]
fn a_reply_that_took_the_row_of_the_message_being_read_is_next_either_way() {
    // Read on its row, message 21 was the newest until 22 came: the row stands for it still, and
    // shows the reply, unread, right where the person is.
    let db = an_inbox(
        "reply-took-the-row",
        &[&[11], &[21, 22], &[31]],
        &[11, 22, 31],
    );

    for query in every_conversation_view() {
        for up in [DOWN, UP] {
            assert_eq!(
                found(&list(&db), &query, on(1, 21), up),
                Some((1, 22, false)),
                "{query:?}, up {up}"
            );
        }
    }
}

#[test]
fn a_message_its_conversation_no_longer_holds_is_read_on_the_row() {
    // Being read inside when it was filed on another device: the place it had is gone with it.
    let db = an_inbox(
        "left-its-conversation",
        &[&[11], &[21, 22], &[31]],
        &[11, 21, 31],
    );

    for query in every_conversation_view() {
        let list = list(&db);
        assert_eq!(
            found(&list, &query, inside(1, 99), DOWN),
            Some((1, 21, true)),
            "{query:?}"
        );
        assert_eq!(
            found(&list, &query, inside(1, 99), UP),
            Some((0, 11, false)),
            "{query:?}"
        );
    }
}

#[test]
fn a_message_marked_unread_again_is_not_found_while_its_closed_conversation_stands_for_it() {
    // Read inside the conversation, which was then closed: its row stands for the message being
    // read and shows the newest one.
    let db = an_inbox(
        "closed-over-it",
        &[&[11], &[21, 22, 23], &[31]],
        &[11, 22, 31],
    );

    for query in every_conversation_view() {
        let list = list(&db);
        assert_eq!(
            found(&list, &query, on(1, 22), DOWN),
            Some((2, 31, false)),
            "{query:?}"
        );
        assert_eq!(
            found(&list, &query, on(1, 22), UP),
            Some((0, 11, false)),
            "{query:?}"
        );
    }
}

#[test]
fn only_mail_in_an_inbox_counts_inside_a_conversation() {
    // Beside the newest, a message filed away unread and a reply sent from here: neither is in the
    // inbox the view is of, nor in the count beside it.
    let db = an_inbox("in-an-inbox-alone", &[&[11], &[23], &[31]], &[]);
    db.place_message_outside_the_inbox(folder(ARCHIVE), 9_021, 21, 100, 23);
    db.place_message_outside_the_inbox(folder(ARCHIVE), 9_022, 22, 200, 23);
    db.only_these_are_unread(&[21, 31]);

    for query in every_conversation_view() {
        assert_eq!(
            found(&list(&db), &query, on(0, 11), DOWN),
            Some((2, 31, false)),
            "{query:?}"
        );
    }

    // Read inside that conversation, the reply sent from here still says where somebody stands.
    db.only_these_are_unread(&[11, 23, 31]);
    for query in every_conversation_view() {
        let list = list(&db);
        assert_eq!(
            found(&list, &query, inside(1, 22), DOWN),
            Some((1, 23, true)),
            "{query:?}"
        );
        assert_eq!(
            found(&list, &query, inside(1, 22), UP),
            Some((1, 23, false)),
            "{query:?}"
        );
    }
}

#[test]
fn what_was_asked_of_a_message_decides_before_the_server_has_heard() {
    // On a row and inside a conversation alike: read here, marked unread here, filed away here.
    let rows: [&[i64]; 4] = [&[11], &[12], &[21, 22], &[31]];
    let query = conversations_in(ViewScope::Everything);

    let db = an_inbox("read-here", &rows, &[12, 21, 31]);
    db.asked_to_mark(12, INBOX, true);
    db.asked_to_mark(21, INBOX, true);
    assert_eq!(
        found(&list(&db), &query, on(0, 11), DOWN),
        Some((3, 31, false)),
        "a message read here is not found again"
    );

    let db = an_inbox("marked-unread-here", &rows, &[31]);
    db.asked_to_mark(21, INBOX, false);
    assert_eq!(
        found(&list(&db), &query, on(0, 11), DOWN),
        Some((2, 21, true)),
        "one marked unread inside a conversation is"
    );
    db.asked_to_mark(12, INBOX, false);
    assert_eq!(
        found(&list(&db), &query, on(0, 11), DOWN),
        Some((1, 12, false)),
        "and so is one on its row"
    );

    let db = an_inbox("filed-here", &rows, &[12, 21, 31]);
    db.asked_to_file(12, INBOX, ARCHIVE);
    db.asked_to_throw_away(21, INBOX);
    assert_eq!(
        found(&list(&db), &query, on(0, 11), DOWN),
        Some((3, 31, false)),
        "one on its way out is passed by"
    );
}

#[test]
fn a_row_on_its_way_out_takes_its_conversation_with_it() {
    // The newest message was filed away, and the window has taken its row out of the list: there is
    // no row to open the older unread one under until a pass has read the newest gone.
    let db = an_inbox("row-on-its-way-out", &[&[11], &[21, 22], &[31]], &[21, 31]);
    db.asked_to_file(22, INBOX, ARCHIVE);

    for query in every_conversation_view() {
        for from in [on(0, 11), on(1, 22), inside(1, 22), reading_nothing(1)] {
            assert_eq!(
                found(&list(&db), &query, from, DOWN),
                Some((2, 31, false)),
                "{query:?}: from {from:?}"
            );
        }
        assert_eq!(
            found(&list(&db), &query, reading_nothing(1), UP),
            None,
            "{query:?}"
        );
    }

    db.read_back_everything();
    db.only_in(22, ARCHIVE as i64);
    for query in every_conversation_view() {
        assert_eq!(
            found(&list(&db), &query, on(0, 11), DOWN),
            Some((1, 21, false)),
            "{query:?}: read gone, the older one has the row"
        );
    }
}

#[test]
fn mail_on_its_way_in_is_found_where_it_will_stand() {
    // Filed away unread, read there by a pass, and asked back: no pass has read it into the inbox,
    // and the list draws it in its place already.
    let db = an_inbox("on-its-way-in", &[&[11], &[12], &[13]], &[12]);
    db.only_in(12, ARCHIVE as i64);
    db.only_these_are_unread(&[12]);
    db.asked_back(12, ARCHIVE, INBOX);

    for query in [
        messages_in(ViewScope::Folder(folder(INBOX))),
        conversations_in(ViewScope::Everything),
    ] {
        assert_eq!(
            found(&list(&db), &query, on(0, 11), DOWN),
            Some((1, 12, false)),
            "{query:?}"
        );
        assert_eq!(
            found(&list(&db), &query, on(2, 13), UP),
            Some((1, 12, false)),
            "{query:?}"
        );
    }
}

#[test]
fn the_unread_view_goes_on_from_the_message_it_keeps() {
    // Every row of it is unread but the one being read, which it keeps where it was.
    let db = an_inbox("in-the-unread-view", &[&[11], &[12], &[13]], &[11, 12, 13]);
    db.asked_to_mark(12, INBOX, true);
    db.every_copy_read(INBOX, 12);

    for scope in [ViewScope::Folder(folder(INBOX)), ViewScope::Everything] {
        let query = ViewQuery {
            unread_only: true,
            keeping: Some(message(12)),
            ..conversations_in(scope)
        };
        assert_eq!(
            found(&list(&db), &query, on(1, 12), DOWN),
            Some((2, 13, false)),
            "{query:?}"
        );
        assert_eq!(
            found(&list(&db), &query, on(1, 12), UP),
            Some((0, 11, false)),
            "{query:?}"
        );
    }
}

#[test]
fn a_search_goes_to_the_unread_message_it_shows_wherever_that_is_filed() {
    // A search lists messages, each on a row of its own, from whatever folder.
    let db = an_inbox("in-a-search", &[&[11], &[12, 13]], &[]);
    db.place_message_outside_the_inbox(folder(ARCHIVE), 9_021, 21, 500, 21);
    for id in [11, 12, 13, 21] {
        db.what_a_message_says(id, "Lunch", "bring the quarterly numbers");
    }
    db.only_these_are_unread(&[12, 21]);

    let query = conversations_in(ViewScope::Looking("lunch".to_owned()));
    let list = list(&db);
    assert_eq!(
        found(&list, &query, on(0, 11), DOWN),
        Some((2, 12, false)),
        "the older of a conversation has a row of its own in a search"
    );
    assert_eq!(
        found(&list, &query, on(2, 12), DOWN),
        Some((3, 21, false)),
        "and so has one that is in no inbox"
    );
}

#[test]
fn a_message_far_along_the_view_is_found_and_named_by_its_place() {
    // Past the rows looked through first, and past those looked through next, on either side of
    // where each ends: the numbers a search that reads in steps can skip or read twice at.
    const ROWS: u32 = 2_450;
    let db = SeededIndex::with("far-along", folder(INBOX), ROWS);
    let list = list(&db);
    let in_the_folder = messages_in(ViewScope::Folder(folder(INBOX)));
    let everywhere = conversations_in(ViewScope::Everything);

    let shown: Vec<u64> = list
        .get_view_window(&in_the_folder, 0, ROWS)
        .expect("readable")
        .rows
        .iter()
        .map(|row| row.message_id.get())
        .collect();
    assert_eq!(shown.len(), ROWS as usize);

    let steps = [AT_FIRST - 1, AT_FIRST, AT_FIRST * 11 - 1, AT_FIRST * 11];
    for far in steps.into_iter().chain([1, ROWS - 1]) {
        let id = shown[far as usize];
        db.only_these_are_unread(&[id]);
        assert_eq!(
            found(&list, &in_the_folder, on(0, shown[0]), DOWN),
            Some((far, id, false)),
            "down to {far}"
        );
        assert_eq!(
            found(&list, &everywhere, on(0, shown[0]), DOWN),
            Some((far, id, false)),
            "down to {far}, everywhere"
        );

        let from_the_end = ROWS - 1 - far;
        let id = shown[from_the_end as usize];
        db.only_these_are_unread(&[id]);
        let last = on(ROWS - 1, shown[ROWS as usize - 1]);
        assert_eq!(
            found(&list, &in_the_folder, last, UP),
            (from_the_end != ROWS - 1).then_some((from_the_end, id, false)),
            "up to {from_the_end}"
        );
    }
}

#[test]
fn a_place_past_the_end_of_the_view_finds_what_is_above_it() {
    // The rows above went since the window was told where it stands.
    let db = an_inbox("past-the-end", &[&[11], &[12], &[13]], &[12]);

    for query in [
        messages_in(ViewScope::Folder(folder(INBOX))),
        conversations_in(ViewScope::Everything),
    ] {
        let list = list(&db);
        // However far past: the way up starts at the view's last row.
        for past in [3, 40, 1_000_000, u32::MAX] {
            assert_eq!(found(&list, &query, reading_nothing(past), DOWN), None);
            assert_eq!(
                found(&list, &query, reading_nothing(past), UP),
                Some((1, 12, false)),
                "{query:?}: from {past}"
            );
        }
    }
}

#[test]
fn each_accounts_conversations_are_looked_through_in_its_own_file() {
    // Two accounts number their conversations and their messages alike, and one unread in the one
    // says nothing about the other.
    let mine = (1u64 << 40) | 1;
    let theirs = (7u64 << 40) | 1;
    let ours = SeededIndex::with("unread-across-ours", folder(mine), 0);
    let others = SeededIndex::with("unread-across-theirs", folder(theirs), 0);
    ours.place_conversation(folder(mine), &[(11, 100), (12, 2_000)], 11);
    others.place_conversation(folder(theirs), &[(21, 100), (22, 1_000)], 21);
    ours.only_these_are_unread(&[]);
    others.only_these_are_unread(&[21]);

    let list = ListReadModel::spanning(
        vec![(1, ours.pool.clone()), (7, others.pool.clone())],
        ours.profile.clone(),
    );
    let across = conversations_in(ViewScope::Everything);
    assert_eq!(found(&list, &across, on(0, 12), DOWN), Some((1, 21, true)));

    // An account that will not answer takes its own mail and nobody else's.
    ours.stops_answering();
    assert_eq!(
        found(&list, &across, reading_nothing(0), DOWN),
        Some((0, 21, true))
    );
}

/// The messages of a conversation are found by the conversation, never by reading the mail.
///
/// It is asked for every row looked through, up to every conversation there is.
#[test]
fn a_conversation_is_looked_through_by_its_own_index() {
    let db = an_inbox("looked-through-plan", &[], &[]);
    let connection = db.pool.get().expect("connection");

    let plan: Vec<String> = connection
        .prepare(&format!(
            "EXPLAIN QUERY PLAN {}",
            conversations_read_through(3)
        ))
        .expect("the statement prepares")
        .query_map([1, 2, 3], |row| row.get(3))
        .expect("the plan is readable")
        .collect::<Result<_, _>>()
        .expect("the plan is readable");

    assert!(
        plan.iter()
            .any(|step| step.contains("SEARCH m USING INDEX idx_messages_thread (thread_id=?)")),
        "{plan:?}"
    );
    assert!(!plan.iter().any(|step| step.contains("SCAN")), "{plan:?}");
}
