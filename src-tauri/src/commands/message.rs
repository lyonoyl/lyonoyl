use crate::commands::list::FolderIdDto;
use serde::Serialize;
use tauri::State;
use ts_rs::TS;

use crate::application::save_attachment::SaveAttachment;
use crate::application::save_message::SaveMessage;
use crate::bootstrap::adapters;
use crate::commands::error::{CommandError, ErrorCode};
use crate::commands::list::MessageIdDto;
use crate::commands::mailboxes::FolderRoleDto;
use crate::read_model::mailboxes::MailboxReadModel;
use crate::read_model::message::{MessageDetails, MessageReadModel, Placement, WhereToRead};
use crate::AppState;
use lyonoyl_domain::attachment::reorders_text;
use lyonoyl_domain::message::{BodyState, FolderId, MessageId};
use lyonoyl_domain::outgoing::LONGEST_ADDRESS;

/// How much of a message is stored locally.
#[derive(Debug, Clone, Copy, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../src/shared/ipc/generated/")]
pub enum BodyStateDto {
    HeadersOnly,
    PreviewCached,
    TextCached,
    FullCached,
}

/// How many of the people one header names the reader is handed. Past that they are a number, so
/// a message naming a million people opens as cheaply as one naming a hundred.
const MOST_SHOWN: usize = 100;

/// The people one header of a message names, as the reader shows them.
#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../src/shared/ipc/generated/")]
pub struct RecipientsDto {
    /// Their addresses in the order written: the first hundred, each without the characters that
    /// turn text around, which would draw it as another, and none longer than an address can be.
    pub shown: Vec<String>,
    /// How many the header named, those not shown among them.
    pub all: u32,
}

impl RecipientsDto {
    fn of(named: &[String]) -> Self {
        Self {
            shown: named
                .iter()
                .filter_map(|address| shown(address))
                .take(MOST_SHOWN)
                .collect(),
            all: u32::try_from(named.len()).unwrap_or(u32::MAX),
        }
    }
}

/// An address a message names, as the reader shows it: without the characters that turn text
/// around, which would draw it as another, and nothing where it is longer than an address can be or
/// where nothing else is left of it.
fn shown(address: &str) -> Option<String> {
    if address.chars().count() > LONGEST_ADDRESS {
        return None;
    }
    let shown: String = address
        .chars()
        .filter(|character| !reorders_text(*character))
        .collect();
    (!shown.is_empty()).then_some(shown)
}

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../src/shared/ipc/generated/")]
pub struct MessagePlacementDto {
    pub folder_id: FolderIdDto,
    pub folder_name: String,
    pub folder_role: FolderRoleDto,
}

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../src/shared/ipc/generated/")]
pub struct MessageDetailsDto {
    pub message_id: MessageIdDto,
    pub subject: Option<String>,
    /// Who it is from by name: the name the message gave, or its address where it gave none.
    pub sender: Option<String>,
    /// The address it came from, as the reader shows it beside the name: never the name, which the
    /// sender writes as they like, and without the characters that turn text around. Absent for a
    /// message that gave no address, or one longer than an address can be.
    pub sender_address: Option<String>,
    /// Who the message is for, and who is kept informed.
    pub to: RecipientsDto,
    pub cc: RecipientsDto,
    /// Unix seconds.
    #[ts(type = "number")]
    pub received_at: i64,
    pub unread: bool,
    pub body_state: BodyStateDto,
    /// What an answer to this message has to carry: the name it goes under, and the conversation it
    /// said it belongs to. Absent for a message that arrived without a name of its own, which
    /// cannot be answered into a thread at all.
    pub named: Option<String>,
    pub chain: Vec<String>,
    /// The account this message arrived in, which is the one an answer to it is written from.
    ///
    /// Nothing when the index knows the message but the profile no longer knows the account —
    /// which is a message left behind by an account that has been removed.
    pub account_id: Option<String>,
    /// Whether this message named anybody besides the person reading it.
    ///
    /// Answering everybody is decided below this boundary, where the person's own addresses are
    /// known, and the window needs to know only whether there is a second answer to offer: what it
    /// is shown of the people a message names decides nothing.
    ///
    /// Conservative where a message reached the person by blind copy: it names one other person,
    /// so the second button is not offered even though answering everybody would reach them. The
    /// answer is still there; the shortcut to it is not.
    pub addressed_to_more: bool,
    /// The address of the mailbox the message is in, while there is another it could be in. Absent
    /// with one mailbox, and for a message whose account has been removed.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub mailbox: Option<String>,
    /// Every folder the message appears in.
    pub placements: Vec<MessagePlacementDto>,
    /// The folders it is flagged in, as the person left them. A flag is on the copy in a folder,
    /// and what the reader flags is the copy in the folder the message is read in.
    pub flagged_in: Vec<FolderIdDto>,
    /// Where archiving would file it: its account's archive, or All Mail where the account marks
    /// none, as on Gmail, and nothing where it marks neither. Told rather than worked out from the
    /// folders, as `can_receive` is: the press files into the folder named here.
    pub archive: Option<FolderIdDto>,
    /// The folders its account's server marks for junk, one as a rule: read in one of them the
    /// message is junk, and where there is none it has nowhere to go as junk.
    pub junk: Vec<FolderIdDto>,
}

impl From<BodyState> for BodyStateDto {
    fn from(state: BodyState) -> Self {
        match state {
            BodyState::HeadersOnly => Self::HeadersOnly,
            BodyState::PreviewCached => Self::PreviewCached,
            BodyState::TextCached => Self::TextCached,
            BodyState::FullCached => Self::FullCached,
        }
    }
}

impl From<Placement> for MessagePlacementDto {
    fn from(placement: Placement) -> Self {
        Self {
            folder_id: FolderIdDto(placement.folder_id.get().to_string()),
            folder_name: placement.folder_name,
            folder_role: placement.folder_role.into(),
        }
    }
}

impl MessageDetailsDto {
    /// The two databases meet here.
    ///
    /// Which account owns a message is a fact the index holds as a number and the profile holds as
    /// an identifier, and what it is called, and nothing can join them in one query because they
    /// are two files. Where it is flagged is read from both as well: what the server said is in the
    /// one, and what the person asked for since in the other. So the caller looks them up and hands
    /// them in, rather than this conversion reaching for a connection.
    fn of(
        details: MessageDetails,
        flagged_in: Vec<FolderId>,
        account_id: Option<String>,
        mailbox: Option<String>,
    ) -> Result<Self, CommandError> {
        let named = |folder: FolderId| FolderIdDto(folder.get().to_string());
        Ok(Self {
            account_id,
            mailbox,
            addressed_to_more: details.to.len() + details.cc.len() > 1,
            message_id: MessageIdDto(details.message_id.get().to_string()),
            subject: details.subject,
            sender: details.sender,
            sender_address: details.sender_address.as_deref().and_then(shown),
            to: RecipientsDto::of(&details.to),
            cc: RecipientsDto::of(&details.cc),
            received_at: details.received_at,
            unread: details.unread,
            body_state: details.body_state.into(),
            named: details.named,
            chain: details.chain,
            placements: details
                .placements
                .into_iter()
                .map(MessagePlacementDto::from)
                .collect(),
            flagged_in: flagged_in.into_iter().map(named).collect(),
            archive: details.archive.map(named),
            junk: details.junk.into_iter().map(named).collect(),
        })
    }
}

/// A message for the window to open, and the folder it is read in.
#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../src/shared/ipc/generated/")]
pub struct OpeningDto {
    pub message_id: MessageIdDto,
    pub folder_id: FolderIdDto,
}

/// The message the window opens on, if any. Nothing in every build but the one made for
/// screenshots, whose scene may name one; asked once, as the window starts.
#[tauri::command]
pub async fn opening_message() -> Result<Option<OpeningDto>, CommandError> {
    Ok(
        crate::bootstrap::opening().map(|(message, folder)| OpeningDto {
            message_id: MessageIdDto(message.get().to_string()),
            folder_id: FolderIdDto(folder.get().to_string()),
        }),
    )
}

/// The copy the account's folder for sent mail holds of a message sent from this device, found by
/// the `Message-ID` it went out under; nothing while the index holds none.
///
/// What the reader opens in place of the message as it was written here once this device lets go
/// of it: the server's copy takes its place there as it does in the list.
#[tauri::command]
pub async fn copy_of_sent(
    state: State<'_, AppState>,
    account_id: String,
    sent_as: String,
) -> Result<Option<OpeningDto>, CommandError> {
    let profile = state.storage.profile()?;
    let number =
        crate::read_model::mailboxes::index_id_of(&profile, &account_id)?.ok_or_else(|| {
            CommandError::new(
                ErrorCode::InvalidRequest,
                "That account is not on this device.",
            )
        })?;
    let index = state.storage.index_of_account(number)?;

    tauri::async_runtime::spawn_blocking(move || {
        crate::read_model::sent_here::copy_of(&index, number, &sent_as)
            .map(|copy| {
                copy.map(|(message, folder)| OpeningDto {
                    message_id: MessageIdDto(message.get().to_string()),
                    folder_id: FolderIdDto(folder.get().to_string()),
                })
            })
            .map_err(CommandError::from)
    })
    .await
    .map_err(|_| CommandError::new(ErrorCode::Internal, "A background task failed."))?
}

/// Reads one message. `None` means it is no longer in the index.
#[tauri::command]
pub async fn get_message(
    state: State<'_, AppState>,
    message_id: String,
) -> Result<Option<MessageDetailsDto>, CommandError> {
    let parsed = message_id
        .parse::<u64>()
        .ok()
        .and_then(|value| MessageId::new(value).ok())
        .ok_or_else(|| {
            CommandError::new(ErrorCode::InvalidRequest, "Message identifier is invalid.")
        })?;

    let pool = state.storage.index_holding_message(parsed.get())?;
    let profile = state.storage.profile()?;
    let found = tauri::async_runtime::spawn_blocking(move || {
        let details = MessageReadModel::new(pool.clone()).get_message(parsed)?;
        let Some(details) = details else {
            return Ok::<_, crate::read_model::list::ReadModelError>(None);
        };
        let flagged_in = MessageReadModel::new(pool.clone()).flagged_in(&profile, parsed)?;

        // Where the message sits says which account it belongs to; the profile says which one that
        // is, and its address. An answer is written from that account and no other.
        let (account_id, mailbox) =
            match MessageReadModel::new(pool.clone()).where_to_read(parsed)? {
                Some(place) => (
                    MailboxReadModel::new(profile.clone(), pool).account_of(place.account)?,
                    crate::read_model::mailboxes::account_address_among_others(
                        &profile,
                        place.account,
                    )?,
                ),
                None => (None, None),
            };

        Ok(Some((details, flagged_in, account_id, mailbox)))
    })
    .await
    .map_err(|_| CommandError::new(ErrorCode::Internal, "A background task failed."))??;

    found
        .map(|(details, flagged_in, account_id, mailbox)| {
            MessageDetailsDto::of(details, flagged_in, account_id, mailbox)
        })
        .transpose()
}

/// Where a message ended up, said in the only terms the interface may hear.
///
/// One field, because there are only two outcomes and a second field could disagree with the
/// first. Nothing means the person closed the panel, which is an answer rather than a failure; a
/// name means the file is there. It is the file's name and never its path — where somebody keeps
/// their files is not something a webview has any business learning (invariant 12).
#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../src/shared/ipc/generated/")]
pub struct SavedMessageDto {
    pub name: Option<String>,
}

/// Saves one message as the file it arrived as.
///
/// No path comes in. The message is named, the system's own panel asks where it goes, and what
/// comes back is a name to show.
#[tauri::command]
pub async fn save_message(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    message_id: String,
) -> Result<SavedMessageDto, CommandError> {
    let message = message_id
        .parse::<u64>()
        .ok()
        .and_then(|value| MessageId::new(value).ok())
        .ok_or_else(|| {
            CommandError::new(ErrorCode::InvalidRequest, "Message identifier is invalid.")
        })?;

    let profile = state.storage.profile()?;
    let index = state.storage.index_holding_message(message.get())?;
    let credentials = state.credentials.sharing(state.secrets.clone());
    let runtime = tauri::async_runtime::handle().inner().clone();
    let event_loop = state.event_loop;

    // On a blocking thread on purpose: the panel holds the event loop until it is answered, and
    // the thread that waits for that answer must not be the one holding it.
    tauri::async_runtime::spawn_blocking(move || {
        let Some(place) = MessageReadModel::new(index.clone()).where_to_read(message)? else {
            return Err(CommandError::new(
                ErrorCode::InvalidRequest,
                "That message is not in the index.",
            ));
        };

        // The subject a pass already stored, which is only a suggestion: what the file is called
        // is decided in the panel, by the person.
        let subject = MessageReadModel::new(index.clone())
            .get_message(message)?
            .and_then(|details| details.subject);

        let Some(account_id) =
            MailboxReadModel::new(profile.clone(), index).account_of(place.account)?
        else {
            return Err(CommandError::new(
                ErrorCode::InvalidRequest,
                "That message belongs to an account that is not here.",
            ));
        };

        let saved = SaveMessage::new(
            adapters::accounts(profile),
            &credentials,
            crate::bootstrap::mail_servers(runtime),
            adapters::save_dialog(app, event_loop),
        )
        .execute(
            &account_id,
            &place.mailbox,
            place.uid_validity,
            place.uid,
            subject.as_deref(),
        )
        .map_err(CommandError::from)?;

        Ok(SavedMessageDto {
            name: saved.map(|file| file.name),
        })
    })
    .await
    .map_err(|_| CommandError::new(ErrorCode::Internal, "A background task failed."))?
}

/// Saves one file that came with a message.
///
/// Asked by naming the message and where the file sits in it. Never a path: where it goes is
/// decided by the person in the system's own dialog, and a path from the window is a path an
/// attacker who reaches the window can choose (invariant 12).
#[tauri::command]
pub async fn save_attachment(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    message_id: String,
    at: u32,
) -> Result<SavedMessageDto, CommandError> {
    let message = message_id
        .parse::<u64>()
        .ok()
        .and_then(|value| MessageId::new(value).ok())
        .ok_or_else(|| {
            CommandError::new(ErrorCode::InvalidRequest, "Message identifier is invalid.")
        })?;

    let profile = state.storage.profile()?;
    let index = state.storage.index_holding_message(message.get())?;
    let credentials = state.credentials.sharing(state.secrets.clone());
    let sealing = adapters::message_key(&state.secrets).map_err(|_| {
        CommandError::new(
            ErrorCode::CredentialsUnavailable,
            "The key this device keeps its mail under cannot be reached.",
        )
    })?;
    let runtime = tauri::async_runtime::handle().inner().clone();
    let event_loop = state.event_loop;

    tauri::async_runtime::spawn_blocking(move || {
        let (place, account_id) = where_its_file_is(profile.clone(), index.clone(), message)?;

        let saved = SaveAttachment::new(
            adapters::accounts(profile),
            &credentials,
            crate::bootstrap::mail_servers(runtime),
            adapters::message_bodies(index, sealing),
            crate::infrastructure::html::MimeParts,
            adapters::save_dialog(app, event_loop),
        )
        .execute(
            &account_id,
            message,
            &place.mailbox,
            place.uid_validity,
            place.uid,
            at,
        )
        .map_err(CommandError::from)?;

        Ok(SavedMessageDto {
            name: saved.map(|file| file.name),
        })
    })
    .await
    .map_err(|_| CommandError::new(ErrorCode::Internal, "A background task failed."))?
}

/// Opens one file that came with a message, in whatever the system opens such a file with.
///
/// Asked as saving one is, by naming the message and where the file sits in it, and answered with
/// nothing but whether it opened: where its copy went is not the window's to learn (invariant 12).
/// It opens only when its own bytes say it is a document of pages or a picture, which the use case
/// reads again from the bytes rather than taking the window's word, given when the message was
/// drawn.
#[tauri::command]
pub async fn open_attachment(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    message_id: String,
    at: u32,
) -> Result<(), CommandError> {
    use crate::application::open_attachment::OpenAttachment;
    use crate::infrastructure::html::MimeParts;

    let message = message_id
        .parse::<u64>()
        .ok()
        .and_then(|value| MessageId::new(value).ok())
        .ok_or_else(|| {
            CommandError::new(ErrorCode::InvalidRequest, "Message identifier is invalid.")
        })?;

    let profile = state.storage.profile()?;
    let index = state.storage.index_holding_message(message.get())?;
    let credentials = state.credentials.sharing(state.secrets.clone());
    let sealing = adapters::message_key(&state.secrets).map_err(|_| {
        CommandError::new(
            ErrorCode::CredentialsUnavailable,
            "The key this device keeps its mail under cannot be reached.",
        )
    })?;
    let opened = crate::bootstrap::opened_files(&app).map_err(|_| {
        CommandError::new(
            ErrorCode::FileNotOpened,
            "This device has no folder for caches to open a file from.",
        )
    })?;
    let runtime = tauri::async_runtime::handle().inner().clone();

    tauri::async_runtime::spawn_blocking(move || {
        let (place, account_id) = where_its_file_is(profile.clone(), index.clone(), message)?;

        OpenAttachment::new(
            adapters::accounts(profile),
            &credentials,
            crate::bootstrap::mail_servers(runtime),
            adapters::message_bodies(index, sealing),
            MimeParts,
            adapters::system_opening(opened),
        )
        .execute(
            &account_id,
            message,
            &place.mailbox,
            place.uid_validity,
            place.uid,
            at,
        )
        .map_err(CommandError::from)
    })
    .await
    .map_err(|_| CommandError::new(ErrorCode::Internal, "A background task failed."))?
}

/// Where a message a file is taken out of is read from, and the account it belongs to.
///
/// One place for saving a file and opening one, so the two cannot drift apart. A message the index
/// measured past what this build reads is refused here, before anything is fetched: read whole, it
/// would be refused only once it was in memory.
fn where_its_file_is(
    profile: crate::infrastructure::sqlite::connection::SqlitePool,
    index: crate::infrastructure::sqlite::connection::SqlitePool,
    message: MessageId,
) -> Result<(WhereToRead, String), CommandError> {
    let Some(place) = MessageReadModel::new(index.clone()).where_to_read(message)? else {
        return Err(CommandError::new(
            ErrorCode::InvalidRequest,
            "That message is not in the index.",
        ));
    };

    refused_when_too_large(place.size)?;

    let Some(account_id) = MailboxReadModel::new(profile, index).account_of(place.account)? else {
        return Err(CommandError::new(
            ErrorCode::InvalidRequest,
            "That message belongs to an account that is not here.",
        ));
    };

    Ok((place, account_id))
}

/// Refuses a message the index measured past what this build reads.
fn refused_when_too_large(size: Option<u64>) -> Result<(), CommandError> {
    if crate::infrastructure::html::too_large_to_read(size) {
        return Err(CommandError::new(
            ErrorCode::InvalidRequest,
            "That message is larger than this build reads.",
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::read_model::message::MessageDetails;
    use lyonoyl_domain::message::MessageId;

    fn details(to: &[&str], cc: &[&str]) -> MessageDetails {
        MessageDetails {
            message_id: MessageId::new(1).expect("non-zero"),
            subject: Some("About Tuesday".to_owned()),
            sender: Some("Zeta Quorin".to_owned()),
            sender_address: Some("zeta@example.com".to_owned()),
            to: to.iter().map(|value| (*value).to_owned()).collect(),
            cc: cc.iter().map(|value| (*value).to_owned()).collect(),
            received_at: 1_700_000_000,
            size: Some(1024),
            unread: false,
            body_state: BodyState::HeadersOnly,
            named: None,
            chain: Vec::new(),
            placements: Vec::new(),
            archive: None,
            junk: Vec::new(),
        }
    }

    fn asked(to: &[&str], cc: &[&str]) -> MessageDetailsDto {
        MessageDetailsDto::of(details(to, cc), Vec::new(), Some("acc-1".to_owned()), None)
            .expect("a readable message")
    }

    #[test]
    fn the_folders_a_message_is_flagged_in_and_is_junk_in_cross_as_text() {
        // Each apart from the other, and past what a JavaScript number can hold.
        let folder = |id: u64| FolderId::new(id).expect("non-zero");
        let dto = MessageDetailsDto::of(
            MessageDetails {
                junk: vec![folder(3), folder(9_007_199_254_740_995)],
                ..details(&[], &[])
            },
            vec![folder(2), folder(9_007_199_254_740_993)],
            None,
            None,
        )
        .expect("a readable message");

        let named = |folders: &[FolderIdDto]| -> Vec<String> {
            folders.iter().map(|folder| folder.0.clone()).collect()
        };
        assert_eq!(named(&dto.flagged_in), ["2", "9007199254740993"]);
        assert_eq!(named(&dto.junk), ["3", "9007199254740995"]);
    }

    #[test]
    fn a_message_naming_only_the_person_reading_it_has_one_answer() {
        // Answering everybody would be the same message, and offering it as a second thing to do
        // invites the one that says nothing extra.
        assert!(!asked(&["you@example.com"], &[]).addressed_to_more);
    }

    #[test]
    fn a_message_with_a_room_on_it_has_two() {
        assert!(asked(&["you@example.com", "kappa@example.net"], &[]).addressed_to_more);
        assert!(asked(&["you@example.com"], &["sigma@example.org"]).addressed_to_more);
    }

    #[test]
    fn who_a_message_names_is_shown_as_the_addresses_written() {
        let dto = asked(
            &["you@example.com", "kappa@example.net"],
            &["sigma@example.org"],
        );

        assert_eq!(dto.to.shown, ["you@example.com", "kappa@example.net"]);
        assert_eq!(dto.to.all, 2);
        assert_eq!(dto.cc.shown, ["sigma@example.org"]);
        assert_eq!(dto.cc.all, 1);
        assert!(asked(&["you@example.com"], &[]).cc.shown.is_empty());
    }

    #[test]
    fn an_address_is_shown_without_the_characters_that_turn_text_around() {
        // Drawn as written, the override shows `kappa` backwards behind the at sign, and an
        // address built for it reads as somebody else's.
        let dto = asked(
            &["\u{202E}kappa@example.net\u{2069}", "\u{200F}\u{202A}"],
            &[],
        );

        assert_eq!(dto.to.shown, ["kappa@example.net"]);
        assert_eq!(
            dto.to.all, 2,
            "what is left of nothing is not shown, and still counted"
        );
    }

    #[test]
    fn the_address_a_message_came_from_is_shown_without_the_characters_that_turn_text_around() {
        // The reader shows it beside the name the message gave: drawn as written, an address built
        // for the override reads as somebody else's there too.
        let from = |address: &str| {
            MessageDetailsDto::of(
                MessageDetails {
                    sender_address: Some(address.to_owned()),
                    ..details(&[], &[])
                },
                Vec::new(),
                None,
                None,
            )
            .expect("a readable message")
            .sender_address
        };

        assert_eq!(
            from("\u{202E}zeta@example.com\u{2069}").as_deref(),
            Some("zeta@example.com")
        );
        assert_eq!(from("\u{200F}\u{202A}"), None, "nothing is left to show");

        let longest = format!("{}@example.com", "a".repeat(LONGEST_ADDRESS - 12));
        assert_eq!(from(&longest), Some(longest.clone()));
        assert_eq!(
            from(&format!("a{longest}")),
            None,
            "longer than an address can be"
        );
    }

    #[test]
    fn a_header_naming_a_crowd_is_shown_as_its_first_hundred_and_a_number() {
        let crowd: Vec<String> = (0..10_000)
            .map(|at| format!("sigma.{at}@example.org"))
            .collect();
        let named: Vec<&str> = crowd.iter().map(String::as_str).collect();

        let dto = asked(&named, &[]);

        assert_eq!(dto.to.shown.len(), MOST_SHOWN);
        assert_eq!(dto.to.shown[0], "sigma.0@example.org");
        assert_eq!(dto.to.all, 10_000);
    }

    #[test]
    fn what_is_longer_than_an_address_can_be_is_counted_and_not_shown() {
        let longest = format!("{}@example.com", "a".repeat(LONGEST_ADDRESS - 12));
        let longer = format!("a{longest}");
        assert_eq!(longest.chars().count(), LONGEST_ADDRESS);

        let dto = asked(&[&longer, &longest], &[]);

        assert_eq!(dto.to.shown, [longest]);
        assert_eq!(dto.to.all, 2);
    }

    #[test]
    fn a_message_measured_past_what_is_read_is_refused_before_a_file_is_taken_out_of_it() {
        // Saving a file and opening one both go through `where_its_file_is`, which asks this
        // before anything is fetched.
        let largest = crate::infrastructure::html::LARGEST_MESSAGE as u64;

        let refused = refused_when_too_large(Some(largest + 1)).expect_err("refused");
        assert_eq!(refused.code, ErrorCode::InvalidRequest);
        assert!(refused_when_too_large(Some(largest)).is_ok());
        assert!(
            refused_when_too_large(None).is_ok(),
            "a size nobody measured is read, and the guards refuse it in hand"
        );
    }
}
