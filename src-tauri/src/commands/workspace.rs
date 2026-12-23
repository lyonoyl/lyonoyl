use serde::Serialize;
use tauri::State;
use ts_rs::TS;

use crate::application::workspace::{GetWorkspaceOverview, WorkspaceOverview};
use crate::bootstrap::adapters;
use crate::commands::error::{CommandError, ErrorCode};
use crate::commands::sign_in::SignInDto;
use crate::AppState;
use lyonoyl_domain::account::MailAccountSummary;

#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../src/shared/ipc/generated/")]
pub struct MailAccountSummaryDto {
    pub id: String,
    pub email: String,
    /// What the person calls the mailbox here. It stays on this device.
    pub display_name: String,
    /// What the messages written from it are signed with beside its address, when it has a name.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub sender_name: Option<String>,
    /// How it signs in: what the window offers when the server refuses it.
    pub signs_in: SignInDto,
    /// Whether a message can be written from it. An account is worth having for reading alone, and
    /// one nobody has given a sending server says so rather than swallowing what was written.
    pub can_send: bool,
    /// What the mailbox puts at the foot of the messages written from it, when it has anything.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub signature: Option<String>,
}

impl MailAccountSummaryDto {
    pub(crate) fn of(account: &MailAccountSummary, can_send: bool) -> Self {
        Self {
            id: account.id().to_owned(),
            email: account.email().to_owned(),
            display_name: account.display_name().to_owned(),
            sender_name: (!account.sender_name().is_empty())
                .then(|| account.sender_name().to_owned()),
            signs_in: account.sign_in().into(),
            can_send,
            signature: (!account.signature().is_empty())
                .then(|| account.signature().as_str().to_owned()),
        }
    }
}

#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../src/shared/ipc/generated/")]
pub struct WorkspaceOverviewDto {
    pub accounts: Vec<MailAccountSummaryDto>,
    pub is_local_first: bool,
}

impl From<WorkspaceOverview> for WorkspaceOverviewDto {
    fn from(overview: WorkspaceOverview) -> Self {
        Self {
            accounts: overview
                .accounts
                .iter()
                .map(|account| {
                    MailAccountSummaryDto::of(
                        account,
                        overview.able_to_send.iter().any(|id| id == account.id()),
                    )
                })
                .collect(),
            is_local_first: overview.is_local_first,
        }
    }
}

/// Reads the workspace overview.
///
/// A synchronous command runs on the main thread, where SQL would freeze the window, so the
/// blocking work goes to `spawn_blocking`.
#[tauri::command]
pub async fn get_workspace_overview(
    state: State<'_, AppState>,
) -> Result<WorkspaceOverviewDto, CommandError> {
    // The first thing the window asks for, so the first moment anything in it is running. What
    // stands between the window appearing and this is the window getting itself ready, and this
    // note is the only thing that bounds it.
    crate::infrastructure::journal::the_window_asked_first_at();

    let pool = state.storage.profile()?;

    let overview = tauri::async_runtime::spawn_blocking(move || {
        GetWorkspaceOverview::new(adapters::accounts(pool)).execute()
    })
    .await
    .map_err(|_| CommandError::new(ErrorCode::Internal, "A background task failed."))??;

    Ok(overview.into())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn work() -> MailAccountSummary {
        MailAccountSummary::new("acc-1", "zeta@example.com", "Work", "imap").expect("a mailbox")
    }

    #[test]
    fn a_mailbox_reaches_the_window_with_the_name_its_mail_is_signed_with_beside_the_one_it_is_shown_by(
    ) {
        let account = MailAccountSummaryDto::of(&work().with_sender_name("Zeta Quorin"), true);

        assert_eq!(account.display_name, "Work");
        assert_eq!(account.sender_name.as_deref(), Some("Zeta Quorin"));
    }

    #[test]
    fn a_mailbox_with_no_name_to_send_with_reaches_the_window_without_one() {
        let account = MailAccountSummaryDto::of(&work(), true);

        assert_eq!(account.sender_name, None);
    }
}
