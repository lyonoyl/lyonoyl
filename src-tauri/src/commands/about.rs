//! What the About panel says about this copy, and the project's pages it opens.
//!
//! The addresses are written here rather than handed over by the window, for the reason the support
//! page's is: a window that could name what to open is a window that could be asked to open
//! something else. They are the product's own and name nobody.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::commands::error::{CommandError, ErrorCode};
use crate::infrastructure::updates::asking_the_project::this_build_can_be_updated;

/// What the About panel says about this copy.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../src/shared/ipc/generated/")]
pub struct AboutDto {
    /// As three numbers, the way it was built.
    pub version: String,
    /// Whether this copy updates itself. A release does; a build from a plain checkout has no key to
    /// check an update's seal with, and is updated by building it again, so it offers no check.
    pub updates_itself: bool,
}

/// One of the project's pages the About panel opens.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../src/shared/ipc/generated/")]
pub enum ProjectPageDto {
    /// What changed in each version, opened at the one running.
    ReleaseNotes,
    /// The source code.
    Source,
    /// The ways to give to the project.
    Donate,
    /// Every package by other people the application is built with, under its license.
    Licenses,
    /// The terms it is offered under.
    Terms,
    /// The privacy policy.
    Privacy,
}

/// The project's site, which holds every page here but the source.
const SITE: &str = "https://lyonoyl.com";

/// Where the source code is.
const SOURCE: &str = "https://github.com/lyonoyl/lyonoyl";

/// Where a page is. The release notes are opened at the version running, under the heading the site
/// gives each version: `v` and its number.
fn address(page: ProjectPageDto, version: &str) -> String {
    match page {
        ProjectPageDto::ReleaseNotes => format!("{SITE}/release-notes#v{version}"),
        ProjectPageDto::Source => SOURCE.to_owned(),
        ProjectPageDto::Donate => format!("{SITE}/donate"),
        ProjectPageDto::Licenses => format!("{SITE}/licenses"),
        ProjectPageDto::Terms => format!("{SITE}/legal/terms/terms_of_service"),
        ProjectPageDto::Privacy => format!("{SITE}/legal/privacy/privacy_policy"),
    }
}

/// What the About panel says about this copy: its version, and whether it updates itself.
#[tauri::command]
pub fn about_this_copy(app: tauri::AppHandle) -> AboutDto {
    AboutDto {
        version: app.package_info().version.to_string(),
        updates_itself: this_build_can_be_updated(),
    }
}

/// Opens one of the project's pages in whatever the system uses to show a web page.
#[tauri::command]
pub fn open_the_project_page(
    app: tauri::AppHandle,
    page: ProjectPageDto,
) -> Result<(), CommandError> {
    use tauri_plugin_opener::OpenerExt;

    let version = app.package_info().version.to_string();
    app.opener()
        .open_url(address(page, &version), None::<&str>)
        .map_err(|_| {
            CommandError::new(
                ErrorCode::Internal,
                "The system would not open the project's page.",
            )
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_page_is_the_project_s_own_address() {
        // Written out rather than built the way the code builds them: the site serves each page at
        // exactly this address, and a typo here is a page that opens on nothing.
        let pages = [
            (ProjectPageDto::Source, "https://github.com/lyonoyl/lyonoyl"),
            (ProjectPageDto::Donate, "https://lyonoyl.com/donate"),
            (ProjectPageDto::Licenses, "https://lyonoyl.com/licenses"),
            (
                ProjectPageDto::Terms,
                "https://lyonoyl.com/legal/terms/terms_of_service",
            ),
            (
                ProjectPageDto::Privacy,
                "https://lyonoyl.com/legal/privacy/privacy_policy",
            ),
        ];
        for (page, expected) in pages {
            assert_eq!(address(page, "1.2.3"), expected, "{page:?}");
        }
    }

    #[test]
    fn the_release_notes_open_at_the_version_running() {
        assert_eq!(
            address(ProjectPageDto::ReleaseNotes, "1.2.3"),
            "https://lyonoyl.com/release-notes#v1.2.3"
        );
        assert_eq!(
            address(ProjectPageDto::ReleaseNotes, "2.0.0-beta.1"),
            "https://lyonoyl.com/release-notes#v2.0.0-beta.1"
        );
    }

    #[test]
    fn the_window_names_a_page_and_never_an_address() {
        let named: ProjectPageDto =
            serde_json::from_str("\"releaseNotes\"").expect("a page the window names is read");
        assert_eq!(named, ProjectPageDto::ReleaseNotes);
        for refused in [
            "\"https://example.com\"",
            "\"support\"",
            "\"laws\"",
            "\"ReleaseNotes\"",
            "\"\"",
            "null",
            "{\"source\":true}",
        ] {
            assert!(
                serde_json::from_str::<ProjectPageDto>(refused).is_err(),
                "{refused}"
            );
        }
    }

    #[test]
    fn the_window_reads_this_copy_in_its_own_words() {
        let about = AboutDto {
            version: "1.2.3".to_owned(),
            updates_itself: true,
        };
        assert_eq!(
            serde_json::to_value(&about).expect("what the window is told is written"),
            serde_json::json!({
                "version": "1.2.3",
                "updatesItself": true,
            })
        );
    }
}
