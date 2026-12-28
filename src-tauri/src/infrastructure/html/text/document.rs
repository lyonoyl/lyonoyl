//! Text as a document: escaped, its lines as they were typed, and its addresses links.

use super::columns;
use super::links_in_text::{links_in, TextLink};
use super::long_words::with_places_to_break;
use crate::infrastructure::html::cost::letters::as_much_as_is_set;
use crate::infrastructure::html::cost::nesting::{cut_at_character, MOST_ELEMENTS};
use crate::infrastructure::html::links;
use crate::infrastructure::html::serving::{self, LINKS};
use crate::infrastructure::html::LARGEST_BODY;
use crate::ports::body::{BodyKind, Link, RenderedBody};

/// Whether the addresses in a text are offered as links.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(in crate::infrastructure::html) enum Addresses {
    /// As links, the way a message's own markup offers them: text somebody reads.
    Linked,
    /// As the text they are: a message's source, which is shown as it arrived.
    AsWritten,
}

/// Text made into a document, with every character that means something in HTML escaped, and every
/// address in it a link behind a name, as an address in markup is: following one reaches this
/// application, which asks the person before anything leaves the machine.
///
/// Text somebody wrote is read in the letters every other message is read in, its lines and spaces
/// kept as they were typed; set in the letters of code, a letter somebody typed reads like a
/// program. Where its columns matter — a patch, a drawing, a table where it stands — it is set in
/// the letters of code, and so is a message's source, because there every column counts.
pub(in crate::infrastructure::html) fn from_text(text: &str, addresses: Addresses) -> RenderedBody {
    // As much as this build shows, and of that as much as the engine sets in the time a message is
    // given: letters that join or stack cost it a hundred times what others do.
    let within = as_much_as_is_set(cut_at_character(text, LARGEST_BODY));
    let truncated = within.len() < text.len();

    let mut found = match addresses {
        Addresses::Linked => links_in(within),
        Addresses::AsWritten => Vec::new(),
    };
    // Each becomes an element, and there are no more of those than in any other message.
    found.truncate(MOST_ELEMENTS);

    let mut escaped = String::with_capacity(within.len() + 32);
    let mut offered = Vec::with_capacity(found.len());
    let mut links = found.into_iter().peekable();
    let mut stretch = |escaped: &mut String, letters: Letters, range: std::ops::Range<usize>| {
        stretch_into(escaped, letters, within, range, &mut links, &mut offered);
    };

    match addresses {
        Addresses::AsWritten => stretch(&mut escaped, Letters::Code, 0..within.len()),
        Addresses::Linked => {
            let mut at = 0;
            for columns in columns::where_they_matter(within) {
                if at < columns.start {
                    stretch(&mut escaped, Letters::Mail, at..columns.start);
                }
                at = columns.end;
                stretch(&mut escaped, Letters::Code, columns);
            }
            if at < within.len() {
                stretch(&mut escaped, Letters::Mail, at..within.len());
            }
        }
    }

    RenderedBody {
        attachments: Vec::new(),
        // Escaped text and nothing else: whatever the message said about colour before it was
        // turned into text is not in what is shown.
        declares_colours: false,
        html: with_places_to_break(escaped),
        parts: Vec::new(),
        links: offered,
        remote: Vec::new(),
        kind: BodyKind::PlainText,
        remote_blocked: 0,
        remote_invisible: 0,
        remote_not_shown: 0,
        remote_not_had: 0,
        truncated,
    }
}

/// The letters a stretch of text is set in.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Letters {
    /// Those of code, every character as wide as the next: where the columns matter.
    Code,
    /// Those every message is read in, the lines kept as they were typed.
    Mail,
}

/// One stretch of a text written into a document in a block of its own, set in `letters`, every
/// address in it a link behind a name.
///
/// A stretch is whole lines and an address never holds a line end, so the addresses in it are the
/// next ones in `links`, and only they.
fn stretch_into(
    document: &mut String,
    letters: Letters,
    text: &str,
    range: std::ops::Range<usize>,
    links: &mut std::iter::Peekable<std::vec::IntoIter<TextLink>>,
    offered: &mut Vec<Link>,
) {
    match letters {
        // Without the room a block of code is given above and below it, which in the middle of a
        // letter parts a table from the lines it stands among. Whatever reads the markup drops a
        // line end right after the tag, so one the stretch starts with is written twice.
        Letters::Code => {
            document.push_str("<pre style=\"margin:0\">");
            if text[range.clone()].starts_with(['\n', '\r']) {
                document.push('\n');
            }
        }
        Letters::Mail => document.push_str("<div style=\"white-space:pre-wrap\">"),
    }
    let mut at = range.start;
    while let Some(link) = links.next_if(|link| link.at.start < range.end) {
        escape_into(document, &text[at..link.at.start]);
        match serving::random_name() {
            Some(name) => {
                // Left to right and set apart, as an address is written: after a character that
                // turns text around, it would be drawn reversed, showing one address and opening
                // another.
                document.push_str(&format!(
                    "<a href=\"/{LINKS}/{name}\" dir=\"ltr\" style=\"unicode-bidi:isolate\">"
                ));
                escape_into(document, &text[link.at.clone()]);
                document.push_str("</a>");
                offered.push(links::offered(name, link.url, &text[link.at.clone()]));
            }
            // Nothing to name it by is an address left as the text it is.
            None => escape_into(document, &text[link.at.clone()]),
        }
        at = link.at.end;
    }
    escape_into(document, &text[at..range.end]);
    document.push_str(match letters {
        Letters::Code => "</pre>",
        Letters::Mail => "</div>",
    });
}

/// Text written into a document, with every character that means something in HTML escaped.
pub(in crate::infrastructure::html) fn escape_into(document: &mut String, text: &str) {
    for character in text.chars() {
        match character {
            '<' => document.push_str("&lt;"),
            '>' => document.push_str("&gt;"),
            '&' => document.push_str("&amp;"),
            '"' => document.push_str("&quot;"),
            '\'' => document.push_str("&#39;"),
            other => document.push(other),
        }
    }
}
