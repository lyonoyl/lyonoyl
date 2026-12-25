//! Which messages of a conversation are flagged in an inbox, once what a person asked for is laid
//! over what the index holds.
//!
//! A conversation's row is marked while any of them is, and unflagging that row takes the flag off
//! every one of them. Both are answered here, so that what a row says and what a press on it does
//! are never about different messages.

use std::collections::{HashMap, HashSet};

use rusqlite::Connection;

use lyonoyl_domain::as_asked::AsAsked;
use lyonoyl_domain::folder::FolderRole;
use lyonoyl_domain::message::{FolderId, MessageId};
use lyonoyl_domain::operation::OperationTarget;

use super::statements::{flagged_in, flagged_in_any_copy, message_id};
use super::{ListReadModel, ListRow, ReadModelError};
use crate::infrastructure::sqlite::connection::SqlitePool;
use crate::read_model::as_asked;
use crate::read_model::mailboxes::account_that_minted;

/// How many conversations or messages one statement asks about: well under what one may hold.
pub(super) const AT_ONCE: usize = 500;

/// A message flagged in an inbox, and whether it is on its way out of it.
///
/// One on its way out marks the row that shows it, for as long as that row stands, and no other: a
/// conversation is marked by what stays in it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Flagged {
    target: OperationTarget,
    leaving: bool,
}

impl ListReadModel {
    /// Lays over each conversation's row what was asked of the other messages in it.
    ///
    /// The index's answer stands for every conversation nothing was asked about, and for those of a
    /// file that will not answer: the window names that account as one whose mail is missing.
    pub(super) fn others_as_the_person_left_them(&self, rows: &mut [ListRow], folded: &AsAsked) {
        if folded.flags_moved().next().is_none() {
            return;
        }

        for (account, index) in &self.indexes {
            // The conversations of this file holding another message than the one their row shows.
            let mut theirs: HashMap<i64, &mut ListRow> = rows
                .iter_mut()
                .filter(|row| row.in_conversation > 1)
                .filter(|row| {
                    row.folder_id
                        .is_some_and(|inbox| self.holds(*account, inbox))
                })
                .filter_map(|row| row.conversation_id.map(|id| (id.get() as i64, row)))
                .collect();

            let threads: Vec<i64> = theirs.keys().copied().collect();
            let moved: HashSet<MessageId> = folded
                .flags_moved()
                .filter(|(_, folder, _)| self.holds(*account, *folder))
                .map(|(message, _, _)| message)
                .collect();
            let Ok(flagged) = as_left_in(index, &threads, &moved, folded) else {
                continue;
            };
            for (thread, flagged) in flagged {
                if let Some(row) = theirs.get_mut(&thread) {
                    row.others_flagged = flagged
                        .iter()
                        .any(|one| one.target.message != row.message_id && !one.leaving);
                }
            }
        }
    }

    /// Every message whose flag marks one of these rows, each row a conversation's and named by the
    /// message it shows: what unflagging the rows takes the flag off.
    pub fn flagged_under(
        &self,
        rows: &[OperationTarget],
    ) -> Result<Vec<OperationTarget>, ReadModelError> {
        let folded = as_asked::folded(&as_asked::everywhere(&self.profile)?, |account| {
            self.trash_of(account)
        });

        let mut under = Vec::new();
        for (account, index) in &self.indexes {
            let theirs: Vec<OperationTarget> = rows
                .iter()
                .copied()
                .filter(|row| self.holds(*account, row.folder))
                .collect();
            if theirs.is_empty() {
                continue;
            }

            let connection = index.get().map_err(|_| ReadModelError::Unavailable)?;
            let threads = threads_of(&connection, theirs.iter().map(|row| row.message))?;
            let wanted: Vec<i64> = threads.values().copied().collect();
            let flagged = flagged_in_the_inboxes(&connection, &wanted, &folded)?;

            for row in theirs {
                under.extend(
                    threads
                        .get(&row.message)
                        .and_then(|thread| flagged.get(thread))
                        .into_iter()
                        .flatten()
                        .filter(|one| one.target.message == row.message || !one.leaving)
                        .map(|one| one.target),
                );
            }
        }

        Ok(under)
    }

    /// Whether this is the file holding a folder: the one there is, or the one whose account is in
    /// the folder's own number.
    pub(super) fn holds(&self, account: i64, folder: FolderId) -> bool {
        self.indexes.len() == 1 || account_that_minted(folder.get()) == Some(account)
    }
}

/// The flagged messages of those of these conversations whose flags something asked can have
/// changed, by conversation. One left out is as the index has it.
///
/// Whichever is fewer is looked up: a window is a hundred rows however long the queue is, and every
/// row of a long view is named while the queue holds a press or two.
fn as_left_in(
    index: &SqlitePool,
    threads: &[i64],
    moved: &HashSet<MessageId>,
    folded: &AsAsked,
) -> Result<HashMap<i64, Vec<Flagged>>, ReadModelError> {
    if threads.is_empty() || moved.is_empty() {
        return Ok(HashMap::new());
    }

    let connection = index.get().map_err(|_| ReadModelError::Unavailable)?;
    let touched: Vec<i64> = if moved.len() < threads.len() {
        let among: HashSet<i64> = threads_of(&connection, moved.iter().copied())?
            .into_values()
            .collect();
        threads
            .iter()
            .copied()
            .filter(|thread| among.contains(thread))
            .collect()
    } else {
        threads.to_vec()
    };

    let mut flagged = flagged_in_the_inboxes(&connection, &touched, folded)?;
    for thread in touched {
        flagged.entry(thread).or_default();
    }
    Ok(flagged)
}

/// Every message of these conversations that is flagged in an inbox as the person left it, by
/// conversation.
fn flagged_in_the_inboxes(
    connection: &Connection,
    threads: &[i64],
    folded: &AsAsked,
) -> Result<HashMap<i64, Vec<Flagged>>, ReadModelError> {
    let mut flagged: HashMap<i64, Vec<Flagged>> = HashMap::new();
    let mut found: HashSet<OperationTarget> = HashSet::new();

    // What the index holds, less what was unflagged since.
    for slice in threads.chunks(AT_ONCE) {
        let read: Vec<(i64, i64, i64)> = read_all(
            connection,
            &flagged_of(slice.len()),
            slice.iter().copied(),
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
        )?;
        for (thread, message, folder) in read {
            let target = OperationTarget::new(message_id(message)?, folder_id(folder)?);
            let shown = folded.copy(target.message, target.folder);
            if shown.is_none_or(|shown| shown.asked_flagged() != Some(false))
                && found.insert(target)
            {
                flagged.entry(thread).or_default().push(Flagged {
                    target,
                    leaving: shown.is_some_and(|shown| shown.leaving),
                });
            }
        }
    }

    // And what was flagged since, or is on its way into an inbox with its flag.
    let inboxes: HashSet<i64> = read_all(
        connection,
        "SELECT id FROM folders WHERE role = ?1",
        [FolderRole::Inbox.stored()],
        |row| row.get(0),
    )?
    .into_iter()
    .collect();
    let asked: Vec<(OperationTarget, bool)> = folded
        .flags_moved()
        .filter(|(_, folder, shown)| {
            inboxes.contains(&(folder.get() as i64))
                && (shown.asked_flagged() == Some(true) || shown.arriving.is_some())
        })
        .map(|(message, folder, shown)| (OperationTarget::new(message, folder), shown.leaving))
        .filter(|(target, _)| !found.contains(target))
        .collect();
    if asked.is_empty() {
        return Ok(flagged);
    }

    let wanted: HashSet<i64> = threads.iter().copied().collect();
    let mut held: HashMap<i64, (i64, Option<i64>, bool)> = HashMap::new();
    for slice in asked.chunks(AT_ONCE) {
        held.extend(read_all(
            connection,
            &where_they_are(slice.len()),
            slice.iter().map(|(target, _)| target.message.get() as i64),
            |row| {
                Ok((
                    row.get::<_, i64>(0)?,
                    (row.get(1)?, row.get(2)?, row.get(3)?),
                ))
            },
        )?);
    }
    for (target, leaving) in asked {
        let Some((thread, inbox, flagged_somewhere)) = held.get(&(target.message.get() as i64))
        else {
            continue;
        };
        let Some(shown) = folded.copy(target.message, target.folder) else {
            continue;
        };
        // In the inbox as the index has it, where its copy was asked about above, or on its way
        // there with the flag of the copy it comes from. Asked of a copy that is neither, the
        // instruction is about one that another device has taken away since.
        let here = *inbox == Some(target.folder.get() as i64);
        if wanted.contains(thread)
            && (here || shown.arriving.is_some())
            && shown.arrived_flagged(!here && *flagged_somewhere)
        {
            flagged
                .entry(*thread)
                .or_default()
                .push(Flagged { target, leaving });
        }
    }

    Ok(flagged)
}

/// The conversation each of these messages is in, for those in one.
fn threads_of(
    connection: &Connection,
    messages: impl Iterator<Item = MessageId>,
) -> Result<HashMap<MessageId, i64>, ReadModelError> {
    let messages: Vec<i64> = messages.map(|message| message.get() as i64).collect();
    let mut threads = HashMap::with_capacity(messages.len());

    for slice in messages.chunks(AT_ONCE) {
        let read: Vec<(i64, i64)> = read_all(
            connection,
            &format!(
                "SELECT id, thread_id FROM messages
                 WHERE id IN ({}) AND thread_id IS NOT NULL",
                places(slice.len())
            ),
            slice.iter().copied(),
            |row| Ok((row.get(0)?, row.get(1)?)),
        )?;
        for (message, thread) in read {
            threads.insert(message_id(message)?, thread);
        }
    }

    Ok(threads)
}

/// The messages of so many conversations that the index has flagged in an inbox, with that inbox.
/// Named for the test that asks how it is answered.
pub(super) fn flagged_of(how_many: usize) -> String {
    format!(
        "SELECT o.thread_id, o.id, o.inbox_folder_id
         FROM messages o INDEXED BY idx_messages_thread
         WHERE o.thread_id IN ({}) AND o.arrived_at IS NOT NULL AND {}",
        places(how_many),
        flagged_in("o.inbox_folder_id", "o.id")
    )
}

/// The conversation each of so many messages is in, the inbox it is in where it is in one, and
/// whether any copy of it is flagged.
fn where_they_are(how_many: usize) -> String {
    format!(
        "SELECT m.id, m.thread_id, CASE WHEN m.arrived_at IS NOT NULL THEN m.inbox_folder_id END, {}
         FROM messages m WHERE m.id IN ({}) AND m.thread_id IS NOT NULL",
        flagged_in_any_copy(),
        places(how_many)
    )
}

pub(super) fn places(how_many: usize) -> String {
    std::iter::repeat_n("?", how_many)
        .collect::<Vec<_>>()
        .join(", ")
}

pub(super) fn read_all<T>(
    connection: &Connection,
    statement: &str,
    asked: impl IntoIterator<Item = i64>,
    read: impl FnMut(&rusqlite::Row<'_>) -> rusqlite::Result<T>,
) -> Result<Vec<T>, ReadModelError> {
    connection
        .prepare(statement)
        .map_err(|_| ReadModelError::Unavailable)?
        .query_map(rusqlite::params_from_iter(asked), read)
        .map_err(|_| ReadModelError::Unavailable)?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|_| ReadModelError::Unavailable)
}

pub(super) fn folder_id(stored: i64) -> Result<FolderId, ReadModelError> {
    u64::try_from(stored)
        .ok()
        .and_then(|value| FolderId::new(value).ok())
        .ok_or(ReadModelError::Corrupted)
}

#[cfg(test)]
mod tests;
