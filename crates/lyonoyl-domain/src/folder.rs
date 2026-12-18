//! Folders and the roles a provider assigns to them.

use thiserror::Error;

use crate::mailbox_name::on_the_wire;

/// What a folder is for.
///
/// Providers name folders differently and localise them, so the name is never used to decide
/// behaviour. The adapter maps whatever the server reports onto this list.
///
/// The numbers are stored in `folders.role` and must not be renumbered.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum FolderRole {
    /// A folder the user made, or one whose purpose the provider did not state.
    #[default]
    Custom = 0,
    Inbox = 1,
    Sent = 2,
    Drafts = 3,
    Trash = 4,
    Junk = 5,
    Archive = 6,
    /// Every message of the account, as Gmail exposes it.
    AllMail = 7,
    /// Starred, flagged, important — a saved view rather than a place.
    Flagged = 8,
}

impl FolderRole {
    /// An unknown number was written by a newer version and reads as a plain folder.
    pub fn from_stored(value: i64) -> Self {
        match value {
            1 => Self::Inbox,
            2 => Self::Sent,
            3 => Self::Drafts,
            4 => Self::Trash,
            5 => Self::Junk,
            6 => Self::Archive,
            7 => Self::AllMail,
            8 => Self::Flagged,
            _ => Self::Custom,
        }
    }

    pub fn stored(self) -> i64 {
        self as i64
    }

    /// Whether deleting a message from this folder removes it from the account entirely.
    pub fn is_terminal(self) -> bool {
        matches!(self, Self::Trash | Self::Junk)
    }
}

/// The one mailbox name the protocol defines rather than the person who made it.
///
/// Everything else is matched by what the server declares. Names are never inspected beyond this:
/// providers translate them, and the Russian for "Sent" is not a role.
pub fn is_inbox(name: &str) -> bool {
    name.eq_ignore_ascii_case("INBOX")
}

/// Whether a whole listing of an account's mailboxes speaks for every mailbox the account has, so
/// that a mailbox it leaves out is one the account no longer has, to go from this device with every
/// copy it held.
///
/// Only one that holds the inbox: every server has one, and a listing without it is not a list of
/// what the server holds, whatever its last line said.
pub fn lists_every_mailbox<'a>(names: impl IntoIterator<Item = &'a str>) -> bool {
    names.into_iter().any(is_inbox)
}

/// What a mailbox is for, given its name and what the server said about it.
///
/// A declared role always wins. Without one, the inbox is still recognisable — no server marks it
/// with SPECIAL-USE, and a mail client that lists it as an ordinary folder is broken.
pub fn role_of_mailbox(name: &str, declared: FolderRole) -> FolderRole {
    match declared {
        FolderRole::Custom if is_inbox(name) => FolderRole::Inbox,
        other => other,
    }
}

/// Whether a person may rename or remove a folder.
///
/// Only one of their own: never the inbox, and never one the server marks for a purpose, whose
/// purpose is what the rest of this application files mail by. A folder whose purpose the server
/// does not state is the person's, which is how a server describes the folders a person made.
pub fn may_be_changed(role: FolderRole) -> bool {
    role == FolderRole::Custom
}

/// What the folder archiving files mail in may be for, for a caller that asks an account for its
/// folders by what they are for. `archive_among` chooses between them.
pub const ARCHIVE_ROLES: [FolderRole; 2] = [FolderRole::Archive, FolderRole::AllMail];

/// Where archiving files an account's mail, among its folders and what each is for: the folder it
/// marks `\Archive`, or where it marks none, the one it marks `\All`. Gmail marks no archive, and
/// its own archiving is a message leaving the inbox and staying in All Mail, which a move into All
/// Mail is. Nothing for an account that marks neither.
pub fn archive_among<F>(folders: impl IntoIterator<Item = (F, FolderRole)>) -> Option<F> {
    let mut all_mail = None;
    for (folder, role) in folders {
        match role {
            FolderRole::Archive => return Some(folder),
            FolderRole::AllMail if all_mail.is_none() => all_mail = Some(folder),
            _ => {}
        }
    }
    all_mail
}

/// The longest name a person may give a folder here.
///
/// Counted in characters, as a group's name is. Far past what a sidebar shows, and short enough that
/// what reaches the server is one ordinary line: servers set their own limits, and say so by refusing
/// a name past them.
pub const LONGEST_FOLDER_NAME: usize = 200;

#[derive(Debug, Error, Clone, Copy, PartialEq, Eq)]
pub enum FolderNameError {
    #[error("a folder name is required")]
    Empty,
    #[error("a folder name may hold at most {LONGEST_FOLDER_NAME} characters")]
    TooLong,
    /// A tab, a line break, or another control character. A person sees one as nothing at all, or
    /// as a space, so a name holding one could not be told from the name without it. What keeps a
    /// name from ending the command that carries it is how it is written there:
    /// [`FolderName::on_the_wire`] spells every such character as printable text.
    #[error("a folder name may not hold a control character")]
    Unwritable,
}

/// A name a person gave a folder, as they read it.
///
/// Surrounding whitespace is removed rather than refused, as with a group's name: a folder called
/// `"Work "` beside one called `"Work"` is a pair nobody can tell apart. What the server is given is
/// [`FolderName::on_the_wire`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FolderName(String);

impl FolderName {
    pub fn new(typed: &str) -> Result<Self, FolderNameError> {
        let trimmed = typed.trim();

        if trimmed.is_empty() {
            return Err(FolderNameError::Empty);
        }
        if trimmed.chars().count() > LONGEST_FOLDER_NAME {
            return Err(FolderNameError::TooLong);
        }
        if trimmed.chars().any(char::is_control) {
            return Err(FolderNameError::Unwritable);
        }

        Ok(Self(trimmed.to_owned()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// The name the server is given, and the one this device keeps the folder under.
    pub fn on_the_wire(&self) -> String {
        on_the_wire(&self.0)
    }

    /// Whether this is the inbox's name, which no folder a person makes or renames may take.
    pub fn is_the_inbox(&self) -> bool {
        is_inbox(&self.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_role_survives_storage_as_a_number() {
        for role in [
            FolderRole::Custom,
            FolderRole::Inbox,
            FolderRole::Sent,
            FolderRole::Drafts,
            FolderRole::Trash,
            FolderRole::Junk,
            FolderRole::Archive,
            FolderRole::AllMail,
            FolderRole::Flagged,
        ] {
            assert_eq!(FolderRole::from_stored(role.stored()), role);
        }
    }

    #[test]
    fn only_a_listing_that_holds_the_inbox_speaks_for_every_mailbox() {
        assert!(lists_every_mailbox(["Work", "Inbox", "Sent"]));
        assert!(lists_every_mailbox(["INBOX"]));
        assert!(!lists_every_mailbox(["Work", "Sent"]));
        assert!(!lists_every_mailbox(["INBOX.Work", "Inboxes"]));
        assert!(!lists_every_mailbox([]));
    }

    #[test]
    fn role_numbers_are_schema_and_must_not_be_renumbered() {
        assert_eq!(FolderRole::Custom.stored(), 0);
        assert_eq!(FolderRole::Inbox.stored(), 1);
        assert_eq!(FolderRole::Flagged.stored(), 8);
    }

    #[test]
    fn an_unknown_stored_role_reads_as_a_plain_folder() {
        assert_eq!(FolderRole::from_stored(99), FolderRole::Custom);
        assert_eq!(FolderRole::from_stored(-1), FolderRole::Custom);
    }

    #[test]
    fn the_inbox_is_recognised_however_it_is_spelled() {
        assert!(is_inbox("INBOX"));
        assert!(is_inbox("Inbox"));
        assert!(is_inbox("inbox"));
        assert!(
            !is_inbox("Inbox/2025"),
            "a child of the inbox is not the inbox"
        );
        assert!(!is_inbox("Входящие"));
    }

    #[test]
    fn a_mailbox_named_inbox_is_the_inbox_even_though_no_server_says_so() {
        assert_eq!(
            role_of_mailbox("INBOX", FolderRole::Custom),
            FolderRole::Inbox
        );
    }

    #[test]
    fn what_the_server_declares_wins_over_the_name() {
        // A mailbox may be named INBOX and be declared something else; the declaration is the
        // server's own statement about it.
        assert_eq!(
            role_of_mailbox("INBOX", FolderRole::Archive),
            FolderRole::Archive
        );
        assert_eq!(
            role_of_mailbox("Sent Items", FolderRole::Sent),
            FolderRole::Sent
        );
    }

    #[test]
    fn a_folder_the_user_made_keeps_no_role() {
        assert_eq!(
            role_of_mailbox("Projects 2026", FolderRole::Custom),
            FolderRole::Custom
        );
        // Translated names are not inspected: guessing at them is how a client decides that a
        // folder called "Archive" in somebody's own language is the archive and then files their
        // mail into the wrong place.
        assert_eq!(
            role_of_mailbox("Отправленные", FolderRole::Custom),
            FolderRole::Custom
        );
    }

    #[test]
    fn mail_is_archived_in_the_archive_or_where_an_account_marks_none_in_all_mail() {
        use FolderRole::{AllMail, Archive, Custom, Inbox, Trash};

        assert_eq!(
            archive_among([(1, Inbox), (2, AllMail), (3, Archive)]),
            Some(3)
        );
        assert_eq!(archive_among([(1, Archive), (2, AllMail)]), Some(1));
        assert_eq!(
            archive_among([(1, Inbox), (2, AllMail), (3, Trash)]),
            Some(2)
        );
        assert_eq!(archive_among([(1, Inbox), (2, Trash), (3, Custom)]), None);
        assert_eq!(archive_among::<u8>([]), None);
        for role in ARCHIVE_ROLES {
            assert_eq!(archive_among([(7, Inbox), (8, role)]), Some(8), "{role:?}");
        }
    }

    #[test]
    fn only_a_folder_with_no_stated_purpose_may_be_renamed_or_removed() {
        for role in [
            FolderRole::Inbox,
            FolderRole::Sent,
            FolderRole::Drafts,
            FolderRole::Trash,
            FolderRole::Junk,
            FolderRole::Archive,
            FolderRole::AllMail,
            FolderRole::Flagged,
        ] {
            assert!(!may_be_changed(role), "{role:?} was offered to be changed");
        }
        assert!(may_be_changed(FolderRole::Custom));
    }

    #[test]
    fn a_folder_name_is_kept_as_it_was_typed_without_the_space_around_it() {
        let name = FolderName::new("  Проекты 2026 \t").expect("a name");

        assert_eq!(name.as_str(), "Проекты 2026");
        assert_eq!(name.on_the_wire(), "&BB8EQAQ+BDUEOgRCBEs- 2026");
    }

    #[test]
    fn a_folder_needs_a_name() {
        assert_eq!(FolderName::new(""), Err(FolderNameError::Empty));
        assert_eq!(FolderName::new(" \t "), Err(FolderNameError::Empty));
    }

    #[test]
    fn a_folder_name_is_bounded_in_characters_rather_than_bytes() {
        let longest = "Ж".repeat(LONGEST_FOLDER_NAME);

        assert!(FolderName::new(&longest).is_ok());
        assert_eq!(
            FolderName::new(&format!("{longest}Ж")),
            Err(FolderNameError::TooLong)
        );
    }

    #[test]
    fn a_line_break_or_another_control_character_is_no_part_of_a_name() {
        for typed in [
            "Work\r\na1 DELETE INBOX",
            "Work\nHome",
            "Wo\u{0}rk",
            "Work\u{7f}",
        ] {
            assert_eq!(
                FolderName::new(typed),
                Err(FolderNameError::Unwritable),
                "{typed:?} was taken"
            );
        }
    }

    #[test]
    fn the_inbox_is_a_name_no_folder_may_take_however_it_is_spelled() {
        assert!(FolderName::new("inbox").expect("a name").is_the_inbox());
        assert!(FolderName::new(" INBOX ").expect("a name").is_the_inbox());
        assert!(!FolderName::new("Inbox old").expect("a name").is_the_inbox());
    }
}
