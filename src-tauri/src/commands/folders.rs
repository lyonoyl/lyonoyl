//! Making, renaming and deleting a person's folders, across the boundary.
//!
//! Transport only: unpack the state, hold the account, hand the strings to the use case, map the
//! error. Which folders may be changed, what a name may be, and what is asked of the server are
//! decided one layer in.

use tauri::State;

use crate::application::arrange_folders::ArrangeFolders;
use crate::bootstrap::adapters;
use crate::commands::act::folder_of;
use crate::commands::error::{CommandError, ErrorCode};
use crate::infrastructure::rounds::schedule::{Claim, Why};
use crate::AppState;

/// Makes a folder in an account, on its server and then here.
#[tauri::command]
pub async fn make_folder(
    state: State<'_, AppState>,
    account_id: String,
    name: String,
) -> Result<(), CommandError> {
    let profile = state.storage.profile()?;
    // The account first, then its file: a folder is made in one account's file and no other's.
    let number = crate::read_model::mailboxes::index_id_of(&profile, &account_id)
        .map_err(CommandError::from)?
        .ok_or_else(|| {
            CommandError::new(
                ErrorCode::InvalidRequest,
                "That account is not on this device.",
            )
        })?;
    let index = state.storage.index_of_account(number)?;
    let credentials = state.credentials.sharing(state.secrets.clone());
    let runtime = tauri::async_runtime::handle().inner().clone();
    let held = holding(&state, &account_id).await?;

    tauri::async_runtime::spawn_blocking(move || {
        ArrangeFolders::new(
            adapters::accounts(profile.clone()),
            credentials,
            crate::bootstrap::mailbox_servers(runtime),
            adapters::mail_index(index),
            adapters::operation_log(profile),
        )
        .make(&account_id, &name)
    })
    .await
    .map_err(background_task_failed)??;

    drop(held);
    Ok(())
}

/// Gives one of an account's folders the name typed, on its server and then here.
#[tauri::command]
pub async fn rename_folder(
    state: State<'_, AppState>,
    account_id: String,
    folder_id: String,
    name: String,
) -> Result<(), CommandError> {
    let folder = folder_of(&folder_id)?;
    let profile = state.storage.profile()?;
    let index = state.storage.index_holding_folder(folder.get())?;
    let credentials = state.credentials.sharing(state.secrets.clone());
    let runtime = tauri::async_runtime::handle().inner().clone();
    let held = holding(&state, &account_id).await?;

    tauri::async_runtime::spawn_blocking(move || {
        ArrangeFolders::new(
            adapters::accounts(profile.clone()),
            credentials,
            crate::bootstrap::mailbox_servers(runtime),
            adapters::mail_index(index),
            adapters::operation_log(profile),
        )
        .rename(&account_id, folder, &name)
    })
    .await
    .map_err(background_task_failed)??;

    drop(held);
    Ok(())
}

/// Deletes one of an account's folders, on its server and then here.
#[tauri::command]
pub async fn delete_folder(
    state: State<'_, AppState>,
    account_id: String,
    folder_id: String,
) -> Result<(), CommandError> {
    let folder = folder_of(&folder_id)?;
    let profile = state.storage.profile()?;
    let index = state.storage.index_holding_folder(folder.get())?;
    let credentials = state.credentials.sharing(state.secrets.clone());
    let runtime = tauri::async_runtime::handle().inner().clone();
    let held = holding(&state, &account_id).await?;

    let deleting = account_id.clone();
    let outcome = tauri::async_runtime::spawn_blocking(move || {
        ArrangeFolders::new(
            adapters::accounts(profile.clone()),
            credentials,
            crate::bootstrap::mailbox_servers(runtime),
            adapters::mail_index(index),
            adapters::operation_log(profile),
        )
        .delete(&deleting, folder)
    })
    .await
    .map_err(background_task_failed)?;
    drop(held);

    // A deletion held back by a message still leaving the folder has told that message to go at
    // the next push, and this is the push: the queue hears of it as of anything written down.
    if let Some(pushes) = state.pushes.get() {
        pushes.please_push(&account_id);
    }

    outcome.map_err(CommandError::from)
}

/// Holds the account while one of its folders changes, as a change on its way to the server does.
///
/// A pass that listed the folders before the change and wrote them down after it would undo the
/// change here: a folder renamed would go and come back as another, one made would go, and one
/// deleted would come back. So the change waits for whatever reads the account, and nothing reads
/// it until the change is written down. A push is never turned away, so this answers only were
/// that rule to change.
async fn holding(state: &State<'_, AppState>, account_id: &str) -> Result<Claim, CommandError> {
    state
        .in_flight
        .claim_waiting(account_id, Why::Push)
        .await
        .ok_or_else(|| {
            CommandError::new(
                ErrorCode::AlreadyReading,
                "That account is being read right now.",
            )
        })
}

fn background_task_failed(_error: tauri::Error) -> CommandError {
    CommandError::new(ErrorCode::Internal, "A background task did not finish.")
}
