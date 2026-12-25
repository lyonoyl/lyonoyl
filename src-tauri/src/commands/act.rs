//! Acting on a message, or on several with one press: the thin edge of it.
//!
//! What arrives is a message and the folder it is being acted on in — a person looking at the
//! same message in two folders is acting on the copy in front of them. No position in a mailbox
//! crosses here, and none is written down: where the message actually sits is looked up when the
//! server is finally told.
//!
//! What a press means — which messages it files, what refuses it, how it is written — is
//! [`ActOnSeveral`]'s, and one message is a press of one. What is here parses what the window sent,
//! finds each message's account and the file that answers for it, and tells the window and the
//! server of every account the press wrote to.
//!
//! The window is one way in and a notification's button is the other: the same instructions, put
//! in the same queue, by the same few lines.

use std::collections::HashMap;

use tauri::State;

use crate::application::act_on_mail::ActOnMail;
use crate::application::act_on_several::{ActOnSeveral, Chosen, Owner, Press, Pressed};
use crate::application::error::UseCaseError;
use crate::application::put_away::{PutAway, PutAwayOutcome};
use crate::bootstrap::adapters;
use crate::commands::error::{CommandError, ErrorCode};
use crate::commands::list::FolderIdDto;
use crate::commands::now::asked_for;
use crate::infrastructure::sqlite::connection::SqlitePool;
use crate::ports::notifier::PutInto;
use crate::ports::op_log::OperationLog;
use crate::read_model::mailboxes::MailboxReadModel;
use crate::AppState;
use lyonoyl_domain::message::{FolderId, MessageId};
use lyonoyl_domain::operation::{DeleteIntent, OperationTarget};

/// Marks a message read, or unread.
///
/// Answers as soon as the intention is written down, not when the server has been told: the point
/// of writing it down is that the two are different moments. What it answers with is where the
/// write stands among everything asked for, which a read of the sidebar answers with too: the
/// window lays the change over counts read before it and over none read after.
///
/// One instruction, written as one: what is marked most often, by every message opened, and the one
/// thing here that is never refused for its folder.
#[tauri::command]
pub async fn mark_message_read(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    message_id: String,
    folder_id: String,
    read: bool,
) -> Result<u64, CommandError> {
    let target = target_of(&message_id, &folder_id)?;
    let profile = state.storage.profile()?;

    let (account_id, asked) = tauri::async_runtime::spawn_blocking(move || {
        let account_id = account_owning(&profile, target.folder)?;

        ActOnMail::new(adapters::operation_log(profile))
            .set_read(&account_id, target, read)
            .map(|asked| (account_id, asked))
            .map_err(CommandError::from)
    })
    .await
    .map_err(|_| CommandError::new(ErrorCode::Internal, "A background task failed."))??;

    asked_for(&app, &state, &account_id);
    Ok(asked)
}

/// Marks several messages read, or unread, with one press, answering as one message does: every
/// message of the press is in the one write it stands for.
#[tauri::command]
pub async fn mark_messages_read(
    app: tauri::AppHandle,
    chosen: Vec<ChosenDto>,
    read: bool,
) -> Result<u64, CommandError> {
    Ok(press(app, targets_of(&chosen)?, Press::MarkRead(read))
        .await?
        .stand)
}

/// Flags the messages it names, or takes their flags off, with one press.
///
/// Each one alone, whatever conversation it is in, and one message is a press of one: this is what
/// is done to the message being read, and to rows that each show one message. It answers with
/// nothing: a flag moves no count, and undoing it is pressing the same thing again.
#[tauri::command]
pub async fn flag_messages(
    app: tauri::AppHandle,
    chosen: Vec<ChosenDto>,
    flagged: bool,
) -> Result<(), CommandError> {
    press(app, targets_of(&chosen)?, Press::Flag(flagged))
        .await
        .map(|_| ())
}

/// Takes the flag off every message that marks the rows of these conversations, each named by the
/// message its row shows, and answers with the messages it took it off.
///
/// A row is marked while any message of its conversation in an inbox is flagged, so taking the mark
/// off the row is taking the flag off each of them. The window knows that a row is marked and not
/// by which messages, which are looked up here, as what emptying a folder takes is.
#[tauri::command]
pub async fn unflag_conversations(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    chosen: Vec<ChosenDto>,
) -> Result<Vec<ChosenDto>, CommandError> {
    let rows = targets_of(&chosen)?;
    let profile = state.storage.profile()?;
    let indexes = state.storage.index_across()?;

    let flagged = tauri::async_runtime::spawn_blocking(move || {
        crate::read_model::list::ListReadModel::spanning(indexes, profile)
            .flagged_under(&rows)
            .map_err(CommandError::from)
    })
    .await
    .map_err(|_| CommandError::new(ErrorCode::Internal, "A background task failed."))??;

    filed(press(app, flagged, Press::Flag(false)).await?)
}

/// Files a message in another folder, and answers whether it did: not when it is there already.
///
/// The destination is refused if it is a folder that means something else: a message sitting where
/// the interface shows drafts, or what has already been sent, is a message shown as something it
/// is not.
#[tauri::command]
pub async fn move_message(
    app: tauri::AppHandle,
    message_id: String,
    folder_id: String,
    to_folder_id: String,
) -> Result<bool, CommandError> {
    let target = target_of(&message_id, &folder_id)?;
    let destination = folder_of(&to_folder_id)?;

    press(app, vec![target], Press::MoveTo(destination))
        .await
        .map(|pressed| !pressed.filed.is_empty())
}

/// Files several messages in another folder with one press, and answers with the ones it filed:
/// not one already there.
#[tauri::command]
pub async fn move_messages(
    app: tauri::AppHandle,
    chosen: Vec<ChosenDto>,
    to_folder_id: String,
) -> Result<Vec<ChosenDto>, CommandError> {
    let destination = folder_of(&to_folder_id)?;

    filed(press(app, targets_of(&chosen)?, Press::MoveTo(destination)).await?)
}

/// Files a message where the account keeps mail it has finished with, and answers whether it did:
/// not when it is in the archive already.
///
/// Which folder that is, is resolved in the core rather than sent in: an interface that had to know
/// would have to keep a map of folder roles, and it would be wrong on the day an account gains one.
#[tauri::command]
pub async fn archive_message(
    app: tauri::AppHandle,
    message_id: String,
    folder_id: String,
) -> Result<bool, CommandError> {
    let target = target_of(&message_id, &folder_id)?;

    press(app, vec![target], Press::Archive)
        .await
        .map(|pressed| !pressed.filed.is_empty())
}

/// Files several messages where each one's account keeps mail it has finished with, with one
/// press, and answers with the ones it filed: not one in the archive already.
#[tauri::command]
pub async fn archive_messages(
    app: tauri::AppHandle,
    chosen: Vec<ChosenDto>,
) -> Result<Vec<ChosenDto>, CommandError> {
    filed(press(app, targets_of(&chosen)?, Press::Archive).await?)
}

/// Moves the messages it names into the folder each one's account's server marks for junk, or out of
/// it into the account's inbox, with one press, and answers with the ones it moved: not one that is
/// already what it is called, in that folder or outside it.
///
/// One message is a press of one. Nothing but the message is touched: no sender is remembered, and
/// what the server makes of a message moved there or back is the server's.
#[tauri::command]
pub async fn junk_messages(
    app: tauri::AppHandle,
    chosen: Vec<ChosenDto>,
    junk: bool,
) -> Result<Vec<ChosenDto>, CommandError> {
    filed(press(app, targets_of(&chosen)?, Press::Junk(junk)).await?)
}

/// Throws a message away, in the sense the person meant, and answers whether it did: not into the
/// trash when it is there already.
///
/// `permanently` is the difference between something they can get back and something they cannot,
/// and it is carried as what was meant rather than as how it will be done: a server with somewhere
/// to keep deleted mail is told to move, one without is told to mark and expunge, and which of
/// those happens is decided against that server when the moment comes. For good is refused for a
/// message that is not in the trash.
#[tauri::command]
pub async fn delete_message(
    app: tauri::AppHandle,
    message_id: String,
    folder_id: String,
    permanently: bool,
) -> Result<bool, CommandError> {
    let target = target_of(&message_id, &folder_id)?;

    press(app, vec![target], Press::Delete(intent(permanently)))
        .await
        .map(|pressed| !pressed.filed.is_empty())
}

/// Throws several messages away with one press, in the sense the person meant, and answers with
/// the ones it threw: into the trash, not one there already.
#[tauri::command]
pub async fn delete_messages(
    app: tauri::AppHandle,
    chosen: Vec<ChosenDto>,
    permanently: bool,
) -> Result<Vec<ChosenDto>, CommandError> {
    filed(
        press(
            app,
            targets_of(&chosen)?,
            Press::Delete(intent(permanently)),
        )
        .await?,
    )
}

/// Throws away everything one folder shows, for good: what a person has asked out of it stays
/// out, and what they have sent into it goes too.
///
/// A press of every message there, written whole as any press is, and through the same lines: what
/// the carrier does with each instruction, how a server without a trash folder is handled, what
/// happens when one of them fails, is the path that is already there.
///
/// Answers with the messages it threw away, which the window takes out of the list at once, as it
/// does a press of several: to the person they are gone the moment they answer the question, and
/// what a server makes of them is the queue's business from there.
#[tauri::command]
pub async fn empty_folder(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    folder_id: String,
) -> Result<Vec<ChosenDto>, CommandError> {
    let (folder, holds) = what_emptying_takes(&state, &folder_id).await?;

    let targets = holds
        .into_iter()
        .map(|message| OperationTarget::new(message, folder))
        .collect();
    filed(press(app, targets, Press::Delete(DeleteIntent::Permanently)).await?)
}

/// How many messages emptying a folder takes now: the number the question before it names.
///
/// Counted the way emptying chooses them rather than read off the list. A message already on its
/// way out keeps its row until its server answers, and emptying does not take it again: counted
/// from the list, a trash emptied a moment ago would offer to be emptied once more for as long as
/// the server takes, and a press of that offer would take nothing. Under a filter of unread mail
/// the list shows only part of what goes, and this counts all of it.
#[tauri::command]
pub async fn emptying_takes(
    state: State<'_, AppState>,
    folder_id: String,
) -> Result<u32, CommandError> {
    let (_, holds) = what_emptying_takes(&state, &folder_id).await?;
    Ok(u32::try_from(holds.len()).unwrap_or(u32::MAX))
}

/// What emptying a folder takes now, read off the thread that answers the window.
async fn what_emptying_takes(
    state: &AppState,
    folder_id: &str,
) -> Result<(FolderId, Vec<MessageId>), CommandError> {
    let folder = folder_of(folder_id)?;
    let profile = state.storage.profile()?;
    let indexes = state.storage.index_across()?;

    let holds = tauri::async_runtime::spawn_blocking(move || {
        crate::read_model::list::ListReadModel::spanning(indexes, profile)
            .what_emptying_takes(folder)
            .map_err(CommandError::from)
    })
    .await
    .map_err(|_| CommandError::new(ErrorCode::Internal, "A background task failed."))??;

    Ok((folder, holds))
}

/// Takes back the last filing of a message — the move, or the delete — that the window offers to
/// undo.
///
/// Three answers, and the window hears two of them as one. Removed: the filing was still waiting,
/// or had stopped, and whatever the server did of it stays. Asked for: the server had carried it
/// out, and a way back is now in the queue like any other instruction. Or nothing that can be
/// done, which is the one answered `false`: deleted for good, forgotten, no longer where it was
/// asked about, or of an account removed since.
#[tauri::command]
pub async fn undo_action(
    app: tauri::AppHandle,
    message_id: String,
    folder_id: String,
) -> Result<bool, CommandError> {
    let target = target_of(&message_id, &folder_id)?;

    take_back(app, vec![target])
        .await
        .map(|back| !back.is_empty())
}

/// Takes back the last filing of each message one press filed, which the window offers to undo as
/// one, and answers with the messages a way back is coming for: each of the others has nothing that
/// can be done, for one of the reasons a single message has.
#[tauri::command]
pub async fn undo_actions(
    app: tauri::AppHandle,
    chosen: Vec<ChosenDto>,
) -> Result<Vec<ChosenDto>, CommandError> {
    let back = take_back(app, targets_of(&chosen)?).await?;

    Ok(back.into_iter().map(ChosenDto::from).collect())
}

/// Puts an instruction that stopped back in the queue.
///
/// What a person does with the explanation on the row. The count and the wait go back to nothing:
/// asking again is a decision, and answering a decision with an hour of backoff is answering it
/// with a timer.
#[tauri::command]
pub async fn try_action_again(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    message_id: String,
    folder_id: String,
) -> Result<(), CommandError> {
    let target = target_of(&message_id, &folder_id)?;
    let profile = state.storage.profile()?;

    tauri::async_runtime::spawn_blocking(move || {
        let account_id = account_owning(&profile, target.folder)?;

        adapters::operation_log(profile)
            .try_again(&account_id, target)
            .map(|_| account_id)
            .map_err(|error| CommandError::from(UseCaseError::from(error)))
    })
    .await
    .map_err(|_| CommandError::new(ErrorCode::Internal, "A background task failed."))
    .and_then(|account| account.map(|account_id| asked_for(&app, &state, &account_id)))
}

/// What the window hears a message put away from a notification on.
pub const PUT_AWAY_FROM_A_NOTICE: &str = "notice:put-away";

/// A message somebody put away from a notification, which the window then holds as a message it
/// filed itself: the row goes from the list, the line under the list says what became of it, and
/// the key takes it back.
#[derive(Clone, serde::Serialize, ts_rs::TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../src/shared/ipc/generated/")]
pub struct PutAwayFromANotice {
    pub message_id: String,
    /// The inbox it was in, which is where the key puts it back.
    pub folder_id: FolderIdDto,
    pub what: FiledAs,
}

/// What became of it, in the window's own words for a message it filed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, ts_rs::TS)]
#[serde(rename_all = "lowercase")]
#[ts(export, export_to = "../../src/shared/ipc/generated/")]
pub enum FiledAs {
    /// In the trash.
    Deleted,
    /// In the junk folder.
    Junked,
}

/// Puts away the message a notification named, where its button said, with the window nowhere in
/// sight.
///
/// What is asked for, and when nothing is, is [`PutAway`]'s to decide. This finds the account, and
/// tells the window last, once the instruction is written.
///
/// Off the thread the system answered on, because SQLite is never touched there. Nothing tells the
/// person when nothing was put away: they are not looking at the window, and a notification about a
/// notification is noise. The journal is told, at the level of what is about one message.
pub fn put_away_from_a_notice(app: &tauri::AppHandle, message: OperationTarget, into: PutInto) {
    use crate::ports::journal::{Journal, Note};
    use tauri::{Emitter, Manager};

    let app = app.clone();

    tauri::async_runtime::spawn_blocking(move || {
        let Some(state) = app.try_state::<AppState>() else {
            return;
        };

        let not_put_away = |event: &'static str| {
            let journal = crate::infrastructure::journal::journal();
            if journal.keeps(Note::Detail) {
                journal.write_down(Note::Detail, event, &[]);
            }
        };

        let (account_id, what) = match put_away(&state, message, into) {
            Ok((account_id, PutAwayOutcome::Deleted)) => (account_id, FiledAs::Deleted),
            Ok((account_id, PutAwayOutcome::Junked)) => (account_id, FiledAs::Junked),
            Ok((_, PutAwayOutcome::NotThere)) => return not_put_away("notice.notThere"),
            Ok((_, PutAwayOutcome::NowhereToPut)) => return not_put_away("notice.nowhereToPut"),
            Err(_) => return not_put_away("notice.notPutAway"),
        };

        asked_for(&app, &state, &account_id);
        let _ = app.emit(
            PUT_AWAY_FROM_A_NOTICE,
            PutAwayFromANotice {
                message_id: message.message.get().to_string(),
                folder_id: FolderIdDto(message.folder.get().to_string()),
                what,
            },
        );
    });
}

/// What the press came to, and the account it was for.
///
/// The account first, from the profile: a press after it was removed is refused here, where asking
/// for the folder's file first would make that account's file again, empty.
fn put_away(
    state: &AppState,
    message: OperationTarget,
    into: PutInto,
) -> Result<(String, PutAwayOutcome), CommandError> {
    let profile = state.storage.profile()?;
    let account_id = account_owning(&profile, message.folder)?;
    let index = state.storage.index_holding_folder(message.folder.get())?;

    let Some(number) = MailboxReadModel::new(profile.clone(), index.clone())
        .account_number_of_folder(message.folder)?
    else {
        return Err(CommandError::new(
            ErrorCode::InvalidRequest,
            "That folder is not on this device.",
        ));
    };

    PutAway::new(
        adapters::operation_log(profile),
        adapters::placements(index),
    )
    .execute(&account_id, number, message, into)
    .map(|outcome| (account_id, outcome))
    .map_err(CommandError::from)
}

/// What the account a folder belongs to is called, or a refusal naming what is missing.
///
/// Takes the profile alone: which account owns a folder is in the folder's own number now, and what
/// that account is called is in the profile. Neither is in the mail, so no file of it is opened —
/// the two commands below that ask it open none at all.
fn account_owning(
    profile: &crate::infrastructure::sqlite::connection::SqlitePool,
    folder: FolderId,
) -> Result<String, CommandError> {
    let number =
        crate::read_model::mailboxes::account_that_minted(folder.get()).ok_or_else(|| {
            CommandError::new(
                ErrorCode::InvalidRequest,
                "That folder is not on this device.",
            )
        })?;

    crate::read_model::mailboxes::account_id_of(profile, number)?.ok_or_else(|| {
        CommandError::new(
            ErrorCode::InvalidRequest,
            "That folder is not on this device.",
        )
    })
}

/// A message and a folder, as the domain names them.
fn target_of(message_id: &str, folder_id: &str) -> Result<OperationTarget, CommandError> {
    let message = message_id
        .parse::<u64>()
        .ok()
        .and_then(|value| MessageId::new(value).ok())
        .ok_or_else(|| {
            CommandError::new(ErrorCode::InvalidRequest, "Message identifier is invalid.")
        })?;

    let folder = folder_of(folder_id)?;

    Ok(OperationTarget::new(message, folder))
}

/// A folder, as the domain names it.
pub(crate) fn folder_of(folder_id: &str) -> Result<FolderId, CommandError> {
    folder_id
        .parse::<u64>()
        .ok()
        .and_then(|value| FolderId::new(value).ok())
        .ok_or_else(|| {
            CommandError::new(ErrorCode::InvalidRequest, "Folder identifier is invalid.")
        })
}

fn intent(permanently: bool) -> DeleteIntent {
    match permanently {
        true => DeleteIntent::Permanently,
        false => DeleteIntent::ToTrash,
    }
}

/// A message the window acts on together with others it chose: the message, and the folder it
/// was chosen in, which is the copy anything is done to.
///
/// Both as text, as a single message's are: neither identifier survives a JavaScript number. And
/// back the same way, for the messages a press filed and a way back is coming for.
#[derive(Debug, Clone, PartialEq, Eq, serde::Deserialize, serde::Serialize, ts_rs::TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../src/shared/ipc/generated/")]
pub struct ChosenDto {
    pub message_id: String,
    pub folder_id: String,
}

impl From<OperationTarget> for ChosenDto {
    fn from(target: OperationTarget) -> Self {
        Self {
            message_id: target.message.get().to_string(),
            folder_id: target.folder.get().to_string(),
        }
    }
}

/// Several messages as the domain names them, in the order the window sent them: refused whole
/// when any of them is not one, so a press names exactly what it acts on or acts on nothing.
fn targets_of(chosen: &[ChosenDto]) -> Result<Vec<OperationTarget>, CommandError> {
    chosen
        .iter()
        .map(|one| target_of(&one.message_id, &one.folder_id))
        .collect()
}

/// The messages a press filed, as the window names them.
fn filed(pressed: Pressed) -> Result<Vec<ChosenDto>, CommandError> {
    Ok(pressed.filed.into_iter().map(ChosenDto::from).collect())
}

/// One press, off the thread that answers the window: written whole by [`ActOnSeveral`], and every
/// account it wrote to told.
async fn press(
    app: tauri::AppHandle,
    targets: Vec<OperationTarget>,
    press: Press,
) -> Result<Pressed, CommandError> {
    tauri::async_runtime::spawn_blocking(move || {
        use tauri::Manager;

        let state = app.state::<AppState>();
        let profile = state.storage.profile()?;
        let (chosen, places) = resolved(&state, &profile, &targets)?;

        let pressed = ActOnSeveral::new(adapters::operation_log(profile), places)
            .press(&chosen, press)
            .map_err(CommandError::from)?;

        for account in &pressed.accounts {
            asked_for(&app, &state, account);
        }
        Ok(pressed)
    })
    .await
    .map_err(|_| CommandError::new(ErrorCode::Internal, "A background task failed."))?
}

/// Takes back a press, off the thread that answers the window, and tells every account whose
/// queue changed.
async fn take_back(
    app: tauri::AppHandle,
    targets: Vec<OperationTarget>,
) -> Result<Vec<OperationTarget>, CommandError> {
    tauri::async_runtime::spawn_blocking(move || {
        use tauri::Manager;

        let state = app.state::<AppState>();
        let profile = state.storage.profile()?;
        let (chosen, places) = resolved(&state, &profile, &targets)?;

        let together = ActOnSeveral::new(adapters::operation_log(profile), places)
            .take_back(&chosen)
            .map_err(CommandError::from)?;

        for account in &together.accounts {
            asked_for(&app, &state, account);
        }
        Ok(together.back)
    })
    .await
    .map_err(|_| CommandError::new(ErrorCode::Internal, "A background task failed."))?
}

/// Each message with the account it is in, and the file that answers for each of those accounts.
///
/// The account first, from the profile: a message of an account removed since is one of no
/// account, and that account's file is never asked for, which would make it again, empty.
#[allow(clippy::type_complexity)]
fn resolved(
    state: &State<'_, AppState>,
    profile: &SqlitePool,
    targets: &[OperationTarget],
) -> Result<
    (
        Vec<Chosen>,
        HashMap<i64, crate::infrastructure::sqlite::placement::SqlitePlacements>,
    ),
    CommandError,
> {
    let mut owners: HashMap<FolderId, Option<Owner>> = HashMap::new();
    let mut places = HashMap::new();
    let mut chosen = Vec::with_capacity(targets.len());

    for &target in targets {
        let owner = match owners.get(&target.folder) {
            Some(owner) => owner.clone(),
            None => {
                let owner = owner_of(profile, target.folder)?;
                owners.insert(target.folder, owner.clone());
                owner
            }
        };
        if let Some(Owner { number, .. }) = owner {
            if let std::collections::hash_map::Entry::Vacant(slot) = places.entry(number) {
                slot.insert(adapters::placements(
                    state.storage.index_of_account(number)?,
                ));
            }
        }
        chosen.push(Chosen { target, owner });
    }

    Ok((chosen, places))
}

/// The account a folder is in, by the identifier the queue keeps it under and the number the index
/// knows it by, or nothing when no account on this device holds it.
fn owner_of(profile: &SqlitePool, folder: FolderId) -> Result<Option<Owner>, CommandError> {
    let Some(number) = crate::read_model::mailboxes::account_that_minted(folder.get()) else {
        return Ok(None);
    };

    Ok(
        crate::read_model::mailboxes::account_id_of(profile, number)?
            .map(|id| Owner { id, number }),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Everything a window can send as a message and a folder, refused or accepted here.
    ///
    /// This is the boundary: `message_id` crosses as text because a 64-bit number does not survive
    /// JSON, so what arrives is whatever the window put in a string. Nothing pinned what happens to
    /// the ones that are not numbers — the checks were there and no test would have noticed them
    /// going.
    #[test]
    fn a_message_identifier_that_is_not_one_is_refused() {
        for written in [
            "",
            " ",
            "abc",
            "1.5",
            "-1",
            "0",                    // zero is not an identifier: `MessageId` refuses it
            "18446744073709551616", // one past what a u64 holds
            "1e3",
            "0x10",
            "1 ",
            "'; DROP TABLE messages;--",
        ] {
            let refused = target_of(written, "1").expect_err("{written:?} is not an identifier");
            assert_eq!(
                refused.code,
                ErrorCode::InvalidRequest,
                "{written:?} was refused for the wrong reason"
            );
        }
    }

    #[test]
    fn a_folder_that_is_not_one_is_refused() {
        // Zero is the only value a folder identifier cannot take, and it is the one a window sends
        // when it has nothing.
        let refused = target_of("1", "0").expect_err("zero is not a folder");
        assert_eq!(refused.code, ErrorCode::InvalidRequest);

        // And a folder that is not a number at all, which a text field can now carry.
        let nonsense = target_of("1", "seven").expect_err("a word is not a folder");
        assert_eq!(nonsense.code, ErrorCode::InvalidRequest);
    }

    #[test]
    fn the_window_hears_a_message_put_away_from_a_notice_in_its_own_words() {
        // The words the window already uses of a message it filed, so what it does with the one it
        // hears of is what it does with its own.
        let heard = serde_json::to_value(PutAwayFromANotice {
            message_id: "9007199254740993".to_owned(),
            folder_id: FolderIdDto("4294967296".to_owned()),
            what: FiledAs::Deleted,
        })
        .expect("written");

        assert_eq!(
            heard,
            serde_json::json!({
                "messageId": "9007199254740993",
                "folderId": "4294967296",
                "what": "deleted",
            })
        );
        assert_eq!(
            serde_json::to_value(FiledAs::Junked).expect("written"),
            serde_json::json!("junked")
        );
    }

    #[test]
    fn what_a_window_legitimately_sends_is_accepted() {
        // Both past what a JavaScript number holds exactly, which is why each crosses as text: a
        // message identifier always was, and a folder identifier outgrows a 32-bit field the
        // moment it carries the file the folder is kept in.
        let target = target_of("9007199254740993", "4294967296").expect("a real target");

        assert_eq!(target.message.get(), 9_007_199_254_740_993);
        assert_eq!(target.folder.get(), 4_294_967_296);
    }

    fn chosen(message: &str, folder: &str) -> ChosenDto {
        ChosenDto {
            message_id: message.to_owned(),
            folder_id: folder.to_owned(),
        }
    }

    /// One identifier that is not one refuses the whole press, wherever it stands in it: a press
    /// acts on exactly what it names or on nothing.
    #[test]
    fn a_press_naming_one_message_that_is_not_one_is_refused_whole() {
        for at in 0..3 {
            let mut press = vec![chosen("1", "2"), chosen("3", "4")];
            press.insert(at, chosen("seven", "4"));

            let refused = targets_of(&press).expect_err("one of them is not a message");
            assert_eq!(refused.code, ErrorCode::InvalidRequest, "refused at {at}");
        }

        let refused =
            targets_of(&[chosen("1", "2"), chosen("3", "0")]).expect_err("zero is not a folder");
        assert_eq!(refused.code, ErrorCode::InvalidRequest);
    }

    #[test]
    fn a_press_of_nothing_names_nothing() {
        assert!(targets_of(&[])
            .expect("nothing is not a refusal")
            .is_empty());
    }

    #[test]
    fn the_messages_coming_back_cross_in_the_words_they_were_chosen_in() {
        let sent = serde_json::json!({
            "messageId": "9007199254740993",
            "folderId": "4294967296",
        });
        let chosen: ChosenDto = serde_json::from_value(sent.clone()).expect("read");
        let target = targets_of(std::slice::from_ref(&chosen)).expect("a message")[0];

        assert_eq!(
            serde_json::to_value(ChosenDto::from(target)).expect("written"),
            sent
        );
    }
}
