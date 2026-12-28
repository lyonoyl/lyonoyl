//! The tags of a cleaned document: where each begins and ends, and what stands between them.
//!
//! The sanitizer writes a `<` in text as `&lt;`, so every `<` left in what it wrote opens a tag, and
//! it closes every element it opens, the last one opened first.

use std::borrow::Cow;

/// The elements that hold nothing, and so are never closed.
const HOLDING_NOTHING: [&str; 4] = ["br", "hr", "img", "wbr"];

/// What the sanitizer, and this build where it writes text into a document, write for a character
/// that means something in markup.
const ESCAPED: [(&str, char); 6] = [
    ("&amp;", '&'),
    ("&lt;", '<'),
    ("&gt;", '>'),
    ("&quot;", '"'),
    ("&#39;", '\''),
    ("&nbsp;", '\u{A0}'),
];

/// One thing after another along a cleaned document.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum Step<'a> {
    /// An element opens.
    Opens(Tag<'a>),
    /// The element opened last, of those still open, closes.
    Closes,
    /// Text, as markup writes it.
    Text(&'a str),
}

/// A tag that opens an element.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Tag<'a> {
    pub(super) name: &'a str,
    attributes: &'a str,
}

impl<'a> Tag<'a> {
    fn of(written: &'a str) -> Self {
        let inside = written.strip_prefix('<').unwrap_or(written);
        let inside = inside.strip_suffix('>').unwrap_or(inside);
        let (name, attributes) = inside.split_once(' ').unwrap_or((inside, ""));

        Self { name, attributes }
    }

    /// What an attribute of it says, and nothing where it has no such attribute.
    pub(super) fn says(&self, attribute: &str) -> Cow<'a, str> {
        let mut rest = self.attributes;
        while let Some((named, after)) = rest.split_once("=\"") {
            let Some((value, next)) = after.split_once('"') else {
                break;
            };
            if named.trim_start() == attribute {
                return as_it_reads(value);
            }
            rest = next;
        }

        Cow::Borrowed("")
    }

    /// Whether anything can lie in it, and a tag closes it.
    pub(super) fn holds_something(&self) -> bool {
        !HOLDING_NOTHING.contains(&self.name)
    }
}

/// A cleaned document from its beginning to its end, without the text of its stylesheets.
pub(super) fn steps(html: &str) -> impl Iterator<Item = Step<'_>> {
    let mut at = 0;

    std::iter::from_fn(move || {
        let rest = html.get(at..).filter(|rest| !rest.is_empty())?;
        if !rest.starts_with('<') {
            let text = &rest[..rest.find('<').unwrap_or(rest.len())];
            at += text.len();
            return Some(Step::Text(text));
        }

        let written = &html[at..tag_ends(html, at)];
        at += written.len();
        if written.starts_with("</") {
            return Some(Step::Closes);
        }
        if is_a_style(written) {
            at = style_ends(html, at);
        }
        Some(Step::Opens(Tag::of(written)))
    })
}

/// Text as a person reads it, with what is escaped in it put back.
pub(super) fn as_it_reads(written: &str) -> Cow<'_, str> {
    if !written.contains('&') {
        return Cow::Borrowed(written);
    }

    let mut read = String::with_capacity(written.len());
    let mut rest = written;
    while let Some(at) = rest.find('&') {
        read.push_str(&rest[..at]);
        rest = &rest[at..];
        let (escaped, character) = ESCAPED
            .into_iter()
            .find(|(escaped, _)| rest.starts_with(escaped))
            .unwrap_or(("&", '&'));
        read.push(character);
        rest = &rest[escaped.len()..];
    }
    read.push_str(rest);

    Cow::Owned(read)
}

/// Where the tag that opens at `opens` is over: past the bracket that closes it outside quotes.
pub(super) fn tag_ends(html: &str, opens: usize) -> usize {
    let mut quoted = None;

    for (at, byte) in html.bytes().enumerate().skip(opens + 1) {
        match (quoted, byte) {
            (None, b'>') => return at + 1,
            (None, b'"' | b'\'') => quoted = Some(byte),
            (Some(quote), _) if byte == quote => quoted = None,
            _ => {}
        }
    }

    html.len()
}

/// Whether a tag opens a style element, whose text is a stylesheet.
pub(super) fn is_a_style(tag: &str) -> bool {
    tag.get(1..6)
        .is_some_and(|name| name.eq_ignore_ascii_case("style"))
        && tag[6..].starts_with(|after: char| after.is_whitespace() || matches!(after, '/' | '>'))
}

/// Where a style element that began at `from` ends: at its `</style`, in any case, or at the end.
///
/// Looked for in place rather than in a lowered copy of the rest: a document of a thousand style
/// elements would otherwise be copied a thousand times.
pub(super) fn style_ends(html: &str, from: usize) -> usize {
    let mut at = from;
    while let Some(found) = html[at..].find("</") {
        let closes = at + found;
        if html
            .get(closes + 2..closes + 7)
            .is_some_and(|name| name.eq_ignore_ascii_case("style"))
        {
            return closes;
        }
        at = closes + 2;
    }
    html.len()
}

#[cfg(test)]
#[path = "tags_tests.rs"]
mod tests;
