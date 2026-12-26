//! Where the tags of a cleaned document begin and end.
//!
//! The sanitizer writes a `<` in text as `&lt;`, so every `<` left in what it wrote opens a tag.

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
