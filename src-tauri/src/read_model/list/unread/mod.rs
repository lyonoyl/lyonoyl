//! The next unread message of a view, for somebody going through it one message at a time.
//!
//! In the order the arrows walk with every conversation open: a row, then the messages of the
//! conversation it stands for, oldest first, then the next row. A row shows the newest message of
//! its conversation, so an older one still unread is seen on no row, and one far along the view is
//! on no page the window holds. Both are found here.

use std::collections::HashMap;

use rusqlite::Connection;

use lyonoyl_domain::as_asked::{AsAsked, Shown};
use lyonoyl_domain::message::MessageId;

use super::flagged::{folder_id, places, read_all, AT_ONCE};
use super::statements::message_id;
use super::{ListReadModel, ListRow, ReadModelError, ViewQuery, MEMBERS_AT_MOST};
use crate::read_model::as_asked;

/// How many rows are looked through first: more than a screen holds, and read as fast as one.
const AT_FIRST: u32 = 200;

/// Where somebody stands in a view, which is where the search starts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StoodAt {
    /// The row, by its place in the view.
    pub row: u32,
    /// The message being read there, and so never the one found. Nothing while none is read, and
    /// then the row itself is looked at too.
    pub reading: Option<MessageId>,
    /// Whether it is read inside the row's open conversation rather than on the row.
    pub inside: bool,
}

/// An unread message, and where the view shows it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NextUnread {
    /// The row, by its place in the view.
    pub row: u32,
    pub message: MessageId,
    /// The conversation it is shown inside, where its row shows another message.
    pub inside: Option<MessageId>,
}

/// A message as its conversation holds it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Line {
    message: MessageId,
    /// Unread in an inbox, as the person left it.
    unread: bool,
}

impl ListReadModel {
    /// The first unread message past where somebody stands, down the view or `up` it, or nothing
    /// where there is none that way.
    ///
    /// The rows looked through are the ones the list draws, with what a person has asked for laid
    /// over them, so a message read here and not yet on the server is not found again, and neither
    /// is one on its way out. A few are read at first, since the next unread message is mostly
    /// near, and ten times as many each time after, so looking through a whole view costs little
    /// more than reading it once.
    ///
    /// Inside a conversation only mail in an inbox is looked for, which is what the view is of and
    /// what the count beside it counts: a message filed away unread stays as it was left.
    pub fn next_unread(
        &self,
        query: &ViewQuery,
        from: StoodAt,
        up: bool,
    ) -> Result<Option<NextUnread>, ReadModelError> {
        let folded = as_asked::folded(&as_asked::everywhere(&self.profile)?, |account| {
            self.trash_of(account)
        });

        let mut nearest = from.row;
        let mut at_once = AT_FIRST;
        loop {
            // `nearest` is the row the search has come to, and the window runs on from it.
            let (offset, limit) = match up {
                true => {
                    let top = nearest.saturating_add(1).saturating_sub(at_once);
                    (top, nearest.saturating_add(1) - top)
                }
                false => (nearest, at_once),
            };
            let window = self.get_view_window(query, offset, limit)?;
            // A view that has shrunk since somebody stood there: the way up starts at its last row
            // rather than going back over rows it no longer has.
            if up && offset >= window.total {
                match window.total.checked_sub(1) {
                    Some(last) => nearest = last,
                    None => return Ok(None),
                }
                continue;
            }
            let conversations = self.conversations_under(&window.rows, &folded);

            let mut rows: Vec<(u32, &ListRow)> = (offset..).zip(&window.rows).collect();
            if up {
                rows.reverse();
            }
            for (at, row) in rows {
                let lines = row
                    .conversation_id
                    .and_then(|conversation| conversations.get(&conversation))
                    .map_or(&[][..], Vec::as_slice);
                let stood = (at == from.row).then_some(&from);
                if let Some((message, inside)) = next_in(row, lines, stood, up) {
                    return Ok(Some(NextUnread {
                        row: at,
                        message,
                        inside: row.conversation_id.filter(|_| inside),
                    }));
                }
            }

            nearest = match up {
                true if offset == 0 => return Ok(None),
                true => offset - 1,
                false if offset.saturating_add(limit) >= window.total => return Ok(None),
                false => offset.saturating_add(limit),
            };
            at_once = at_once.saturating_mul(10).min(MEMBERS_AT_MOST);
        }
    }

    /// The messages of every conversation these rows stand for, each conversation's in the order it
    /// is read in, by its own name. None for a row that stands for one message.
    ///
    /// A file that will not answer leaves its conversations out: what its rows say themselves is
    /// still looked at, and the window names that account as one whose mail is missing.
    fn conversations_under(
        &self,
        rows: &[ListRow],
        folded: &AsAsked,
    ) -> HashMap<MessageId, Vec<Line>> {
        let mut under = HashMap::new();
        for (account, index) in &self.indexes {
            let threads: Vec<i64> = rows
                .iter()
                .filter(|row| row.in_conversation > 1)
                .filter(|row| {
                    row.folder_id
                        .is_some_and(|inbox| self.holds(*account, inbox))
                })
                .filter_map(|row| row.conversation_id.map(|id| id.get() as i64))
                .collect();
            if threads.is_empty() {
                continue;
            }
            if let Ok(lines) = index
                .get()
                .map_err(|_| ReadModelError::Unavailable)
                .and_then(|connection| lines_of(&connection, &threads, folded))
            {
                under.extend(lines);
            }
        }
        under
    }
}

/// Which message of a row comes next for somebody coming to it, or standing on it as `stood` says,
/// and whether it is inside the row's conversation rather than on the row.
///
/// None on a row on its way out, whatever its conversation still holds: the window has taken it out
/// of the list, and the rest of its conversation comes back under a row of its own once a pass has
/// read it gone.
fn next_in(
    row: &ListRow,
    conversation: &[Line],
    stood: Option<&StoodAt>,
    up: bool,
) -> Option<(MessageId, bool)> {
    if row.leaving {
        return None;
    }

    let reading = stood.and_then(|stood| stood.reading);
    let inside = stood.is_some_and(|stood| stood.inside);

    // Not the message being read, which can be another than the row shows: a reply that arrived
    // meanwhile took the row, and is the next one to read whichever way somebody goes.
    let on_the_row =
        (row.unread && Some(row.message_id) != reading).then_some((row.message_id, false));

    let read_at = conversation
        .iter()
        .position(|line| Some(line.message) == reading)
        .filter(|_| inside);
    let ahead = match (reading, read_at) {
        (None, _) => conversation,
        (_, Some(at)) if up => &conversation[..at],
        (_, Some(at)) => &conversation[at + 1..],
        // Read on the row, which stands above every message of its conversation.
        (_, None) if up => &[],
        (_, None) => conversation,
    };
    let next_line = |line: &&Line| line.unread && Some(line.message) != reading;
    let as_a_line = |line: &Line| (line.message, true);

    match up {
        // The newest is read on the row, which comes after the rest of them on the way up.
        true => ahead
            .iter()
            .rev()
            .filter(|line| line.message != row.message_id)
            .find(next_line)
            .map(as_a_line)
            .or(on_the_row),
        // From inside the conversation its row is behind.
        false => on_the_row
            .filter(|_| !inside)
            .or_else(|| ahead.iter().find(next_line).map(as_a_line)),
    }
}

/// The messages of these conversations of one file, by conversation, in the order each is read in.
fn lines_of(
    connection: &Connection,
    threads: &[i64],
    folded: &AsAsked,
) -> Result<HashMap<MessageId, Vec<Line>>, ReadModelError> {
    let mut lines: HashMap<MessageId, Vec<Line>> = HashMap::new();
    for slice in threads.chunks(AT_ONCE) {
        let read: Vec<(i64, i64, Option<i64>, Option<i64>)> = read_all(
            connection,
            &conversations_read_through(slice.len()),
            slice.iter().copied(),
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?)),
        )?;
        for (thread, message, inbox, seen) in read {
            let message = message_id(message)?;
            lines.entry(message_id(thread)?).or_default().push(Line {
                message,
                unread: match (inbox, seen) {
                    (Some(inbox), Some(seen)) => {
                        left_unread(folded.copy(message, folder_id(inbox)?), seen == 0)
                    }
                    _ => false,
                },
            });
        }
    }
    Ok(lines)
}

/// Whether a message in an inbox is unread there once what was asked of it is laid over what the
/// index says. One on its way out is not in it any more.
fn left_unread(shown: Option<&Shown>, unread: bool) -> bool {
    shown.map_or(unread, |shown| {
        !shown.leaving && shown.asked_seen().map_or(unread, |seen| !seen)
    })
}

/// Every message of so many conversations, each conversation's in the order it is read in: the
/// conversation, the message, the inbox it is in, and whether it is read there, which is nothing
/// for a message in no inbox. Named for the test that asks how it is answered.
pub(super) fn conversations_read_through(how_many: usize) -> String {
    format!(
        "SELECT m.thread_id, m.id, m.inbox_folder_id, m.inbox_unread
         FROM messages m INDEXED BY idx_messages_thread
         WHERE m.thread_id IN ({})
         ORDER BY m.received_at, m.id",
        places(how_many)
    )
}

#[cfg(test)]
mod tests;
