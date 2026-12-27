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

#[cfg(any(test, fuzzing))]
pub(crate) mod asked_of_any_message;
mod cleaning;
mod cost;
mod parts;
pub mod printing;
pub mod serving;
mod styles;
mod tags;
mod text;

// The module is one subject from outside: what a message turns into, whether that is something to
// show, something to search by, or something to pass on.
// The engine probe writes a message as costly as this build lets one be, and only a development
// build holds the probe: a release has nobody to read this name.
#[cfg(debug_assertions)]
pub(crate) use cost::nesting::MOST_ELEMENTS;
pub(crate) use parts::files::files_inside;
pub use parts::files::MimeParts;
pub use parts::original;
pub(crate) use parts::pieces::Body;
pub(crate) use parts::words::{only_says_base64, said_in};
pub use parts::words::{text_of, text_to_index, Read};
pub use text::links_in_text::links_in;
pub use text::typed;

use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex};

use mail_parser::MessageParser;

use cleaning::{cleaner, Counting};
use cost::guards::{self, behind_the_guards, Writing};
use cost::nesting::{bound_passed, bound_passed_by_all, Bound, ReadAs};
use parts::files::{pictures_declined, pictures_inside, Carried};
use parts::pieces::{as_much_as_is_read, Piece, Written};
use parts::words;
use styles::colours::names_a_colour;
use styles::{styles_that_draw, stylesheets};
use text::document::{escape_into, from_text, Addresses};
use text::long_words::with_places_to_break;
use text::text_instead;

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

#[cfg(test)]
mod tests;
