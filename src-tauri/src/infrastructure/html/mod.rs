//! Turning a message body into something that can be shown.
//!
//! A message is hostile input, and this is the first of the four layers between it and the person
//! reading it: what leaves here is sanitized HTML, and what makes it safe to show is also the
//! custom scheme it is served on, the response CSP, and the sandboxed frame it is embedded in. A
//! sanitizer is not a boundary — ammonia had three confirmed bypasses in eleven months — so nothing
//! here is allowed to be the only thing standing between a message and the window.
//!
//! What this module never does is hand its result to the interface as a string: the result reaches
//! the frame through its own origin, and the type below stays inside the application.

// Reached from the composition root once a message body can be served. Until then the module is
// exercised by its tests and by the corpus.
#![allow(dead_code)]

mod columns;
mod files;
pub(crate) use files::files_inside;
pub use files::MimeParts;
use files::{pictures_declined, pictures_inside, Carried};
pub(crate) use styling::{filtered_style, plain_value};
pub(crate) use written_in::picture_written_in;

mod guards;
mod links_in_text;
pub use links_in_text::links_in;
mod faces;
mod letters;
mod lines;
mod long_words;
mod look;
pub(crate) mod nesting;
pub mod original;
mod pieces;
pub mod printing;
mod styling;
mod tables;
mod text_instead;
pub mod typed;
mod words;
mod written_in;

// The module is one subject from outside: what a message turns into, whether that is
// something to show or something to search by.
pub(crate) use pieces::Body;
pub(crate) use words::{only_says_base64, said_in};
pub use words::{text_of, text_to_index, Read};

use guards::{behind_the_guards, Writing};
use long_words::{is_a_style, tag_ends, with_places_to_break};
use nesting::{bound_passed, bound_passed_by_all, cut_at_character, Bound, ReadAs};
use pieces::{as_much_as_is_read, Piece, Written};

pub mod serving;
mod styles_that_draw;
mod stylesheets;

use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::Arc;

use std::collections::{HashMap, HashSet};
use std::sync::Mutex;

use mail_parser::MessageParser;

use crate::infrastructure::html::serving::LINKS;
use crate::ports::body::{
    Attached, BodyForm, BodyKind, BodyRenderer, InlinePart, Link, Pictures, RenderedBody, Viewing,
};

/// The largest message this build will parse.
///
/// A message is a file someone else wrote. Past this, parsing is refused and the reader is told,
/// which is a state the interface can show — unlike the window stopping.
pub const LARGEST_MESSAGE: usize = 32 * 1024 * 1024;

/// Whether a message the index has already measured is past that limit.
///
/// The check inside `body_of` runs once the whole thing is in memory, which is too late to be a
/// defence against size: how large a message is, is chosen by whoever sent it. A pass records what
/// the server said, so the answer is usually known before anything is fetched. Unknown is not
/// refused — a message with no recorded size still meets the limit above, one step later.
pub fn too_large_to_read(size: Option<u64>) -> bool {
    size.is_some_and(|size| size > LARGEST_MESSAGE as u64)
}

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
fn names_a_colour(html: &str) -> bool {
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

/// Where a style element that began at `from` ends: at its `</style`, in any case, or at the end.
///
/// Looked for in place rather than in a lowered copy of the rest: a document of a thousand style
/// elements would otherwise be copied a thousand times.
fn style_ends(html: &str, from: usize) -> usize {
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

/// The largest HTML body this build will sanitize.
///
/// Separate from the message limit: a body is what gets parsed into a tree, and the tree is what
/// costs memory. Past this the text of the message is shown instead.
const LARGEST_BODY: usize = 2 * 1024 * 1024;

/// The sanitizer, as the use cases see it.
pub struct Sanitizer;

impl BodyRenderer for Sanitizer {
    fn render(&self, raw: &[u8], viewing: Viewing) -> RenderedBody {
        body_of(raw, viewing)
    }
}

/// Reads a whole message and gives back what can be shown of its body.
///
/// Runs on a thread of its own, with a stack of its own, a time limit and a catch for a panic: the
/// three ways a parser fed a hostile file takes the process with it. A message that trips any of
/// them shows as nothing, and the reader is told — `panic = "unwind"` is what makes that possible
/// and is why it is kept.
pub fn body_of(raw: &[u8], viewing: Viewing) -> RenderedBody {
    let read = behind_the_guards(
        raw,
        "message-body",
        guards::Asking::SomebodyIsWaiting,
        move |message| rendered_from(message, viewing),
    );

    shown(read)
}

/// What each of the three answers looks like to a reader.
///
/// Apart from `body_of` so that it can be asked without making the machine busy: a test that
/// saturated the places this process shares would make it busy for every test beside it, which is
/// the flakiness this whole change is about.
fn shown(read: guards::Guarded<RenderedBody>) -> RenderedBody {
    match read {
        guards::Guarded::Answered(body) => body,
        guards::Guarded::Refused => RenderedBody::nothing(),
        // Not the same as nothing to show: the machine is busy with other messages, and calling
        // the message empty would be false. It answers for itself, and asking again is worth doing.
        guards::Guarded::Busy => RenderedBody::busy(),
    }
}

fn rendered_from(raw: &[u8], viewing: Viewing) -> RenderedBody {
    // The message itself, read as text. Nothing is parsed to show it — which is the point of
    // offering it at all: it is what to look at when parsing produced nothing worth seeing.
    //
    // On the same thread as everything else even so. It is linear and cannot recurse, so it costs
    // nothing to put here — and a claim that every body goes through one bounded place is either
    // true of all of them or it is not a claim.
    if viewing.form == BodyForm::Source {
        return from_text(&String::from_utf8_lossy(raw), Addresses::AsWritten);
    }

    let Some(parsed) = MessageParser::default().parse(raw) else {
        return RenderedBody::nothing();
    };

    // Its parts as they were written, never as the parser is willing to convert them. `html_bodies`
    // turns a text part into HTML and `text_bodies` turns an HTML part into text — both would put
    // the escaping, or the HTML parsing, in a library whose job is reading mail rather than
    // distrusting it. What is HTML is sanitized here; what is text is escaped here.
    let body = Body::of(&parsed);

    // The text alone, when that is what was asked for: a message whose HTML renders as nothing
    // often has a text part that says the same thing.
    if viewing.form == BodyForm::Text {
        let texts: Vec<Piece> = body
            .read
            .iter()
            .copied()
            .filter(|piece| matches!(piece, Piece::Text(_)))
            .collect();
        return in_words(&texts, body.blank);
    }

    // A picture this build does not draw is one of the files beside the message and nothing else.
    let pictures = pictures_inside(&parsed, &body);
    let can_be_drawn: HashSet<u32> = pictures.iter().map(|picture| picture.at).collect();
    let shown: Vec<Piece> = body
        .shown
        .iter()
        .copied()
        .filter(|piece| match piece {
            Piece::Picture(part) => can_be_drawn.contains(&part.id()),
            Piece::Page(_) | Piece::Text(_) => true,
        })
        .collect();

    // Listed whatever the body is shown as: most messages with an invoice attached say so in one
    // line of text, and one whose whole content is a file is a message this application must still
    // hand over.
    let files = files_inside(&parsed);
    if shown.iter().all(|piece| matches!(piece, Piece::Text(_))) {
        return RenderedBody {
            attachments: files,
            ..in_words(&shown, body.blank)
        };
    }

    let declined = pictures_declined(&parsed, &pictures);
    from_pieces(
        &shown,
        &body.read,
        pictures,
        declined,
        viewing.pictures,
        files,
    )
}

/// Text shown as text: what these pieces say, a blank message where nothing was written in it, and
/// nothing to show where there is no text at all.
fn in_words(texts: &[Piece<'_>], blank: bool) -> RenderedBody {
    match words::in_words(texts) {
        Some(text) => from_text(&text, Addresses::Linked),
        None if blank || !texts.is_empty() => from_text("", Addresses::Linked),
        None => RenderedBody::nothing(),
    }
}

/// The schemes a link may be offered in.
///
/// What this build is willing to hand to the system when a person says yes. Anything else — a
/// `file:` that would open something on this machine, a scheme some other application registered —
/// is not something a message gets to offer.
const OPENABLE: [&str; 3] = ["http", "https", "mailto"];

/// The address a link is offered and opened as, or nothing when it is not one this build opens.
///
/// Read by the URL standard's parser and written back out by it, and that writing is the address
/// from then on: the host the person is asked about, the address shown under it, and what is
/// handed to the system are one string. As written in a message, an address is two addresses
/// wherever two parsers disagree about it. `https://good.example\@evil.example/` is a path on
/// `good.example` to the standard, which takes a backslash for a slash, and a sign-in at
/// `evil.example` to the parser macOS opens links with — a panel naming the one host, and the
/// other opening. Written out, the backslash is a slash, and there is nothing left for the second
/// reader to read differently. An address the standard cannot read at all is not offered.
pub fn openable(written: &str) -> Option<url::Url> {
    let parsed = url::Url::parse(written).ok()?;

    OPENABLE.contains(&parsed.scheme()).then_some(parsed)
}

/// The largest picture this build will serve from inside a message.
const LARGEST_PICTURE: usize = 8 * 1024 * 1024;

/// The types a picture inside a message may be served as.
///
/// An allowlist. What the message claimed the type is decides nothing else — the bytes are served
/// as the type this list names.
///
/// SVG is in it, and is the one that needs a reason. An SVG *is* a document that can carry script,
/// and this build refused it for that. What that reasoning missed is the only way one can ever be
/// reached here: the sanitizer keeps `src` on `img` and `href` on `a`, and drops `object`,
/// `embed`, `iframe`, `svg` and every other element that could point at one — so a picture is
/// loaded as an image and in no other way. An SVG in an `<img>` is rendered in the restricted mode
/// every engine uses for it: no script runs, no external reference is followed, nothing is
/// interactive. On top of that the part is served under `default-src 'none'; sandbox`, so a
/// request that reached it as a page could still do nothing at all.
///
/// Three things keep that true, and each has a test: the sanitizer's element list, the policy on
/// the part, and the policy on the frame.
const PICTURES: [(&str, &str); 6] = [
    ("png", "image/png"),
    ("jpeg", "image/jpeg"),
    ("gif", "image/gif"),
    ("webp", "image/webp"),
    ("bmp", "image/bmp"),
    ("svg+xml", "image/svg+xml"),
];

/// The type a picture may be served as, from what it claims to be.
///
/// One list for both places a picture can come from — inside the message and from a host it points
/// at — because the question is the same: what will this build put in front of a reader. What the
/// message or the host claimed decides nothing else.
pub fn picture_served_as(claimed: &str) -> Option<&'static str> {
    let subtype = claimed
        .rsplit('/')
        .next()?
        .split(';')
        .next()?
        .trim()
        .to_ascii_lowercase();

    PICTURES
        .iter()
        .find(|(named, _)| *named == subtype)
        .map(|(_, served)| *served)
}

/// A body with a page or a picture in it: its pieces sanitized, one under another, or its words in
/// their place when they are past what this build draws.
fn from_pieces(
    shown: &[Piece<'_>],
    // The same pieces in words, with the text its sender wrote beside a page in place of it.
    read: &[Piece<'_>],
    pictures: Vec<Carried>,
    // Names the message carries a picture under that this build will not render.
    declined: HashSet<String>,
    remote: Pictures,
    // Everything the message carries that is a file, the pictures inside it among them. One the
    // body draws where a page points at it is not listed too: a photograph somebody saves and then
    // finds already in the message. Shown as text, the body draws nothing, and all of them are.
    files: Vec<Attached>,
) -> RenderedBody {
    let (written, truncated) = as_much_as_is_read(shown);

    // Measured before anything is drawn from it, by the parser that draws it. `nesting` says what
    // each bound is and what it was measured against. A document past any of them, or one that
    // takes too long to write out, is shown as text.
    //
    // Measured once more when it is cleaned, because the window reads that anew, and what it makes
    // of it is not always the tree it was written from. An element the cleaning drops can be what
    // kept two others apart: a paragraph in a marquee in a paragraph ends the outer one once the
    // marquee is gone, and all that is left open there is made again in every paragraph after it.
    //
    // All of a body is measured together both times, so a message in many parts comes to no more
    // than a message in one.
    let pages = written.iter().filter_map(|piece| match piece {
        Written::Page(html) => Some(&**html),
        Written::Text(_) | Written::Picture(_) => None,
    });
    let body = match bound_passed_by_all(pages, ReadAs::Body) {
        Some(bound) => Err(bound),
        None => drawn(&written, truncated, pictures, declined, remote)
            .ok_or(Bound::Time)
            .and_then(|drawn| bound_passed(&drawn.0.html, ReadAs::Cleaned).map_or(Ok(drawn), Err)),
    };

    match body {
        Ok((body, in_place)) => RenderedBody {
            attachments: files
                .into_iter()
                .filter(|file| !in_place.contains(&file.at))
                .collect(),
            ..body
        },
        Err(bound) => RenderedBody {
            attachments: files,
            ..in_place_of_markup(read, bound)
        },
    }
}

/// What a message whose markup is past a bound is shown as.
///
/// Never the markup itself: a reader shown `<div>` and `&lt;` has been shown the source, and the
/// source has a view of its own. In place of each page is the text its sender wrote beside it, which
/// is what they wrote for a client that cannot show it; where there is none, the words of the
/// markup, taken out by a scan that builds no tree. Either way it is escaped text, so nothing the
/// message wrote is read as markup here. A message with no words in it at all is said to have
/// nothing to show, which is the sentence that points the reader at its source.
fn in_place_of_markup(read: &[Piece<'_>], bound: Bound) -> RenderedBody {
    let (written, mut truncated) = as_much_as_is_read(read);
    let (mut pages, mut bytes) = (0, 0);

    let words = words::one_under_another(written.into_iter().filter_map(|piece| match piece {
        Written::Text(text) => Some(text.into_owned()),
        Written::Page(html) => {
            let (words, capped) = text_instead::words_of_markup(&html, LARGEST_BODY);
            truncated |= capped;
            pages += 1;
            bytes += html.len();
            Some(words)
        }
        Written::Picture(_) => None,
    }));
    let shown = match words.is_empty() {
        true => RenderedBody::nothing(),
        false => {
            let shown = from_text(&words, Addresses::Linked);
            RenderedBody {
                truncated: truncated || shown.truncated,
                ..shown
            }
        }
    };

    // Said in the journal because nothing on screen says it: a reader looking at a reply as text
    // cannot tell a message written as text from one this build declined to draw, and whoever reads
    // a report needs to.
    use crate::ports::journal::{Journal, Note, Value, Word};

    let journal = crate::infrastructure::journal::journal();
    if journal.keeps(Note::Detail) {
        let why = match bound {
            Bound::Depth => Word::TooDeep,
            Bound::Elements => Word::TooMany,
            Bound::Weight => Word::TooLarge,
            Bound::Time => Word::TooLongToRead,
            Bound::Look => Word::TooCostly,
        };
        journal.write_down(
            Note::Detail,
            "body.shownAsText",
            &[
                ("why", Value::Word(why)),
                ("textPart", Value::Yes(pages == 0)),
                ("truncated", Value::Yes(shown.truncated)),
                ("bytes", Value::Bytes(bytes as u64)),
            ],
        );
    }

    shown
}

/// What a piece of a body with others beside it stands in: a block that holds all of it, whatever it
/// floats, with room before the next.
const A_PIECE: &str = "<div style=\"display:flow-root;margin:0 0 12px\">";

/// The pieces drawn one under another, and the places of the pictures drawn where a page points at
/// them, or nothing where writing them out takes too long.
///
/// Each page is cleaned against the allowlist on its own, with every picture and link it names
/// counted and put behind a name, so that nothing left open in one reaches into the next. Only for
/// pages within every bound: this is where one becomes a tree.
fn drawn(
    written: &[Written<'_>],
    mut truncated: bool,
    pictures: Vec<Carried>,
    declined: HashSet<String>,
    remote: Pictures,
) -> Option<(RenderedBody, HashSet<u32>)> {
    let began = std::time::Instant::now();

    let blocked = Arc::new(AtomicU32::new(0));
    let not_shown = Arc::new(AtomicU32::new(0));
    let written_in: Arc<Mutex<Vec<InlinePart>>> = Arc::new(Mutex::new(Vec::new()));
    let declined = Arc::new(declined);
    let offered: Arc<Mutex<Vec<Link>>> = Arc::new(Mutex::new(Vec::new()));
    let pointed_at: Arc<Mutex<Vec<Link>>> = Arc::new(Mutex::new(Vec::new()));
    let inside: Arc<HashMap<String, String>> = Arc::new(
        pictures
            .iter()
            .filter_map(|picture| Some((picture.pointed_at.clone()?, picture.part.name.clone())))
            .collect(),
    );
    let counting = || Counting {
        blocked: Arc::clone(&blocked),
        not_shown: Arc::clone(&not_shown),
        written_in: Arc::clone(&written_in),
        declined: Arc::clone(&declined),
    };

    let writing = Writing::begins();
    let mut room = stylesheets::Room::whole();
    let mut pages = Vec::new();
    for piece in written {
        let Written::Page(html) = piece else {
            continue;
        };
        let cleaned = cleaner(
            counting(),
            Arc::clone(&inside),
            Arc::clone(&offered),
            Arc::clone(&pointed_at),
            remote,
        )
        .clean(html);
        let cleaned = writing.piece(|into| cleaned.write_to(into))?;

        // A message's own stylesheet, which the sanitizer lets through whole, is written anew here,
        // and its pictures take the same road as every other: the address leaves and a name served
        // from here takes its place. Done after the cleaning rather than before, on text the
        // sanitizer has already vouched for — and the golden test pins that nothing between those
        // tags is ever markup, so where a block ends is not a question.
        let cleaned = styles_that_draw::stylesheets_pointing_at_pictures(
            &cleaned,
            &mut room,
            &counting(),
            &pointed_at,
            remote,
            &inside,
        );
        pages.push(with_places_to_break(cleaned));
    }

    // A picture a page points at is drawn there and not where it stands in the message as well.
    let in_place: HashSet<u32> = {
        let named: HashSet<&str> = pages
            .iter()
            .flat_map(|page| serving::names_in(page))
            .collect();
        pictures
            .iter()
            .filter(|picture| named.contains(picture.part.name.as_str()))
            .map(|picture| picture.at)
            .collect()
    };

    let standing: HashMap<u32, &Carried> = pictures
        .iter()
        .filter(|picture| !in_place.contains(&picture.at))
        .map(|picture| (picture.at, picture))
        .collect();
    let mut links = Vec::new();
    let mut cleaned = String::new();
    let mut pages = pages.into_iter();
    for piece in written {
        let drawn = match piece {
            Written::Page(_) => pages.next(),
            Written::Text(text) => {
                let shown = from_text(text, Addresses::Linked);
                truncated |= shown.truncated;
                links.extend(shown.links);
                Some(shown.html)
            }
            Written::Picture(at) => standing.get(at).map(|picture| {
                let mut called = String::new();
                escape_into(&mut called, &picture.called);
                format!("<img src=\"/{}\" alt=\"{called}\">", picture.part.name)
            }),
        };
        let Some(drawn) = drawn else {
            continue;
        };

        // A message in one piece is that piece and nothing around it.
        if written.len() == 1 {
            cleaned = drawn;
            continue;
        }
        cleaned.push_str(A_PIECE);
        cleaned.push_str(&drawn);
        cleaned.push_str("</div>");
    }

    let named = serving::names_in(&cleaned);

    // Only the ones the body actually refers to: a part nobody points at is an attachment, and an
    // attachment is not something to hold in memory for the sake of a picture nobody asked for.
    let mut referred: Vec<InlinePart> = pictures
        .into_iter()
        .map(|picture| picture.part)
        .filter(|part| named.contains(part.name.as_str()))
        .collect();

    // The ones the body carried in itself, held under the names the cleaning gave them.
    referred.extend(
        written_in
            .lock()
            .expect("the lock is never poisoned")
            .drain(..)
            .filter(|part| named.contains(part.name.as_str())),
    );

    // Only the ones that survived the cleaning: a link inside markup the sanitizer dropped was
    // given a name and then thrown away with the element that carried it.
    links.extend(
        offered
            .lock()
            .expect("the lock is never poisoned")
            .drain(..)
            .filter(|link| named.contains(link.name.as_str())),
    );

    let pointed_at: Vec<Link> = pointed_at
        .lock()
        .expect("the lock is never poisoned")
        .drain(..)
        .filter(|picture| named.contains(picture.name.as_str()))
        .collect();

    let body = RenderedBody {
        // Listed by whoever asked for the drawing, because a body shown as text lists more.
        attachments: Vec::new(),
        declares_colours: names_a_colour(&cleaned),
        html: cleaned,
        parts: referred,
        links,
        remote: pointed_at,
        kind: BodyKind::Html,
        remote_blocked: blocked.load(Ordering::SeqCst),
        remote_not_shown: not_shown.load(Ordering::SeqCst),
        remote_not_had: 0,
        truncated,
    };

    // One line saying what the reader is about to be told and what is behind it. The three counters
    // reach the screen as two sentences and a button, and a person reading "nine pictures are not
    // shown here" cannot tell which of four different things happened — the message named a picture
    // it does not carry, or an address this build does not fetch, or a kind it does not draw. Here
    // they are apart, beside how many are actually held, which is the number the sentences never
    // say and the only one that says whether anything will appear.
    use crate::ports::journal::{Journal, Note, Value, Word};

    let journal = crate::infrastructure::journal::journal();
    if journal.keeps(Note::Detail) {
        journal.write_down(
            Note::Detail,
            "body.rendered",
            &[
                ("kind", Value::Word(Word::Html)),
                ("held", Value::Count(body.parts.len() as u64)),
                ("toFetch", Value::Count(body.remote.len() as u64)),
                ("blocked", Value::Count(u64::from(body.remote_blocked))),
                ("notShown", Value::Count(u64::from(body.remote_not_shown))),
                ("links", Value::Count(body.links.len() as u64)),
                ("truncated", Value::Yes(body.truncated)),
                ("bytes", Value::Bytes(body.html.len() as u64)),
                ("took", Value::Millis(began.elapsed().as_millis() as u64)),
            ],
        );
    }

    Some((body, in_place))
}

/// Whether the addresses in a text are offered as links.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Addresses {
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
fn from_text(text: &str, addresses: Addresses) -> RenderedBody {
    // As much as this build shows, and of that as much as the engine sets in the time a message is
    // given: letters that join or stack cost it a hundred times what others do.
    let within = letters::as_much_as_is_set(cut_at_character(text, LARGEST_BODY));
    let truncated = within.len() < text.len();

    let mut found = match addresses {
        Addresses::Linked => links_in(within),
        Addresses::AsWritten => Vec::new(),
    };
    // Each becomes an element, and there are no more of those than in any other message.
    found.truncate(nesting::MOST_ELEMENTS);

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
    links: &mut std::iter::Peekable<std::vec::IntoIter<links_in_text::TextLink>>,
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
                offered.push(Link {
                    name,
                    url: link.url.into(),
                });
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
fn escape_into(document: &mut String, text: &str) {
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

/// What the cleaning keeps a running answer in.
///
/// One value rather than six arguments: what a picture turned out to be is one question with
/// several answers, and the cleaner is handed the place to put them.
struct Counting {
    blocked: Arc<AtomicU32>,
    not_shown: Arc<AtomicU32>,
    written_in: Arc<Mutex<Vec<InlinePart>>>,
    declined: Arc<std::collections::HashSet<String>>,
}

/// How many columns or rows a cell takes: what the digits its attribute begins with come to, and at
/// most the thousand a browser allows it in columns. Nothing where that is no number of either.
fn places_taken(written: &str) -> Option<u32> {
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
fn cleaner(
    counting: Counting,
    inside: Arc<HashMap<String, String>>,
    offered: Arc<Mutex<Vec<Link>>>,
    pointed_at: Arc<Mutex<Vec<Link>>>,
    remote: Pictures,
) -> ammonia::Builder<'static> {
    let mut builder = ammonia::Builder::default();

    builder
        .tags(std::collections::HashSet::from([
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
        .generic_attributes(std::collections::HashSet::from(["title", "style", "align"]))
        // `src` and `href` are listed here and then always removed by the filter below. An
        // attribute the sanitizer drops on its own never reaches that filter, and what the reader
        // is told — how many pictures a message wanted to fetch — is counted there.
        .tag_attributes(std::collections::HashMap::from([
            (
                "img",
                std::collections::HashSet::from(["alt", "src", "width", "height"]),
            ),
            ("a", std::collections::HashSet::from(["href"])),
            (
                "td",
                std::collections::HashSet::from([
                    "colspan", "rowspan", "width", "height", "valign", "bgcolor",
                ]),
            ),
            (
                "th",
                std::collections::HashSet::from([
                    "colspan", "rowspan", "width", "height", "valign", "bgcolor",
                ]),
            ),
            (
                "table",
                std::collections::HashSet::from([
                    "width",
                    "border",
                    "cellpadding",
                    "cellspacing",
                    "bgcolor",
                ]),
            ),
            ("tr", std::collections::HashSet::from(["valign", "bgcolor"])),
        ]))
        // The schemes a message may plausibly carry, listed so that an attribute holding one
        // reaches the filter below, which is what decides. Anything else -- a `javascript:` link
        // above all -- is dropped before that, by the sanitizer itself.
        //
        // `data` is here so a picture written into the body reaches the filter and is decoded
        // there. Dropped before it, the whole element went with it: no picture, no count, and
        // nothing on screen to say why. It is still only ever a picture: the filter serves what it
        // can decode as one and removes everything else, and `openable` keeps it out of links.
        .url_schemes(std::collections::HashSet::from([
            "http", "https", "mailto", "cid", "data",
        ]))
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

#[cfg(test)]
mod tests;

#[cfg(test)]
mod long_thread_tests;

#[cfg(test)]
mod pieces_drawn_tests;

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
fn as_an_address(value: &str) -> String {
    value
        .chars()
        .filter(|character| !matches!(character, '\t' | '\n' | '\r'))
        .collect::<String>()
        .trim()
        .to_owned()
}
