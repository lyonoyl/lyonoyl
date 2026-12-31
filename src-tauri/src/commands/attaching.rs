//! The files going with a message being written, from the moment each is attached until it is sent.
//!
//! Transport only: the core holds them, and what crosses is a name, a size and a token.

use std::borrow::Cow;

use tauri::http::HeaderMap;
use tauri::ipc::{InvokeBody, Request};
use tauri::State;

use ts_rs::TS;

use crate::application::attach_dropped_file::{take_in, NotTaken};
use crate::bootstrap::adapters;
use crate::commands::error::{CommandError, ErrorCode};
use crate::infrastructure::attaching::FilesBeingAttached;
use crate::infrastructure::desktop::dropping::{take_away_the_copy, DroppedOnWindow};
use crate::ports::file_import::{ChosenFile, FileImport, FileImportError};
use crate::AppState;
use lyonoyl_domain::outgoing::OutgoingFile;

/// A file chosen for a message being written.
#[derive(Debug, Clone, serde::Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../src/shared/ipc/generated/")]
pub struct AttachingDto {
    /// What the message sends back to attach it, and to change its mind.
    pub token: String,
    /// Already made safe: it is about to be written into a message header.
    pub name: String,
    /// Bytes, as text, for the same reason every other size here is.
    pub bytes: String,
}

/// What the window is told about a file the core holds for it.
///
/// A name and a count. Its own function because that is the line the whole design rests on, and
/// inside the dialog call it was a line no test could reach: a build that put the file itself in
/// `bytes` — the field is already text — would hand a webview a copy of somebody's document,
/// change no type, regenerate no binding, and break nothing that anybody was watching.
pub(super) fn told_about(token: String, name: &str, size: usize) -> AttachingDto {
    AttachingDto {
        token,
        name: name.to_owned(),
        bytes: size.to_string(),
    }
}

/// Asks which file to attach, reads it, and keeps it until the message is sent.
///
/// Asked for this way, the window never names the file and never sees it. It says "let me attach
/// something", the system's own panel asks, and what comes back is a name and a size. `beside` is
/// the files already on screen and the message passed on in its own form, by their tokens: one that
/// would make them heavier than a message may be is refused.
#[tauri::command]
pub async fn attach_file(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    beside: Vec<String>,
) -> Result<Option<AttachingDto>, CommandError> {
    let event_loop = state.event_loop;
    let attaching = state.attaching.clone();

    // On a blocking thread: the panel holds the event loop until it is answered, and the thread
    // that waits for that answer must not be the one holding it.
    tauri::async_runtime::spawn_blocking(move || {
        let chosen = adapters::open_dialog(app, event_loop)
            .choose()
            .map_err(not_attached)?;

        let Some(chosen) = chosen else {
            return Ok(None);
        };

        held_beside(chosen, &beside, &attaching, a_fresh_token()).map(Some)
    })
    .await
    .map_err(|_| CommandError::new(ErrorCode::Internal, "A background task failed."))?
}

/// Attaches a file dropped on the message, where the system hands it to the window, and keeps it
/// until the message is sent.
///
/// The body of the request is the file, byte for byte: as an argument it would be a list of
/// numbers written out in text, several times its size. What is said beside it is in a header.
#[tauri::command]
pub async fn attach_dropped_file(
    state: State<'_, AppState>,
    request: Request<'_>,
) -> Result<AttachingDto, CommandError> {
    held_from_a_drop(
        request.body(),
        request.headers(),
        &state.attaching,
        a_fresh_token(),
        take_away_the_copy,
    )
}

/// A dropped file taken out of the request it came in, held as a chosen one is. `take_away` is
/// given its name and its bytes once they are here, whether the file is held or refused: the page
/// has read whatever copy it was handed.
fn held_from_a_drop(
    body: &InvokeBody,
    headers: &HeaderMap,
    attaching: &FilesBeingAttached,
    token: String,
    take_away: impl FnOnce(&str, &[u8]),
) -> Result<AttachingDto, CommandError> {
    let malformed = || {
        CommandError::new(
            ErrorCode::InvalidRequest,
            "A dropped file comes as its bytes, under a header naming it.",
        )
    };
    let InvokeBody::Raw(bytes) = body else {
        return Err(malformed());
    };
    let (name, beside) = said_of_a_drop(headers).ok_or_else(malformed)?;

    let held = taken_in_beside(&name, bytes, &beside, attaching, token);
    take_away(&name, bytes);

    held
}

/// The header a dropped file's name comes in, with the tokens of what is on screen already.
const DROPPED_FILE: &str = "dropped-file";

/// The name a dropped file came under, and the tokens of what it goes beside. Nothing where the
/// window named no file.
///
/// Written as a form is, which a header can hold whatever alphabet the name is in.
fn said_of_a_drop(headers: &HeaderMap) -> Option<(String, Vec<String>)> {
    let mut name = None;
    let mut beside = Vec::new();
    for (field, value) in url::form_urlencoded::parse(headers.get(DROPPED_FILE)?.as_bytes()) {
        match &*field {
            "name" => name = Some(value.into_owned()),
            "beside" => beside.push(value.into_owned()),
            _ => {}
        }
    }

    Some((name?, beside))
}

/// Something dropped on the window that the core was handed in its place.
#[derive(Debug, Clone, serde::Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../src/shared/ipc/generated/")]
pub struct DroppedFileDto {
    /// What the window asks for it by, once.
    pub token: String,
    /// As it is on the disk, for a person to tell it by among what they dropped. It is made safe as
    /// it is attached.
    pub name: String,
    /// Bytes, as text, for the same reason every other size here is.
    pub bytes: String,
    /// Whether it is a folder, which has no bytes to attach.
    pub folder: bool,
}

/// What was just dropped on the window, where the system hands it to the core: on Linux, whose
/// engine keeps dropped files from the page. Nothing on the other systems, where the page has them.
#[tauri::command]
pub async fn dropped_files(
    state: State<'_, AppState>,
) -> Result<Vec<DroppedFileDto>, CommandError> {
    let dropped = state.dropped.clone();

    // On a blocking thread, as is reading one: they may lie on a disk that takes its time.
    tauri::async_runtime::spawn_blocking(move || {
        dropped
            .told(a_fresh_token)
            .into_iter()
            .map(|one| DroppedFileDto {
                token: one.token,
                name: one.name,
                bytes: one.bytes.to_string(),
                folder: one.folder,
            })
            .collect()
    })
    .await
    .map_err(|_| CommandError::new(ErrorCode::Internal, "A background task failed."))
}

/// Attaches one of the files `dropped_files` told of, by its token, and keeps it until the message
/// is sent.
#[tauri::command]
pub async fn attach_dropped_by_token(
    state: State<'_, AppState>,
    token: String,
    beside: Vec<String>,
) -> Result<AttachingDto, CommandError> {
    let dropped = state.dropped.clone();
    let attaching = state.attaching.clone();

    tauri::async_runtime::spawn_blocking(move || {
        held_by_its_token(&token, &dropped, &beside, &attaching, a_fresh_token())
    })
    .await
    .map_err(|_| CommandError::new(ErrorCode::Internal, "A background task failed."))?
}

/// A dropped file the core reads itself, held as a chosen one is, under a token of its own.
fn held_by_its_token(
    asked_by: &str,
    dropped: &DroppedOnWindow,
    beside: &[String],
    attaching: &FilesBeingAttached,
    token: String,
) -> Result<AttachingDto, CommandError> {
    let (name, bytes) = dropped.read(asked_by).map_err(not_attached)?;

    taken_in_beside(&name, bytes, beside, attaching, token)
}

/// A dropped file, whichever way it came, held beside the files already on screen.
fn taken_in_beside<'a>(
    name: &str,
    bytes: impl Into<Cow<'a, [u8]>>,
    beside: &[String],
    attaching: &FilesBeingAttached,
    token: String,
) -> Result<AttachingDto, CommandError> {
    let taken = take_in(name, bytes).map_err(|why| match why {
        NotTaken::TooLarge => not_attached(FileImportError::TooLarge),
        NotTaken::StandsForAnother => CommandError::new(
            ErrorCode::FileStandsForAnother,
            "That file is an alias or a shortcut.",
        ),
    })?;

    held_beside(taken, beside, attaching, token)
}

/// Why a file was not attached, in the codes the window has a sentence for.
fn not_attached(why: FileImportError) -> CommandError {
    match why {
        FileImportError::CannotAsk => CommandError::new(
            ErrorCode::NoPlaceToSave,
            "There is no way to ask which file to attach.",
        ),
        FileImportError::TooLarge => {
            CommandError::new(ErrorCode::FileTooLarge, "That file is too large to attach.")
        }
        FileImportError::NotRead => {
            CommandError::new(ErrorCode::FileNotRead, "That file could not be read.")
        }
    }
}

/// A file chosen for a message, held beside the files already on screen, and what the window is
/// told about it.
///
/// Refused, and nothing held, when it would make them heavier than one message may be.
fn held_beside(
    chosen: ChosenFile,
    beside: &[String],
    attaching: &FilesBeingAttached,
    token: String,
) -> Result<AttachingDto, CommandError> {
    let told = told_about(token.clone(), &chosen.name, chosen.bytes.len());
    let file = OutgoingFile {
        // Guessed from the name, never asked of the contents: what a file *is* is not a question
        // this application answers, and a type read out of the bytes would be this application
        // telling the recipient what to open it with.
        content_type: kind_of(&chosen.name),
        name: chosen.name,
        bytes: chosen.bytes,
    };

    attaching
        .hold_beside(token, file, beside)
        .then_some(told)
        .ok_or_else(|| {
            CommandError::new(
                ErrorCode::FileTooLarge,
                "That file would make the message heavier than a message may be.",
            )
        })
}

/// Forgets a file somebody attached and changed their mind about, or one a composer that closed
/// was holding.
#[tauri::command]
pub async fn forget_attachment(
    state: State<'_, AppState>,
    token: String,
) -> Result<(), CommandError> {
    state.attaching.forget(&token);
    Ok(())
}

/// Whether the message says that a file goes with it, asked of one about to be sent with none.
#[tauri::command]
pub async fn mentions_attachment(subject: String, text: String) -> bool {
    lyonoyl_domain::attachment::mentions_attachment(&subject, &text)
}

/// What a file is known by to the window: random, and nothing else.
pub(super) fn a_fresh_token() -> String {
    uuid::Uuid::new_v4().simple().to_string()
}

/// What to label a file as, from its name alone.
///
/// A short list and a catch-all. Guessing from the extension is what every mail client does, and
/// the alternative — reading the bytes — would be this application deciding what somebody's file
/// is, which is both harder and none of its business. A recipient's own system decides what to
/// open it with either way.
pub(super) fn kind_of(name: &str) -> String {
    let extension = name
        .rsplit_once('.')
        .map(|(_, tail)| tail.to_ascii_lowercase())
        .unwrap_or_default();

    match extension.as_str() {
        "pdf" => "application/pdf",
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "txt" | "log" | "md" => "text/plain",
        "csv" => "text/csv",
        "html" | "htm" => "text/html",
        "json" => "application/json",
        "zip" => "application/zip",
        // A message kept as a file, which the other end opens as a message rather than as bytes.
        "eml" => "message/rfc822",
        "doc" | "docx" => "application/msword",
        "xls" | "xlsx" => "application/vnd.ms-excel",
        _ => "application/octet-stream",
    }
    .to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;
    use lyonoyl_domain::outgoing::HEAVIEST_MESSAGE;
    use tauri::http::HeaderValue;

    fn a_file(name: &str) -> OutgoingFile {
        OutgoingFile {
            name: name.to_owned(),
            content_type: "text/plain".to_owned(),
            bytes: name.as_bytes().to_vec(),
        }
    }

    #[test]
    fn a_file_too_heavy_beside_the_ones_on_screen_is_refused_as_too_large_and_held_nowhere() {
        // Said with the sentence about a file too large to attach, which the window already has,
        // and as it is chosen: held, every keep of the draft after it would be refused, with
        // whatever was typed meanwhile.
        let attaching = FilesBeingAttached::default();
        attaching.hold(
            "t1".to_owned(),
            OutgoingFile {
                bytes: vec![0; HEAVIEST_MESSAGE - 10],
                ..a_file("video.mov")
            },
        );
        let beside = ["t1".to_owned()];
        let chosen = |size: usize| ChosenFile {
            name: "photo.jpg".to_owned(),
            bytes: vec![0; size],
        };

        let refused = held_beside(chosen(11), &beside, &attaching, "t2".to_owned())
            .expect_err("too heavy beside the video");
        assert_eq!(refused.code, ErrorCode::FileTooLarge);
        assert!(
            attaching.to_keep(&["t2".to_owned()]).is_none(),
            "the file refused is held all the same"
        );

        let told = held_beside(chosen(10), &beside, &attaching, "t3".to_owned())
            .expect("a file that fits is held");
        assert_eq!(
            (told.token.as_str(), told.name.as_str(), told.bytes.as_str()),
            ("t3", "photo.jpg", "10")
        );
        assert_eq!(
            attaching
                .to_keep(&["t1".to_owned(), "t3".to_owned()])
                .expect("both are held")
                .into_iter()
                .map(|one| one.file.content_type.clone())
                .collect::<Vec<_>>(),
            vec!["text/plain".to_owned(), "image/jpeg".to_owned()]
        );
    }

    #[tokio::test]
    async fn the_lines_the_composer_writes_itself_mention_no_file_in_any_language() {
        // The line over a quotation, and what stands over a message passed on: both open a message
        // before a word of it is written, and a question over them would come at every answer.
        let catalogues =
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../src/shared/i18n/locales");
        let mut read = 0;
        for entry in std::fs::read_dir(catalogues).expect("the catalogues") {
            let path = entry.expect("a catalogue").path();
            let catalogue: serde_json::Value =
                serde_json::from_slice(&std::fs::read(&path).expect("a catalogue is read"))
                    .expect("a catalogue is JSON");
            let line = |key: &str| {
                catalogue[key]
                    .as_str()
                    .expect(key)
                    .replace("{who}", "Zeta Quorin")
                    .replace("{when}", "10:30")
            };
            let theirs = "Please find attached the report";
            let over_a_quotation = |key: &str| format!("\n\n{}\n> {theirs}", line(key));
            let passed_on = format!(
                "\n\n{}\n{}\n{}\n\n{theirs}",
                line("compose.forwarded"),
                line("compose.forwardedFrom"),
                line("compose.forwardedDate"),
            );

            for text in [
                over_a_quotation("compose.answering"),
                over_a_quotation("compose.answeringUnknown"),
                passed_on,
            ] {
                assert!(
                    !mentions_attachment(String::new(), text.clone()).await,
                    "{}: {text}",
                    path.display()
                );
                assert!(
                    mentions_attachment(String::new(), format!("{theirs}{text}")).await,
                    "{}: what is written over it is not read: {text}",
                    path.display()
                );
            }
            read += 1;
        }
        assert!(read > 1, "no catalogue was read");
    }

    /// A header as the window writes one for a dropped file.
    fn dropped_as(value: &'static str) -> HeaderMap {
        let mut headers = HeaderMap::new();
        headers.insert(DROPPED_FILE, HeaderValue::from_static(value));
        headers
    }

    /// The same, of a file that was on the disk already: no copy of it was made.
    fn held_from_the_disk(
        body: &InvokeBody,
        headers: &HeaderMap,
        attaching: &FilesBeingAttached,
        token: String,
    ) -> Result<AttachingDto, CommandError> {
        held_from_a_drop(body, headers, attaching, token, |_, _| ())
    }

    #[test]
    fn the_copy_of_a_dropped_file_goes_whether_the_file_is_held_or_refused() {
        let attaching = FilesBeingAttached::default();
        let gone = |headers: &HeaderMap, body: InvokeBody| {
            let mut gone = None;
            let held = held_from_a_drop(
                &body,
                headers,
                &attaching,
                a_fresh_token(),
                |name, bytes| {
                    gone = Some((name.to_owned(), bytes.to_vec()));
                },
            );
            (held.map_err(|refused| refused.code).err(), gone)
        };
        // As the page has it, before it is made safe: the copy lies under that name.
        let photo = dropped_as("name=%CE%96%CE%AE%CF%84%CE%B1%3A1.jpg");
        let heavy = vec![0; HEAVIEST_MESSAGE + 1];
        let alias = b"book\0\0\0\0mark\0\0\0\0".to_vec();

        for (bytes, refused) in [
            (b"photo".to_vec(), None),
            (heavy, Some(ErrorCode::FileTooLarge)),
            (alias, Some(ErrorCode::FileStandsForAnother)),
        ] {
            assert!(
                gone(&photo, InvokeBody::Raw(bytes.clone()))
                    == (refused, Some(("Ζήτα:1.jpg".to_owned(), bytes))),
                "left on the disk, or taken under another name: {refused:?}"
            );
        }

        // Named by nobody, it is nothing a copy could be known by.
        let nameless = gone(&dropped_as("beside=t1"), InvokeBody::Raw(b"photo".to_vec()));
        assert_eq!(nameless, (Some(ErrorCode::InvalidRequest), None));
    }

    #[test]
    fn a_dropped_file_is_held_under_a_safe_name_and_weighed_beside_what_its_header_names() {
        // The same as a chosen one from here on: held by the core, labelled from its name, and
        // refused as it is dropped where the message could never be sent with it.
        let attaching = FilesBeingAttached::default();
        attaching.hold(
            "t1".to_owned(),
            OutgoingFile {
                bytes: vec![0; HEAVIEST_MESSAGE - 10],
                ..a_file("video.mov")
            },
        );
        let photo = |size: usize| InvokeBody::Raw(vec![0; size]);
        let beside = dropped_as("name=..%2Fphoto.jpg&beside=t1");

        let refused = held_from_the_disk(&photo(11), &beside, &attaching, "t2".to_owned())
            .expect_err("too heavy beside the video");
        assert_eq!(refused.code, ErrorCode::FileTooLarge);
        assert!(
            attaching.to_keep(&["t2".to_owned()]).is_none(),
            "the file refused is held all the same"
        );

        let told = held_from_the_disk(&photo(10), &beside, &attaching, "t3".to_owned())
            .expect("a file that fits is held");
        assert_eq!(
            (told.token.as_str(), told.name.as_str(), told.bytes.as_str()),
            ("t3", "_photo.jpg", "10")
        );
        assert_eq!(
            attaching
                .to_keep(&["t3".to_owned()])
                .expect("it is held")
                .into_iter()
                .map(|one| (one.file.name.clone(), one.file.content_type.clone()))
                .collect::<Vec<_>>(),
            vec![("_photo.jpg".to_owned(), "image/jpeg".to_owned())]
        );
    }

    #[test]
    fn a_dropped_alias_is_refused_as_one_and_held_nowhere() {
        let attaching = FilesBeingAttached::default();
        let alias = InvokeBody::Raw(b"book\0\0\0\0mark\0\0\0\0".to_vec());

        let refused = held_from_the_disk(
            &alias,
            &dropped_as("name=report.pdf"),
            &attaching,
            "t1".to_owned(),
        )
        .expect_err("an alias was taken for a file");

        assert_eq!(refused.code, ErrorCode::FileStandsForAnother);
        assert!(attaching.to_keep(&["t1".to_owned()]).is_none());
    }

    #[test]
    fn a_dropped_file_the_core_reads_itself_is_held_to_what_one_from_the_window_is() {
        // On Linux: named by a token, read from where it lies, and from there on the same as any
        // other. Held under a token of its own, so what the window asked by takes nothing off a
        // message.
        let folder = std::env::temp_dir().join(format!("lyonoyl-by-token-{}", std::process::id()));
        std::fs::create_dir_all(&folder).expect("a folder");
        let photo = folder.join("photo \u{202e}gpj.exe");
        let alias = folder.join("report.pdf");
        std::fs::write(&photo, [7; 11]).expect("a file");
        std::fs::write(&alias, b"book\0\0\0\0mark\0\0\0\0").expect("a file");
        let dropped = DroppedOnWindow::default();
        let attaching = FilesBeingAttached::default();
        attaching.hold(
            "t1".to_owned(),
            OutgoingFile {
                bytes: vec![0; HEAVIEST_MESSAGE - 11],
                ..a_file("video.mov")
            },
        );
        attaching.hold("t2".to_owned(), a_file("notes.txt"));
        let mut asked = ["d1", "d2", "d3"].into_iter();
        dropped.keep(vec![photo.clone(), photo, alias]);
        dropped.told(|| asked.next().expect("a token").to_owned());
        let ask = |by: &str, beside: &[&str]| {
            let beside: Vec<_> = beside.iter().map(|one| (*one).to_owned()).collect();
            held_by_its_token(by, &dropped, &beside, &attaching, format!("held {by}"))
        };

        let told = ask("d1", &["t1"]).expect("a file that fits is held");
        let refused =
            [ask("d2", &["t1", "t2"]), ask("d3", &[]), ask("d4", &[])].map(|one| one.map(|_| ()));
        std::fs::remove_dir_all(&folder).ok();

        assert_eq!(
            (told.token.as_str(), told.name.as_str(), told.bytes.as_str()),
            ("held d1", "photo gpj.exe", "11")
        );
        assert_eq!(
            refused.map(|one| one.expect_err("held all the same").code),
            [
                ErrorCode::FileTooLarge,
                ErrorCode::FileStandsForAnother,
                ErrorCode::FileNotRead
            ]
        );
        assert!(attaching.to_keep(&["held d1".to_owned()]).is_some());
        for token in ["held d2", "held d3"] {
            assert!(attaching.to_keep(&[token.to_owned()]).is_none(), "{token}");
        }
    }

    #[test]
    fn a_dropped_file_is_known_by_what_its_header_says_in_any_alphabet() {
        // A header holds ASCII alone, and a name any letter, and the characters the header is
        // itself written with.
        assert_eq!(
            said_of_a_drop(&dropped_as(
                "name=%CE%96%CE%AE%CF%84%CE%B1+1%262%3D3%2B4%25.pdf&beside=t1&beside=t2"
            )),
            Some((
                "Ζήτα 1&2=3+4%.pdf".to_owned(),
                vec!["t1".to_owned(), "t2".to_owned()]
            ))
        );
        assert_eq!(
            said_of_a_drop(&dropped_as("name=notes.txt")),
            Some(("notes.txt".to_owned(), Vec::new()))
        );
    }

    #[test]
    fn a_dropped_file_with_no_name_or_no_bytes_of_its_own_is_a_malformed_request() {
        let attaching = FilesBeingAttached::default();
        let raw = InvokeBody::Raw(b"notes".to_vec());
        let named = dropped_as("name=notes.txt");
        for (body, headers) in [
            (&raw, &HeaderMap::new()),
            (&raw, &dropped_as("beside=t1")),
            (&InvokeBody::Json(serde_json::json!([110, 111])), &named),
        ] {
            let refused = held_from_the_disk(body, headers, &attaching, "t1".to_owned())
                .expect_err("a request that is no dropped file was taken");
            assert_eq!(refused.code, ErrorCode::InvalidRequest);
        }
        assert!(attaching.to_keep(&["t1".to_owned()]).is_none());
    }

    #[test]
    fn a_message_kept_as_a_file_is_labelled_a_message() {
        // So the other end shows a message passed on whole as a message, and one attached from the
        // disk the same way.
        assert_eq!(kind_of("About Tuesday.eml"), "message/rfc822");
        assert_eq!(kind_of("LUNCH.EML"), "message/rfc822");
        assert_eq!(kind_of("notes.emlx"), "application/octet-stream");
    }

    #[test]
    fn what_the_window_is_told_about_a_file_is_a_count_and_never_the_file() {
        // The size is written as a literal rather than computed here, so a build that put the
        // contents in the field cannot also move the number this compares against.
        let told = told_about("t1".to_owned(), "invoice.pdf", 27);

        assert_eq!(told.name, "invoice.pdf");
        assert_eq!(told.bytes, "27");
    }

    #[test]
    fn what_crosses_does_not_grow_with_the_file() {
        // The property, not the number: whatever the window is told about a five-megabyte
        // photograph is the same handful of characters it is told about an empty file, because
        // megabytes crossing that boundary would be a copy of somebody's file in a webview.
        let empty = told_about("t1".to_owned(), "photo.jpg", 0);
        let large = told_about("t1".to_owned(), "photo.jpg", 5_000_000);

        assert_eq!(large.name.len(), empty.name.len());
        assert!(
            large.bytes.len() < 16,
            "the window was handed something the size of the file: {}",
            large.bytes.len()
        );
    }
}
