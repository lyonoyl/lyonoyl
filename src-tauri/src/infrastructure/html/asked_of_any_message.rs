//! What must hold of anything a stranger wrote, once it is read here.
//!
//! Four readings, one for each way such a thing comes in: a message read whole, its markup alone,
//! the row the list shows for one, and a link. Each asks what the person reading was promised, and
//! panics where the promise is broken. The tests ask them of every message in the corpus, and the
//! fuzzer in `tests/fuzz/` of whatever it makes up.
//!
//! They ask the reading itself, not the reading behind the guards. In the application a parser that
//! panics or runs away costs one message that shows nothing; here that is the finding.

use dom_query::Document;
use lyonoyl_domain::attachment::reorders_text;
use lyonoyl_domain::mail_link::MailLink;
use lyonoyl_domain::outgoing::EmailAddress;
use mail_parser::MessageParser;

use super::cost::nesting::{DEEPEST_NESTING, MOST_ELEMENTS};
use super::links::{another_site, without_tags};
use super::original::as_message;
use super::parts::files::to_pass_on;
use super::parts::words::words_to_index;
use super::serving::{names_in, page_around, LAST_WORD, LINKS};
use super::{links_in, openable, picture_served_as, rendered_from, LARGEST_MESSAGE};
use crate::infrastructure::http::fetchable;
use crate::infrastructure::imap::described_whole;
use crate::ports::body::{BodyForm, BodyKind, Pictures, RenderedBody, Viewing};

/// The elements the frame is handed: the ones the sanitizer keeps, the page around a body, and the
/// places a long word may break at.
///
/// Written out again rather than shared with the sanitizer: a list that grew there by mistake would
/// grow here with it, and nobody would be told.
const ELEMENTS: [&str; 46] = [
    "html",
    "head",
    "meta",
    "body",
    "style",
    "a",
    "abbr",
    "b",
    "blockquote",
    "br",
    "caption",
    "code",
    "dd",
    "div",
    "dl",
    "dt",
    "em",
    "h1",
    "h2",
    "h3",
    "h4",
    "h5",
    "h6",
    "hr",
    "i",
    "img",
    "li",
    "ol",
    "p",
    "pre",
    "s",
    "small",
    "span",
    "strong",
    "sub",
    "sup",
    "table",
    "tbody",
    "td",
    "tfoot",
    "th",
    "thead",
    "tr",
    "u",
    "ul",
    "wbr",
];

/// The longest line the list shows under a subject, in characters.
const LONGEST_PREVIEW: usize = 320;

/// A message read whole, every way this application reads one: shown as it was sent, with its
/// pictures and without, as its text and as its source, put into words for the search, and passed
/// on to somebody else.
pub fn a_message(raw: &[u8]) {
    // Refused by the guards before anything reads it.
    if raw.is_empty() || raw.len() > LARGEST_MESSAGE {
        return;
    }

    let plainly = Viewing {
        form: BodyForm::Sent,
        pictures: Pictures::Blocked,
    };
    the_same_pictures(
        &read_as(raw, plainly),
        &read_as(
            raw,
            Viewing {
                pictures: Pictures::Shown,
                ..plainly
            },
        ),
    );
    for form in [BodyForm::Text, BodyForm::Source] {
        let body = read_as(raw, Viewing { form, ..plainly });
        assert!(
            body.remote.is_empty(),
            "a picture is fetched for a message opened without them"
        );
    }

    let _ = words_to_index(raw);

    let Some(parsed) = MessageParser::default().parse(raw) else {
        return;
    };
    let passed = to_pass_on(&parsed);
    for (name, _) in &passed.files {
        a_file_name(name);
    }
    // The composer draws a message passed on in its own form the way the reader draws any other.
    if let Some(original) = &passed.original {
        a_body(&rendered_from(&as_message(original), plainly));
    }
}

/// The markup of a message and nothing around it, with its pictures and without. What is wrong in it
/// is wrong in a message read whole as well, and is reached here many times sooner.
pub fn a_markup(html: &str) {
    let raw = format!("Content-Type: text/html; charset=utf-8\r\n\r\n{html}");

    let [waiting, asked_for] = [Pictures::Blocked, Pictures::Shown].map(|pictures| {
        read_as(
            raw.as_bytes(),
            Viewing {
                form: BodyForm::Sent,
                pictures,
            },
        )
    });
    the_same_pictures(&waiting, &asked_for);
}

/// A message read one way, once it is what was promised of it.
fn read_as(raw: &[u8], viewing: Viewing) -> RenderedBody {
    let body = rendered_from(raw, viewing);
    a_body(&body);

    body
}

/// That a message opened without its pictures fetches none, and says of them what it turns out to be
/// once they are asked for: how many nobody can see, and how many there are to load.
fn the_same_pictures(waiting: &RenderedBody, asked_for: &RenderedBody) {
    assert!(
        waiting.remote.is_empty(),
        "a picture is fetched for a message opened without them"
    );
    // One shown in its own form, and as its text the other way, has no pictures to compare.
    if waiting.kind != asked_for.kind {
        return;
    }
    assert_eq!(
        waiting.remote_invisible, asked_for.remote_invisible,
        "a picture nobody can see is another one once the pictures are asked for"
    );
    assert_eq!(
        waiting.remote_blocked as usize,
        asked_for.remote.len() + asked_for.remote_blocked as usize,
        "asking for the pictures loads another number of them than were said to wait"
    );
}

/// The row the list shows for a message, read from its headers and the first of its text.
pub fn a_listing(raw: &[u8]) {
    let listed = described_whole(raw);

    if let Some(preview) = &listed.preview {
        assert!(!preview.trim().is_empty(), "a preview says nothing");
        assert!(
            preview.chars().count() <= LONGEST_PREVIEW,
            "a preview is longer than the list shows"
        );
        assert!(
            !preview.contains(['\n', '\r']),
            "a preview is more than one line"
        );
    }

    // What an answer is addressed to and what it says it answers. Both are written back into a
    // message's header, where whatever ends a line begins a header of its own.
    for written in listed
        .sender_address
        .iter()
        .chain(&listed.to)
        .chain(&listed.cc)
    {
        if let Ok(address) = EmailAddress::parse(written) {
            assert!(
                one_word(&address.as_str()),
                "an address ends its header's line"
            );
        }
    }
    for named in listed.rfc822_message_id.iter().chain(&listed.references) {
        assert!(
            one_word(named.as_str()),
            "an identifier ends its header's line"
        );
    }
}

/// A link: one a message offers, one written in its text, and one the system hands over for a new
/// message.
pub fn a_link(written: &str) {
    if let Some(url) = openable(written) {
        opens_as_shown(&url);
        leads_where_it_did(&url);
    }

    let mut read_to = 0;
    for link in links_in(written) {
        assert!(link.at.start >= read_to, "two links share their letters");
        read_to = link.at.end;
        assert!(
            written.get(link.at).is_some_and(one_word),
            "a link runs past its own address"
        );
        opens_as_shown(&link.url);
    }

    // The words of a link, whichever they are, on one that leads to a site.
    names_a_site(another_site(written, "https://example.com/").as_deref());

    let Ok(asked) = MailLink::parse(written) else {
        return;
    };
    for address in asked.to().iter().chain(asked.cc()).chain(asked.bcc()) {
        assert!(
            one_word(address) && !address.chars().any(reorders_text),
            "a mail link names somebody no address can name"
        );
    }
    assert!(
        !asked
            .subject()
            .chars()
            .any(|character| character.is_control() || reorders_text(character)),
        "a mail link's subject is more than a line of text"
    );
    assert!(
        !asked
            .body()
            .chars()
            .any(|character| character.is_control() && !matches!(character, '\n' | '\t')),
        "a mail link's text holds more than text"
    );
}

/// What the frame is handed, read again by the rules an engine reads a page by.
///
/// The tree is asked rather than the markup it was written from: a sanitizer is got past by markup
/// that says one thing to it and another to whoever reads it next.
fn a_body(body: &RenderedBody) {
    let (page, _) = page_around(&body.html, None, body.declares_colours);
    let document = Document::from(page.as_str());

    let offered = |name: &str| body.links.iter().any(|link| link.name == name);
    let served = |name: &str| {
        body.parts.iter().any(|part| part.name == name)
            || body.remote.iter().any(|picture| picture.name == name)
    };

    if body.kind == BodyKind::Html {
        no_larger_than_is_drawn(&document);
    }

    let mut sheets = Vec::new();
    for node in document.root().descendants() {
        assert!(!node.is_comment(), "a comment reaches the frame");
        if !node.is_element() {
            continue;
        }

        let element = node.node_name().unwrap_or_default().to_string();
        assert!(
            ELEMENTS.contains(&element.as_str()),
            "<{element}> reaches the frame"
        );
        for attribute in node.attrs() {
            let name = attribute.name.local.as_ref();
            assert!(
                may_carry(&element, name),
                "<{element} {name}> reaches the frame"
            );

            let value = attribute.value.as_ref();
            let kept = match name {
                "href" => value
                    .strip_prefix('/')
                    .and_then(|rest| rest.strip_prefix(LINKS))
                    .and_then(|rest| rest.strip_prefix('/'))
                    .is_some_and(offered),
                "src" => value.strip_prefix('/').is_some_and(served),
                "style" => a_style(value, served),
                _ => true,
            };
            assert!(kept, "<{element} {name}> leads somewhere else");
        }

        if element == "style" {
            sheets.push(node.text().to_string());
        }
    }
    // The page opens with a stylesheet of its own and closes with another. What stands between them
    // the message wrote.
    let [_, of_the_message @ .., last] = sheets.as_slice() else {
        panic!("a page is served without its own stylesheets");
    };
    assert_eq!(
        last, LAST_WORD,
        "a message had the last word on its own page"
    );
    for sheet in of_the_message {
        assert!(
            a_sheet(sheet, served),
            "a message's stylesheet leads somewhere else, or brings something in"
        );
    }

    for link in &body.links {
        match openable(&link.url) {
            Some(url) => {
                assert_eq!(url.as_str(), link.url, "a link opens another address");
                assert_eq!(without_tags(url).1, 0, "a link still carries a tag");
            }
            None => panic!("a link is offered that nothing here opens"),
        }
        names_a_site(link.says.as_deref());
    }
    let drawn = names_in(&body.html);
    for picture in &body.remote {
        assert!(fetchable(&picture.url), "a picture is fetched by no scheme");
        assert!(
            drawn.contains(picture.name.as_str()),
            "a picture is fetched that is not on the page"
        );
    }
    for part in &body.parts {
        assert_eq!(
            picture_served_as(&part.content_type),
            Some(part.content_type.as_str()),
            "a picture is served as what the message called it"
        );
    }
    for file in &body.attachments {
        a_file_name(&file.name);
    }
}

/// That a message drawn in its own form comes to no more, read as the engine reads it, than the
/// bounds it was measured against before.
fn no_larger_than_is_drawn(page: &Document) {
    // The page's own last stylesheet stands beside what the message holds.
    let made = page.select("body *").length() - 1;
    assert!(
        made <= MOST_ELEMENTS,
        "a message is drawn with more elements than are drawn"
    );

    let mut level: Vec<_> = page.select("body").nodes().to_vec();
    let mut levels = 0;
    while !level.is_empty() {
        level = level
            .iter()
            .flat_map(|node| node.element_children())
            .collect();
        levels += usize::from(!level.is_empty());
    }
    assert!(
        levels <= DEEPEST_NESTING,
        "a message is drawn deeper than is drawn"
    );
}

/// Whether an element that reaches the frame may carry an attribute of that name.
fn may_carry(element: &str, attribute: &str) -> bool {
    matches!(
        (element, attribute),
        (_, "title" | "style" | "align")
            | ("a", "href" | "rel" | "dir")
            | ("img", "src" | "alt" | "width" | "height")
            | (
                "table",
                "width" | "border" | "cellpadding" | "cellspacing" | "bgcolor"
            )
            | ("tr", "valign" | "bgcolor")
            | (
                "td" | "th",
                "colspan" | "rowspan" | "width" | "height" | "valign" | "bgcolor"
            )
            | ("meta", "charset" | "name" | "content")
    )
}

/// Whether a style only says how something looks: nothing in it runs, hides the rest of it or spells
/// a word another way, and all it draws is a picture served beside the page.
fn a_style(value: &str, served: impl Fn(&str) -> bool) -> bool {
    let lowered = value.to_ascii_lowercase();

    !["expression(", "javascript:", "image-set(", "/*", "@", "\\"]
        .iter()
        .any(|refused| lowered.contains(refused))
        && lowered.split("url(").skip(1).all(|rest| {
            rest.strip_prefix('/')
                .and_then(|rest| rest.split_once(')'))
                .is_some_and(|(name, _)| served(name))
        })
}

/// Whether a stylesheet of a message's own says no more than a style may, of the elements it names,
/// and under no rule but an `@media`: one that brought in another sheet or a face would ask for it.
fn a_sheet(css: &str, served: impl Fn(&str) -> bool + Copy) -> bool {
    let mut stretches = css.split('@');

    stretches.next().is_some_and(|rules| a_style(rules, served))
        && stretches.all(|stretch| {
            stretch
                .strip_prefix("media ")
                .and_then(|rule| rule.split_once('{'))
                .is_some_and(|(condition, said)| a_condition(condition) && a_style(said, served))
        })
}

/// Whether the condition of an `@media` holds nothing but words, numbers, and brackets. Any word may
/// stand there, since nothing is fetched or run from one, and no mark that would end it.
fn a_condition(written: &str) -> bool {
    written.chars().all(|character| {
        character.is_ascii_alphanumeric()
            || character.is_ascii_whitespace()
            || "():,.-".contains(character)
    })
}

/// A name a file from a message is offered under: one a save panel can be handed.
fn a_file_name(name: &str) {
    assert!(!name.trim().is_empty(), "a file is offered under no name");
    assert!(
        !name.starts_with('.') && !name.ends_with(['.', ' ']),
        "a file's name hides it, or is one the system cuts"
    );
    assert!(
        !name.chars().any(|character| {
            character.is_control()
                || reorders_text(character)
                || matches!(
                    character,
                    '/' | '\\' | ':' | '?' | '*' | '"' | '<' | '>' | '|'
                )
        }),
        "a file's name leads somewhere, or reads as another"
    );
}

/// That the site a link is said to name can stand in the sentence that names it.
fn names_a_site(says: Option<&str>) {
    assert!(
        says.is_none_or(|says| one_word(says) && !says.chars().any(reorders_text)),
        "a link names a site no person can read"
    );
}

/// That an address opens as the one a person is shown: written out and read again, it is itself.
fn opens_as_shown(url: &url::Url) {
    assert_eq!(
        openable(url.as_str()).as_ref(),
        Some(url),
        "an address read again is another address"
    );
}

/// That an address without the tags that only track is the same place, asked for the same things in
/// the same order, and carries no such tag.
fn leads_where_it_did(url: &url::Url) {
    let (offered, tags) = without_tags(url.clone());

    let mut alike = url.clone();
    alike.set_query(offered.query());
    assert_eq!(alike, offered, "a link without its tags leads elsewhere");

    let mut written = asked_for(url).into_iter();
    assert!(
        asked_for(&offered)
            .iter()
            .all(|kept| written.by_ref().any(|asked| asked == *kept)),
        "a link without its tags asks for something else"
    );
    assert_eq!(
        asked_for(url).len() - asked_for(&offered).len(),
        usize::try_from(tags).expect("a count"),
        "a link loses more than the tags it is said to"
    );

    opens_as_shown(&offered);
    assert_eq!(
        without_tags(offered.clone()),
        (offered, 0),
        "a link still carries a tag"
    );
}

/// What an address asks of the place it leads to, as it is written. Two `&` with nothing between
/// them ask for nothing.
fn asked_for(url: &url::Url) -> Vec<&str> {
    url.query()
        .unwrap_or_default()
        .split('&')
        .filter(|written| !written.is_empty())
        .collect()
}

/// Whether something is a run of characters with nothing in it that ends a line or a word.
fn one_word(written: &str) -> bool {
    !written.is_empty()
        && !written
            .chars()
            .any(|character| character.is_control() || character.is_whitespace())
}

#[cfg(test)]
#[path = "asked_of_any_message_tests.rs"]
mod tests;
