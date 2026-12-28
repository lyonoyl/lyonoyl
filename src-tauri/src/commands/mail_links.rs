//! `mailto:` links: the ones the system hands over, the ones followed in a message, and whether the
//! system hands them here.

use std::sync::{Mutex, PoisonError};

use base64::Engine;
use serde::Serialize;
use tauri::State;
use ts_rs::TS;

use lyonoyl_domain::mail_link::MailLink;

use crate::application::mail_links::{
    MailLinksShown, MailLinksTaken, OfferMailLinks, ShowMailLinks, TakeMailLinks,
};
use crate::bootstrap::adapters;
use crate::commands::error::{CommandError, ErrorCode};
use crate::infrastructure::desktop::mail_links::ascii_address;
use crate::ports::mail_links::MailLinksHandler;
use crate::AppState;

/// The new message a mail link asks for, for the composer to open with.
///
/// Text for the composer's fields, to be edited and never drawn as markup, and nothing is sent
/// until the person sends it. Every address has its domain in ASCII, so one drawn to look like
/// another reads as what it is.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../src/shared/ipc/generated/")]
pub struct MailLinkDto {
    pub to: Vec<String>,
    pub cc: Vec<String>,
    pub bcc: Vec<String>,
    pub subject: String,
    pub body: String,
}

impl From<&MailLink> for MailLinkDto {
    fn from(link: &MailLink) -> Self {
        let written = |addresses: &[String]| {
            addresses
                .iter()
                .filter_map(|address| ascii_address(address))
                .collect()
        };

        Self {
            to: written(link.to()),
            cc: written(link.cc()),
            bcc: written(link.bcc()),
            subject: link.subject().to_owned(),
            body: link.body().to_owned(),
        }
    }
}

/// The event the window hears when the system hands over a mail link. It carries nothing: the
/// window takes the link with [`take_arrived_mail_link`].
pub const MAIL_LINK_ARRIVED: &str = "mail-link:arrived";

/// The link the system handed over last, kept until the window takes it.
///
/// Kept rather than only announced: the system hands a link to an application it is starting
/// before the window is there to hear anything, and a window still welcoming somebody takes it once
/// there is an account to write from. One, the latest: the message opened is the one for the link
/// followed last.
pub struct ArrivedMailLink(Mutex<Option<MailLinkDto>>);

impl ArrivedMailLink {
    pub const fn new() -> Self {
        Self(Mutex::new(None))
    }

    /// Keeps what was handed over, when it is a mail link. Anything else—an argument meant for
    /// something else, a file the system asks to have opened—is passed over.
    pub fn keep(&self, written: &str) -> bool {
        let Ok(link) = MailLink::parse(written) else {
            return false;
        };

        *self.0.lock().unwrap_or_else(PoisonError::into_inner) = Some((&link).into());
        true
    }

    pub fn take(&self) -> Option<MailLinkDto> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner).take()
    }
}

static ARRIVED: ArrivedMailLink = ArrivedMailLink::new();

/// Takes what the system handed over, when it is a mail link: kept for the window, and the window
/// told.
pub fn arrived(app: &tauri::AppHandle, written: &str) {
    use tauri::Emitter;

    if ARRIVED.keep(written) {
        let _ = app.emit(MAIL_LINK_ARRIVED, ());
    }
}

/// The link the system handed over and no message was opened for yet, taken once.
#[tauri::command]
pub fn take_arrived_mail_link() -> Option<MailLinkDto> {
    ARRIVED.take()
}

/// The new message a mail link in the open message asks for.
///
/// Found by the name the link is known by, as a link to open is: the window is never handed an
/// address to send back, and a name that does not belong to the message being read writes nothing.
#[tauri::command]
pub fn write_from_link(
    state: State<'_, AppState>,
    name: String,
) -> Result<MailLinkDto, CommandError> {
    let Some(link) = state.bodies.link(&name) else {
        return Err(CommandError::new(
            ErrorCode::InvalidRequest,
            "That link does not belong to the message being read.",
        ));
    };

    let asked = MailLink::parse(&link.url).map_err(|_| {
        CommandError::new(
            ErrorCode::InvalidRequest,
            "That link does not ask for a message.",
        )
    })?;

    Ok((&asked).into())
}

/// Which application opens mail links, as the settings show it.
#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../src/shared/ipc/generated/")]
pub struct MailLinksShownDto {
    pub opened_by: MailLinksHandlerDto,
    /// Whether this copy can ask to be the one, which is whether the settings offer it.
    pub can_take: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(tag = "kind", rename_all = "camelCase")]
#[ts(export, export_to = "../../src/shared/ipc/generated/")]
pub enum MailLinksHandlerDto {
    Here,
    /// Another application: its name as the system gives it, and its icon as an address the window
    /// can draw, where the system gives one.
    Elsewhere {
        name: Option<String>,
        icon: Option<String>,
    },
    Nobody,
    /// The system did not say.
    Unknown,
}

/// The longest application name shown, in characters.
const LONGEST_NAME: usize = 80;

impl From<MailLinksShown> for MailLinksShownDto {
    fn from(shown: MailLinksShown) -> Self {
        let opened_by = match shown.handler {
            Some(MailLinksHandler::Here) => MailLinksHandlerDto::Here,
            Some(MailLinksHandler::Elsewhere { name, icon }) => MailLinksHandlerDto::Elsewhere {
                name: name.and_then(|name| shown_name(&name)),
                icon: icon.map(|icon| {
                    format!(
                        "data:{};base64,{}",
                        icon.media_type,
                        base64::engine::general_purpose::STANDARD.encode(icon.bytes)
                    )
                }),
            },
            Some(MailLinksHandler::Nobody) => MailLinksHandlerDto::Nobody,
            None => MailLinksHandlerDto::Unknown,
        };

        Self {
            opened_by,
            can_take: shown.can_take,
        }
    }
}

/// An application's name as a line of the settings can hold it: on one line, with no mark that
/// reverses the text around it, and no longer than [`LONGEST_NAME`]. Any application can write
/// its own name.
fn shown_name(name: &str) -> Option<String> {
    let kept: String = name
        .chars()
        .filter(|&c| !c.is_control() && !lyonoyl_domain::attachment::reorders_text(c))
        .take(LONGEST_NAME)
        .collect();
    let kept = kept.trim();

    (!kept.is_empty()).then(|| kept.to_owned())
}

/// Reads which application opens mail links, from the system, every time the settings ask.
#[tauri::command]
pub async fn mail_links_shown() -> Result<MailLinksShownDto, CommandError> {
    let shown = tauri::async_runtime::spawn_blocking(|| {
        ShowMailLinks::new(adapters::mail_links(), adapters::takes_mail_links()).execute()
    })
    .await
    .map_err(|_| CommandError::new(ErrorCode::Internal, "A background task failed."))?;

    Ok(shown.into())
}

/// Whether the corner of the window offers to open mail links here.
#[tauri::command]
pub async fn mail_links_offered(state: State<'_, AppState>) -> Result<bool, CommandError> {
    let pool = state.storage.profile()?;
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |since| {
            i64::try_from(since.as_secs()).unwrap_or(i64::MAX)
        });

    let offered = tauri::async_runtime::spawn_blocking(move || {
        OfferMailLinks::new(
            adapters::mail_links(),
            adapters::preferences(pool.clone()),
            adapters::accounts(pool),
            adapters::takes_mail_links(),
        )
        .execute(now)
    })
    .await
    .map_err(|_| CommandError::new(ErrorCode::Internal, "A background task failed."))??;

    Ok(offered)
}

/// What asking for mail links came to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../src/shared/ipc/generated/")]
pub enum MailLinksTakenDto {
    Done,
    /// The system's own page is open, and the person chooses there.
    AskedTheSystem,
    Refused,
}

impl From<MailLinksTaken> for MailLinksTakenDto {
    fn from(taken: MailLinksTaken) -> Self {
        match taken {
            MailLinksTaken::Done => Self::Done,
            MailLinksTaken::AskedTheSystem => Self::AskedTheSystem,
            MailLinksTaken::Refused => Self::Refused,
        }
    }
}

/// Asks the system to hand mail links to this application, and answers the corner's offer.
#[tauri::command]
pub async fn take_mail_links(
    state: State<'_, AppState>,
) -> Result<MailLinksTakenDto, CommandError> {
    let pool = state.storage.profile()?;

    let taken = tauri::async_runtime::spawn_blocking(move || {
        TakeMailLinks::new(
            adapters::mail_links(),
            adapters::preferences(pool),
            adapters::takes_mail_links(),
        )
        .execute()
    })
    .await
    .map_err(|_| CommandError::new(ErrorCode::Internal, "A background task failed."))??;

    Ok(taken.into())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ports::mail_links::HandlerIcon;

    #[test]
    fn a_link_the_system_hands_over_is_kept_until_it_is_taken_once() {
        let arrived = ArrivedMailLink::new();

        assert!(arrived.keep("mailto:zeta@example.com?subject=Hello"));
        assert!(!arrived.keep("/Applications/Lyonoyl Mail.app"));

        let taken = arrived.take().expect("the link");
        assert_eq!(taken.to, ["zeta@example.com"]);
        assert_eq!(taken.subject, "Hello");
        assert_eq!(arrived.take(), None);
    }

    #[test]
    fn the_link_followed_last_is_the_one_kept() {
        let arrived = ArrivedMailLink::new();

        arrived.keep("mailto:zeta@example.com");
        arrived.keep("mailto:kappa@example.net");

        assert_eq!(arrived.take().expect("a link").to, ["kappa@example.net"]);
    }

    #[test]
    fn every_address_travels_with_its_domain_in_ascii() {
        let link = MailLink::parse(
            "mailto:zeta@пример.example?cc=kappa@example.net&bcc=sigma@exаmple.org",
        )
        .expect("a mail link");
        let written = MailLinkDto::from(&link);

        assert_eq!(written.to, ["zeta@xn--e1afmkfd.example"]);
        assert_eq!(written.cc, ["kappa@example.net"]);
        assert_eq!(written.bcc, ["sigma@xn--exmple-4nf.org"]);
    }

    #[test]
    fn an_application_is_named_on_one_line_with_nothing_reversing_it() {
        assert_eq!(
            shown_name("Some\u{202E}liaM\nMail ").as_deref(),
            Some("SomeliaMMail")
        );
        assert_eq!(
            shown_name(&"m".repeat(LONGEST_NAME + 5)).map(|name| name.chars().count()),
            Some(LONGEST_NAME)
        );
        assert_eq!(shown_name("\u{202E}\u{2066}"), None);
    }

    #[test]
    fn the_settings_get_the_icon_as_an_address_the_window_draws() {
        let shown = MailLinksShownDto::from(MailLinksShown {
            handler: Some(MailLinksHandler::Elsewhere {
                name: Some("Some Mail".to_owned()),
                icon: Some(HandlerIcon {
                    media_type: "image/tiff",
                    bytes: vec![1, 2, 3],
                }),
            }),
            can_take: true,
        });

        assert_eq!(
            serde_json::to_value(&shown).expect("serializes"),
            serde_json::json!({
                "openedBy": {
                    "kind": "elsewhere",
                    "name": "Some Mail",
                    "icon": "data:image/tiff;base64,AQID",
                },
                "canTake": true,
            })
        );
    }

    #[test]
    fn a_system_that_does_not_say_travels_as_unknown() {
        let shown = MailLinksShownDto::from(MailLinksShown {
            handler: None,
            can_take: false,
        });

        assert_eq!(shown.opened_by, MailLinksHandlerDto::Unknown);
        assert_eq!(
            serde_json::to_value(MailLinksTakenDto::AskedTheSystem).expect("serializes"),
            "askedTheSystem"
        );
    }
}
