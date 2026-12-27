//! What a message carries beside its body.
//!
//! Its own file because the one it came out of had grown past what a person reads at once, and
//! because this is a separate question from rendering: a body is made safe to look at, and a file
//! is made safe to *save*, or to go on with the message passed on to somebody else. The two share
//! a parser and nothing else.

use std::borrow::Cow;
use std::collections::HashSet;

use mail_parser::{DecodeProblems, Encoding, Message, MessageParser, MessagePart, PartKind};

use lyonoyl_domain::attachment::opens::opens_as;

use super::original::cut_down;
use super::pieces::{is_a_picture, is_the_message_itself, Body, Piece};
use super::words::written_text;
use crate::infrastructure::html::cost::guards::{behind_the_guards, Asking, Guarded};
use crate::infrastructure::html::text::typed::in_a_text_box;
use crate::infrastructure::html::{picture_served_as, serving, LARGEST_PICTURE};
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
pub(in crate::infrastructure::html) fn taken_out(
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
pub(in crate::infrastructure::html) fn passed_as(read: Guarded<PassedOn>) -> Option<PassedOn> {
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
/// The files are all it carries but the pictures its markup draws where it goes: passed on as text,
/// the message draws nothing, and a picture somebody saw in it would otherwise be lost on the way.
/// Every one of them can be taken off before it goes.
pub(in crate::infrastructure::html) fn to_pass_on(parsed: &Message<'_>) -> PassedOn {
    let text = written_text(parsed)
        .map(|text| in_a_text_box(&text))
        .unwrap_or_default();
    let original = cut_down(parsed, &text);
    let drawn = original
        .as_ref()
        .map(|(_, inside)| inside.clone())
        .unwrap_or_default();

    PassedOn {
        // Into the field only when nothing draws it: passed on in its own form, its text goes with
        // it.
        text: match original {
            Some(_) => String::new(),
            None => text,
        },
        files: files_inside(parsed)
            .into_iter()
            .filter(|one| !drawn.contains(&one.at))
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

/// The files a message carries, in the order it carries them.
///
/// Listed, never held. What comes back is a position, a name, a size, whether it opens and whether
/// it came whole — the bytes stay in the message until somebody asks to save or open one, because a
/// message with four photographs in it is four photographs nobody has asked for yet.
///
/// A part is a file here when it has a filename of its own, says that it is an attachment, or can be
/// pointed at by the body, whatever the body does with it. A picture the body draws where it points
/// at it is taken out of the list by whoever draws it: only drawing tells which those are, since a
/// `Content-ID` is on every attachment of some senders and on no picture of others. A picture, a
/// sound or a film is a file without any of the three, because nothing else would say that it is
/// there. Any other part with neither a name nor a disposition is the message's own text in one of
/// its forms, and inside a `multipart/alternative` it is that under any name.
///
/// A message carried inside it is one, whatever it says about itself. A file written in text — a
/// table, a note, an invitation — is one too. The parser reads every text part as text, whatever
/// it is for, so such a file arrives as text rather than as bytes; it is a file where the parser set
/// it aside rather than reading it as the message.
///
/// A file damaged on its way is listed with what is left of it, and said to be damaged. What is left
/// can be the whole of it: a server that breaks a line it finds too long writes a mark where it broke
/// it, and nothing of the file is gone.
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
                damaged: part.encoding() == Encoding::Base64
                    && is_damaged(&part, part.decoded_checked().1),
            });
            continue;
        }

        let named = part.attachment_name();
        let says_so = part
            .content_disposition()
            .is_some_and(|disposition| disposition.ctype().eq_ignore_ascii_case("attachment"));
        let is_a_file = match part.kind() {
            PartKind::Binary | PartKind::InlineBinary => {
                named.is_some() || says_so || part.content_id().is_some() || is_media(&part)
            }
            PartKind::Text | PartKind::Html => {
                (named.is_some() || says_so)
                    && part.is_attachment()
                    && !is_the_message_itself(&part)
            }
            _ => false,
        };
        if !is_a_file {
            continue;
        }

        let Some((bytes, damaged)) = as_it_came(&part) else {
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
            damaged,
        });
    }

    found
}

/// What a part holds, as `bytes_of` reads it, and whether it was damaged on its way.
fn as_it_came<'m>(part: &MessagePart<'m>) -> Option<(Cow<'m, [u8]>, bool)> {
    let (bytes, problems) = part.decoded_checked();
    let holds = match is_bytes(part) {
        true => bytes,
        false => bytes_of(part)?,
    };

    Some((holds, is_damaged(part, problems)))
}

/// What a part holds, and nothing where it was damaged on its way: a picture is drawn as it was sent
/// or not at all.
pub(super) fn as_it_was_sent<'m>(part: &MessagePart<'m>) -> Option<Cow<'m, [u8]>> {
    as_it_came(part).and_then(|(bytes, damaged)| (!damaged).then_some(bytes))
}

/// Whether a part's base64 was damaged on its way, by the problems reading it met: it holds
/// something that stands for nothing, and what is left of the part may not be what was sent.
///
/// An `=` that stands for nothing in quoted-printable is no damage. The sender wrote the file as it
/// was and only said that it was encoded, and the parser leaves the mark where it stands.
fn is_damaged(part: &MessagePart<'_>, problems: DecodeProblems) -> bool {
    part.encoding() == Encoding::Base64
        && problems.contains(DecodeProblems::MALFORMED_TRANSFER_ENCODING)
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
pub(crate) fn pictures_declined(parsed: &Message<'_>, taken: &[Carried]) -> HashSet<String> {
    let held: HashSet<&str> = taken
        .iter()
        .filter_map(|picture| picture.pointed_at.as_deref())
        .collect();

    // Whatever the reason `pictures_inside` passed it over -- a kind this build will not render, one
    // too large to hold -- the answer to a reader is the same and this cannot drift from it: what it
    // did not take is what is declined.
    parsed
        .root()
        .parts()
        .filter(is_bytes)
        .filter_map(|part| pointed_at(&part))
        .filter(|named| !held.contains(named.as_str()))
        .collect()
}

/// Whether a part is neither text nor made of other parts.
fn is_bytes(part: &MessagePart<'_>) -> bool {
    matches!(part.kind(), PartKind::Binary | PartKind::InlineBinary)
}

/// Whether a part is a picture, a sound or a film by the type it gives itself.
fn is_media(part: &MessagePart<'_>) -> bool {
    part.content_type().is_some_and(|kind| {
        ["image", "audio", "video"]
            .iter()
            .any(|media| kind.ctype().eq_ignore_ascii_case(media))
    })
}

/// The name a body points at a part by, after `cid:`.
fn pointed_at(part: &MessagePart<'_>) -> Option<String> {
    part.content_id()
        .map(|named| named.trim_matches(|c| c == '<' || c == '>').to_owned())
}

/// A picture a message carries that this build can put on screen.
pub(crate) struct Carried {
    /// Where in the message it sits.
    pub(in crate::infrastructure::html) at: u32,
    /// The name a page points at it by, where it has one.
    pub(in crate::infrastructure::html) pointed_at: Option<String>,
    /// What it is called as a file, which is what is said in its place where it is not seen.
    pub(in crate::infrastructure::html) called: String,
    /// What is served of it.
    pub(in crate::infrastructure::html) part: InlinePart,
}

/// The pictures of a message that its body can draw: those a page can point at, and those that stand
/// in the body by themselves.
pub(crate) fn pictures_inside(parsed: &Message<'_>, body: &Body<'_>) -> Vec<Carried> {
    let standing: HashSet<u32> = body
        .shown
        .iter()
        .filter_map(|piece| match piece {
            Piece::Picture(part) => Some(part.id()),
            Piece::Page(_) | Piece::Text(_) => None,
        })
        .collect();
    let mut found = Vec::new();

    for part in parsed.root().parts() {
        let can_be_drawn = is_a_picture(&part)
            && (part.content_id().is_some() || standing.contains(&part.id()))
            && part.decoded_len() <= LARGEST_PICTURE;
        if !can_be_drawn {
            continue;
        }

        let Some(content_type) = part
            .content_type()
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

        found.push(Carried {
            at: part.id(),
            pointed_at: pointed_at(&part),
            called: lyonoyl_domain::attachment::safe_name(
                part.attachment_name().unwrap_or_default(),
            ),
            part: InlinePart {
                name,
                content_type,
                bytes: bytes.into_owned(),
            },
        });
    }

    found
}
