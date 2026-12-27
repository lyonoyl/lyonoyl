use std::sync::Arc;

use tauri::State;

use serde::Serialize;
use ts_rs::TS;

use crate::application::error::UseCaseError;
use crate::application::sync::SyncAccount;
use crate::bootstrap::adapters;
use crate::commands::error::{CommandError, ErrorCode};
use crate::infrastructure::rounds::inbox_first::InboxFirst;
use crate::ports::account_sync::AccountChanged;
use crate::read_model::mailboxes::MailboxReadModel;
use crate::AppState;

/// What one pass over one account brought in.
#[derive(Debug, Clone, Default, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../src/shared/ipc/generated/")]
pub struct SyncReportDto {
    pub folders: u32,
    /// Messages stored that were not there before, whether they are new or older than what was
    /// already read.
    pub arrived: u32,
    /// Folders that still have history below what has been read.
    pub folders_incomplete: u32,
    /// Folders whose pass failed. The rest of the account still synchronised.
    pub folders_failed: u32,
}

/// Reads one account: which mailboxes it has, then what is in each of them.
///
/// Reading only on the server: nothing is created, renamed, moved or deleted there. What changes
/// here is what the server already has: a folder it no longer lists goes, with its copies, and one
/// renamed elsewhere comes back under its new name.
#[tauri::command]
pub async fn sync_account(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    account_id: String,
) -> Result<SyncReportDto, CommandError> {
    let told_about = account_id.clone();
    let profile = state.storage.profile()?;
    // The account first, then its file. A pass belongs to one account and reads nothing of another,
    // which is what makes it able to name the file before opening it.
    let number = crate::read_model::mailboxes::index_id_of(&profile, &account_id)
        .map_err(CommandError::from)?
        .ok_or_else(|| {
            CommandError::new(
                ErrorCode::InvalidRequest,
                "That account is not on this device.",
            )
        })?;
    let index = state.storage.index_of_account(number)?;
    let runtime = tauri::async_runtime::handle().inner().clone();

    // Held for the whole pass, so a round coming round does not open a second connection to the
    // same server.
    //
    // Background work holding the account is waited for; another read a person asked for is
    // said so, rather than answered with a report of nothing. Those two look the same to a caller
    // — a pass that found no folders and a pass that never ran — and the caller acts on it: the
    // sidebar records the account as asked and does not ask again for the rest of the session, so
    // a refusal answered as nothing would leave an account empty until the application restarts.
    // Counted from now rather than from its turn: the window asks about every mailbox it reads at
    // once, and a total counted as each was let in read three of four, then five of nine.
    let asked = state.in_flight.ask(&account_id);
    let asked_at = std::time::Instant::now();

    // Waits its turn where the window has asked about more mailboxes than may talk to a server at
    // once. Held for the whole pass, and the same width a background round uses: a window that
    // asks about a hundred accounts has asked for a hundred connections unless something here
    // says otherwise. Waiting is not refusing — every account asked for is read, in turn.
    let _turn = state
        .reading_at_once
        .clone()
        .acquire_owned()
        .await
        .map_err(|_| CommandError::new(ErrorCode::Internal, "Reading was shut down."))?;

    // A round, a watcher or a push holding the account is waited for rather than answered with
    // "being read": all three are silent, and a refresh turned away by work nobody can see is a
    // button that does nothing. Only a read a person already asked for answers for this one.
    let Some(claim) = state
        .in_flight
        .claim_waiting(
            &account_id,
            crate::infrastructure::rounds::schedule::Why::Person,
        )
        .await
    else {
        return Err(CommandError::new(
            ErrorCode::AlreadyReading,
            "That account is being read right now.",
        ));
    };
    // Its turn has come, and the claim counts it from here.
    drop(asked);

    // The same held passwords the background rounds use: the store is asked once per
    // account per run, not once per pass.
    let state_credentials = state.credentials.sharing(state.secrets.clone());

    let how_far = state.how_far.clone();
    // What the conversations opened beside this pass's own take their places from: the same
    // places this pass waited its turn for, taken only where one is free.
    let room = state.reading_at_once.clone();
    // The window hears of the inbox the moment it is written down, and of the rest when the pass
    // ends. A pass reads the inbox first and the rest after it — every other folder, its older mail
    // and its messages read whole — and over a server slow to answer each command the rest takes
    // seconds more: told only at the end, the person who has just added the mailbox watches it read
    // folders while its inbox is there to be shown.
    let told = Arc::new(InboxFirst::telling(Arc::new({
        let window = app.clone();
        move |account_id: &str, changed: AccountChanged| {
            crate::bootstrap::mail_changed(
                &window,
                account_id,
                changed.arrived,
                changed.updated,
                changed.removed,
            );
        }
    })));
    let telling = Arc::clone(&told);

    let pass = tauri::async_runtime::spawn_blocking(move || {
        let claim = claim;
        let written_to = profile.clone();

        let number = MailboxReadModel::new(profile.clone(), index.clone())
            .index_id_of(&account_id)?
            .ok_or_else(|| {
                CommandError::new(
                    ErrorCode::InvalidRequest,
                    "That account is not on this device.",
                )
            })?;

        // Its end written down the way a round writes down its own, so the foot of the window counts
        // the account as current, or as not updating, whichever kind of pass read it last.
        let sealing = match adapters::message_key(&state_credentials) {
            Ok(sealing) => sealing,
            Err(_) => {
                crate::bootstrap::workspace_sync::a_pass_ended(
                    &written_to,
                    &account_id,
                    Err(&UseCaseError::StorageUnavailable),
                );
                return Err(CommandError::new(
                    ErrorCode::Internal,
                    "The mail key is unavailable.",
                ));
            }
        };

        let pass = SyncAccount::new(
            adapters::accounts(profile.clone()),
            &state_credentials,
            crate::bootstrap::mail_servers_for_a_refresh(runtime, room),
            adapters::mail_index(index.clone()),
            adapters::operation_log(profile),
            adapters::message_bodies(index, sealing),
            (&how_far, &*telling),
        )
        .execute(&account_id, number);
        // How the sign-in went, for the timer: a password that works lifts a refusal, and one the
        // server refused is left for a while.
        claim.ended(
            pass.as_ref()
                .map(|_| ())
                .map_err(crate::bootstrap::workspace_sync::for_the_schedule),
        );
        crate::bootstrap::workspace_sync::a_pass_ended(
            &written_to,
            &account_id,
            pass.as_ref().map(|_| ()),
        );
        pass.map_err(CommandError::from)
    })
    .await
    .map_err(|_| CommandError::new(ErrorCode::Internal, "A background task failed."))??;

    // What it cost, written down the same way a round writes it. Without this a pass somebody
    // asked for — the refresh button, or the sidebar asking about an account with no folders —
    // left no trace at all, and the journal answered "why is this slow" about only some of them.
    crate::infrastructure::journal::wrote_down_a_pass(&pass, asked_at.elapsed());

    // Said the same way a background round says it. Without this, a pass somebody asked for
    // changed the mail and only the pane that asked knew: the account's folders appeared in the
    // sidebar and the list beside it went on showing what it had — including nothing at all,
    // which is what an account looks like for the minute after it is added.
    // What the pass let go -- instructions that were waiting for exactly this read -- goes to the
    // server now, the way a round sends it on after its own pass. Left for the next round, a way
    // back already shown as done waits minutes for what a push tells the server in a second.
    if pass.operations_found > 0 {
        if let Some(pushes) = state.pushes.get() {
            pushes.please_push(&told_about);
        }
    }

    // Through the function a round says it with, so the window reads again and the number on the
    // icon is redrawn with it: told only to the window, the list showed the new mail and the icon
    // kept the old count. What the inbox brought was said when it was written down, so this is the
    // rest of it, counted as a round counts it: a folder made or taken away, or a message read
    // whole or forgotten, changes the window as much as mail does, and nothing after this pass
    // would say so.
    let rest = told.rest_of(pass.changed());
    if rest.is_anything() {
        crate::bootstrap::mail_changed(&app, &told_about, rest.arrived, rest.updated, rest.removed);
    }

    Ok(SyncReportDto {
        folders: pass.folders,
        arrived: pass.arrived,
        folders_failed: pass.folders_failed,
        folders_incomplete: pass.folders_incomplete,
    })
}
