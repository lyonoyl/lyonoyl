//! The folders a person makes, renames and deletes, as they are recorded after the server's word.

use rusqlite::{OptionalExtension, TransactionBehavior};

use super::SqliteMailIndex;
use crate::ports::mail_index::{KnownFolder, KnownFolders, MailIndexError};
use lyonoyl_domain::folder::FolderRole;
use lyonoyl_domain::message::{FolderId, UidValidity};

/// A folder's identifier as it is stored, read back into the type everything else uses.
fn folder_id(stored: i64) -> Result<FolderId, MailIndexError> {
    u64::try_from(stored)
        .ok()
        .and_then(|value| FolderId::new(value).ok())
        .ok_or(MailIndexError::Corrupted)
}

impl KnownFolders for SqliteMailIndex {
    fn known(&self, folder: FolderId) -> Result<Option<KnownFolder>, MailIndexError> {
        self.pool
            .get()
            .map_err(|_| MailIndexError::Unavailable)?
            .query_row(
                "SELECT account_id, name, role, uid_validity FROM folders WHERE id = ?1",
                [folder.get() as i64],
                |row| {
                    Ok(KnownFolder {
                        account: row.get(0)?,
                        name: row.get(1)?,
                        role: FolderRole::from_stored(row.get(2)?),
                        // One this build cannot represent is no reading at all, as a pass takes it.
                        uid_validity: row
                            .get::<_, Option<i64>>(3)?
                            .and_then(|value| u32::try_from(value).ok())
                            .and_then(|value| UidValidity::new(value).ok()),
                    })
                },
            )
            .optional()
            .map_err(|_| MailIndexError::Unavailable)
    }

    fn named(&self, account: i64, name: &str) -> Result<Option<FolderId>, MailIndexError> {
        self.pool
            .get()
            .map_err(|_| MailIndexError::Unavailable)?
            .query_row(
                "SELECT id FROM folders WHERE account_id = ?1 AND name = ?2",
                (account, name),
                |row| row.get::<_, i64>(0),
            )
            .optional()
            .map_err(|_| MailIndexError::Unavailable)?
            .map(folder_id)
            .transpose()
    }

    fn made(&self, account: i64, name: &str) -> Result<FolderId, MailIndexError> {
        let mut connection = self.pool.get().map_err(|_| MailIndexError::Unavailable)?;
        let transaction = connection
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(|_| MailIndexError::Unavailable)?;

        // Recorded the way a listing records a folder, so it is numbered as every other folder of
        // the account is. A row under the name already is one a pass recorded, which only a caller
        // that skipped the account's claim lets happen — nothing reads the account while a change
        // runs (`commands/folders.rs`) — and that row is the folder.
        transaction
            .execute(
                "INSERT INTO folders (account_id, name, role) VALUES (?1, ?2, ?3)
                 ON CONFLICT(account_id, name) DO NOTHING",
                (account, name, FolderRole::Custom.stored()),
            )
            .map_err(|_| MailIndexError::Unavailable)?;
        let id: i64 = transaction
            .query_row(
                "SELECT id FROM folders WHERE account_id = ?1 AND name = ?2",
                (account, name),
                |row| row.get(0),
            )
            .map_err(|_| MailIndexError::Unavailable)?;

        transaction
            .commit()
            .map_err(|_| MailIndexError::Unavailable)?;

        folder_id(id)
    }

    fn renamed(
        &self,
        folder: FolderId,
        name: &str,
        divider: Option<&str>,
    ) -> Result<(), MailIndexError> {
        let mut connection = self.pool.get().map_err(|_| MailIndexError::Unavailable)?;
        let transaction = connection
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(|_| MailIndexError::Unavailable)?;

        let recorded: Option<(i64, String)> = transaction
            .query_row(
                "SELECT account_id, name FROM folders WHERE id = ?1",
                [folder.get() as i64],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .optional()
            .map_err(|_| MailIndexError::Unavailable)?;

        // Gone already. Nothing reads the account while a change runs (`commands/folders.rs`), so
        // only a caller that skipped that claim meets this, and nothing is left to rename.
        let Some((account, old)) = recorded else {
            return Ok(());
        };

        // The folder, and every folder inside it: the server renamed them with it. Matched here
        // rather than in the statement, where `%` and `_` in a name would match names it is not.
        let mut renaming = vec![(folder.get() as i64, old.clone(), name.to_owned())];
        if let Some(divider) = divider {
            let inside = format!("{old}{divider}");
            let held: Vec<(i64, String)> = transaction
                .prepare("SELECT id, name FROM folders WHERE account_id = ?1")
                .and_then(|mut statement| {
                    statement
                        .query_map([account], |row| Ok((row.get(0)?, row.get(1)?)))?
                        .collect::<rusqlite::Result<Vec<_>>>()
                })
                .map_err(|_| MailIndexError::Unavailable)?;
            for (id, held_name) in held {
                if let Some(rest) = held_name.strip_prefix(&inside) {
                    renaming.push((id, held_name.clone(), format!("{name}{divider}{rest}")));
                }
            }
        }
        let moving: Vec<i64> = renaming.iter().map(|(id, _, _)| *id).collect();

        // A folder recorded under a name one of these has now is one the server did not have, or
        // it would have refused the name. It goes, so the name is free for the folder that has it.
        for (_, _, new_name) in &renaming {
            let taken: Option<i64> = transaction
                .query_row(
                    "SELECT id FROM folders WHERE account_id = ?1 AND name = ?2",
                    (account, new_name.as_str()),
                    |row| row.get(0),
                )
                .optional()
                .map_err(|_| MailIndexError::Unavailable)?;
            if let Some(taken) = taken.filter(|taken| !moving.contains(taken)) {
                transaction
                    .execute("DELETE FROM folders WHERE id = ?1", [taken])
                    .map_err(|_| MailIndexError::Unavailable)?;
            }
        }

        // The deepest first, so no name is taken while the folder that had it still holds it.
        renaming.sort_by_key(|(_, old_name, _)| std::cmp::Reverse(old_name.len()));
        for (id, _, new_name) in &renaming {
            transaction
                .execute(
                    "UPDATE folders SET name = ?2 WHERE id = ?1",
                    (id, new_name.as_str()),
                )
                .map_err(|_| MailIndexError::Unavailable)?;
        }

        transaction
            .commit()
            .map_err(|_| MailIndexError::Unavailable)
    }

    fn removed(&self, folder: FolderId) -> Result<(), MailIndexError> {
        // Every copy it held goes with it, by the schema's own cascade, and its messages wait for
        // the pass that has been through every folder.
        self.pool
            .get()
            .map_err(|_| MailIndexError::Unavailable)?
            .execute("DELETE FROM folders WHERE id = ?1", [folder.get() as i64])
            .map(|_| ())
            .map_err(|_| MailIndexError::Unavailable)
    }
}
