//! Whether a message paints itself, which decides the surface it is read on.

use crate::infrastructure::html::tags::{is_a_style, style_ends, tag_ends};

/// Whether the sanitized body says anything about colour itself.
///
/// Read from what will actually be shown rather than from the message as it arrived: what was
/// filtered out cannot affect how the result looks, and a message whose only colour was in a
/// property this build refuses is a message with no colour.
///
/// `border-color` is not a colour for this purpose — a border does not decide what surface the
/// text sits on — so `color:` is only counted where a hyphen does not precede it.
///
/// Only where a document says how it looks: in its tags and in its style elements. In its text,
/// "favourite color: blue" or an address asking `?text=hi` is somebody's words.
pub(in crate::infrastructure::html) fn names_a_colour(html: &str) -> bool {
    how_it_looks(html).into_iter().any(|said| {
        said.contains("background:")
            || said.contains("background-color:")
            // Attributes, each written after a space: a link's address asking `?text=` is not one.
            || said.contains(" bgcolor=")
            || said.contains(" text=")
            || said.match_indices("color:").any(|(at, _)| {
                at == 0
                    || !said.as_bytes()[at - 1].is_ascii_alphanumeric()
                        && said.as_bytes()[at - 1] != b'-'
            })
    })
}

/// The stretches of a sanitized document that say how it looks: every tag, with its attributes,
/// read to the bracket that closes it outside quotes, and what every style element holds.
///
/// The sanitizer writes a `<` in text as `&lt;`, so every `<` left opens a tag.
fn how_it_looks(html: &str) -> Vec<&str> {
    let mut said = Vec::new();
    let mut at = 0;

    while let Some(found) = html[at..].find('<') {
        let opens = at + found;
        at = tag_ends(html, opens);
        let tag = &html[opens..at];
        said.push(tag);

        if is_a_style(tag) {
            let ends = style_ends(html, at);
            said.push(&html[at..ends]);
            at = ends;
        }
    }

    said
}
