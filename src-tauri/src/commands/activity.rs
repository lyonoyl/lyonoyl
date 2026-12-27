//! One line about the whole workspace: is the mail current, and did what was asked for land.

use serde::Serialize;
use tauri::State;
use ts_rs::TS;

use crate::commands::error::{CommandError, ErrorCode};
use crate::commands::sign_in::SignInDto;
use crate::ports::activity::WhyItStopped;
use crate::read_model::activity::{ActivityReadModel, NotUpdating};
use crate::AppState;

/// Why passes are not finishing, in the terms a person can act on.
#[derive(Debug, Clone, Copy, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../src/shared/ipc/generated/")]
pub enum WhyItStoppedDto {
    Offline,
    SignIn,
    Storage,
    Other,
}

impl From<WhyItStopped> for WhyItStoppedDto {
    fn from(why: WhyItStopped) -> Self {
        match why {
            WhyItStopped::Offline => Self::Offline,
            WhyItStopped::SignIn => Self::SignIn,
            WhyItStopped::Storage => Self::Storage,
            WhyItStopped::Other => Self::Other,
        }
    }
}

/// An account that is not updating, as the line says which when it is pressed.
#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../src/shared/ipc/generated/")]
pub struct NotUpdatingDto {
    pub account_id: String,
    pub email: String,
    /// How it signs in: what signing it in again asks of the person.
    pub signs_in: SignInDto,
    /// Why its last pass did not finish. Absent when none failed and it is only late.
    pub why: Option<WhyItStoppedDto>,
    /// Unix seconds of its last pass that finished, absent before one ever has.
    #[ts(type = "number | null")]
    pub last_success_at: Option<i64>,
}

impl From<NotUpdating> for NotUpdatingDto {
    fn from(account: NotUpdating) -> Self {
        Self {
            account_id: account.account_id,
            email: account.email,
            signs_in: account.signs_in.into(),
            why: account.why.map(WhyItStoppedDto::from),
            last_success_at: account.last_success_at,
        }
    }
}

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../src/shared/ipc/generated/")]
pub struct HowThingsAreDto {
    /// Unix seconds. Declared as a number rather than a big integer: seconds fit a JavaScript
    /// number exactly.
    #[ts(type = "number | null")]
    pub last_success_at: Option<i64>,
    /// Present only while no account is finishing a pass: one signed-out account among four does
    /// not make the mail on screen stale.
    pub stopped_by: Option<WhyItStoppedDto>,
    /// The accounts not updating, in the order of their addresses.
    pub not_updating: Vec<NotUpdatingDto>,
    /// Instructions no server has taken yet, and late: tried at least once, or waiting longer than
    /// a push and a round take. One on its way as usual is not counted.
    pub waiting: u32,
    /// Messages somebody pressed send on that no server has taken yet, counted the same way.
    pub sending: u32,
    /// Instructions that stopped and are waiting for a person.
    pub stopped: u32,
    /// Messages somebody pressed send on that are back in the drafts, because the outbox will not
    /// try them again. A server would not take them, would not let the account sign in, or could
    /// not be reached on any of the outbox's tries; or nobody knows whether one has them, because
    /// the conversation ended after the message was handed over or a round took them and never
    /// wrote down what became of them. Each counted for as long as the draft it came back as is
    /// there, and not once that draft is sent again or thrown away.
    pub came_back: u32,
}

/// What a person asked to be read from a server, and how far it has got.
///
/// Only what a person asked for: the refresh button, or the first read of an account just added.
/// A round on the timer, a server saying something arrived and a change on its way to the server
/// are all silent, because nobody is waiting on them.
///
/// Its own command, and deliberately cheap: it reads a number held in memory and asks no database
/// anything. `how_things_are` walks several tables, so it is asked twice a minute — and a round
/// lasts a few seconds, so a line that waited for it would miss every round there was. That is
/// what the progress line did: it showed nothing, because it was never looking when anything was
/// happening.
///
/// Counts and nothing else. Which mailboxes those are is not the window's business and would be a
/// list of somebody's addresses crossing the boundary for a line that shows a number.
#[tauri::command]
pub async fn what_is_being_read(state: State<'_, AppState>) -> Result<BeingReadDto, CommandError> {
    let mailboxes = state.in_flight.how_far();
    let along = state.how_far.along(mailboxes.done, mailboxes.asked);

    Ok(BeingReadDto {
        done: along.mailboxes_done,
        asked: along.mailboxes,
        through: along.through,
        of: along.of,
    })
}

/// How far the reading happening right now has got.
#[derive(Debug, Clone, Copy, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../src/shared/ipc/generated/")]
pub struct BeingReadDto {
    /// Mailboxes finished.
    pub done: u32,
    /// Mailboxes this burst of reading was asked for. Nought when nothing is being read.
    pub asked: u32,
    /// How far through the whole burst the reading has got, and out of what.
    ///
    /// The bar moves by these rather than by mailboxes: nine mailboxes read at once start and
    /// finish together, so counted by mailbox a bar is empty for most of a round and then full.
    /// A folder finishes every few hundred milliseconds, all round long, and each mailbox counts
    /// for the same share of the whole however many folders it happens to hold.
    pub through: u32,
    pub of: u32,
}

#[tauri::command]
pub async fn how_things_are(state: State<'_, AppState>) -> Result<HowThingsAreDto, CommandError> {
    let profile = state.storage.profile()?;
    // Three rounds back, once the rounds have run that long with the machine awake throughout.
    let late_before = crate::infrastructure::rounds::awake::awake().late_before();

    let how = tauri::async_runtime::spawn_blocking(move || {
        ActivityReadModel::new(profile)
            .late_before(late_before)
            .how_things_are()
    })
    .await
    .map_err(|_| CommandError::new(ErrorCode::Internal, "A background task failed."))??;

    Ok(HowThingsAreDto {
        last_success_at: how.last_success_at,
        stopped_by: how.stopped_by.map(WhyItStoppedDto::from),
        not_updating: how.not_updating.into_iter().map(Into::into).collect(),
        waiting: how.waiting,
        sending: how.sending,
        stopped: how.stopped,
        came_back: how.came_back,
    })
}

#[cfg(test)]
mod tests {
    use lyonoyl_domain::sign_in::SignIn;

    use super::NotUpdatingDto;
    use crate::ports::activity::WhyItStopped;
    use crate::read_model::activity::NotUpdating;

    #[test]
    fn a_mailbox_not_updating_crosses_whole_under_the_names_the_window_reads() {
        let crossed = NotUpdatingDto::from(NotUpdating {
            account_id: "acc-1".to_owned(),
            email: "zeta@example.com".to_owned(),
            signs_in: SignIn::Google,
            why: Some(WhyItStopped::SignIn),
            last_success_at: Some(1_700_000_000),
        });

        assert_eq!(
            serde_json::to_value(&crossed).expect("the answer is written as JSON"),
            serde_json::json!({
                "accountId": "acc-1",
                "email": "zeta@example.com",
                "signsIn": "google",
                "why": "signIn",
                "lastSuccessAt": 1_700_000_000,
            })
        );
    }

    #[test]
    fn a_mailbox_only_late_crosses_with_no_reason_and_one_never_updated_with_no_time() {
        // The window offers nothing to do for the first and says "not updated yet" for the second,
        // so an absence must cross as one rather than as a reason or a time of its own.
        let crossed = NotUpdatingDto::from(NotUpdating {
            account_id: "acc-2".to_owned(),
            email: "kappa@example.net".to_owned(),
            signs_in: SignIn::Password,
            why: None,
            last_success_at: None,
        });

        assert_eq!(
            serde_json::to_value(&crossed).expect("the answer is written as JSON"),
            serde_json::json!({
                "accountId": "acc-2",
                "email": "kappa@example.net",
                "signsIn": "password",
                "why": null,
                "lastSuccessAt": null,
            })
        );
    }
}
