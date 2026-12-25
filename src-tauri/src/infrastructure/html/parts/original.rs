//! A message passed on in its own form.
//!
//! What goes beneath what the person writes when a message is passed on with its look: its markup,
//! read into a tree and written back out as one document, with every part the message was written in;
//! what it says as text, for whoever reads no markup; and the pictures its markup draws by name. Cut
//! down from the message as it is passed on, behind the guards a body is shown behind, because
//! reading the markup is parsing what a stranger wrote.
//!
//! Joining it to what the person writes reads nothing. The document is kept as the two pieces it
//! was written from, which meet where its drawing begins, and what the person wrote goes between
//! them, escaped, when the message is written for sending. A place found by looking through the
//! markup for a tag would be a second reader of what the parser read, and the two disagree wherever
//! a stranger makes them.

use std::collections::HashSet;

use dom_query::{Document, NodeData, NodeRef, SerializableNodeRef};
use html5ever::serialize::{serialize, SerializeOpts, TraversalScope};
use mail_builder::headers::content_type::ContentType;
use mail_builder::mime::{BodyPart, MimePart};
use mail_parser::{Message, PartKind};

use lyonoyl_domain::outgoing::{Original, OriginalPicture, HEAVIEST_MESSAGE};

use super::files::as_it_was_sent;
use super::pieces::{as_much_as_is_read, Body, Written};
use crate::infrastructure::html::cost::guards::Writing;
use crate::infrastructure::html::cost::nesting::{bound_passed_by_all, ReadAs};
use crate::infrastructure::html::styles::styling::{
    filtered_style, pictures_pointed_at, ThePicture,
};
use crate::infrastructure::html::text::typed::{self, Colours};
use crate::infrastructure::html::{picture_served_as, A_PIECE};

/// The longest name a picture may be drawn by and still be passed on with it.
///
/// The name is written back into a header of the message that carries it, and a header line holds
/// 998 characters with its name in front.
const LONGEST_PICTURE_NAME: usize = 250;

/// The message cut down to what draws it, with `text` as what it says, and where in the message
/// each picture it takes along sits, for the files passed on beside it to leave out.
///
/// Nothing for a message with no markup, one whose markup is its text and nothing more — what this
/// application sends beside what a person typed — one whose markup has no body to draw in — a page
/// of frames — one past what this build reads into a tree, or one heavier than a message may be on
/// its own. Each of those is passed on as text, which the person can edit.
///
/// A message in several parts goes as one document: the first page of it with everything before and
/// after in its place. A picture that stands between them, which nothing points at, goes as a file.
///
/// A picture goes inside when its markup draws it, by the name after `cid:` in a picture's source
/// or in a style that draws it, once, if it is of a kind this build draws and under a name that can
/// be written back into a header as it was. Any other part stays a file beside the message, as it
/// is when a message is passed on as text, and that includes an attachment carrying such a name.
pub(super) fn cut_down(parsed: &Message<'_>, text: &str) -> Option<(Original, HashSet<u32>)> {
    let body = Body::of(parsed);
    let (written, cut) = as_much_as_is_read(&body.shown);
    let pages: Vec<&str> = written
        .iter()
        .filter_map(|piece| match piece {
            Written::Page(markup) => Some(&**markup),
            Written::Text(_) | Written::Picture(_) => None,
        })
        .collect();
    if pages.is_empty() || says_only_its_text(&written, &as_much_as_is_read(&body.read).0) {
        return None;
    }

    // The bounds a body is drawn within, and for the same reason: reading a tree costs what the
    // tree is, and that is whoever wrote it's to choose.
    if cut || bound_passed_by_all(pages, ReadAs::Page).is_some() {
        return None;
    }

    let (opening, drawing, drawn) = as_one_document(&written)?;

    let mut inside = HashSet::new();
    let mut taken: std::collections::HashMap<&str, (usize, u32)> = std::collections::HashMap::new();
    let mut pictures: Vec<OriginalPicture> = Vec::new();
    for part in parsed.root().parts() {
        if !matches!(part.kind(), PartKind::Binary | PartKind::InlineBinary) {
            continue;
        }
        let Some(named) = part
            .content_id()
            .map(|named| named.trim_matches(|c| c == '<' || c == '>'))
            .filter(|named| writable(named) && drawn.contains(*named))
        else {
            continue;
        };
        let Some(content_type) = part
            .content_type()
            .filter(|kind| kind.ctype().eq_ignore_ascii_case("image"))
            .and_then(|kind| kind.subtype())
            .and_then(picture_served_as)
        else {
            continue;
        };
        // Damaged, it is one the reader does not draw either.
        let Some(bytes) = as_it_was_sent(&part) else {
            continue;
        };
        let picture = OriginalPicture {
            named: named.to_owned(),
            content_type: content_type.to_owned(),
            bytes: bytes.into_owned(),
        };
        let at = part.id();
        // The last part under a name is the one the reader draws, so it is the one that goes.
        match taken.get(named).copied() {
            Some((position, earlier)) => {
                inside.remove(&earlier);
                pictures[position] = picture;
                taken.insert(named, (position, at));
            }
            None => {
                taken.insert(named, (pictures.len(), at));
                pictures.push(picture);
            }
        }
        inside.insert(at);
    }

    let original = Original {
        opening,
        drawing,
        text: text.to_owned(),
        pictures,
    };

    (original.weighs() <= HEAVIEST_MESSAGE).then_some((original, inside))
}

/// Whether every page of a body is the markup of the text beside it and nothing more.
///
/// Its pieces go in pairs with the same pieces in words where each page has its text, so a footer
/// that a mailing list wrote under such a message stands beside itself.
fn says_only_its_text(shown: &[Written<'_>], read: &[Written<'_>]) -> bool {
    let shown: Vec<_> = shown
        .iter()
        .filter(|piece| !matches!(piece, Written::Picture(_)))
        .collect();

    shown.len() == read.len()
        && shown.into_iter().zip(read).all(|pair| match pair {
            (Written::Page(markup), Written::Text(text)) => {
                typed::is_the_markup_of(markup, &typed::in_a_text_box(text))
            }
            (shown, read) => matches!((shown, read), (Written::Text(_), Written::Text(_))),
        })
}

/// Whether a picture can go inside the message that passes its original on: one of a kind this build
/// draws, labelled as this build labels that kind, under a name that can be written into a header
/// as it is.
fn goes_inside(picture: &OriginalPicture) -> bool {
    writable(&picture.named)
        && picture_served_as(&picture.content_type) == Some(picture.content_type.as_str())
}

/// Whether a picture's name can be written back into a header as it was: letters, digits and marks
/// a header may hold, without the brackets that close a name or a space that ends one, and short
/// enough for one line.
fn writable(named: &str) -> bool {
    !named.is_empty()
        && named.len() <= LONGEST_PICTURE_NAME
        && named
            .bytes()
            .all(|byte| byte.is_ascii_graphic() && byte != b'<' && byte != b'>')
}

/// A body as one document, in two pieces that meet just inside its body, where the drawing begins, and
/// the names its pictures are drawn by.
///
/// The document is the first page of it. What stands before and after that page goes into its body
/// in turn, each in a block of its own: text as every message's text goes as markup (`typed`), and
/// another page by what its body holds, with its sheets.
fn as_one_document(written: &[Written<'_>]) -> Option<(String, String, HashSet<String>)> {
    let writing = Writing::begins();
    let mut opening = None;
    let mut drawing = String::new();
    let mut drawn = HashSet::new();
    let pieces: Vec<&Written<'_>> = written
        .iter()
        .filter(|piece| !matches!(piece, Written::Picture(_)))
        .collect();

    for piece in &pieces {
        let holds = match piece {
            Written::Page(markup) => {
                let page = page_of(markup, &writing)?;
                drawn.extend(page.drawn);
                match opening {
                    None => {
                        opening = Some(page.opening);
                        page.holds
                    }
                    Some(_) => page.sheets + &page.holds,
                }
            }
            Written::Text(text) => typed::boxed(&typed::in_a_text_box(text), None),
            Written::Picture(_) => continue,
        };

        // A page alone is passed on as it was, with nothing around it.
        if pieces.len() == 1 {
            drawing = holds;
            continue;
        }
        drawing.push_str(A_PIECE);
        drawing.push_str(&holds);
        drawing.push_str("</div>");
    }

    Some((opening?, format!("{drawing}</body></html>"), drawn))
}

/// A page read into a tree and written back out.
struct Page {
    /// Its declaration, its root, its head, and its body as they open.
    opening: String,
    /// The stylesheets of its head.
    sheets: String,
    /// What its body holds.
    holds: String,
    /// The names its pictures are drawn by.
    drawn: HashSet<String>,
}

/// The markup read into a tree and written back out as a page.
///
/// Written in pieces this build puts together, so the place its drawing begins at is known rather
/// than looked for: the document's declaration as the parser read it, its root and its body as they
/// open with nothing inside them, and what its head and its body hold as the parser writes them. A
/// declaration of the characters it is written in goes, and one saying what it is written in now
/// takes its place.
///
/// The declaration is kept as it was, because whether a document declares itself, and as what,
/// decides how an engine lays it out: a picture in a table that sits flush in one mode has a gap
/// under it in another, and a message cut into pictures is drawn with lines through it.
///
/// A picture is drawn by the name after `cid:` in its source, in a style attribute or in a
/// stylesheet, read by the readers the sanitizer reads them with, so a picture goes inside the
/// message where the reader would draw it.
fn page_of(markup: &str, writing: &Writing) -> Option<Page> {
    let document = Document::from(markup);
    let tree = document.root();

    let root = tree
        .element_children()
        .into_iter()
        .find(|node| named(node, "html"))?;
    let parts = root.element_children();
    let head = parts.iter().find(|node| named(node, "head"))?;
    let body = parts.iter().find(|node| named(node, "body"))?;

    for meta in head.element_children() {
        let declares_characters = named(&meta, "meta")
            && (meta.has_attr("charset")
                || meta
                    .attr("http-equiv")
                    .is_some_and(|value| value.eq_ignore_ascii_case("content-type")));
        if declares_characters {
            meta.remove_from_parent();
        }
    }

    let declared = tree
        .children()
        .iter()
        .find_map(|node| {
            node.query(|node| match &node.data {
                NodeData::Doctype {
                    name,
                    public_id,
                    system_id,
                } => Some(declaration(name, public_id, system_id)),
                _ => None,
            })
            .flatten()
        })
        .unwrap_or_default();

    let mut drawn = HashSet::new();
    let mut points_at = |address: &str| {
        if let Some(carried) = address.strip_prefix("cid:") {
            drawn.insert(carried.trim_matches(['<', '>']).to_owned());
        }
        ThePicture::NeverArriving
    };
    for picture in document.select("img[src]").nodes() {
        if let Some(source) = picture.attr("src") {
            points_at(&source);
        }
    }
    for styled in document.select("[style]").nodes() {
        if let Some(style) = styled.attr("style") {
            let _ = filtered_style(&style, &mut points_at);
        }
    }
    for sheet in document.select("style").nodes() {
        pictures_pointed_at(&sheet.text(), &mut points_at);
    }

    let mut sheets = String::new();
    for sheet in head.element_children() {
        if named(&sheet, "style") {
            sheets.push_str(&written(writing, &sheet, TraversalScope::IncludeNode)?);
        }
    }
    let in_head = written(writing, head, TraversalScope::ChildrenOnly(None))?;
    let holds = written(writing, body, TraversalScope::ChildrenOnly(None))?;

    body.remove_children();
    let body_opens = written(writing, body, TraversalScope::IncludeNode)?
        .strip_suffix("</body>")?
        .to_owned();
    root.remove_children();
    let root_opens = written(writing, &root, TraversalScope::IncludeNode)?
        .strip_suffix("</html>")?
        .to_owned();

    Some(Page {
        opening: format!(
            "{declared}{root_opens}<head><meta charset=\"utf-8\">{in_head}</head>{body_opens}"
        ),
        sheets,
        holds,
        drawn,
    })
}

/// A node written out as markup, or nothing where the document takes too long to write.
fn written(writing: &Writing, node: &NodeRef<'_>, scope: TraversalScope) -> Option<String> {
    let as_read = SerializeOpts {
        scripting_enabled: false,
        traversal_scope: scope,
        create_missing_parent: false,
    };

    writing.piece(|into| serialize(into, &SerializableNodeRef::from(*node), as_read))
}

/// Whether a node is the element of that name.
fn named(node: &NodeRef<'_>, name: &str) -> bool {
    node.node_name()
        .is_some_and(|written| written.eq_ignore_ascii_case(name))
}

/// A document's declaration, written back as the parser read it: its name, and the public and
/// system identifiers it gave.
///
/// An identifier ends at the quotation mark it opened with, so it can hold only the other kind, and
/// is written between the kind it does not hold.
fn declaration(name: &str, public: &str, system: &str) -> String {
    let quoted = |identifier: &str| match identifier.contains('"') {
        true => format!("'{identifier}'"),
        false => format!("\"{identifier}\""),
    };

    match (public.is_empty(), system.is_empty()) {
        (true, true) => format!("<!DOCTYPE {name}>"),
        (false, true) => format!("<!DOCTYPE {name} PUBLIC {}>", quoted(public)),
        (false, false) => format!(
            "<!DOCTYPE {name} PUBLIC {} {}>",
            quoted(public),
            quoted(system)
        ),
        (true, false) => format!("<!DOCTYPE {name} SYSTEM {}>", quoted(system)),
    }
}

/// The markup of a message that passes one on in its own form: what its writer wrote, drawn first,
/// and the message passed on beneath it.
///
/// What was written is text, and goes as every message's text goes as markup (`typed`): escaped,
/// a line a block of its own, spaces kept, quoted lines quoted and addresses linked. It carries its
/// own colours, because it sits inside the original's body, whose colours were chosen for what that
/// body draws; and on every element it is made of, because a rule of the original's sheet that
/// names an element, `div` or `a`, beats a colour the element would only have inherited.
pub fn beneath(written: &str, original: &Original) -> String {
    format!(
        "{}{}{}",
        original.opening,
        typed::boxed(written, Some(&ABOVE)),
        original.drawing
    )
}

/// The colours of what is written above a message passed on in its own form: those a page that
/// names none is drawn in, black on white and links blue.
const ABOVE: Colours = Colours {
    text: "#000000",
    ground: "#ffffff",
    link: "#0000ee",
};

/// What a message passing one on in its own form goes as: its text, and its markup with the
/// pictures that markup draws beside it, for whoever reads the one rather than the other.
///
/// The one writer of it, for the message sent and for the one the composer draws. Each picture is
/// asked again whether it may go inside: what is written comes from the drafts or the outbox, and a
/// label or a name read back from a damaged row is the one way a second header could be written
/// into a message. Cut by random boundaries, as a message sent from here is.
pub fn written_with<'x>(
    text: impl Into<BodyPart<'x>>,
    markup: impl Into<BodyPart<'x>>,
    pictures: &'x [OriginalPicture],
) -> MimePart<'x> {
    let boundary = || uuid::Uuid::new_v4().simple().to_string();

    let mut drawn = vec![MimePart::new("text/html", markup)];
    drawn.extend(
        pictures
            .iter()
            .filter(|picture| goes_inside(picture))
            .map(|picture| {
                MimePart::new(picture.content_type.as_str(), picture.bytes.as_slice())
                    .inline()
                    .cid(picture.named.as_str())
            }),
    );

    MimePart::new(
        ContentType::new("multipart/alternative").attribute("boundary", boundary()),
        vec![
            MimePart::new("text/plain", text),
            MimePart::new(
                ContentType::new("multipart/related").attribute("boundary", boundary()),
                drawn,
            ),
        ],
    )
}

/// The original as a message of its own, as a reader that shows a message would be handed one.
///
/// What the composer shows beneath what is being written, drawn the way the reader draws any
/// message, through the same sanitizer and the same frame.
pub fn as_message(original: &Original) -> Vec<u8> {
    let mut written = Vec::new();
    // Into memory, which does not fail.
    let _ = written_with(
        original.text.as_str(),
        format!("{}{}", original.opening, original.drawing),
        &original.pictures,
    )
    .write_part(&mut written);
    written
}

#[cfg(test)]
#[path = "original_tests.rs"]
mod tests;
