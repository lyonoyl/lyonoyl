//! The allowlist: what the markup of a message may be made of, and the road every picture and link in
//! it takes.

use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex};

use super::openable;
use super::parts::written_in::picture_written_in;
use super::serving::{self, LINKS};
use super::styles::styles_that_draw;
use super::styles::styling::{filtered_style, plain_value};
use crate::ports::body::{InlinePart, Link, Pictures};

/// What the cleaning keeps a running answer in.
///
/// One value rather than six arguments: what a picture turned out to be is one question with
/// several answers, and the cleaner is handed the place to put them.
pub(super) struct Counting {
    pub(super) blocked: Arc<AtomicU32>,
    pub(super) not_shown: Arc<AtomicU32>,
    pub(super) written_in: Arc<Mutex<Vec<InlinePart>>>,
    pub(super) declined: Arc<HashSet<String>>,
}

/// How many columns or rows a cell takes: what the digits its attribute begins with come to, and at
/// most the thousand a browser allows it in columns. Nothing where that is no number of either.
pub(super) fn places_taken(written: &str) -> Option<u32> {
    let written = written.trim_start();
    let digits = written
        .find(|character: char| !character.is_ascii_digit())
        .unwrap_or(written.len());

    match written[..digits].trim_start_matches('0') {
        "" => None,
        many => Some(many.parse().map_or(1_000, |many: u32| many.min(1_000))),
    }
}

/// The allowlist: what a message is allowed to be made of.
///
/// Named rather than defaulted, so what is permitted is a decision in this file and a change to it
/// is a change to this file.
pub(super) fn cleaner(
    counting: Counting,
    inside: Arc<HashMap<String, String>>,
    offered: Arc<Mutex<Vec<Link>>>,
    pointed_at: Arc<Mutex<Vec<Link>>>,
    remote: Pictures,
) -> ammonia::Builder<'static> {
    let mut builder = ammonia::Builder::default();

    builder
        .tags(HashSet::from([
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
        ]))
        // `style` is here and filtered below, declaration by declaration: a message that cannot
        // say how it looks is a message shown as something other than what was written, and inside
        // a frame with no network and no script the things CSS is usually cut for cannot happen.
        .generic_attributes(HashSet::from(["title", "style", "align"]))
        // `src` and `href` are listed here and then always removed by the filter below. An
        // attribute the sanitizer drops on its own never reaches that filter, and what the reader
        // is told — how many pictures a message wanted to fetch — is counted there.
        .tag_attributes(HashMap::from([
            ("img", HashSet::from(["alt", "src", "width", "height"])),
            ("a", HashSet::from(["href"])),
            (
                "td",
                HashSet::from(["colspan", "rowspan", "width", "height", "valign", "bgcolor"]),
            ),
            (
                "th",
                HashSet::from(["colspan", "rowspan", "width", "height", "valign", "bgcolor"]),
            ),
            (
                "table",
                HashSet::from(["width", "border", "cellpadding", "cellspacing", "bgcolor"]),
            ),
            ("tr", HashSet::from(["valign", "bgcolor"])),
        ]))
        // The schemes a message may plausibly carry, listed so that an attribute holding one
        // reaches the filter below, which is what decides. Anything else -- a `javascript:` link
        // above all -- is dropped before that, by the sanitizer itself.
        //
        // `data` is here so a picture written into the body reaches the filter and is decoded
        // there. Dropped before it, the whole element went with it: no picture, no count, and
        // nothing on screen to say why. It is still only ever a picture: the filter serves what it
        // can decode as one and removes everything else, and `openable` keeps it out of links.
        .url_schemes(HashSet::from(["http", "https", "mailto", "cid", "data"]))
        // Elements whose text is not something anybody wrote to be read. A tag that is neither
        // allowed nor named here has its tag dropped and its **text kept**, which is right for a
        // `<div>` and wrong for a `<title>`: every message template puts the subject line in the
        // head, and one that failed to fill it in put `${subject}` at the top of the message.
        // Named with `add_` so `script` and `style`, which are cleared by default, stay cleared.
        // A message's own stylesheet, let through whole here and written anew by `stylesheets`:
        // its rules about elements by their names are how a message says once what its cells, its
        // paragraphs, and its links look like, and without them it is shown as something other
        // than what was written.
        //
        // Every declaration of it goes through the filter a `style=` goes through. Behind that
        // stand the policy the document is served under and the frame it is served into:
        // `default-src 'none'` with `img-src lyomsg:` means the frame reaches nothing except this
        // application, and `engine_probe` asks the engine whether that holds, with a sheet no
        // filter has seen. There is no script in the frame to read what CSS matched, and a link is
        // followed only through a panel outside the frame that names the address, so a stylesheet
        // cannot turn a person's click into somewhere else.
        .rm_clean_content_tags(["style"])
        .add_tags(["style"])
        .add_clean_content_tags([
            "title", "meta", "link", "base", "template", "noscript", "textarea", "xmp", "iframe",
            "frame", "frameset", "object", "embed", "applet", "param", "source", "track", "canvas",
            "map", "area", "form", "button", "select", "option", "optgroup", "datalist", "output",
            "svg", "math",
        ])
        .strip_comments(true)
        .attribute_filter(move |element, attribute, value| {
            // What a message says about how it looks, kept declaration by declaration.
            if attribute == "style" {
                // A picture this style draws takes the road a picture in an `<img>` takes: the
                // address leaves, this application fetches it if the reader asked, and what stays
                // is a name served from here. Before this, such a picture was refused outright and
                // counted by nobody — an empty box where a logo belongs, with nothing to press.
                let (kept, blocked, never) = filtered_style(value, |address| {
                    styles_that_draw::a_picture_a_stylesheet_points_at(
                        address,
                        &counting,
                        &pointed_at,
                        remote,
                        &inside,
                    )
                });

                // After the filter and not before it: what is counted is what survived, so a
                // number in front of a reader always has a picture behind it.
                counting.blocked.fetch_add(blocked, Ordering::SeqCst);
                counting.not_shown.fetch_add(never, Ordering::SeqCst);

                return kept.map(std::borrow::Cow::Owned);
            }

            // The old way of saying the same things: a number, a colour or a keyword, and nothing
            // long enough to be anything else.
            if matches!(
                attribute,
                "width"
                    | "height"
                    | "align"
                    | "valign"
                    | "bgcolor"
                    | "border"
                    | "cellpadding"
                    | "cellspacing"
            ) {
                return plain_value(value).map(std::borrow::Cow::Owned);
            }

            // How many columns or rows a cell takes, written as the number a browser makes of it.
            if matches!(attribute, "colspan" | "rowspan") {
                return places_taken(value).map(|many| std::borrow::Cow::Owned(many.to_string()));
            }

            if element == "img" && attribute == "src" {
                // A picture that travelled inside the message is served from beside the body, by a
                // name that means nothing outside this moment. One that lives somewhere else is
                // counted and taken out: fetching it would tell its owner the message was opened.
                // Written into the body itself. Already in hand: nothing is fetched, and nobody
                // learns the message was opened.
                if let Some((kind, bytes)) = picture_written_in(value) {
                    if let Some(name) = serving::random_name() {
                        counting
                            .written_in
                            .lock()
                            .expect("the lock is never poisoned")
                            .push(InlinePart {
                                name: name.clone(),
                                content_type: kind.to_owned(),
                                bytes,
                            });

                        return Some(std::borrow::Cow::Owned(format!("/{name}")));
                    }
                }

                if let Some(carried) = value.strip_prefix("cid:") {
                    let carried = carried.trim_matches(|c| c == '<' || c == '>');

                    if let Some(name) = inside.get(carried) {
                        return Some(std::borrow::Cow::Owned(format!("/{name}")));
                    }

                    // Carried, and of a kind this build will not put on screen. Said as its own
                    // sentence: fetching it again cannot help, because there is nothing anywhere
                    // to fetch -- it is right here, and the refusal is ours.
                    if counting.declined.contains(carried) {
                        counting.not_shown.fetch_add(1, Ordering::SeqCst);
                        return None;
                    }
                }

                // Somewhere else, and the reader asked for it: the body gets a name, and the
                // bytes are fetched by this application and put under that name. The frame still
                // reaches nothing but this origin.
                let address = as_an_address(value);

                if remote == Pictures::Shown && crate::infrastructure::http::fetchable(&address) {
                    if let Some(name) = serving::random_name() {
                        pointed_at
                            .lock()
                            .expect("the lock is never poisoned")
                            .push(Link {
                                name: name.clone(),
                                url: address,
                            });

                        return Some(std::borrow::Cow::Owned(format!("/{name}")));
                    }
                }

                counting.blocked.fetch_add(1, Ordering::SeqCst);
                return None;
            }

            if element == "a" && attribute == "href" {
                // The address stays here; what goes into the body is a name. Following it reaches
                // this application, which asks the person before anything leaves the machine.
                // Folded the same way a picture's address is, and read back the same way: a
                // link a person is shown and asked about must be the one that was written, not
                // the one the wrapping made of it.
                //
                // Kept in the spelling the parser writes out rather than the message's own: the
                // same address, as the one string the person is asked about and the system is
                // handed.
                if let Some(address) = openable(&as_an_address(value)) {
                    if let Some(name) = serving::random_name() {
                        offered
                            .lock()
                            .expect("the lock is never poisoned")
                            .push(Link {
                                name: name.clone(),
                                url: address.into(),
                            });

                        return Some(std::borrow::Cow::Owned(format!("/{LINKS}/{name}")));
                    }
                }

                // A scheme this build will not open, or an address nothing can read, is not a
                // link: it is dropped like any other markup nobody can act on.
                return None;
            }

            // Nothing else is kept: what is not in the allowlist above is gone either way, and this
            // is where what is worth counting is counted.
            None
        });

    builder
}

/// One address as a browser reads it.
///
/// Mail is folded: a long address in a message arrives wrapped across lines, and what the parser
/// hands over then has a newline and the next line's indent inside it. Sent as it stands it is not
/// the address anybody wrote, and the host answers with a refusal — which reached the reader as
/// "the picture could not be fetched", about a picture nobody had ever asked for correctly.
///
/// The rule is the URL standard's own: a tab, a line feed and a carriage return are removed
/// wherever they appear, and what is left is trimmed. Nothing else is touched -- an address with a
/// space in it is an address with a space in it, and inventing one is worse than not fetching one.
pub(super) fn as_an_address(value: &str) -> String {
    value
        .chars()
        .filter(|character| !matches!(character, '\t' | '\n' | '\r'))
        .collect::<String>()
        .trim()
        .to_owned()
}
