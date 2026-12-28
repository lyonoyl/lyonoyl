//! Opening the body of a message.
//!
//! What crosses the boundary is an address, never the body: the frame fetches it from a scheme of
//! its own, under a policy of its own, and the window that holds IPC never parses a byte of it.

use serde::{Deserialize, Serialize};
use tauri::State;
use ts_rs::TS;

use crate::application::open_message::OpenMessage;
use crate::bootstrap::adapters;
use crate::commands::error::{CommandError, ErrorCode};
use crate::infrastructure::html::Sanitizer;
use crate::infrastructure::html::{self, serving};
use crate::ports::body::{BodyForm, Link, Pictures, Viewing};
use crate::read_model::mailboxes::MailboxReadModel;
use crate::read_model::message::MessageReadModel;
use crate::AppState;
use lyonoyl_domain::message::MessageId;

/// How the reader is looking at a message.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../src/shared/ipc/generated/")]
pub enum BodyFormDto {
    Sent,
    Text,
    Source,
}

impl From<BodyFormDto> for BodyForm {
    fn from(form: BodyFormDto) -> Self {
        match form {
            BodyFormDto::Sent => Self::Sent,
            BodyFormDto::Text => Self::Text,
            BodyFormDto::Source => Self::Source,
        }
    }
}

/// What the interface needs in order to show a body it is never given.
#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../src/shared/ipc/generated/")]
pub struct MessageBodyDto {
    /// The name this body is held under. What the window sends back to close it.
    pub name: String,
    /// Where the frame fetches it from. It answers until the window closes this body: when the
    /// message is left, or a redraw replaces it.
    pub url: String,
    /// `html`, `plainText`, or `nothing` when there was nothing that could be shown.
    pub kind: String,
    /// How many pictures the message wanted from elsewhere and did not get.
    ///
    /// A host that was unreachable or answered with something else. One of these may be there the
    /// next time somebody asks.
    pub remote_blocked: u32,
    /// How many pictures nobody can see the message wanted from elsewhere. They are fetched for
    /// nobody, asked for or not, and are in none of the other counts.
    pub remote_invisible: u32,
    /// How many are not shown here: a kind this build does not draw, or one too large to hold.
    ///
    /// Apart from the count above on purpose: asking again cannot help with one of these, and a
    /// notice that invites someone to try is a notice that wastes their time.
    pub remote_not_shown: u32,
    /// Asked for and did not arrive. Trying again is worth doing; for `remote_blocked` it is not.
    pub remote_not_had: u32,
    /// Whether what is shown is the beginning of the body rather than all of it.
    pub truncated: bool,
    /// The files the message carried beside its body.
    ///
    /// Names, sizes, whether each opens and whether it came whole, only. The bytes stay in the
    /// message until somebody asks to save or open one, and what is asked for is a position rather
    /// than a name: two files may share a name, and a message is free to give none.
    pub attachments: Vec<AttachedDto>,
}

/// A file a message carried.
///
/// Where it sits, what it is called, how large it is, whether it opens and whether it was damaged on
/// its way, and nothing more. Not the type the message declares for it: the window names a file's
/// kind by its name, which is what the system goes by once the file is saved, and a declared type
/// beside the name is the sender's claim handed to the one place that could repeat it. Whether it
/// opens is decided by the core, from its bytes, and crosses as that decision.
#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../src/shared/ipc/generated/")]
pub struct AttachedDto {
    /// Where it sits in the message, and what is sent back to save or open it.
    pub at: u32,
    /// Already made safe to show and to hand to a save panel — never the string the message
    /// carried.
    pub name: String,
    /// Bytes, as text: a file can be larger than a JavaScript number holds exactly.
    pub bytes: String,
    /// Whether pressing it opens it, because its bytes are a document of pages or a picture.
    /// Every other file is saved.
    pub opens: bool,
    /// Whether it was damaged on its way: opened or saved, it is what is left of it.
    pub damaged: bool,
}

impl AttachedDto {
    fn of(file: &crate::ports::body::Attached) -> Self {
        Self {
            at: file.at,
            name: file.name.clone(),
            bytes: file.bytes.to_string(),
            opens: file.opens,
            damaged: file.damaged,
        }
    }
}

/// `form` says what the reader is looking at: the message as sent, its text alone, or the message
/// itself. The last two are the way out when what was sent renders as almost nothing.
#[tauri::command]
pub async fn open_message_body(
    state: State<'_, AppState>,
    message_id: String,
    form: BodyFormDto,
    pictures: bool,
    background: Option<String>,
    foreground: Option<String>,
) -> Result<MessageBodyDto, CommandError> {
    // A string, like everywhere else a message identifier crosses: it is a 64-bit number, and a
    // 64-bit number does not survive a round trip through JSON.
    let message = message_id
        .parse::<u64>()
        .ok()
        .and_then(|value| MessageId::new(value).ok())
        .ok_or_else(|| {
            CommandError::new(ErrorCode::InvalidRequest, "Message identifier is invalid.")
        })?;

    // What the window is wearing, so a message that says nothing about colour can wear it too.
    // Refused unless both halves are plainly colours; refused, the message is shown on white,
    // which is what a message that says nothing about colour was written for anyway.
    let surface = background
        .zip(foreground)
        .and_then(|(background, foreground)| serving::Surface::of(&background, &foreground));

    let viewing = Viewing {
        form: BodyForm::from(form),
        pictures: match pictures {
            true => Pictures::Shown,
            false => Pictures::Blocked,
        },
    };
    // The same trust policy the mail transport uses, built the same way it builds it. One policy
    // per open rather than one for the application: two places make one each, and nothing shares
    // one between them.
    let road =
        std::sync::Arc::new(adapters::transport().map_err(|_| {
            CommandError::new(ErrorCode::Internal, "The trust policy is unavailable.")
        })?);
    let profile = state.storage.profile()?;
    let index = state.storage.index_holding_message(message.get())?;
    let credentials = state.credentials.sharing(state.secrets.clone());
    // The key the mail on this disk is kept under. Read here rather than inside the store so the
    // failure has somewhere to go: a device whose secret store cannot be reached cannot read its
    // own mail, and saying so is better than an empty message.
    let sealing = adapters::message_key(&state.secrets).map_err(|_| {
        CommandError::new(
            ErrorCode::CredentialsUnavailable,
            "The key this device keeps its mail under cannot be reached.",
        )
    })?;
    let held = state.bodies.clone();
    let runtime = tauri::async_runtime::handle().inner().clone();

    let rendered = tauri::async_runtime::spawn_blocking(move || {
        let Some(place) = MessageReadModel::new(index.clone())
            .where_to_read(message)
            .map_err(read_failed)?
        else {
            return Err(CommandError::new(
                ErrorCode::InvalidRequest,
                "That message is not in the index.",
            ));
        };

        // Refused before it is fetched rather than after it is in memory.
        if html::too_large_to_read(place.size) {
            return Err(CommandError::new(
                ErrorCode::InvalidRequest,
                "That message is larger than this build reads.",
            ));
        }

        let Some(account_id) = MailboxReadModel::new(profile.clone(), index.clone())
            .account_of(place.account)
            .map_err(read_failed)?
        else {
            return Err(CommandError::new(
                ErrorCode::InvalidRequest,
                "That message belongs to an account that is not here.",
            ));
        };

        let client = adapters::http_client(road);

        OpenMessage::new(
            adapters::accounts(profile),
            &credentials,
            crate::bootstrap::mail_servers(runtime.clone()),
            Sanitizer,
            adapters::remote_pictures(std::sync::Arc::new(client), runtime),
            adapters::message_bodies(index, sealing),
        )
        .execute(
            &account_id,
            message,
            &place.mailbox,
            place.uid_validity,
            place.uid,
            viewing,
        )
        .map_err(CommandError::from)
    })
    .await
    .map_err(|_| CommandError::new(ErrorCode::Internal, "A background task failed."))??;

    held_for_the_frame(&held, &rendered, surface.as_ref())
}

/// A body held for the frame that is about to ask for it, and for nothing else, and what the window
/// is told about it.
fn held_for_the_frame(
    held: &serving::BodyBeingRead,
    rendered: &crate::ports::body::RenderedBody,
    surface: Option<&serving::Surface>,
) -> Result<MessageBodyDto, CommandError> {
    let token = held.hold(rendered, surface).ok_or_else(|| {
        CommandError::new(
            ErrorCode::Internal,
            "This machine has no randomness to spare.",
        )
    })?;

    Ok(MessageBodyDto {
        name: token.clone(),
        url: serving::url_for(&token),
        kind: match rendered.kind {
            crate::ports::body::BodyKind::Html => "html",
            crate::ports::body::BodyKind::PlainText => "plainText",
            crate::ports::body::BodyKind::Nothing => "nothing",
            crate::ports::body::BodyKind::Busy => "busy",
        }
        .to_owned(),
        remote_blocked: rendered.remote_blocked,
        remote_invisible: rendered.remote_invisible,
        remote_not_shown: rendered.remote_not_shown,
        remote_not_had: rendered.remote_not_had,
        truncated: rendered.truncated,
        attachments: rendered.attachments.iter().map(AttachedDto::of).collect(),
    })
}

/// Opens the message a composer passes on in its own form, for the frame beneath what is being
/// written.
///
/// Drawn the way the reader draws a message, through the same sanitizer, the same scheme and the
/// same frame, from the message held under `token`, cut down to what draws it: its pictures drawn
/// inside it, and nothing from the web, which nobody has asked this message being written to load.
/// Closed by the name it answers with, as a message's body is.
#[tauri::command]
pub async fn open_original_body(
    state: State<'_, AppState>,
    token: String,
    background: Option<String>,
    foreground: Option<String>,
) -> Result<MessageBodyDto, CommandError> {
    let surface = background
        .zip(foreground)
        .and_then(|(background, foreground)| serving::Surface::of(&background, &foreground));
    let original = state.attaching.original_of(&token).ok_or_else(|| {
        CommandError::new(
            ErrorCode::InvalidRequest,
            "The message this one passes on is no longer here.",
        )
    })?;

    let rendered = tauri::async_runtime::spawn_blocking(move || {
        html::body_of(
            &html::original::as_message(&original),
            Viewing {
                form: BodyForm::Sent,
                pictures: Pictures::Blocked,
            },
        )
    })
    .await
    .map_err(|_| CommandError::new(ErrorCode::Internal, "A background task failed."))?;

    held_for_the_frame(&state.bodies, &rendered, surface.as_ref())
}

/// Opens a link the message offered, after the person said yes to it.
///
/// The address is looked up here rather than sent in: the window knows a name, and a name that does
/// not belong to the message being read now opens nothing. The scheme is checked again at the last
/// moment — the check that decided a link could be offered ran when the message was rendered, and
/// this is the one that runs when something is actually handed to the system.
#[tauri::command]
pub fn open_link(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    name: String,
) -> Result<(), CommandError> {
    use tauri_plugin_opener::OpenerExt;

    let Some(link) = state.bodies.link(&name) else {
        return Err(CommandError::new(
            ErrorCode::InvalidRequest,
            "That link does not belong to the message being read.",
        ));
    };

    // Read once more by the parser that named the host in the panel, and what is handed over is
    // what that parser writes out — never the text as it was held.
    let Some(url) = crate::infrastructure::html::openable(&link.url) else {
        return Err(CommandError::new(
            ErrorCode::InvalidRequest,
            "That address is not one this application opens.",
        ));
    };

    app.opener()
        .open_url(url.as_str(), None::<&str>)
        .map_err(|_| CommandError::new(ErrorCode::Internal, "The link could not be opened."))
}

/// Asks about an address in a message sent from this device and not read back yet, the way a link
/// in a message being read is asked about.
///
/// Such a message is shown before its copy is read back, from what was written here, and is not
/// served as a body. What the window sends is the text an address takes up, and it is found again
/// here, in that message and by the reading every text gets: what that message does not hold as an
/// address is not one this opens. Held under a name, as any link is, and the name is what the
/// window sends back when the person says yes.
#[tauri::command]
pub async fn ask_about_a_written_link(
    state: State<'_, AppState>,
    account_id: String,
    id: u32,
    written: String,
) -> Result<LinkAsked, CommandError> {
    let profile = state.storage.profile()?;
    let number =
        crate::read_model::mailboxes::index_id_of(&profile, &account_id)?.ok_or_else(|| {
            CommandError::new(
                ErrorCode::InvalidRequest,
                "That account is not on this device.",
            )
        })?;
    let index = state.storage.index_of_account(number)?;

    let sent = tauri::async_runtime::spawn_blocking(move || {
        crate::read_model::sent_here::of(&profile, &index, &account_id, number)
    })
    .await
    .map_err(|_| CommandError::new(ErrorCode::Internal, "A background task failed."))?
    .map_err(CommandError::from)?;

    let address = sent
        .iter()
        .find(|one| one.id == i64::from(id))
        .and_then(|one| address_written_in(&one.body, &written))
        .ok_or_else(|| {
            CommandError::new(
                ErrorCode::InvalidRequest,
                "That is not an address in a message sent from here.",
            )
        })?;

    let link = state
        .bodies
        .hold_written_link(address, &written)
        .ok_or_else(|| CommandError::new(ErrorCode::Internal, "The link could not be held."))?;

    Ok(asked_about(&link))
}

/// What the address that takes up the text `written` in `text` opens: only one written there whole,
/// and only as the reading every text gets finds it.
fn address_written_in(text: &str, written: &str) -> Option<url::Url> {
    html::links_in(text)
        .into_iter()
        .find(|link| text[link.at.clone()] == *written)
        .map(|link| link.url)
}

/// Closes one body, by the name it was served under.
///
/// Addressed rather than "close whatever is open": these calls and the ones that open a body race
/// each other, and an unaddressed close that arrives late takes the body that replaced the one it
/// meant — which is a message that renders as nothing, for no reason a reader can see.
#[tauri::command]
pub fn close_message_body(state: State<'_, AppState>, name: String) {
    state.bodies.forget(&name);
}

fn read_failed(_error: crate::read_model::list::ReadModelError) -> CommandError {
    CommandError::new(
        ErrorCode::StorageUnavailable,
        "The mail index could not be read.",
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ports::body::Attached;

    const WRITTEN: &str = "Read https://example.com/a and www.example.org, then reply.";

    #[test]
    fn an_address_written_in_a_message_sent_from_here_opens_what_it_says() {
        assert_eq!(
            address_written_in(WRITTEN, "https://example.com/a")
                .as_ref()
                .map(url::Url::as_str),
            Some("https://example.com/a")
        );
        // As the parser writes it out, which is what the person is asked about and what is opened.
        assert_eq!(
            address_written_in(WRITTEN, "www.example.org")
                .as_ref()
                .map(url::Url::as_str),
            Some("https://www.example.org/")
        );
        assert_eq!(
            address_written_in("Write to zeta@example.com.", "zeta@example.com")
                .as_ref()
                .map(url::Url::as_str),
            Some("mailto:zeta@example.com")
        );
    }

    #[test]
    fn nothing_the_message_does_not_hold_as_an_address_is_opened() {
        // The window names an address by its text; one that text is not, or a piece of one, or
        // something only near it, opens nothing.
        for asked in [
            "https://elsewhere.example/",
            "https://example.com",
            "https://example.com/a and",
            "example.org",
            "reply",
            "",
        ] {
            assert_eq!(address_written_in(WRITTEN, asked), None, "{asked:?}");
        }
    }

    #[test]
    fn a_held_address_is_found_by_its_name_and_the_next_lets_it_go() {
        let bodies = serving::BodyBeingRead::default();

        let hold = |address: &str| {
            bodies
                .hold_written_link(address.parse().expect("an address"), address)
                .expect("named")
        };

        let first = hold("https://example.com/a");
        assert_eq!(first.url, "https://example.com/a");
        assert_eq!(bodies.link(&first.name), Some(first.clone()));

        let second = hold("https://example.org/b");
        assert_eq!(
            bodies.link(&first.name),
            None,
            "the one asked about before is let go"
        );
        assert_eq!(bodies.link(&second.name), Some(second));
        assert_eq!(bodies.link("a name nobody gave"), None);
    }

    #[test]
    fn an_address_in_a_message_sent_from_here_opens_without_its_tags_too() {
        // The message is the person's own and stays as they wrote it; what opens is still a link.
        let bodies = serving::BodyBeingRead::default();
        let written = "https://example.com/a?id=7&utm_source=letter";
        let address = address_written_in(&format!("Look: {written}"), written).expect("found");

        let link = bodies.hold_written_link(address, written).expect("named");

        assert_eq!(link.url, "https://example.com/a?id=7");
        assert_eq!(asked_about(&link).tags_removed, 1);
    }

    #[test]
    fn a_link_that_pretends_is_asked_about_whatever_the_settings_say() {
        let opening = |url: &str, says: Option<&str>| {
            asked_about(&Link {
                name: "held".to_owned(),
                url: url.to_owned(),
                tags: 0,
                says: says.map(str::to_owned),
            })
        };

        let plain = opening("https://example.com/", None);
        assert_eq!((plain.says, plain.always_asked), (None, false));

        let names_another = opening("https://example.com/", Some("example.net"));
        assert_eq!(names_another.says.as_deref(), Some("example.net"));
        assert!(names_another.always_asked);

        // The Greek letters of "zeta", which only the panel shows for what they are.
        let in_other_letters = opening("https://xn--jxagn1d.example/", None);
        assert_eq!(in_other_letters.host, "ζήτα.example");
        assert_eq!(
            in_other_letters.host_as_written.as_deref(),
            Some("xn--jxagn1d.example")
        );
        assert_eq!(in_other_letters.says, None);
        assert!(in_other_letters.always_asked);
    }

    #[test]
    fn an_address_in_a_message_sent_from_here_can_pretend_too() {
        // Quoted from somebody else's, as an answer quotes what it answers.
        let written = "https://example.net@example.com/";
        let address = address_written_in(&format!("> {written}"), written).expect("found");

        let link = serving::BodyBeingRead::default()
            .hold_written_link(address, written)
            .expect("named");

        assert_eq!(link.says.as_deref(), Some("example.net"));
    }

    #[test]
    fn the_window_is_told_what_became_of_the_pictures_each_number_under_its_own_name() {
        let told = held_for_the_frame(
            &serving::BodyBeingRead::default(),
            &crate::ports::body::RenderedBody {
                remote_blocked: 1,
                remote_invisible: 2,
                remote_not_shown: 3,
                remote_not_had: 4,
                ..crate::ports::body::RenderedBody::nothing()
            },
            None,
        )
        .expect("a body held for the frame");

        assert_eq!(
            (
                told.remote_blocked,
                told.remote_invisible,
                told.remote_not_shown,
                told.remote_not_had,
            ),
            (1, 2, 3, 4)
        );
    }

    #[test]
    fn a_file_crosses_as_its_place_its_name_its_size_and_what_the_core_found_in_its_bytes() {
        // And as nothing else. A field that crosses is one the window may show, and the type a
        // message declares for a file is the sender's word for it: a message calls an application
        // a PDF, and the window names a file's kind by its name. Whether it opens crosses as the
        // decision the core made from its bytes, never as what it was made from. The size is a
        // number past what a JavaScript number holds exactly, so it is seen to cross as text.
        let crossed = serde_json::to_value(AttachedDto::of(&Attached {
            at: 2,
            name: "Statement.pdf.app".to_owned(),
            bytes: 9_007_199_254_740_993,
            opens: false,
            damaged: true,
        }))
        .expect("written out");

        assert_eq!(
            crossed,
            serde_json::json!({
                "at": 2,
                "name": "Statement.pdf.app",
                "bytes": "9007199254740993",
                "opens": false,
                "damaged": true,
            })
        );
    }
}

/// What the window is told about a link, and what it needs to ask about it.
#[derive(Clone, serde::Serialize, ts_rs::TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../src/shared/ipc/generated/")]
pub struct LinkAsked {
    /// The name the link is known by here, and what the window sends back if the person says yes.
    /// The window is shown the address and never hands one back to be opened.
    pub name: String,
    /// The host, in the letters it stands for. `xn--jxagn1d.example` reads as the Greek letters of
    /// "zeta" followed by `.example`, and a person cannot be asked about a name they cannot read.
    pub host: String,
    /// The host exactly as written, when that is not the same text. A name that looks like one
    /// thing and is written as another is the whole of a homograph attack, and hiding either half
    /// is how it works.
    pub host_as_written: Option<String>,
    /// The whole address, to show under the host.
    pub url: String,
    /// How many tags that only track were taken out of the address, which is shown, copied, and
    /// opened without them.
    pub tags_removed: u32,
    /// The site the words of the link name, when it leads to another.
    pub says: Option<String>,
    /// Whether the person is asked about it even with the question turned off: its words name
    /// another site, or its host is written in other letters than it shows.
    pub always_asked: bool,
    /// Whether the link asks for a message to be written rather than for a page: such a link
    /// opens a new message here, written from the account the message came to, and is not asked
    /// about.
    pub mailto: bool,
}

/// What the window is told of a link.
pub fn asked_about(link: &Link) -> LinkAsked {
    let parsed = url::Url::parse(&link.url).ok();
    let written = parsed
        .as_ref()
        .and_then(|parsed| parsed.host_str().map(str::to_owned));

    let (decoded, host_as_written) = match &written {
        Some(written) => {
            let (decoded, _) = idna::domain_to_unicode(written);
            let differs = decoded != *written;

            (decoded, differs.then(|| written.clone()))
        }
        // No host at all is what `mailto:` looks like; the address itself is then the whole story.
        None => (String::new(), None),
    };

    LinkAsked {
        name: link.name.clone(),
        host: decoded,
        always_asked: link.says.is_some() || host_as_written.is_some(),
        host_as_written,
        says: link.says.clone(),
        mailto: parsed.is_some_and(|parsed| parsed.scheme() == "mailto"),
        tags_removed: link.tags,
        // Shown whole, so what a message wrote into it is shown whole. A right-to-left override in
        // the middle of an address reverses everything after it on the screen while the bytes stay
        // as they are, which turns this panel — the one that exists so a person can read where
        // they are going — into the message's own way of saying somewhere else. Replaced rather
        // than dropped, so a reader sees that something was taken out.
        url: link
            .url
            .chars()
            .map(|character| {
                if lyonoyl_domain::attachment::reorders_text(character) {
                    '\u{FFFD}'
                } else {
                    character
                }
            })
            .collect(),
    }
}
