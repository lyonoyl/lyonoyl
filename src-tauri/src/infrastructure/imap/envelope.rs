//! Turning a header block and the opening of a body into what the index stores.
//!
//! The one part of this adapter that never touches a session, a UID or an async_imap type: bytes
//! written by a stranger in, one `MessageEnvelope` out. Somebody asking why a subject shows as
//! mojibake, or why there is markup under one, is looking for this file.

use std::borrow::Cow;

use super::*;
use crate::infrastructure::html::{only_says_base64, said_in, Body};
use mail_parser::decoders::charsets::charset_decoder;
use mail_parser::{html_to_text, MessagePart, PartKind};

/// How much of the body one pass takes, for the opening line the list shows.
///
/// A prefix, not the message: enough for three lines under a subject, and bounded so a mailbox of
/// large messages does not become a large download. Whatever is cut mid-way is cut — the parser is
/// written for messages that arrive broken.
pub(super) const PREVIEW_BYTES: usize = 2048;
/// How much text the list is given. Longer than three lines at any width, and short enough that a
/// hundred thousand of them are still a small database.
pub(super) const PREVIEW_CHARS: usize = 320;

/// Turns a header block into what the index stores about a message.
///
/// Everything here is untrusted input written by whoever sent the message. Nothing is parsed by
/// hand: a malformed header yields a missing field, never a failure and never a panic.
pub(super) fn envelope_of(
    header: &[u8],
    body: &[u8],
    internal_date: Option<i64>,
    size: Option<u32>,
    flags: Flags,
) -> MessageEnvelope {
    let parsed = MessageParser::default().parse_headers(header);

    let subject = parsed
        .as_ref()
        .and_then(|message| message.subject())
        .map(str::to_owned)
        .filter(|subject| !subject.trim().is_empty());

    let sender = parsed.as_ref().and_then(|message| sender_of(message));
    let sender_address = parsed
        .as_ref()
        .and_then(|message| sender_address_of(message));
    let to = parsed
        .as_ref()
        .map(|message| addresses_of(message.to()))
        .unwrap_or_default();
    let cc = parsed
        .as_ref()
        .map(|message| addresses_of(message.cc()))
        .unwrap_or_default();

    let rfc822_message_id = parsed
        .as_ref()
        .and_then(|message| message.message_id())
        .and_then(|value| Rfc822MessageId::parse(value).ok());

    let references = parsed
        .as_ref()
        .map(|message| references_of(message))
        .unwrap_or_default();

    // The server's own arrival time is preferred: a `Date` header is written by the sender and is
    // wrong often enough that sorting by it puts mail from the future at the top of the list.
    let received_at = internal_date
        .or_else(|| {
            parsed
                .as_ref()
                .and_then(|message| message.date())
                .map(|date| date.to_timestamp())
        })
        .unwrap_or(0);

    MessageEnvelope {
        preview: preview_of(header, body),
        rfc822_message_id,
        subject,
        sender,
        sender_address,
        to,
        cc,
        received_at,
        rfc822_size: size,
        references,
        flags,
    }
}

/// What a message read whole says about itself, described the way a pass describes one: from its
/// header block and the opening of what follows it.
///
/// For a message the pass could not describe — a server that would not hand it over then, or a
/// parser that broke on it — once its bytes are here. The bound a pass rests on holds here too:
/// however long the message is, the parser is given its header and two kilobytes of what follows.
pub(crate) fn described_whole(raw: &[u8]) -> MessageEnvelope {
    // The end of the header block, the blank line included, by either line ending a message may
    // arrive in, and the earlier of the two where both appear.
    let crlf = raw
        .windows(4)
        .position(|window| window == b"\r\n\r\n")
        .map(|at| at + 4);
    let lf = raw
        .windows(2)
        .position(|window| window == b"\n\n")
        .map(|at| at + 2);
    let ends = crlf.into_iter().chain(lf).min().unwrap_or(raw.len());
    let (header, body) = raw.split_at(ends);

    envelope_of(header, body, None, None, Flags::NONE)
}

/// What the index stores about a message whose bytes could not be read: only what the server said
/// about it, with nothing parsed out of what the sender wrote.
///
/// A row with no subject and no sender is still the message. It is listed, counted and opened like
/// any other, and the round that reads messages whole and the opening of one each catch a panic in
/// the parser for themselves — and fill in, from the message they read, what this row is missing.
pub(super) fn nothing_read(
    internal_date: Option<i64>,
    size: Option<u32>,
    flags: Flags,
) -> MessageEnvelope {
    MessageEnvelope {
        preview: None,
        rfc822_message_id: None,
        subject: None,
        sender: None,
        sender_address: None,
        to: Vec::new(),
        cc: Vec::new(),
        received_at: internal_date.unwrap_or(0),
        rfc822_size: size,
        references: Vec::new(),
        flags,
    }
}

/// The opening of a message, as plain text.
///
/// The header block and the piece of body are parsed together, because what the bytes mean —
/// which charset, which transfer encoding, which part of a multipart message — is stated in the
/// headers and nowhere else.
///
/// **This parses HTML.** A message written solely in it gets an opening made of its text, not of its
/// markup, by the parser's own `html_to_text`. What makes that acceptable is the bound: the server
/// is asked for `BODY.PEEK[TEXT]<0.2048>`, so no more than two kilobytes of a body reach the parser,
/// and the cost this project guards against, the sanitizer's, begins nowhere near there.
///
/// What it does not have is most of what the reading path has: no thread of its own, no larger
/// stack, no timeout. What it does have is a `catch_unwind` around each message the pass describes,
/// so a panic here leaves that one message described by what the server said about it and the pass
/// goes on — which `panic = "unwind"` is what makes possible. Anything that widens what is fed to
/// this belongs behind the reading path's guards instead.
fn preview_of(header: &[u8], body: &[u8]) -> Option<String> {
    if body.is_empty() {
        return None;
    }

    let mut message = Vec::with_capacity(header.len() + body.len() + 2);
    message.extend_from_slice(header);
    if !header.ends_with(b"\r\n\r\n") {
        message.extend_from_slice(b"\r\n");
    }
    message.extend_from_slice(&body[..body.len().min(PREVIEW_BYTES)]);

    let parsed = MessageParser::default().parse(&message)?;
    let written = words_of(&Body::of(&parsed).first_read()?)?;
    let text = decoded_if_still_encoded(&written);

    // And what was under an encoding nobody declared may itself be markup, which the parser would
    // have turned into text had the part said what it was. Bounded by the same prefix: base64 of
    // two kilobytes is fifteen hundred bytes of markup.
    let decoded = match looks_like_markup(&text) {
        true => html_to_text(&text),
        false => text,
    };

    opening_of(&decoded)
}

/// An opening made from a message's text rather than from the first two kilobytes of its body.
///
/// For a message whose first two kilobytes held no words — a page whose head of styles runs past
/// the cut — once it has been read whole: its text for search is taken out of all of it, behind the
/// guards every whole message goes through (`text_to_index`). The same steps make the opening as
/// make it from the prefix, over as many characters as a pass reads bytes of a body, so a long
/// message costs no more than a short one. That text is one line, and a quotation is told apart by
/// its lines, so one stays in what this makes; a page of markup marks none in lines anyway.
pub(crate) fn opening_from_text(text: &str) -> Option<String> {
    let start: String = text.chars().take(PREVIEW_BYTES).collect();
    opening_of(&start)
}

/// The line the list shows under a subject, out of a message's text.
fn opening_of(text: &str) -> Option<String> {
    // What a person wrote, not what they wrote it under. A reply quotes the message it answers,
    // and a preview of that is a preview of something already read.
    let written = without_quoted_reply(text);

    // One line, however the message was wrapped: the list gives it three lines of its own and
    // decides where they break.
    let collapsed = written.split_whitespace().collect::<Vec<_>>().join(" ");
    let trimmed: String = collapsed.chars().take(PREVIEW_CHARS).collect();

    // What a part says it holds is its sender's word. A line of tags left over from one, of an
    // encoding nothing above could read, or of letters nobody can, is worse under a subject than
    // nothing.
    if trimmed.is_empty()
        || looks_like_markup(&trimmed)
        || reads_as_encoding(&trimmed)
        || is_mostly_marks(&trimmed)
    {
        return None;
    }

    Some(trimmed)
}

/// Decodes quoted-printable or base64 sent in a part that does not say so.
///
/// Run over every preview, since nothing else tells such a part: text nobody encoded comes back
/// unchanged. A result that is not valid text is thrown away and the original kept — a preview is
/// worth less than the certainty that it says something.
fn decoded_if_still_encoded(text: &str) -> String {
    if let Some(written) = base64_that_was_never_decoded(text) {
        return written;
    }

    let (bytes, broken) = Encoding::QuotedPrintable.decode_checked(text.as_bytes());
    (!broken)
        .then(|| text_up_to_the_cut(bytes.into_owned()))
        .flatten()
        .unwrap_or_else(|| text.to_owned())
}

/// The words a part of text holds, from as much of the part as there is, with markup read as text.
///
/// Read in the part's charset with the parser's own decoder for it: in windows-1251 or KOI8-R every
/// byte is a letter, so a part cut anywhere is still words. Read as UTF-8 up to a letter the cut
/// went through (`text_up_to_the_cut`) where no charset is said, where it is UTF-8, where it names
/// ASCII, and where the parser does not know it. What is not UTF-8 either is what the reader shows
/// of it, a mark in place of each letter that cannot be read.
fn words_of(part: &MessagePart<'_>) -> Option<String> {
    let bytes = decoded_up_to_the_cut(part);
    let decoder = part
        .content_type()
        .and_then(|kind| kind.attribute("charset"))
        .filter(|name| !names_ascii(name))
        .and_then(|name| charset_decoder(name.as_bytes()));

    let written = match decoder {
        Some(decoder) => decoder(&bytes),
        None => match text_up_to_the_cut(bytes.into_owned()) {
            Some(text) => text,
            None => said_in(part)?.into_owned(),
        },
    };

    Some(match part.kind() {
        PartKind::Html => html_to_text(&written),
        _ => written,
    })
}

/// What a part's encoding stands for, without the escape the cut went through: the parser keeps the
/// half of one as it was written, and it is not part of the text. What is written, where the part
/// only says that it has an encoding.
fn decoded_up_to_the_cut<'m>(part: &MessagePart<'m>) -> Cow<'m, [u8]> {
    let written = part.raw_body();
    if only_says_base64(part) {
        return Cow::Borrowed(written);
    }

    let whole = match (part.encoding(), written) {
        (Encoding::QuotedPrintable, [whole @ .., b'='] | [whole @ .., b'=', _]) => whole,
        _ => written,
    };

    part.encoding().decode(whole)
}

/// Whether a charset is ASCII, by any of the names the parser knows it by.
///
/// The parser reads ASCII as windows-1252, which agrees with it on every byte ASCII has. A byte past
/// those under the name of ASCII was never ASCII, and it is UTF-8 far more often than anything else:
/// read as windows-1252, every Russian letter is two Latin ones.
fn names_ascii(charset: &str) -> bool {
    let charset = charset.replace('_', "-");
    ["us-ascii", "ascii", "ansi-x3.4-1968"]
        .iter()
        .any(|name| charset.eq_ignore_ascii_case(name))
}

/// Whether most of a line is marks in place of letters that could not be read.
///
/// One here and there is a line somebody can still read: a name with an accent in a message that
/// says no charset. Russian sent the same way is nothing but marks.
fn is_mostly_marks(line: &str) -> bool {
    let letters = line.chars().filter(|one| !one.is_whitespace()).count();
    let marks = line.matches(char::REPLACEMENT_CHARACTER).count();

    marks * 2 > letters
}

/// Decoded bytes as text, up to a letter the cut went through.
///
/// The prefix is cut at a byte count, and a letter outside ASCII takes two bytes or more: in Russian
/// the cut lands inside one about every other message. A run refused whole for that half a letter
/// keeps its encoding, and the list shows the encoding instead of the words. The letter is dropped,
/// as the base64 past the last whole group is. A fault anywhere before the end is bytes that are not
/// UTF-8, and those are refused.
fn text_up_to_the_cut(bytes: Vec<u8>) -> Option<String> {
    match String::from_utf8(bytes) {
        Ok(text) => Some(text),
        Err(error) if error.utf8_error().error_len().is_none() => {
            let whole = error.utf8_error().valid_up_to();
            let mut bytes = error.into_bytes();
            bytes.truncate(whole);
            String::from_utf8(bytes).ok()
        }
        Err(_) => None,
    }
}

/// The words behind base64 sent in a part that does not say so.
///
/// The more visible half of that fault: quoted-printable leaves `=E2=80=99` under a subject, which
/// is ugly, and base64 leaves the whole message as one unbroken word.
///
/// **Recognised by shape, and the shape has to be narrow.** Anything at all decodes as base64 if
/// nothing refuses it, so this asks for what prose never looks like: no spaces at all once the line
/// breaks are gone, long enough not to be a word, only the alphabet, and — the part that does the
/// work — a result that is text a person could have written. A token, a signature or a key comes
/// back as bytes that are not text and is left exactly as it was.
fn base64_that_was_never_decoded(text: &str) -> Option<String> {
    /// Shorter than this is a word, an identifier or a fragment, not a message.
    const ENOUGH_TO_BE_A_MESSAGE: usize = 64;

    let packed: String = text.split_whitespace().collect();

    if packed.len() < ENOUGH_TO_BE_A_MESSAGE
        || !packed
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'+' | b'/' | b'='))
    {
        return None;
    }

    // The cut lands mid-group, so the last few characters are not a whole one. They are dropped
    // rather than guessed at: three characters of somebody's sentence are not worth a decoder that
    // invents a fourth.
    let whole = &packed[..packed.len() - packed.len() % 4];
    let (bytes, broken) = Encoding::Base64.decode_checked(whole.as_bytes());
    if broken {
        return None;
    }
    let written = text_up_to_the_cut(bytes.into_owned())?;

    // What came out has to read as writing. Most of what is not text decodes to control characters
    // and replacement marks, and a preview of those is worse than no preview at all.
    let readable = written
        .chars()
        .filter(|character| !character.is_control() || matches!(character, '\n' | '\r' | '\t'))
        .count();

    (readable * 10 >= written.chars().count() * 9 && !written.trim().is_empty()).then_some(written)
}

/// Whether text is really markup that was not recognised as such.
///
/// A rejection, not a parser: the worst it can do is leave a message without a preview, and it is
/// deliberately blunt for that reason. A closing tag or an opening tag with an attribute is not
/// something a person writes into the first lines of a message.
fn looks_like_markup(text: &str) -> bool {
    if text.contains("</") {
        return true;
    }

    text.split('<').skip(1).any(|after| {
        let tag = after.split('>').next().unwrap_or_default();
        // `<p>`, `<div class="x">`, `<br/>` — but not `<name@example.com>`, which is an address.
        !tag.is_empty()
            && tag.len() < 200
            && after.contains('>')
            && !tag.contains('@')
            && tag.starts_with(|first: char| {
                first.is_ascii_alphabetic() || first == '!' || first == '/'
            })
    })
}

/// Whether text is a run of an encoding that nothing above could read.
///
/// What is left of a part that does not say how it was sent, over words in another charset than
/// UTF-8 or bytes that were never text. A line of it under the subject is worse than a blank row, as
/// a line of tags is. Told from writing by its shape, and narrowly, since what this refuses is a row
/// left blank:
///
/// - **base64** is lines of 76 characters of its alphabet with nothing between them, where the
///   words a person writes are a tenth of that;
/// - **quoted-printable** is escapes one after another, `=D0=9F=D1`, which nobody writes: an `=` in
///   a sentence, in a link or in a line of them under a heading has no two hexadecimal digits after
///   it, or not three times running.
///
/// Migration 033 clears stored openings by the same rule.
fn reads_as_encoding(text: &str) -> bool {
    /// Fewer characters than this is a word or an identifier, not a message.
    const ENOUGH_TO_BE_A_MESSAGE: usize = 64;
    /// Longer than a word is, and shorter than a line of base64.
    const LONGER_THAN_A_WORD: usize = 40;

    let words = text.split_whitespace().count();
    let letters: usize = text
        .split_whitespace()
        .map(|word| word.chars().count())
        .sum();
    if letters < ENOUGH_TO_BE_A_MESSAGE {
        return false;
    }

    let base64 = letters >= LONGER_THAN_A_WORD * words
        && text.split_whitespace().all(|word| {
            word.bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'+' | b'/' | b'='))
        });
    // Three running, in capitals as the standard writes them: the pattern migration 033 asks SQLite
    // for, so the two say the same.
    let escapes = text.as_bytes().windows(9).any(|run| {
        run.chunks(3).all(|escape| {
            escape[0] == b'='
                && escape[1..]
                    .iter()
                    .all(|digit| matches!(digit, b'0'..=b'9' | b'A'..=b'F'))
        })
    });

    base64 || escapes
}

/// Drops the part of a reply that is the message being replied to.
///
/// Lines marked with `>` are the quoted original; the line introducing them ("On … wrote:") goes
/// with it. What is left is what this person actually wrote — and when nothing is left, the whole
/// text is used, because a preview of something is better than a preview of nothing.
fn without_quoted_reply(text: &str) -> String {
    let mut written = Vec::new();

    for line in text.lines() {
        let trimmed = line.trim_start();
        if trimmed.starts_with('>') {
            // The attribution sits directly above the quotation and reads as part of it.
            if written
                .last()
                .is_some_and(|previous: &&str| previous.trim_end().ends_with("wrote:"))
            {
                written.pop();
            }
            break;
        }
        written.push(line);
    }

    if written.iter().any(|line| !line.trim().is_empty()) {
        written.join("\n")
    } else {
        text.to_owned()
    }
}

/// Who the message is from, as the list shows it: the name when there is one, the address when
/// there is not.
fn sender_of(message: &Message<'_>) -> Option<String> {
    let from = message.from()?;
    let first = from.first()?;

    match (first.name(), first.address()) {
        (Some(name), _) if !name.trim().is_empty() => Some(name.trim().to_owned()),
        (_, Some(address)) if !address.trim().is_empty() => Some(address.trim().to_owned()),
        _ => None,
    }
}

/// The address the message is from, which is where an answer to it goes.
///
/// Never the display name: a reply addressed to `Zeta Quorin` is a reply that cannot be sent, and
/// a display name written to look like an address is a reply sent somewhere the message never came
/// from. Only what the `From` header gave as the address itself.
fn sender_address_of(message: &Message<'_>) -> Option<String> {
    let address = message.from()?.first()?.address()?.trim();
    (!address.is_empty()).then(|| address.to_owned())
}

/// Every address in one of the headers that names people, each once and in the order written.
///
/// Addresses only. A display name cannot be replied to, and a group — `To: friends:;` — is a name
/// for a list whose members the header does not carry, so there is nothing in it to answer.
fn addresses_of(header: Option<AddressList<'_>>) -> Vec<String> {
    let Some(header) = header else {
        return Vec::new();
    };

    let mut found: Vec<String> = Vec::new();
    for entry in header.mailboxes() {
        let Some(address) = entry.address().map(str::trim).filter(|it| !it.is_empty()) else {
            continue;
        };
        // The same person named twice in one header is a copy of the answer they did not ask for.
        if !found.iter().any(|held| held == address) {
            found.push(address.to_owned());
        }
    }

    found
}

/// The identifiers this message answers, oldest first. What threading is built from.
fn references_of(message: &Message<'_>) -> Vec<Rfc822MessageId> {
    let mut found: Vec<Rfc822MessageId> = message
        .references()
        .into_iter()
        .flat_map(|names| names.iter())
        .filter_map(|name| Rfc822MessageId::parse(name).ok())
        .collect();

    // `In-Reply-To` names the direct parent, which a broken client sometimes leaves out of
    // `References`.
    if let Some(parent) = message
        .in_reply_to()
        .and_then(|names| names.last())
        .and_then(|name| Rfc822MessageId::parse(name).ok())
    {
        if !found.contains(&parent) {
            found.push(parent);
        }
    }

    found
}
