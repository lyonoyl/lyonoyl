//! What the body of a message is made of, in the order it is read.
//!
//! A body can be written in several parts: words, a photograph and more words, as a telephone sends
//! them, or a page and the footer a mailing list puts under it. Each of them is the body, so each is
//! shown, one under another, and all of them are what it is searched, quoted and passed on by.
//!
//! Which parts those are the parser tells, by the rule mail applications share (RFC 8621, section
//! 4.1.4): a page, text and a picture are, unless they say that they are attached, and text with a
//! name of its own is a file where it does not come first. Their order is the message's own, and of
//! a `multipart/alternative`, which is one thing written several ways, one way is shown.

use std::borrow::Cow;

use mail_parser::{Encoding, Message, MessagePart, PartFlags, PartKind};

use super::words::said_in;
use crate::infrastructure::html::cost::nesting::cut_at_character;
use crate::infrastructure::html::LARGEST_BODY;

/// One part of a body.
#[derive(Clone, Copy)]
pub(crate) enum Piece<'m> {
    /// Markup.
    Page(MessagePart<'m>),
    /// Text.
    Text(MessagePart<'m>),
    /// A picture that stands between the words rather than inside a page.
    Picture(MessagePart<'m>),
}

/// The body of a message, as it is shown and as it reads in words.
#[derive(Default)]
pub(crate) struct Body<'m> {
    /// What is shown, one under another.
    pub(in crate::infrastructure::html) shown: Vec<Piece<'m>>,
    /// The same as text: in place of a page, what its sender wrote for a client that shows none.
    pub(in crate::infrastructure::html) read: Vec<Piece<'m>>,
    /// Whether a part of it is blank. Where nothing else is there, nothing was written in the
    /// message, which is not the same as nothing that can be shown.
    pub(in crate::infrastructure::html) blank: bool,
}

impl<'m> Body<'m> {
    pub(crate) fn of(parsed: &'m Message<'_>) -> Self {
        Self::within(&parsed.root_part())
    }

    /// The first part it is read from as text.
    pub(crate) fn first_read(&self) -> Option<MessagePart<'m>> {
        self.read.first().map(|piece| match piece {
            Piece::Page(part) | Piece::Text(part) | Piece::Picture(part) => *part,
        })
    }

    /// What one part gives the body. The parser follows parts into one another only so far, so this
    /// goes no deeper.
    fn within(part: &MessagePart<'m>) -> Self {
        if !matches!(part.kind(), PartKind::Multipart) {
            return Self::alone(part);
        }

        let inside = part.children().map(|part| Self::within(&part));
        match part.is_content_type("multipart", "alternative") {
            true => Self::one_way_of(inside),
            false => Self::one_under_another(inside),
        }
    }

    /// A part that holds no others.
    fn alone(part: &MessagePart<'m>) -> Self {
        let is_text = matches!(part.kind(), PartKind::Html) || is_plain_text(part);

        if is_text && (!part.is_attachment() || is_the_message_itself(part)) {
            if !says_anything(part) {
                return Self {
                    blank: true,
                    ..Self::default()
                };
            }
            let piece = match part.kind() {
                PartKind::Html => Piece::Page(*part),
                _ => Piece::Text(*part),
            };
            return Self {
                shown: vec![piece],
                read: vec![piece],
                blank: false,
            };
        }

        if is_a_picture(part) && (part.in_html_body() || part.in_text_body()) {
            return Self {
                shown: vec![Piece::Picture(*part)],
                ..Self::default()
            };
        }

        Self::default()
    }

    fn one_under_another(parts: impl Iterator<Item = Self>) -> Self {
        parts.fold(Self::default(), |mut body, part| {
            body.shown.extend(part.shown);
            body.read.extend(part.read);
            body.blank |= part.blank;
            body
        })
    }

    /// One thing written several ways: shown the first way that is a page, or where none is, that
    /// is text, and read the first way that is text.
    ///
    /// Not shown as a page the message stops inside, where the sender wrote the same thing beside it
    /// as text: the text is there whole, and the page only as far as the message goes.
    fn one_way_of(ways: impl Iterator<Item = Self>) -> Self {
        let mut blank = false;
        let (mut page, mut text, mut neither) = (None, None, None);
        for way in ways {
            blank |= way.blank;
            let first = if way
                .shown
                .iter()
                .any(|piece| matches!(piece, Piece::Page(_)))
            {
                &mut page
            } else if !way.read.is_empty() {
                &mut text
            } else {
                &mut neither
            };
            if first.is_none() && !way.shown.is_empty() {
                *first = Some(way);
            }
        }

        let way = match (page, text) {
            (Some(page), Some(text)) => Self {
                shown: match page.stops_short() {
                    true => text.shown,
                    false => page.shown,
                },
                read: text.read,
                blank,
            },
            (page, text) => page.or(text).or(neither).unwrap_or_default(),
        };

        Self { blank, ..way }
    }

    /// Whether the message ends inside a page of this.
    fn stops_short(&self) -> bool {
        self.shown.iter().any(|piece| {
            matches!(piece, Piece::Page(part)
                if part.flags().contains(PartFlags::MISSING_DELIMITER))
        })
    }
}

/// A piece of a body as it is written, a picture as the place in the message it sits at.
pub(in crate::infrastructure::html) enum Written<'m> {
    Page(Cow<'m, str>),
    Text(Cow<'m, str>),
    Picture(u32),
}

/// The pieces of a body as they are written, as much of them all as this build reads, and whether
/// that is less than there is.
pub(in crate::infrastructure::html) fn as_much_as_is_read<'m>(
    pieces: &[Piece<'m>],
) -> (Vec<Written<'m>>, bool) {
    let mut room = LARGEST_BODY;
    let mut written = Vec::with_capacity(pieces.len());

    for piece in pieces {
        let (Piece::Page(part) | Piece::Text(part) | Piece::Picture(part)) = piece;
        if matches!(piece, Piece::Picture(_)) {
            written.push(Written::Picture(part.id()));
            continue;
        }
        let Some(said) = said_in(part) else {
            continue;
        };

        let within = cut_at_character(&said, room).len();
        let is_whole = within == said.len();
        room -= within;
        let said = match said {
            Cow::Borrowed(said) => Cow::Borrowed(&said[..within]),
            Cow::Owned(mut said) => {
                said.truncate(within);
                Cow::Owned(said)
            }
        };
        if !said.is_empty() {
            written.push(match piece {
                Piece::Page(_) => Written::Page(said),
                _ => Written::Text(said),
            });
        }
        if !is_whole {
            return (written, true);
        }
    }

    (written, false)
}

/// Whether there is anything in a part of text but blank space, by what its encoding stands for.
fn says_anything(part: &MessagePart<'_>) -> bool {
    let written = !part.raw_body().trim_ascii().is_empty();

    match part.encoding() {
        Encoding::Base64 | Encoding::QuotedPrintable => {
            written && said_in(part).is_some_and(|said| !said.trim().is_empty())
        }
        _ => written,
    }
}

/// Whether a part is plain text and no other kind of it.
///
/// `mail-parser` also files `text/x-amp-html`, `text/calendar`, `text/enriched` and
/// `text/watch-html` as text, and showing one of those as the message would put its own markup, or
/// a raw calendar, on the page. A part with no type of its own is plain text, which is what a bare
/// `text/` defaults to.
fn is_plain_text(part: &MessagePart<'_>) -> bool {
    matches!(part.kind(), PartKind::Text)
        && part.content_type().is_none_or(|kind| {
            kind.subtype()
                .is_none_or(|subtype| subtype.eq_ignore_ascii_case("plain"))
        })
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

/// Whether a part is a picture by the type it gives itself.
pub(super) fn is_a_picture(part: &MessagePart<'_>) -> bool {
    matches!(part.kind(), PartKind::Binary | PartKind::InlineBinary)
        && part
            .content_type()
            .is_some_and(|kind| kind.ctype().eq_ignore_ascii_case("image"))
}

#[cfg(test)]
#[path = "pieces_tests.rs"]
mod tests;
