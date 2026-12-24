//! Printing the message being read: the system's dialog, over the body the reader holds.
//!
//! The window sends back the name the body is held under, never the body, and the words it shows
//! above the message, which are printed above it as they are.

use serde::Deserialize;
use tauri::{AppHandle, State};
use ts_rs::TS;

use crate::application::print_message::PrintMessage;
use crate::bootstrap::adapters;
use crate::commands::error::{CommandError, ErrorCode};
use crate::ports::printing::{Direction, Heading, HeadingRow, PrintError};
use crate::AppState;

/// The lines printed above a message, as the reader shows them: its subject, then a label and its
/// value for each line, in the window's language.
#[derive(Debug, Clone, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../src/shared/ipc/generated/")]
pub struct PrintHeadingDto {
    pub title: String,
    pub rows: Vec<PrintRowDto>,
    /// Whether the window's language is written from right to left.
    pub right_to_left: bool,
    /// The window's language, as its tag.
    pub language: String,
}

/// One line above a printed message: what it is, and what it says.
#[derive(Debug, Clone, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../src/shared/ipc/generated/")]
pub struct PrintRowDto {
    pub label: String,
    pub value: String,
}

impl From<PrintHeadingDto> for Heading {
    fn from(heading: PrintHeadingDto) -> Self {
        Self {
            title: heading.title,
            rows: heading
                .rows
                .into_iter()
                .map(|row| HeadingRow {
                    label: row.label,
                    value: row.value,
                })
                .collect(),
            direction: if heading.right_to_left {
                Direction::RightToLeft
            } else {
                Direction::LeftToRight
            },
            language: heading.language,
        }
    }
}

/// Opens the system's dialog for printing the body held under `body`, headed by `heading`.
///
/// Returns once the dialog is on its way: what the person does in it is the system's.
#[tauri::command]
pub async fn print_message(
    state: State<'_, AppState>,
    app: AppHandle,
    body: String,
    heading: PrintHeadingDto,
) -> Result<(), CommandError> {
    let bodies = state.bodies.clone();
    let heading = Heading::from(heading);

    // On a blocking thread: the window a page is printed from is made on the event loop, and the
    // thread that waits for it must not be the one holding the loop.
    tauri::async_runtime::spawn_blocking(move || {
        PrintMessage::new(bodies.clone(), adapters::printer(app, bodies))
            .execute(&body, &heading)
            .map_err(failed)
    })
    .await
    .map_err(|_| CommandError::new(ErrorCode::Internal, "A background task failed."))?
}

fn failed(error: PrintError) -> CommandError {
    let code = match error {
        PrintError::NotAHeading | PrintError::NotHeld => ErrorCode::InvalidRequest,
        PrintError::Busy | PrintError::NotStarted => ErrorCode::Internal,
    };

    CommandError::new(code, error.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_heading_reaches_the_core_as_the_window_wrote_it() {
        let heading = Heading::from(PrintHeadingDto {
            title: "Quarterly report".into(),
            rows: vec![PrintRowDto {
                label: "From".into(),
                value: "Zeta Quorin <zeta@example.com>".into(),
            }],
            right_to_left: true,
            language: "ar".into(),
        });

        assert_eq!(heading.title, "Quarterly report");
        assert_eq!(heading.rows.len(), 1);
        assert_eq!(heading.rows[0].label, "From");
        assert_eq!(heading.rows[0].value, "Zeta Quorin <zeta@example.com>");
        assert_eq!(heading.direction, Direction::RightToLeft);
        assert_eq!(heading.language, "ar");
    }

    #[test]
    fn the_window_is_told_which_kind_of_failure_it_was() {
        assert_eq!(
            failed(PrintError::NotAHeading).code,
            ErrorCode::InvalidRequest
        );
        assert_eq!(failed(PrintError::NotHeld).code, ErrorCode::InvalidRequest);
        assert_eq!(failed(PrintError::Busy).code, ErrorCode::Internal);
        assert_eq!(failed(PrintError::NotStarted).code, ErrorCode::Internal);
    }
}
