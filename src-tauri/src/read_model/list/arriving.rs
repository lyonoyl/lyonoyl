//! Mail a person sent somewhere that no pass has read there yet, and where a view shows it.
//!
//! The index holds what the server said, so a message filed, thrown away or taken back stays where
//! the index has it until a pass reads where it went. A view shows it where it will stand once a
//! pass has: in a folder by its copy's date, which a server moving a message keeps, and in a view
//! of inboxes by when it arrived, which is that same date. Shown first in a folder, a message taken
//! back would jump from the top to its place when the pass came; left out of a view of inboxes, it
//! would be gone from the list until then.

use std::collections::HashMap;

use lyonoyl_domain::as_asked::AsAsked;
use lyonoyl_domain::folder::FolderRole;
use lyonoyl_domain::message::{FolderId, MessageId};

use super::statements::{flagged_in_any_copy, others_flagged, read_row, unread_in_any_copy, Shape};
use super::{ListReadModel, ListRow, ReadModelError, ViewQuery, ViewScope};
use crate::infrastructure::sqlite::connection::SqlitePool;
use crate::read_model::as_asked;

/// How many messages on their way one statement asks about: well under what a statement may hold.
const ARRIVING_AT_ONCE: usize = 500;

/// Where a row stands in a view one file answers: the greater, the nearer the top.
pub(super) type Standing = (i64, i64);

/// What the queue changes about a view.
#[derive(Debug, Default)]
pub(super) struct Laid {
    /// Rows the index holds that the view shows somewhere else.
    ///
    /// A conversation that a message on its way back into an inbox makes newer: the index has it
    /// where its other messages put it, and it stands where the message on its way will put it.
    pub(super) moved: Vec<Moved>,
    /// Rows the index does not hold, in the view's order.
    pub(super) arriving: Vec<Arrival>,
    /// Everything asked of the accounts a view of inboxes spans, folded: what was asked of a
    /// conversation's other messages is laid over its row from here. Nothing in any other view,
    /// whose rows stand for a message each.
    pub(super) folded: AsAsked,
}

/// A row the index holds that stands somewhere else in the view.
#[derive(Debug)]
pub(super) struct Moved {
    /// The file it is in.
    pub(super) account: i64,
    /// What the view fetches it by, which for a conversation is its thread.
    pub(super) fetched_by: i64,
    /// Where the index has it.
    pub(super) standing: Standing,
}

/// A row the index does not hold, and where it stands.
#[derive(Debug)]
pub(super) struct Arrival {
    /// The file it was read from.
    pub(super) account: i64,
    pub(super) standing: Standing,
    pub(super) row: ListRow,
}

/// Where a row stands in a view one file answers, as the view's own order reads it.
///
/// A folder is ordered by date and then by the number each copy has there. A copy on its way in
/// has no number yet, and the server gives it one above every copy already there, so it stands
/// above a copy of the same second. A view of inboxes is ordered by when a row arrived, and then
/// by its conversation, or by its message where it lists messages.
pub(super) fn standing(shape: &Shape<'_>, row: &ListRow) -> Standing {
    match shape.query.scope {
        ViewScope::Folder(_) => (row.received_at, i64::from(row.arriving)),
        _ if shape.fetched_by_the_thread() => (
            row.received_at,
            row.conversation_id.map_or(0, |thread| thread.get() as i64),
        ),
        _ => (row.received_at, row.message_id.get() as i64),
    }
}

/// A row on its way into a folder, as it will be once it is there: in that folder, so anything
/// else done to it is done where it is going, and read or unread as asked of it on the way, and
/// otherwise as it was where it came from. A view of unread mail leaves out by that; what was
/// asked of its flag is laid over it with every other row of the window.
fn as_it_arrives(folded: &AsAsked, row: ListRow, into: FolderId) -> ListRow {
    ListRow {
        folder_id: Some(into),
        arriving: true,
        unread: folded
            .copy(row.message_id, into)
            .map_or(row.unread, |shown| !shown.arrived_seen(row.unread)),
        ..row
    }
}

impl Laid {
    /// The rows at `offset..offset + limit` of a view one file answers, once this is laid into
    /// what the index holds there from position `start` on.
    ///
    /// `start` is `offset` less the rows on their way, since none of them pushes a row the index
    /// holds down by more than that, and `held` runs past the window by as many rows as the view
    /// shows elsewhere, since each of those leaves a place the row after it takes.
    pub(super) fn window(
        &self,
        shape: &Shape<'_>,
        held: Vec<ListRow>,
        start: u32,
        offset: u32,
        limit: u32,
    ) -> Vec<ListRow> {
        let (start, offset, limit) = (start as usize, offset as usize, limit as usize);
        let at_most = limit.min(held.len() + self.arriving.len());
        let elsewhere = |row: &ListRow| {
            self.moved.iter().any(|moved| {
                row.conversation_id.map(|thread| thread.get() as i64) == Some(moved.fetched_by)
            })
        };

        let Some(first) = held.first() else {
            // Nothing the index holds from `start` on. From the top, what is on its way is all the
            // view holds; further down, every row on its way stands above the last row the index
            // holds, which is above the window.
            return match start {
                0 => self
                    .arriving
                    .iter()
                    .skip(offset)
                    .take(limit)
                    .map(|arrival| arrival.row.clone())
                    .collect(),
                _ => Vec::new(),
            };
        };
        let top = standing(shape, first);

        // Where the first row read stands in the view: below every row the index holds above it,
        // less those shown elsewhere. The rows on their way that stand above it are counted as the
        // merge passes them, and once the window is not at the top they all stand above it, so
        // passing them shows none of them.
        let gone_from_above = self
            .moved
            .iter()
            .filter(|moved| moved.standing > top)
            .count();
        let mut position = start.saturating_sub(gone_from_above);

        let mut arriving = self.arriving.iter().peekable();
        let mut held = held.into_iter().filter(|row| !elsewhere(row)).peekable();
        let mut window = Vec::with_capacity(at_most);

        while window.len() < limit {
            let next = match (arriving.peek(), held.peek()) {
                (Some(arrival), Some(row)) if arrival.standing > standing(shape, row) => {
                    arriving.next().map(|arrival| arrival.row.clone())
                }
                (_, Some(_)) => held.next(),
                (Some(_), None) => arriving.next().map(|arrival| arrival.row.clone()),
                (None, None) => None,
            };
            let Some(row) = next else {
                break;
            };
            if position >= offset {
                window.push(row);
            }
            position += 1;
        }

        window
    }
}

impl ListReadModel {
    /// What the queue changes about the view `query` asks for.
    pub(super) fn laid_over(&self, query: &ViewQuery) -> Result<Laid, ReadModelError> {
        let shape = Shape::of(query);

        match &query.scope {
            ViewScope::Folder(folder) => {
                let Some(account) = self.account_of(*folder)? else {
                    return Ok(Laid::default());
                };
                let arriving = self
                    .arriving_into_of(account, *folder)?
                    .into_iter()
                    .filter(|row| shows(query, row))
                    .map(|row| Arrival {
                        account,
                        standing: standing(&shape, &row),
                        row,
                    })
                    .collect();
                Ok(Laid {
                    arriving,
                    ..Laid::default()
                })
            }
            ViewScope::Account(_) | ViewScope::Everything | ViewScope::Group(_) => {
                self.toward_the_inboxes(&shape)
            }
            // A search names messages wherever they are filed, so where one is going moves nothing.
            ViewScope::Looking(_) => Ok(Laid::default()),
        }
    }

    /// The messages on their way into this folder, which no pass has read into it yet.
    ///
    /// Read from the operation log, which is where what a person asked for lives, and turned into
    /// rows out of the index, which is where what the message says lives. Neither is changed: the
    /// index goes on holding what the server said, and this is the two of them read together.
    ///
    /// A delete counts as arriving in the trash, because that is what "delete" means on an account
    /// that has one -- and the trash is exactly the folder somebody opens to check.
    pub(super) fn arriving_into(&self, folder: FolderId) -> Result<Vec<ListRow>, ReadModelError> {
        match self.account_of(folder)? {
            Some(account) => self.arriving_into_of(account, folder),
            None => Ok(Vec::new()),
        }
    }

    fn arriving_into_of(
        &self,
        account: i64,
        folder: FolderId,
    ) -> Result<Vec<ListRow>, ReadModelError> {
        let queued = as_asked::of_account(&self.profile, account)?;
        if queued.is_empty() {
            return Ok(Vec::new());
        }

        let folded = as_asked::folded(&queued, |account| self.trash_of(account));
        let waiting: Vec<MessageId> = folded.arriving_into(folder);
        if waiting.is_empty() {
            return Ok(Vec::new());
        }

        let index = self
            .the_file_holding(&ViewScope::Folder(folder))?
            .get()
            .map_err(|_| ReadModelError::Unavailable)?;

        // In slices, as the overlay reads the queue: a statement holds at most so many values, and
        // a press of forty thousand into one folder would be a list nobody could open.
        let mut rows = Vec::with_capacity(waiting.len());
        for slice in waiting.chunks(ARRIVING_AT_ONCE) {
            let places = std::iter::repeat_n("?", slice.len())
                .collect::<Vec<_>>()
                .join(", ");

            // Not the ones a pass has already brought in: between the instruction and the pass a
            // message is in one of these lists, never in both, or it would be two rows for one
            // message.
            let mut statement = index
                .prepare(&format!(
                    "SELECT m.id, m.subject, m.sender, m.preview, m.received_at, {unread},
                            {flagged}, NULL, 1
                     FROM messages m
                     WHERE m.id IN ({places})
                       AND NOT EXISTS (SELECT 1 FROM message_placements p
                                       WHERE p.message_id = m.id AND p.folder_id = ?{destination})",
                    unread = unread_in_any_copy(),
                    flagged = flagged_in_any_copy(),
                    places = places,
                    destination = slice.len() + 1,
                ))
                .map_err(|_| ReadModelError::Unavailable)?;

            let mut asked: Vec<i64> = slice.iter().map(|message| message.get() as i64).collect();
            asked.push(folder.get() as i64);

            rows.extend(
                statement
                    .query_map(rusqlite::params_from_iter(&asked), |row| Ok(read_row(row)))
                    .map_err(|_| ReadModelError::Unavailable)?
                    .collect::<Result<Vec<_>, _>>()
                    .map_err(|_| ReadModelError::Unavailable)?
                    .into_iter()
                    .collect::<Result<Vec<ListRow>, _>>()?,
            );
        }
        // Newest first across every slice, as one statement would have ordered them.
        rows.sort_by(|one, other| {
            other
                .received_at
                .cmp(&one.received_at)
                .then(other.message_id.get().cmp(&one.message_id.get()))
        });

        Ok(rows
            .into_iter()
            .map(|row| as_it_arrives(&folded, row, folder))
            .collect())
    }

    /// The messages on their way into an inbox of an account this view spans, which no pass has
    /// read into one: each a row of its own where the view lists messages, and where it lists
    /// conversations, the conversation it makes newer.
    fn toward_the_inboxes(&self, shape: &Shape<'_>) -> Result<Laid, ReadModelError> {
        let queued = match &shape.query.scope {
            ViewScope::Account(account) => as_asked::of_account(&self.profile, *account)?,
            _ => as_asked::everywhere(&self.profile)?,
        };
        if queued.is_empty() {
            return Ok(Laid::default());
        }

        let folded = as_asked::folded(&queued, |account| self.trash_of(account));
        let arrivals = folded.arrivals();
        if arrivals.is_empty() {
            return Ok(Laid {
                folded,
                ..Laid::default()
            });
        }

        let files: Vec<(i64, &SqlitePool)> = match &shape.query.scope {
            ViewScope::Account(account) => {
                vec![(*account, self.the_file_holding(&shape.query.scope)?)]
            }
            ViewScope::Group(accounts) => self
                .indexes
                .iter()
                .filter(|(held, _)| accounts.contains(held))
                .map(|(held, pool)| (*held, pool))
                .collect(),
            _ => self
                .indexes
                .iter()
                .map(|(held, pool)| (*held, pool))
                .collect(),
        };

        // Whose each message is, read off the instructions about it, so a file is asked about its
        // own account's mail alone: a message filed in one of a hundred accounts is one question to
        // one file rather than a hundred. The one file there is answers for everything, as it does
        // wherever a file is chosen.
        let whose: HashMap<u64, i64> = queued
            .iter()
            .map(|one| (one.message.get(), one.account))
            .collect();
        let one_file = self.indexes.len() == 1;

        let mut laid = Laid::default();
        for (account, pool) in files {
            let theirs: Vec<(MessageId, FolderId)> = arrivals
                .iter()
                .filter(|(message, _)| one_file || whose.get(&message.get()) == Some(&account))
                .copied()
                .collect();
            if theirs.is_empty() {
                continue;
            }
            // A file that will not answer is an account the window names as not answering, and
            // what is on its way into it is missing with the rest of its mail rather than failing
            // every other account's.
            if let Ok((moved, arriving)) =
                Self::toward_an_inbox_in(pool, shape, account, &theirs, &folded)
            {
                laid.moved.extend(moved);
                laid.arriving.extend(arriving);
            }
        }
        laid.arriving
            .sort_by_key(|arrival| std::cmp::Reverse(arrival.standing));
        laid.folded = folded;

        Ok(laid)
    }

    /// What is on its way into an inbox one file holds, and in no inbox yet.
    fn toward_an_inbox_in(
        pool: &SqlitePool,
        shape: &Shape<'_>,
        account: i64,
        arrivals: &[(MessageId, FolderId)],
        folded: &AsAsked,
    ) -> Result<(Vec<Moved>, Vec<Arrival>), ReadModelError> {
        let connection = pool.get().map_err(|_| ReadModelError::Unavailable)?;

        // Which of the folders mail is on its way into are this file's inboxes. Few: a queue sends
        // mail into a handful of folders at most, however much of it.
        let mut destinations: Vec<i64> =
            arrivals.iter().map(|(_, into)| into.get() as i64).collect();
        destinations.sort_unstable();
        destinations.dedup();
        let mut inboxes: Vec<i64> = Vec::new();
        for slice in destinations.chunks(ARRIVING_AT_ONCE) {
            let places = std::iter::repeat_n("?", slice.len())
                .collect::<Vec<_>>()
                .join(", ");
            let mut statement = connection
                .prepare(&format!(
                    "SELECT id FROM folders WHERE role = ?1 AND id IN ({places})"
                ))
                .map_err(|_| ReadModelError::Unavailable)?;
            let mut asked = vec![FolderRole::Inbox.stored()];
            asked.extend(slice);
            inboxes.extend(
                statement
                    .query_map(rusqlite::params_from_iter(&asked), |row| {
                        row.get::<_, i64>(0)
                    })
                    .map_err(|_| ReadModelError::Unavailable)?
                    .collect::<Result<Vec<_>, _>>()
                    .map_err(|_| ReadModelError::Unavailable)?,
            );
        }

        let mut into: HashMap<i64, FolderId> = HashMap::new();
        for (message, folder) in arrivals {
            if inboxes.contains(&(folder.get() as i64)) {
                into.entry(message.get() as i64).or_insert(*folder);
            }
        }
        if into.is_empty() {
            return Ok((Vec::new(), Vec::new()));
        }

        let conversations = shape.fetched_by_the_thread();
        let only_this_account = matches!(shape.query.scope, ViewScope::Account(_));
        let waiting: Vec<i64> = into.keys().copied().collect();

        // Each with the conversation it is in and where that conversation stands now, which is
        // nowhere when no message of it is in an inbox.
        let mut read = Vec::with_capacity(waiting.len());
        for slice in waiting.chunks(ARRIVING_AT_ONCE) {
            let places = std::iter::repeat_n("?", slice.len())
                .collect::<Vec<_>>()
                .join(", ");
            let statement = match conversations {
                true => format!(
                    "SELECT m.id, m.subject, m.sender, m.preview, m.received_at, {unread},
                            {flagged}, NULL, c.messages, c.thread_id, {others},
                            c.newest_at, c.newest_message
                     FROM messages m
                     JOIN conversations c ON c.thread_id = m.thread_id
                     WHERE m.id IN ({places}) AND m.arrived_at IS NULL{narrowed}",
                    unread = unread_in_any_copy(),
                    flagged = flagged_in_any_copy(),
                    others = others_flagged(),
                    narrowed = match only_this_account {
                        true => format!(" AND m.account_id = ?{}", slice.len() + 1),
                        false => String::new(),
                    },
                ),
                false => format!(
                    "SELECT m.id, m.subject, m.sender, m.preview, m.received_at, {unread},
                            {flagged}, NULL, 1, NULL, 0, 0, 0
                     FROM messages m
                     WHERE m.id IN ({places}) AND m.arrived_at IS NULL{narrowed}",
                    unread = unread_in_any_copy(),
                    flagged = flagged_in_any_copy(),
                    narrowed = match only_this_account {
                        true => format!(" AND m.account_id = ?{}", slice.len() + 1),
                        false => String::new(),
                    },
                ),
            };

            let mut asked: Vec<i64> = slice.to_vec();
            if only_this_account {
                asked.push(account);
            }

            let mut prepared = connection
                .prepare(&statement)
                .map_err(|_| ReadModelError::Unavailable)?;
            let rows = prepared
                .query_map(rusqlite::params_from_iter(&asked), |row| {
                    Ok((
                        read_row(row),
                        row.get::<_, i64>(11)?,
                        row.get::<_, i64>(12)?,
                    ))
                })
                .map_err(|_| ReadModelError::Unavailable)?
                .collect::<Result<Vec<_>, _>>()
                .map_err(|_| ReadModelError::Unavailable)?;
            for (row, newest_at, newest_message) in rows {
                read.push((row?, newest_at, newest_message));
            }
        }

        let mut moved = Vec::new();
        let mut arriving = Vec::new();
        // The newest message on its way into each conversation, which is the one it will show.
        let mut newest: HashMap<i64, (ListRow, i64, i64)> = HashMap::new();

        for (row, newest_at, newest_message) in read {
            let Some(folder) = into.get(&(row.message_id.get() as i64)).copied() else {
                continue;
            };
            let row = as_it_arrives(folded, row, folder);

            match (conversations, row.conversation_id) {
                (true, Some(thread)) => {
                    let thread = thread.get() as i64;
                    let newer = newest.get(&thread).is_none_or(|(held, _, _)| {
                        (row.received_at, row.message_id) > (held.received_at, held.message_id)
                    });
                    if newer {
                        newest.insert(thread, (row, newest_at, newest_message));
                    }
                }
                (true, None) => {}
                (false, _) => {
                    if shows(shape.query, &row) {
                        arriving.push(Arrival {
                            account,
                            standing: (row.received_at, row.message_id.get() as i64),
                            row,
                        });
                    }
                }
            }
        }

        for (thread, (row, newest_at, newest_message)) in newest {
            // A conversation already standing where this message would put it, or above, stays.
            // One standing nowhere, or lower, stands where the message will put it, and leaves the
            // place the index has it in.
            let shown = newest_at > 0;
            if shown
                && (row.received_at, row.message_id.get() as i64) <= (newest_at, newest_message)
            {
                continue;
            }
            if shown {
                moved.push(Moved {
                    account,
                    fetched_by: thread,
                    standing: (newest_at, thread),
                });
            }
            arriving.push(Arrival {
                account,
                standing: (row.received_at, thread),
                row,
            });
        }

        Ok((moved, arriving))
    }
}

/// Whether a row on its way belongs in the view: every one does, but in the unread view only one
/// that will be unread there, or the message being read, which that view keeps.
fn shows(query: &ViewQuery, row: &ListRow) -> bool {
    !query.unread_only || row.unread || query.keeping == Some(row.message_id)
}
