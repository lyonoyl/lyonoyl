use thiserror::Error;

use crate::ports::account_repository::AccountRepositoryError;
use crate::ports::credential_store::CredentialError;
use crate::ports::file_export::FileExportError;
use crate::ports::file_opening::FileOpeningError;
use crate::ports::mail_actions::MailboxChangeError;
use crate::ports::mail_index::MailIndexError;
use crate::ports::mail_provider::MailProviderError;
use crate::ports::op_log::OperationLogError;
use crate::ports::settings_repository::SettingsError;
use crate::ports::sign_in::SignInError;
use lyonoyl_domain::folder::FolderNameError;

/// What a use case can fail with.
///
/// Every variant maps to a distinct action for the user, so the boundary keeps them apart
/// instead of collapsing into a `String`: "offline", "wrong password" and "database corrupted"
/// lead to different screens.
#[derive(Debug, Error)]
pub enum UseCaseError {
    #[error("local storage is unavailable")]
    StorageUnavailable,
    #[error("locally stored data is invalid")]
    StorageCorrupted,
    #[error("the mail provider cannot be reached")]
    Offline,
    #[error("the mail provider rejected the credentials")]
    Unauthorized,
    #[error("the mail provider answered in a way this build cannot use")]
    ProviderProtocol,
    /// The copy running is not one this build can replace in place.
    ///
    /// Its own kind rather than a storage failure, because it is not one: on Linux an application
    /// is a package the system owns, on Windows nothing swaps a running installation, and a copy on
    /// a disk image cannot be written to at all. A person reading a disk error about this would go
    /// looking at their disk.
    #[error("this copy cannot be replaced in place")]
    NotOursToReplace,
    #[error("the operation was cancelled")]
    Cancelled,
    #[error("the provider answered about a folder that was not asked for")]
    UnexpectedFolder,
    #[error("the pass started from a position that is no longer stored")]
    StaleSyncBatch,
    #[error("the credential store is unavailable")]
    CredentialsUnavailable,
    #[error("the stored password is missing")]
    CredentialsMissing,
    #[error("an account with this address is already on this device")]
    AccountAlreadyAdded,
    /// The person stopped waiting for a sign-in. Not a failure: nothing is said about it.
    #[error("the sign-in was stopped")]
    SignInStopped,
    /// The person did not let this application read their mail, on the provider's page.
    #[error("access to the mail was not given")]
    SignInNotGiven,
    /// The provider did not complete the sign-in, or answered it in a way this build cannot use.
    #[error("the sign-in did not complete")]
    SignInFailed,
    /// The browser could not be asked to show the sign-in page.
    #[error("the browser could not be used to sign in")]
    NoBrowser,
    /// An account was signed in again as somebody other than itself.
    #[error("the sign-in was for another account")]
    SignedInAsAnother,
    /// This build was made without what signing in this way needs.
    #[error("this build cannot sign in this way")]
    SignInNotOffered,
    /// This device has numbered as many accounts as an identifier can carry.
    #[error("this device cannot number another account")]
    NoNumbersLeftForAnAccount,
    #[error("that account is not on this device")]
    UnknownAccount,
    /// Nothing has been read from the account yet, so there is no mailbox to watch. Not a failure
    /// of anything: the first pass has not run.
    #[error("the account's mailboxes have not been read yet")]
    MailboxesNotKnownYet,
    /// There is no system dialog to ask in. A person cannot choose where a file goes, and this
    /// build will not choose for them.
    #[error("there is no way to ask where a file should go")]
    NoPlaceToSave,
    #[error("the file could not be written where it was asked to go")]
    FileNotWritten,
    /// A file asked to be opened that is not opened: its bytes are not one of the kinds that open,
    /// it is a message carried inside another, its copy could not be written or marked, or the
    /// system would not open it. One answer for all of them, because what the person can do is the
    /// same — save it, which every file allows.
    #[error("the file was not opened")]
    FileNotOpened,
    /// Something else changed the queue while this instruction was being folded into it.
    #[error("the operation log changed while this was being decided")]
    OperationRaced,
    /// A message, or a folder, of no account on this device: removed since it was shown, or one of
    /// another account's folders named as a destination.
    #[error("that folder is not on this device")]
    NotOnThisDevice,
    /// The folder named as a destination is one that means something else — where drafts are
    /// kept, or what has already been sent.
    #[error("messages cannot be filed in that folder")]
    FolderCannotReceive,
    /// The account's server marks neither a folder it keeps archived mail in nor one holding all
    /// its mail, so there is nowhere to archive to; a folder merely called Archive is not one this
    /// build guesses at.
    #[error("the account marks neither an archive nor All Mail")]
    NoArchive,
    /// The account's server marks no folder it keeps junk in, so there is nowhere to move junk to; a
    /// folder merely called Junk or Spam is not one this build guesses at.
    #[error("the account marks no folder for junk")]
    NoJunk,
    /// Throwing away for good asked of a message that is not in its account's trash, which is the
    /// one place a way back is given up on purpose.
    #[error("only what is in the trash is thrown away for good")]
    NotInTheTrash,

    /// A message with nobody to send it to. Not a refusal about its contents: a message with
    /// nothing written in it is a message somebody meant to send.
    #[error("that message has no recipients")]
    MessageHasNoRecipients,
    /// The message is larger than this build will write down. Refused before it is committed: the
    /// outbox is the one database here that is never dropped and never rebuilt.
    #[error("that message is larger than this build will write down")]
    MessageIsTooLarge,
    /// The message says it is from an address this account cannot send as. Refused before it is
    /// written down: a message bearing an address the person does not own is one they appear to
    /// have written, and it sits in their own outbox looking like it.
    #[error("that account cannot send as that address")]
    NotThisAccountsAddress,
    /// The same message written down twice. A `Message-ID` names one message for ever.
    #[error("that message is already waiting to be sent")]
    MessageAlreadyWaiting,
    /// A draft of its own past how many an account keeps, or a keep that would leave an account's
    /// drafts heavier together than they may be. Refused before anything is committed, in the
    /// change that would have written it: the drafts are in the database nothing clears.
    #[error("that account keeps as much in its drafts as this build will write down")]
    NoRoomForDrafts,

    /// A group with no name. Refused rather than stored: a row in the sidebar whose label draws
    /// as nothing cannot be told from the gap above it.
    #[error("a group name is required")]
    GroupNameRequired,
    #[error("that group name is too long")]
    GroupNameTooLong,
    /// More than a mailbox's signature may hold. The window stops the typing there first, so this
    /// is a caller that skipped the window.
    #[error("that signature is too long")]
    SignatureTooLong,
    /// Named a group this device does not hold — usually one removed in another window.
    #[error("that group is not on this device")]
    UnknownGroup,
    /// The message has no such file in it. Not a fault: a message can be fetched again between
    /// being listed and being asked about, and what was third a moment ago may be second now.
    #[error("that message has no such file in it")]
    NoSuchPart,
    /// Every place a message is read in was taken. Nothing is known about the message, which is
    /// not the same as knowing it says nothing: asking again when the machine is quieter is a
    /// different question rather than the same one repeated.
    #[error("every place a message is read in is taken")]
    TooBusyToRead,

    /// A folder with no name. The window lets nobody save an empty name, so this is a caller that
    /// skipped it.
    #[error("a folder name is required")]
    FolderNameRequired,
    #[error("that folder name is too long")]
    FolderNameTooLong,
    /// A line break or another control character, which no folder name holds.
    #[error("a folder name may not hold a control character")]
    FolderNameUnwritable,
    /// The account has a folder under that name already, or the name is the inbox's.
    #[error("that account has a folder of that name already")]
    FolderNameTaken,
    /// Named a folder of an account other than the one given.
    #[error("that folder belongs to another account")]
    UnknownFolder,
    /// The inbox, or a folder the server marks for a purpose. The window never offers to change
    /// one, so this is a caller that skipped it.
    #[error("that folder is not one a person changes")]
    FolderNotTheirs,
    /// A message is still on its way out of the folder: a move or a delete the server has not
    /// carried out yet, which a deletion now would take with the folder. A moment later it has.
    #[error("a message is still on its way out of that folder")]
    MessagesStillLeaving,
    /// The server would not make, rename or delete the folder, and asking again will not change
    /// that. Nothing was changed, on the server or here.
    #[error("the server would not change that folder")]
    FolderChangeRefused,
    /// The folder is no longer on the server as this device knows it: deleted or renamed on another
    /// device since this one last read the account, or replaced by another under the same name, or
    /// gone from this device already, where a pass found it gone. Nothing was changed, and the next
    /// pass shows what the server holds.
    #[error("that folder is no longer on the server")]
    FolderNotThere,
    /// The server did not say the change was made: the answer was lost, or the server could not
    /// do it, or say which folder the name is, at that moment. The next pass shows whether it was.
    #[error("the server did not confirm the change to that folder")]
    FolderChangeNotConfirmed,
    /// Other folders sit inside the folder to be deleted, and none is deleted with another inside
    /// it. Nothing was changed, and deleting those first is a way through.
    #[error("other folders sit inside that folder")]
    FolderHoldsFolders,
}

impl From<FolderNameError> for UseCaseError {
    fn from(error: FolderNameError) -> Self {
        match error {
            FolderNameError::Empty => Self::FolderNameRequired,
            FolderNameError::TooLong => Self::FolderNameTooLong,
            FolderNameError::Unwritable => Self::FolderNameUnwritable,
        }
    }
}

impl From<MailboxChangeError> for UseCaseError {
    fn from(error: MailboxChangeError) -> Self {
        match error {
            // A moment's matter, like a network that is not there: asking again later is another
            // question.
            MailboxChangeError::NotNow => Self::Offline,
            MailboxChangeError::NotConfirmed => Self::FolderChangeNotConfirmed,
            MailboxChangeError::Taken => Self::FolderNameTaken,
            MailboxChangeError::Unauthorized => Self::Unauthorized,
            // The folder the change is about is not on the server as this device knows it, so
            // there is nothing to change, and the next pass shows what is there instead.
            MailboxChangeError::NotThere | MailboxChangeError::Replaced => Self::FolderNotThere,
            MailboxChangeError::HoldsOthers => Self::FolderHoldsFolders,
            MailboxChangeError::Refused => Self::FolderChangeRefused,
        }
    }
}

impl From<MailProviderError> for UseCaseError {
    fn from(error: MailProviderError) -> Self {
        match error {
            MailProviderError::Offline => Self::Offline,
            MailProviderError::Unauthorized => Self::Unauthorized,
            MailProviderError::Protocol => Self::ProviderProtocol,
            MailProviderError::Cancelled => Self::Cancelled,
            // A moment's matter, like a network that is not there: the next round asks again.
            MailProviderError::RefusedForNow => Self::Offline,
        }
    }
}

impl From<FileExportError> for UseCaseError {
    fn from(error: FileExportError) -> Self {
        match error {
            FileExportError::CannotAsk => Self::NoPlaceToSave,
            FileExportError::NotWritten => Self::FileNotWritten,
        }
    }
}

impl From<FileOpeningError> for UseCaseError {
    fn from(_error: FileOpeningError) -> Self {
        Self::FileNotOpened
    }
}

impl From<OperationLogError> for UseCaseError {
    fn from(error: OperationLogError) -> Self {
        match error {
            OperationLogError::Unavailable => Self::StorageUnavailable,
            OperationLogError::Corrupted => Self::StorageCorrupted,
            // Read again, fold again. What was folded described a moment that has passed.
            OperationLogError::ChangedUnderneath => Self::OperationRaced,
        }
    }
}

impl From<crate::ports::message_bodies::MessageBodyError> for UseCaseError {
    fn from(_: crate::ports::message_bodies::MessageBodyError) -> Self {
        Self::StorageUnavailable
    }
}

impl From<crate::ports::drafts::DraftError> for UseCaseError {
    fn from(error: crate::ports::drafts::DraftError) -> Self {
        use crate::ports::drafts::DraftError;

        match error {
            DraftError::Unavailable => Self::StorageUnavailable,
            DraftError::NoRoom => Self::NoRoomForDrafts,
        }
    }
}

impl From<crate::ports::outbox::OutboxError> for UseCaseError {
    fn from(error: crate::ports::outbox::OutboxError) -> Self {
        use crate::ports::outbox::OutboxError;

        match error {
            OutboxError::Unavailable => Self::StorageUnavailable,
            OutboxError::Corrupted => Self::StorageCorrupted,
            OutboxError::AlreadyWaiting => Self::MessageAlreadyWaiting,
        }
    }
}

impl From<crate::ports::placement::PlacementError> for UseCaseError {
    fn from(_: crate::ports::placement::PlacementError) -> Self {
        Self::StorageUnavailable
    }
}

impl From<MailIndexError> for UseCaseError {
    fn from(error: MailIndexError) -> Self {
        match error {
            MailIndexError::Unavailable => Self::StorageUnavailable,
            MailIndexError::Corrupted => Self::StorageCorrupted,
            MailIndexError::UnknownFolder => Self::UnexpectedFolder,
        }
    }
}

impl From<SettingsError> for UseCaseError {
    fn from(error: SettingsError) -> Self {
        match error {
            SettingsError::Unavailable => Self::StorageUnavailable,
            SettingsError::Corrupted => Self::StorageCorrupted,
        }
    }
}

impl From<SignInError> for UseCaseError {
    fn from(error: SignInError) -> Self {
        match error {
            SignInError::Stopped => Self::SignInStopped,
            SignInError::NotGiven => Self::SignInNotGiven,
            // A grant the provider would not complete and an answer this build cannot read end the
            // same way for a person: this sign-in did not work, and another may.
            SignInError::Refused | SignInError::Protocol => Self::SignInFailed,
            SignInError::Offline => Self::Offline,
            SignInError::NoBrowser => Self::NoBrowser,
        }
    }
}

impl From<CredentialError> for UseCaseError {
    fn from(error: CredentialError) -> Self {
        match error {
            CredentialError::Unavailable => Self::CredentialsUnavailable,
            CredentialError::NotFound => Self::CredentialsMissing,
            // The same next step as a password a server refused: the person signs in again.
            CredentialError::Refused => Self::Unauthorized,
            CredentialError::IssuerOffline => Self::Offline,
            CredentialError::NotOffered => Self::SignInNotOffered,
        }
    }
}

impl From<AccountRepositoryError> for UseCaseError {
    fn from(error: AccountRepositoryError) -> Self {
        match error {
            AccountRepositoryError::Unavailable => Self::StorageUnavailable,
            AccountRepositoryError::Corrupted => Self::StorageCorrupted,
            AccountRepositoryError::NoNumbersLeft => Self::NoNumbersLeftForAnAccount,
        }
    }
}
