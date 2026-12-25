//! Taking the words out of a message, as opposed to showing it.
//!
//! Two shapes. The index wants tokens, so every run of whitespace collapses; an answer wants a
//! quotation and a message passed on wants its text, so the shape of the lines is left alone.
//! Each goes behind the guards, because each converts markup and a message is written by whoever
//! sent it.

use std::borrow::Cow;

use mail_parser::decoders::charsets::charset_decoder;
use mail_parser::{
    html_to_text, Encoding, Message, MessageParser, MessagePart, PartFlags, PartKind,
};

use super::guards::{self, behind_the_guards};
use super::text_instead::{is_plain_text, says_anything, written_beside};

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
        |message| {
            let text = written_text(&MessageParser::default().parse(message)?)?;
            Some(text.split_whitespace().collect::<Vec<_>>().join(" "))
        },
    ) {
        guards::Guarded::Answered(Some(text)) => Read::Said(text),
        guards::Guarded::Answered(None) | guards::Guarded::Refused => Read::SaidNothing,
        guards::Guarded::Busy => Read::NotLookedAt,
    }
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
/// The text part as it was written, and where there is none, the message read as text.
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
    let part = read_part(&parsed)?;

    match part.kind() {
        PartKind::Html => match behind_the_guards(
            raw,
            "message-quote",
            guards::Asking::SomebodyIsWaiting,
            |message| written_text(&MessageParser::default().parse(message)?),
        ) {
            guards::Guarded::Answered(text) => text,
            guards::Guarded::Refused | guards::Guarded::Busy => None,
        },
        _ => said_in(&part).map(Cow::into_owned),
    }
}

/// What a message says, as text: its text part as written, and where it has none, its markup read
/// as text with the shape of its lines left alone.
///
/// For a caller already behind the guards, which converting markup needs.
pub(super) fn written_text(parsed: &Message<'_>) -> Option<String> {
    let part = read_part(parsed)?;
    let written = said_in(&part)?;
    let said = match part.kind() {
        PartKind::Html => html_to_text(&written),
        _ => written.into_owned(),
    };

    (!said.trim().is_empty()).then_some(said)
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

/// The part a message is shown from: the first of its markup, and where it has none, of its text.
///
/// Not the markup a message stops inside, where the sender wrote the same thing beside it as text:
/// the text is there whole, and the markup is there only as far as the message goes.
///
/// A blank one where nothing else is there: a file sent with no words beside it is a message with
/// nothing written in it, and not one that cannot be shown.
pub(super) fn shown_part<'m>(parsed: &'m Message<'_>) -> Option<MessagePart<'m>> {
    let is_its_markup = |part: &MessagePart<'m>| {
        matches!(part.kind(), PartKind::Html)
            && (part.in_html_body() || is_the_message_itself(part))
    };
    let markup = first_said(parsed, is_its_markup);
    let whole_beside = markup
        .filter(|markup| markup.flags().contains(PartFlags::MISSING_DELIMITER))
        .and_then(|markup| written_beside(&markup));

    whole_beside
        .or(markup)
        .or_else(|| text_part(parsed))
        .or_else(|| parsed.root().parts().find(is_its_markup))
}

/// The part a message is read from as text: the one it is shown from, or the text its sender wrote
/// for a client that shows no markup.
///
/// The first part of its text, whichever kind that is. A list's footer comes after the page it was
/// added to, and it is not what the message says.
pub(crate) fn read_part<'m>(parsed: &'m Message<'_>) -> Option<MessagePart<'m>> {
    let shown = shown_part(parsed)?;

    match shown.kind() {
        PartKind::Html => first_said(parsed, |part| {
            part.in_text_body() || (is_plain_text(part) && is_the_message_itself(part))
        })
        .or(Some(shown)),
        _ => Some(shown),
    }
}

/// The text part as it was written, where the message has one: the first that says anything, or a
/// blank one where none does.
pub(super) fn text_part<'m>(parsed: &'m Message<'_>) -> Option<MessagePart<'m>> {
    let is_its_text = |part: &MessagePart<'m>| {
        matches!(part.kind(), PartKind::Text)
            && (part.in_text_body() || is_the_message_itself(part))
    };

    first_said(parsed, is_its_text).or_else(|| parsed.root().parts().find(is_its_text))
}

/// The first part that says anything, out of those asked about.
///
/// A photograph sent from a telephone stands between two texts, and the first is often blank.
fn first_said<'m>(
    parsed: &'m Message<'_>,
    asked_about: impl Fn(&MessagePart<'m>) -> bool,
) -> Option<MessagePart<'m>> {
    parsed
        .root()
        .parts()
        .find(|part| part.is_text() && asked_about(part) && says_anything(part))
}

/// Whether a part is the message written one of several ways, whatever name it goes by.
///
/// The parser goes by the standard, where text with a name of its own is a file unless it comes
/// first. Inside a `multipart/alternative` each part is the whole message written another way, so a
/// name there makes no file of it, and saying that it is an attachment does.
pub(super) fn is_the_message_itself(part: &MessagePart<'_>) -> bool {
    let is_attached = part
        .content_disposition()
        .is_some_and(|disposition| disposition.is_attachment());

    (matches!(part.kind(), PartKind::Html) || is_plain_text(part))
        && !is_attached
        && part
            .parent()
            .is_some_and(|holder| holder.is_content_type("multipart", "alternative"))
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
