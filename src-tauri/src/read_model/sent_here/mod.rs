//! What the folder for sent mail shows from this device: messages sent here whose copy the
//! account's index does not hold yet.
//!
//! Read from both databases because the answer lives in both: a message is in the profile from the
//! moment somebody presses send, and its copy is in the index once the account has been read back.
//! Nothing here writes to either.

use crate::infrastructure::sqlite::connection::SqlitePool;
use crate::read_model::list::ReadModelError;
use lyonoyl_domain::folder::FolderRole;
use lyonoyl_domain::message::{FolderId, MessageId, Rfc822MessageId};
use rusqlite::OptionalExtension;

/// How much of the text a row shows: as much as the list is given for a message read from a server.
const PREVIEW_CHARS: usize = 320;

/// One message sent from this device, as the list of sent mail shows it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SentHere {
    /// Its row in the outbox.
    pub id: i64,
    /// The address it is from.
    pub sender: String,
    /// The name it went out with beside that address: what the list shows for it, as it shows for
    /// its copy once the account has been read back. Nothing for a mailbox with no name.
    pub sender_name: Option<String>,
    pub to: Vec<String>,
    pub cc: Vec<String>,
    pub bcc: Vec<String>,
    pub subject: String,
    pub body: String,
    /// The opening of the text, cut the way the list cuts the opening of a message it read.
    pub preview: Option<String>,
    /// The names of the files it carries, in the order they were attached.
    pub files: Vec<String>,
    /// When it was written: the date it goes out with, and the date its copy carries.
    pub written_at: i64,
    /// Whether no server has taken it yet.
    pub on_its_way: bool,
    /// The `Message-ID` it went out under, as the outbox keeps it: what its copy carries, and so
    /// what finds that copy once the account has been read back with it.
    pub sent_as: String,
}

/// What one account sent from this device that its folder for sent mail does not hold yet, newest
/// first.
///
/// A message given back to the drafts is a draft, and one held is not sent: neither is here. A
/// message whose copy the index holds in the account's folder for sent mail is shown from there
/// and not twice; a copy of it anywhere else, the inbox of somebody who wrote to themselves among
/// them, is a different place and hides nothing.
pub fn of(
    profile: &SqlitePool,
    index: &SqlitePool,
    account_id: &str,
    number: i64,
) -> Result<Vec<SentHere>, ReadModelError> {
    let profile = profile.get().map_err(|_| ReadModelError::Unavailable)?;
    let rows = {
        let mut statement = profile
            .prepare(
                "SELECT id, message_id, sender, sender_name, subject, body, written_at, state
                 FROM outbox
                 WHERE account_id = ?1
                   AND came_back_as IS NULL
                   AND state IN ('waiting', 'sending', 'sent')
                 ORDER BY written_at DESC, id DESC",
            )
            .map_err(|_| ReadModelError::Unavailable)?;
        let rows = statement
            .query_map([account_id], |row| {
                Ok((
                    row.get::<_, i64>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, String>(2)?,
                    row.get::<_, Option<String>>(3)?,
                    row.get::<_, String>(4)?,
                    row.get::<_, String>(5)?,
                    row.get::<_, i64>(6)?,
                    row.get::<_, String>(7)?,
                ))
            })
            .map_err(|_| ReadModelError::Unavailable)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(|_| ReadModelError::Unavailable)?;
        rows
    };
    if rows.is_empty() {
        return Ok(Vec::new());
    }

    let index = index.get().map_err(|_| ReadModelError::Unavailable)?;
    let mut sent = Vec::new();
    for (id, message_id, sender, sender_name, subject, body, written_at, state) in rows {
        if copy_in_sent(&index, number, &message_id)?.is_some() {
            continue;
        }

        sent.push(SentHere {
            id,
            sender,
            sender_name,
            to: recipients(&profile, id, "to")?,
            cc: recipients(&profile, id, "cc")?,
            bcc: recipients(&profile, id, "bcc")?,
            subject,
            preview: preview_of(&body),
            body,
            files: file_names(&profile, id)?,
            written_at,
            on_its_way: state != "sent",
            sent_as: message_id,
        });
    }

    Ok(sent)
}

/// The copy of a message sent from this device that the account's folder for sent mail holds, and
/// that folder, found by the `Message-ID` it went out under. Nothing while the index holds none.
///
/// Where the reader goes from the message as it was written here once this device lets go of it:
/// the server's copy takes its place there as it does in the list, and answering, filing and its
/// links act on that copy.
pub fn copy_of(
    index: &SqlitePool,
    number: i64,
    sent_as: &str,
) -> Result<Option<(MessageId, FolderId)>, ReadModelError> {
    let index = index.get().map_err(|_| ReadModelError::Unavailable)?;
    copy_in_sent(&index, number, sent_as)
}

/// The copy the index holds of the message in one of the account's folders for sent mail, and that
/// folder: the first by the folder's number, then the message's, where there are several.
///
/// The outbox keeps the header's value in its angle brackets and the index keeps it without them,
/// so it is compared as the domain reads it. A value that does not read as one names nothing the
/// index could hold.
fn copy_in_sent(
    index: &rusqlite::Connection,
    number: i64,
    message_id: &str,
) -> Result<Option<(MessageId, FolderId)>, ReadModelError> {
    let Ok(message_id) = Rfc822MessageId::parse(message_id) else {
        return Ok(None);
    };

    let found: Option<(i64, i64)> = index
        .query_row(
            "SELECT m.id, p.folder_id
             FROM messages m
             JOIN message_placements p ON p.message_id = m.id
             JOIN folders f ON f.id = p.folder_id
             WHERE m.account_id = ?1 AND m.rfc822_message_id = ?2 AND f.role = ?3
             ORDER BY p.folder_id, m.id
             LIMIT 1",
            rusqlite::params![number, message_id.as_str(), FolderRole::Sent.stored()],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .optional()
        .map_err(|_| ReadModelError::Unavailable)?;

    found
        .map(|(message, folder)| {
            let message = u64::try_from(message)
                .ok()
                .and_then(|value| MessageId::new(value).ok());
            let folder = u64::try_from(folder)
                .ok()
                .and_then(|value| FolderId::new(value).ok());
            message.zip(folder).ok_or(ReadModelError::Corrupted)
        })
        .transpose()
}

fn recipients(
    profile: &rusqlite::Connection,
    id: i64,
    kind: &str,
) -> Result<Vec<String>, ReadModelError> {
    let mut statement = profile
        .prepare(
            "SELECT address FROM outbox_recipients
             WHERE outbox_id = ?1 AND kind = ?2
             ORDER BY address",
        )
        .map_err(|_| ReadModelError::Unavailable)?;

    let addresses = statement
        .query_map(rusqlite::params![id, kind], |row| row.get(0))
        .map_err(|_| ReadModelError::Unavailable)?
        .collect::<Result<Vec<String>, _>>()
        .map_err(|_| ReadModelError::Unavailable)?;

    Ok(addresses)
}

fn file_names(profile: &rusqlite::Connection, id: i64) -> Result<Vec<String>, ReadModelError> {
    let mut statement = profile
        .prepare(
            "SELECT name FROM outbox_files
             WHERE outbox_id = ?1
             ORDER BY position, id",
        )
        .map_err(|_| ReadModelError::Unavailable)?;

    let names = statement
        .query_map([id], |row| row.get(0))
        .map_err(|_| ReadModelError::Unavailable)?
        .collect::<Result<Vec<String>, _>>()
        .map_err(|_| ReadModelError::Unavailable)?;

    Ok(names)
}

/// One line, however the text was wrapped, and no more of it than the list is given.
fn preview_of(body: &str) -> Option<String> {
    let collapsed = body.split_whitespace().collect::<Vec<_>>().join(" ");
    let cut: String = collapsed.chars().take(PREVIEW_CHARS).collect();
    (!cut.is_empty()).then_some(cut)
}

#[cfg(test)]
mod tests;
