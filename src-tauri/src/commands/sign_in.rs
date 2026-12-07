//! Signing an account in through the person's browser: adding one that way, signing one in again,
//! and stopping a sign-in the person gave up on.

use serde::{Deserialize, Serialize};
use tauri::State;
use ts_rs::TS;

use crate::application::error::UseCaseError;
use crate::application::sign_in::SignInAccount;
use crate::bootstrap::adapters;
use crate::commands::accounts::{background_task_failed, new_account_id, passwords};
use crate::commands::error::CommandError;
use crate::commands::workspace::MailAccountSummaryDto;
use crate::AppState;
use lyonoyl_domain::account::MailAccount;
use lyonoyl_domain::sign_in::SignIn;

/// How an account signs in: with a password it keeps, or through the person's browser, on a
/// provider's own page.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../src/shared/ipc/generated/")]
pub enum SignInDto {
    Password,
    Google,
}

impl From<SignIn> for SignInDto {
    fn from(sign_in: SignIn) -> Self {
        match sign_in {
            SignIn::Password => Self::Password,
            SignIn::Google => Self::Google,
        }
    }
}

impl From<SignInDto> for SignIn {
    fn from(sign_in: SignInDto) -> Self {
        match sign_in {
            SignInDto::Password => Self::Password,
            SignInDto::Google => Self::Google,
        }
    }
}

/// The ways of signing in through the browser this build was made with. A build made without what
/// they need has none, and the window offers the form alone.
#[tauri::command]
pub fn sign_in_offered(state: State<'_, AppState>) -> Vec<SignInDto> {
    state
        .signing_in
        .offered()
        .into_iter()
        .map(SignInDto::from)
        .collect()
}

/// Adds the account a person signs in to through their browser, on the page of `way`.
///
/// Answers once the browser is back and the account is kept, or once the sign-in is stopped.
/// `words` is what the browser is left showing, in the person's language: the core writes no
/// sentence for a person.
#[tauri::command]
pub async fn add_signed_in_account(
    way: SignInDto,
    words: String,
    app: tauri::AppHandle,
    state: State<'_, AppState>,
) -> Result<MailAccountSummaryDto, CommandError> {
    let pool = state.storage.profile()?;
    let secrets = passwords(&state.credentials, &state.secrets);
    let runtime = tauri::async_runtime::handle().inner().clone();
    let services = state.signing_in.services();
    let browser = state.signing_in.browser();
    let stop = state.signing_in.begin();
    let id = new_account_id();

    let added = tauri::async_runtime::spawn_blocking(move || {
        SignInAccount::new(
            adapters::accounts(pool),
            secrets,
            crate::bootstrap::mail_servers(runtime),
            services,
            browser,
        )
        .add(way.into(), id, &words, &stop)
    })
    .await
    .map_err(background_task_failed)?;

    let account = back_from_the_browser(&app, added)?;

    // Read by the sidebar, as an account added with a password is: it asks for the first read of
    // every account with no folders the moment it sees one.
    Ok(MailAccountSummaryDto::of(
        account.summary(),
        account.submission().is_some(),
    ))
}

/// Signs an account in again through the browser, the way it signs in, in place of a grant its
/// provider no longer accepts.
#[tauri::command]
pub async fn sign_in_again(
    account_id: String,
    words: String,
    app: tauri::AppHandle,
    state: State<'_, AppState>,
) -> Result<MailAccountSummaryDto, CommandError> {
    let pool = state.storage.profile()?;
    let secrets = passwords(&state.credentials, &state.secrets);
    let runtime = tauri::async_runtime::handle().inner().clone();
    let services = state.signing_in.services();
    let browser = state.signing_in.browser();
    let stop = state.signing_in.begin();
    let signed_in = account_id.clone();

    let again = tauri::async_runtime::spawn_blocking(move || {
        SignInAccount::new(
            adapters::accounts(pool),
            secrets,
            crate::bootstrap::mail_servers(runtime),
            services,
            browser,
        )
        .again(&account_id, &words, &stop)
    })
    .await
    .map_err(background_task_failed)?;

    let account = back_from_the_browser(&app, again)?;

    // Signed in again: everything may ask the server again, where a refused sign-in had left the
    // account to the person.
    state.in_flight.refused().lift(&signed_in);

    Ok(MailAccountSummaryDto::of(
        account.summary(),
        account.submission().is_some(),
    ))
}

/// Stops waiting for the sign-in underway: the person closed the page, or gave up on it.
#[tauri::command]
pub fn stop_signing_in(state: State<'_, AppState>) {
    state.signing_in.stop();
}

/// Brings the window forward once the browser is done with: the person is there, and whatever came
/// of the sign-in is said here.
///
/// Not for a sign-in that was stopped. Either the person stopped it from the window, which is in
/// front already, or they started another, and the browser they are in is showing its page.
fn back_from_the_browser(
    app: &tauri::AppHandle,
    ended: Result<MailAccount, UseCaseError>,
) -> Result<MailAccount, UseCaseError> {
    if !matches!(ended, Err(UseCaseError::SignInStopped)) {
        crate::bootstrap::window::bring_forward(app);
    }
    ended
}
