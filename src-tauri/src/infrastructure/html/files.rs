//! What a message carries beside its body.
//!
//! Its own file because the one it came out of had grown past what a person reads at once, and
//! because this is a separate question from rendering: a body is made safe to look at, and a file
//! is made safe to *save*, or to go on with the message passed on to somebody else. The two share
//! a parser and nothing else.

use std::borrow::Cow;

use mail_parser::{DecodeProblems, Encoding, Message, MessageParser, MessagePart, PartKind};

use lyonoyl_domain::attachment::opens::opens_as;

use super::guards::{behind_the_guards, Asking, Guarded};
use super::words::is_the_message_itself;
use super::{picture_served_as, serving, LARGEST_PICTURE};
use crate::ports::body::{Attached, InlinePart};
use crate::ports::message_parts::{FileTakenOut, NotReadNow, PassedOn};

/// Takes what a message carries out of it: one file by where it sits, or all of it to pass on.
pub struct MimeParts;

impl crate::ports::message_parts::MessageParts for MimeParts {
    fn file_at(&self, raw: &[u8], at: u32) -> Result<Option<FileTakenOut>, NotReadNow> {
        // Behind the guards, as showing it is: the message is whole and written by whoever sent
        // it, and a parse that runs away runs away here as well as there.
        taken_out(behind_the_guards(
            raw,
            "message-file",
            Asking::SomebodyIsWaiting,
            move |message| {
                let parsed = MessageParser::default().parse(message)?;
                let part = part_at(&parsed, at)?;
                let bytes = bytes_of(&part)?.into_owned();

                // The same rules the listing followed, applied again rather than trusted from
                // there: what arrives here is a number the window sent, and the message may have
                // been fetched again since the listing was made.
                let (name, a_message) = match part.kind() {
                    PartKind::Message(nested) => (
                        message_named(part.attachment_name(), nested.subject()),
                        true,
                    ),
                    _ => (
                        lyonoyl_domain::attachment::safe_name(
                            part.attachment_name().unwrap_or_default(),
                        ),
                        false,
                    ),
                };

                Some(FileTakenOut {
                    name,
                    bytes,
                    a_message,
                })
            },
        ))
    }

    fn passed_on(&self, raw: &[u8]) -> Option<PassedOn> {
        // Behind the guards, as showing it is: what is taken out converts markup, and the message
        // is whole and written by whoever sent it.
        passed_as(behind_the_guards(
            raw,
            "message-passed-on",
            Asking::SomebodyIsWaiting,
            |message| {
                MessageParser::default()
                    .parse(message)
                    .map(|parsed| to_pass_on(&parsed))
                    .unwrap_or_default()
            },
        ))
    }
}

/// What each of the guards' three answers is for a file taken out of a message.
///
/// Apart from `file_at` for the reason `passed_as` is: a test that took the places the process
/// shares would take them from every test beside it.
pub(super) fn taken_out(
    read: Guarded<Option<FileTakenOut>>,
) -> Result<Option<FileTakenOut>, NotReadNow> {
    match read {
        Guarded::Answered(found) => Ok(found),
        // More than this build reads, or a reading that ran past its time or broke. The listing
        // the person pressed came from a reading that finished, so this is the moment rather than
        // the message, and it is said as one rather than as a file the message no longer holds.
        Guarded::Refused | Guarded::Busy => Err(NotReadNow),
    }
}

/// What each of the guards' three answers is for a message passed on.
///
/// Apart from `passed_on` so that it can be asked without making the machine busy, as `shown` is
/// for a body: a test that took the places the process shares would take them from every test
/// beside it.
pub(super) fn passed_as(read: Guarded<PassedOn>) -> Option<PassedOn> {
    match read {
        Guarded::Answered(passed) => Some(passed),
        // Looked at, for as long as this build looks at anything, and nothing came of it: the
        // reader shows nothing of this message either, and a message passed on carries what was
        // seen of it.
        Guarded::Refused => Some(PassedOn::default()),
        Guarded::Busy => None,
    }
}

/// What a message parsed whole carries when it is passed on: its text, its files in the order it
/// carries them, and the message cut down to what draws it, where it has markup to draw.
///
/// The files are the ones the reader lists beside the message, and the pictures inside it that
/// its markup does not draw where it goes: passed on as text, the message draws nothing, and a
/// picture somebody saw in it would otherwise be lost on the way. Every one of them can be taken
/// off before it goes.
fn to_pass_on(parsed: &Message<'_>) -> PassedOn {
    // Its lines as it wrote them, ending as a text box ends them: a line that ends in a return as
    // well is one a window rewrites the moment it is shown.
    let text = super::words::written_text(parsed)
        .map(|text| text.lines().collect::<Vec<_>>().join("\n"))
        .unwrap_or_default();
    let original = super::original::cut_down(parsed, &text);
    let drawn = original
        .as_ref()
        .map(|(_, inside)| inside.clone())
        .unwrap_or_default();

    let mut carried = files_inside(parsed);
    carried.extend(
        pictures_as_files(parsed)
            .into_iter()
            .filter(|one| !drawn.contains(&one.at)),
    );
    carried.sort_by_key(|one| one.at);

    PassedOn {
        // Into the field only when nothing draws it: passed on in its own form, its text goes with
        // it.
        text: match original {
            Some(_) => String::new(),
            None => text,
        },
        files: carried
            .into_iter()
            .filter_map(|one| {
                let part = part_at(parsed, one.at)?;
                Some((one.name, bytes_of(&part)?.into_owned()))
            })
            .collect(),
        original: original.map(|(original, _)| original),
    }
}

/// What one part holds, as the file it is: the bytes as they were decoded, and a part read as text
/// as that text.
///
/// Text parts too: a message can attach a `.txt` or a `.csv`, and refusing to save it because it
/// happens to be readable would be an odd rule to explain.
///
/// A message carried inside this one is the bytes it was carried as: those it was written in, or
/// where it was carried encoded, those the encoding stands for.
fn bytes_of<'m>(part: &MessagePart<'m>) -> Option<Cow<'m, [u8]>> {
    match part.kind() {
        PartKind::Binary | PartKind::InlineBinary | PartKind::Message(_) => Some(part.decoded()),
        PartKind::Text | PartKind::Html => part.text().map(|text| match text {
            Cow::Borrowed(text) => Cow::Borrowed(text.as_bytes()),
            Cow::Owned(text) => Cow::Owned(text.into_bytes()),
        }),
        PartKind::Multipart => None,
    }
}

/// The part of this message at a place in it.
///
/// The places are counted through the messages carried inside this one as well. A part of one of
/// those is not a file of this message: the message carrying it is.
fn part_at<'m>(parsed: &'m Message<'_>, at: u32) -> Option<MessagePart<'m>> {
    parsed
        .part(at)
        .filter(|part| part.message().container().is_none())
}

/// The files a message carries that its body does not refer to.
///
/// Listed, never held. What comes back is a position, a name, a size and whether it opens — the
/// bytes stay in the message until somebody asks to save or open one, because a message with four
/// photographs in it is four photographs nobody has asked for yet.
///
/// A part is a file here when it has a filename of its own, or says it is an attachment. A part
/// the body points at is a picture and belongs to the body; a part with neither a name nor a
/// disposition is the message's own text in one of its forms, and inside a
/// `multipart/alternative` it is that under any name.
///
/// A message carried inside it is one, whatever it says about itself. A file written in text — a
/// table, a note, an invitation — is one too. The parser reads every text part as text, whatever
/// it is for, so such a file arrives as text rather than as bytes; it is a file where the parser set
/// it aside rather than reading it as the message, and could decode it: a part it could not is not
/// what was sent.
pub(crate) fn files_inside(parsed: &Message<'_>) -> Vec<Attached> {
    let mut found = Vec::new();

    for part in parsed.root().parts() {
        // A message carried inside this one is a file whatever it says about itself: it is not
        // this message's text in any of its forms. Named so a system opens it as a message.
        if let PartKind::Message(nested) = part.kind() {
            found.push(Attached {
                at: part.id(),
                name: message_named(part.attachment_name(), nested.subject()),
                bytes: part.decoded_len() as u64,
                // A message, saved as one whatever its bytes begin with, and named `.eml`, which
                // opening refuses too.
                opens: false,
            });
            continue;
        }

        match part.kind() {
            PartKind::Binary | PartKind::InlineBinary => {}
            PartKind::Text | PartKind::Html
                if part.is_attachment() && !is_the_message_itself(&part) => {}
            _ => continue,
        }

        // A part the body refers to is a picture in it, not a file beside it. Shown twice, it
        // would be a photograph a person saves and then finds already in the message.
        if part.content_id().is_some() {
            continue;
        }

        let named = part.attachment_name();
        let says_so = part
            .content_disposition()
            .is_some_and(|disposition| disposition.ctype().eq_ignore_ascii_case("attachment"));

        if named.is_none() && !says_so {
            continue;
        }

        let Some(bytes) = as_it_was_sent(&part) else {
            continue;
        };

        // Never the string the message carried: it is written by whoever sent it, and it is about
        // to reach a save panel.
        let name = lyonoyl_domain::attachment::safe_name(named.unwrap_or_default());
        found.push(Attached {
            at: part.id(),
            // Read from the bytes saving it would write and the name it is offered under, by the
            // rule opening it reads them by again.
            opens: opens_as(&name, &bytes).is_some(),
            name,
            bytes: bytes.len() as u64,
        });
    }

    found
}

/// What a part holds, as `bytes_of` reads it, and nothing where its base64 was damaged on its way:
/// what is left of it is not what was sent.
///
/// An `=` that stands for nothing in quoted-printable is no damage. The sender wrote the file as it
/// was and only said that it was encoded, and the parser leaves the mark where it stands.
pub(super) fn as_it_was_sent<'m>(part: &MessagePart<'m>) -> Option<Cow<'m, [u8]>> {
    let (bytes, problems) = part.decoded_checked();
    if part.encoding() == Encoding::Base64
        && problems.contains(DecodeProblems::MALFORMED_TRANSFER_ENCODING)
    {
        return None;
    }

    match is_bytes(part) {
        true => Some(bytes),
        false => bytes_of(part),
    }
}

/// The name a message carried inside another goes by: the name it was given, made safe and ending as
/// a message's file does, or where it was given none, its own subject.
fn message_named(given: Option<&str>, subject: Option<&str>) -> String {
    match given {
        Some(given) if given.to_ascii_lowercase().ends_with(".eml") => {
            lyonoyl_domain::attachment::safe_name(given)
        }
        Some(given) => lyonoyl_domain::attachment::message_file_name(Some(given)),
        None => lyonoyl_domain::attachment::message_file_name(subject),
    }
}

/// The pictures a message carries inside it, listed as files to save.
///
/// The complement of `files_inside`, which passes over every part with a `Content-ID` because the
/// body draws it in place. When the body is shown as text instead of drawn, nothing draws them any
/// more, so a picture that travelled inside the message becomes a file beside it — listed and
/// savable rather than lost. Only for that fallback; the drawn path shows them in place and lists
/// nothing here.
///
/// Every binary part with a `Content-ID` is listed, whatever its kind or size: `files_inside`
/// skipped it for being a picture, and one this build would not have drawn even were it drawing is
/// still a file its reader may want.
pub(crate) fn pictures_as_files(parsed: &Message<'_>) -> Vec<Attached> {
    let mut found = Vec::new();

    for part in parsed.root().parts() {
        if !is_bytes(&part) || part.content_id().is_none() {
            continue;
        }
        let Some(bytes) = as_it_was_sent(&part) else {
            continue;
        };

        let name =
            lyonoyl_domain::attachment::safe_name(part.attachment_name().unwrap_or_default());
        found.push(Attached {
            at: part.id(),
            opens: opens_as(&name, &bytes).is_some(),
            name,
            bytes: bytes.len() as u64,
        });
    }

    found
}

/// The pictures a message carries inside it that this build will not put on screen, by the name
/// the body refers to them by.
///
/// Kept apart from the ones it will. Both are "the picture is not on screen", and they are not the
/// same sentence: one is a message pointing at something it does not carry, which is a broken
/// message, and the other is this build passing one over -- one too large to hold, or of a kind
/// nothing here draws.
///
/// Told apart because the wrong one was being said. A message whose pictures are ten inline
/// drawings was reported as pointing at ten pictures that are not where it says they are, and
/// offered a button to fetch them again -- which could never do anything, because there was
/// nothing anywhere to fetch.
pub(crate) fn pictures_declined(
    parsed: &Message<'_>,
    taken: &[(String, InlinePart)],
) -> std::collections::HashSet<String> {
    let held: std::collections::HashSet<&str> =
        taken.iter().map(|(name, _)| name.as_str()).collect();
    let mut declined = std::collections::HashSet::new();

    for part in parsed.root().parts() {
        if !is_bytes(&part) {
            continue;
        }

        let Some(identifier) = part.content_id() else {
            continue;
        };
        let identifier = identifier.trim_matches(|c| c == '<' || c == '>').to_owned();

        // Whatever the reason `pictures_inside` passed it over -- a kind this build will not
        // render, one too large to hold -- the answer to a reader is the same and this cannot
        // drift from it: what it did not take is what is declined.
        if !held.contains(identifier.as_str()) {
            declined.insert(identifier);
        }
    }

    declined
}

/// Whether a part is neither text nor made of other parts.
fn is_bytes(part: &MessagePart<'_>) -> bool {
    matches!(part.kind(), PartKind::Binary | PartKind::InlineBinary)
}

pub(crate) fn pictures_inside(parsed: &Message<'_>) -> Vec<(String, InlinePart)> {
    let mut found = Vec::new();

    for part in parsed.root().parts() {
        if !is_bytes(&part) || part.decoded_len() > LARGEST_PICTURE {
            continue;
        }

        let Some(identifier) = part.content_id() else {
            continue;
        };
        let Some(content_type) = part
            .content_type()
            .filter(|kind| kind.ctype().eq_ignore_ascii_case("image"))
            .and_then(|kind| kind.subtype())
            .and_then(picture_served_as)
            .map(str::to_owned)
        else {
            continue;
        };

        let Some(bytes) = as_it_was_sent(&part) else {
            continue;
        };
        let Some(name) = serving::random_name() else {
            continue;
        };
        let identifier = identifier.trim_matches(|c| c == '<' || c == '>').to_owned();

        found.push((
            identifier,
            InlinePart {
                name,
                content_type,
                bytes: bytes.into_owned(),
            },
        ));
    }

    found
}
