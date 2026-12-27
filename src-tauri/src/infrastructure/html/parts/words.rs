//! Taking the words out of a message, as opposed to showing it.
//!
//! Two shapes. The index wants tokens, so every run of whitespace collapses; an answer wants a
//! quotation and a message passed on wants its text, so the shape of the lines is left alone.
//! Each goes behind the guards, because each converts markup and a message is written by whoever
//! sent it.

use std::borrow::Cow;

use mail_parser::decoders::charsets::charset_decoder;
use mail_parser::{html_to_text, Encoding, Message, MessageParser, MessagePart};

use super::pieces::{Body, Piece};
use crate::infrastructure::html::cost::guards::{self, behind_the_guards};

/// The text of a message, for the index that has to find it again.
///
/// Behind the same guards as showing it, and for the same reason: this converts markup, and the
/// message it converts is whole. The synchronisation path reads two kilobytes for the opening and
/// says in its own comment that anything widening what is fed to a parser belongs here instead —
/// this is that.
///
/// The parser's own conversion is used, not the reader's: what goes in is a message and what comes
/// out is words to be tokenised, so there is nothing to sanitize and nothing to escape. A message
/// that carries only markup is exactly the one this is for — without it, most of what a person is
/// sent could not be searched at all.
pub fn text_to_index(raw: &[u8]) -> Read<String> {
    match behind_the_guards(
        raw,
        "message-text",
        guards::Asking::NobodyIsWaiting,
        words_to_index,
    ) {
        guards::Guarded::Answered(Some(text)) => Read::Said(text),
        guards::Guarded::Answered(None) | guards::Guarded::Refused => Read::SaidNothing,
        guards::Guarded::Busy => Read::NotLookedAt,
    }
}

/// The words themselves, for a caller already behind the guards.
pub(in crate::infrastructure::html) fn words_to_index(message: &[u8]) -> Option<String> {
    let text = written_text(&MessageParser::default().parse(message)?)?;
    Some(text.split_whitespace().collect::<Vec<_>>().join(" "))
}

/// What reading a message for the index came to.
///
/// The last of the three is the one that had nowhere to live. A message nobody could look at was
/// recorded as a message with nothing to say — and because a message is read whole exactly once,
/// that took it out of every search for good, on nothing worse than a busy minute.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Read<T> {
    Said(T),
    /// Looked at, and there is nothing in it to find later by.
    SaidNothing,
    /// Not looked at. Nothing is known, and the round after this one may know.
    NotLookedAt,
}
impl<T> Read<T> {
    /// Whether this reading is one to write down.
    ///
    /// A message nobody could look at is not a message with nothing to say, and only the second is
    /// a fact about the message. Recording the second when the first happened is what took a
    /// message out of every search for good: a message is read whole exactly once, so a minute
    /// when every place was taken was permanent.
    pub fn was_looked_at(&self) -> bool {
        !matches!(self, Self::NotLookedAt)
    }
}

/// The text a message was written in, for quoting it back into an answer.
///
/// Every part of it as text: what was written in text as it was written, and a page with no text
/// beside it read as text.
///
/// The markup is converted where reading a hostile message is safe — its own thread, its own
/// stack, a time limit and a catch for a panic — built for the index and used here for the same
/// reason, never in a library whose job is reading mail rather than distrusting it. What comes
/// back is words rather than markup, and it goes into a text box, so there is nothing to sanitize
/// and nothing to escape.
///
/// Most of what a person is sent carries no text part at all, so answering one with nothing would
/// open a blank page with nothing on it to say why — the same silence as an application that has
/// failed.
pub fn text_of(raw: &[u8]) -> Option<String> {
    let parsed = MessageParser::default().parse(raw)?;
    let read = Body::of(&parsed).read;

    if !read.iter().any(|piece| matches!(piece, Piece::Page(_))) {
        return in_words(&read);
    }

    match behind_the_guards(
        raw,
        "message-quote",
        guards::Asking::SomebodyIsWaiting,
        |message| written_text(&MessageParser::default().parse(message)?),
    ) {
        guards::Guarded::Answered(text) => text,
        guards::Guarded::Refused | guards::Guarded::Busy => None,
    }
}

/// What a message says, as text: every part of it in turn, what was written in text as written, and
/// a page with no text beside it read as text with the shape of its lines left alone.
///
/// For a caller already behind the guards, which converting markup needs.
pub(super) fn written_text(parsed: &Message<'_>) -> Option<String> {
    in_words(&Body::of(parsed).read)
}

/// What these pieces say, one under another, or nothing where none of them says anything.
pub(in crate::infrastructure::html) fn in_words(pieces: &[Piece<'_>]) -> Option<String> {
    let said = one_under_another(pieces.iter().filter_map(|piece| match piece {
        Piece::Page(part) => said_in(part).map(|markup| html_to_text(&markup)),
        Piece::Text(part) => said_in(part).map(Cow::into_owned),
        Piece::Picture(_) => None,
    }));

    (!said.trim().is_empty()).then_some(said)
}

/// Several texts as one, with a blank line between two of them. One alone stays as it was written.
pub(in crate::infrastructure::html) fn one_under_another(
    texts: impl IntoIterator<Item = String>,
) -> String {
    let mut whole = String::new();

    for text in texts {
        let Some(says) = text.find(|character: char| !character.is_whitespace()) else {
            continue;
        };
        if whole.is_empty() {
            whole = text;
            continue;
        }
        // Without the blank lines on either side of where they meet, and with the room the first
        // line of the next stands in from the edge.
        let first_line = text[..says].rfind(['\n', '\r']).map_or(0, |at| at + 1);
        whole.truncate(whole.trim_end().len());
        whole.push_str("\n\n");
        whole.push_str(&text[first_line..]);
    }

    whole
}

/// What a part of text says, in its charset: what its encoding stands for, or where it only says that
/// it has one, what is written there.
pub(crate) fn said_in<'m>(part: &MessagePart<'m>) -> Option<Cow<'m, str>> {
    if !(part.is_text() && only_says_base64(part)) {
        return part.text();
    }

    let decoder = part
        .content_type()
        .and_then(|kind| kind.attribute("charset"))
        .and_then(|name| charset_decoder(name.as_bytes()));
    Some(match decoder {
        Some(decoder) => Cow::Owned(decoder(part.raw_body())),
        None => String::from_utf8_lossy(part.raw_body()),
    })
}

/// Whether a part says base64 over words nobody encoded.
///
/// Undone all the same, Latin letters come out as marks nobody can read, and any others not at all.
/// Told by the first line, since base64 with a footer written under it is base64 still.
pub(crate) fn only_says_base64(part: &MessagePart<'_>) -> bool {
    let written = part.raw_body().trim_ascii_start();
    let first_line = written
        .split(|byte| matches!(byte, b'\r' | b'\n'))
        .next()
        .unwrap_or_default()
        .trim_ascii_end();
    let begins_as_base64 = first_line.len() % 4 == 0
        && first_line
            .iter()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'+' | b'/' | b'='));

    part.encoding() == Encoding::Base64
        && !begins_as_base64
        && Encoding::Base64.decode_checked(written).1
}

#[cfg(test)]
mod tests {
    use super::Read;

    #[test]
    fn a_reading_that_did_not_happen_is_not_written_down() {
        assert!(Read::Said("what it says").was_looked_at());
        assert!(
            Read::<&str>::SaidNothing.was_looked_at(),
            "looked at and empty is a fact about the message, and asking again answers the same"
        );
        assert!(
            !Read::<&str>::NotLookedAt.was_looked_at(),
            "recorded, this message is never read again and is in no search for good"
        );
    }
}
