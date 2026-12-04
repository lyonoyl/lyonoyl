//! Making, renaming and deleting an account's folders, on the person's word.
//!
//! The server first, and this device after. A folder is recorded under a name only once the server
//! answers to it, and forgotten only once the server has deleted it: written the other way round, a
//! change the server then refused would leave the sidebar showing a folder the server does not have,
//! or hiding one it does. A change the server made is done, whatever happens to this device's record
//! of it after: the next pass lists every folder of the account and records what the server holds.
//!
//! Only a folder the person made is changed here: the inbox, and every folder the server marks for a
//! purpose, are what the rest of this application files mail by. What a deletion does to the
//! messages in the folder is the server's own: most delete them for good, and one where a folder is
//! a label keeps them wherever else they are filed. Nothing here is particular to any server.

use crate::application::error::UseCaseError;
use crate::ports::account_repository::AccountRepository;
use crate::ports::credential::Credential;
use crate::ports::credential_store::{CredentialPurpose, CredentialRef, CredentialStore};
use crate::ports::mail_actions::{MailboxChange, MailboxChanges, MailboxServers};
use crate::ports::mail_index::{KnownFolder, KnownFolders};
use crate::ports::op_log::WaitingToLeave;
use lyonoyl_domain::folder::{may_be_changed, FolderName};
use lyonoyl_domain::message::FolderId;

/// Makes, renames and deletes the folders of an account.
pub struct ArrangeFolders<R, C, S, I, L>
where
    R: AccountRepository,
    C: CredentialStore,
    S: MailboxServers,
    I: KnownFolders,
    L: WaitingToLeave,
{
    accounts: R,
    credentials: C,
    servers: S,
    folders: I,
    queue: L,
}

impl<R, C, S, I, L> ArrangeFolders<R, C, S, I, L>
where
    R: AccountRepository,
    C: CredentialStore,
    S: MailboxServers,
    I: KnownFolders,
    L: WaitingToLeave,
{
    pub fn new(accounts: R, credentials: C, servers: S, folders: I, queue: L) -> Self {
        Self {
            accounts,
            credentials,
            servers,
            folders,
            queue,
        }
    }

    /// Makes a folder in an account under the name typed.
    ///
    /// A name the account has a folder under already is refused before the server is asked, and
    /// so is the inbox's, which every server has whatever it is spelled like.
    pub fn make(&self, account_id: &str, typed: &str) -> Result<(), UseCaseError> {
        let name = FolderName::new(typed)?;
        let account = self.number_of(account_id)?;
        let wire = name.on_the_wire();

        if name.is_the_inbox() || self.folders.named(account, &wire)?.is_some() {
            return Err(UseCaseError::FolderNameTaken);
        }

        self.server_of(account_id)?
            .change(MailboxChange::Make { name: &wire })?;

        // Made. A record that fails now is written by the next pass, which lists the folder.
        let _ = self.folders.made(account, &wire);
        Ok(())
    }

    /// Gives one of the person's folders the name typed.
    ///
    /// The folder keeps everything else, here as on the server: what it holds, and how far this
    /// device has read it. The name it has already is nothing to do.
    pub fn rename(
        &self,
        account_id: &str,
        folder: FolderId,
        typed: &str,
    ) -> Result<(), UseCaseError> {
        let name = FolderName::new(typed)?;
        let account = self.number_of(account_id)?;
        // Not on this device: a pass found it gone from the server a moment ago.
        let known = self
            .folders
            .known(folder)?
            .ok_or(UseCaseError::FolderNotThere)?;
        self.theirs_to_change(account, &known)?;

        let wire = name.on_the_wire();
        if wire == known.name {
            return Ok(());
        }
        if name.is_the_inbox() || self.folders.named(account, &wire)?.is_some() {
            return Err(UseCaseError::FolderNameTaken);
        }

        let changed = self.server_of(account_id)?.change(MailboxChange::Rename {
            from: &known.name,
            to: &wire,
            as_read: known.uid_validity,
        })?;

        // Renamed, with the folders inside it. A record that fails now is written by the next pass,
        // which finds each under its new name and reads it as one it has not read before.
        let _ = self
            .folders
            .renamed(folder, &wire, changed.divider.as_deref());
        Ok(())
    }

    /// Deletes one of the person's folders, on the server and then here.
    ///
    /// Not while a message is still on its way out of it: a move or a delete the server has not
    /// carried out yet would find the message gone with the folder, from where the person had
    /// already filed it out of. Those are told to go at the next push rather than at their turn, so
    /// asking again a moment later finds them gone. A folder this device no longer has, and one the
    /// server has no longer under its name, is refused rather than taken as deleted: renamed on
    /// another device, it is still on the server with every message in it, and the next pass shows
    /// it under its new name.
    pub fn delete(&self, account_id: &str, folder: FolderId) -> Result<(), UseCaseError> {
        let account = self.number_of(account_id)?;
        // Not on this device: a pass found it gone from the server a moment ago, deleted there or
        // renamed.
        let known = self
            .folders
            .known(folder)?
            .ok_or(UseCaseError::FolderNotThere)?;
        self.theirs_to_change(account, &known)?;

        if self.queue.waiting_to_leave(account_id, folder)? {
            // The refusal stands whether or not the hurry is written down: the moves go at their
            // turn without it.
            let _ = self.queue.hurry(account_id, folder);
            return Err(UseCaseError::MessagesStillLeaving);
        }

        self.server_of(account_id)?.change(MailboxChange::Delete {
            name: &known.name,
            as_read: known.uid_validity,
        })?;

        // Deleted. A record that fails now is taken away by the next pass, whose listing leaves the
        // folder out.
        let _ = self.folders.removed(folder);
        Ok(())
    }

    /// The number the index knows the account by.
    fn number_of(&self, account_id: &str) -> Result<i64, UseCaseError> {
        self.accounts
            .number_of(account_id)?
            .ok_or(UseCaseError::UnknownAccount)
    }

    /// Refuses a folder of another account, and one the person may not change.
    ///
    /// The window offers neither, so either is a caller that skipped it — and the account is asked
    /// with the folder rather than taken from it, because an account's password is what the server
    /// is reached with.
    fn theirs_to_change(&self, account: i64, known: &KnownFolder) -> Result<(), UseCaseError> {
        if known.account != account {
            return Err(UseCaseError::UnknownFolder);
        }
        if !may_be_changed(known.role) {
            return Err(UseCaseError::FolderNotTheirs);
        }
        Ok(())
    }

    /// The account's server, reached with its password, which is read at the moment it is needed
    /// and handed straight to the adapter that sends it.
    fn server_of(&self, account_id: &str) -> Result<Box<dyn MailboxChanges>, UseCaseError> {
        let account = self
            .accounts
            .find(account_id)?
            .ok_or(UseCaseError::UnknownAccount)?;
        let password = self.credentials.read(&CredentialRef::new(
            account_id.to_owned(),
            CredentialPurpose::ImapPassword,
        ))?;

        Ok(self.servers.of(&account, &Credential::password(password))?)
    }
}

#[cfg(test)]
mod tests;
