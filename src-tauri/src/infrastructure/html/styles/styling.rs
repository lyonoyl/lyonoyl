//! What a message may say about how it looks.
//!
//! Its own file because it is a list and a filter over it, read one entry at a time: a message that
//! cannot say how it looks is a message shown as something other than what was written, and inside
//! a frame with no network and no script the things CSS is usually cut for cannot happen. What can
//! is an engine kept busy, and the window with it: what makes it lay the same thing out over and
//! over is refused here, and what costs by how much of it there is, `look` counts.

/// The longest style attribute this build reads.
///
/// A declaration list is a list, and a message can send a very long one. Past this the attribute is
/// dropped whole rather than parsed: nothing a person wrote needs two kilobytes of it.
pub(in crate::infrastructure::html) const LONGEST_STYLE: usize = 2048;

/// What a message may say about how it looks.
///
/// Everything here describes text, spacing, colour or the size of a box. What is not here is
/// everything that positions something relative to the window, animates, or names a thing to fetch
/// or run. Mail is written in these properties; the ones left out are not what a newsletter is made
/// of, and each of them is a way to make a frame behave unlike a document.
const STYLE_PROPERTIES: [&str; 50] = [
    "background",
    "background-color",
    // The four a message draws a picture with. Their values reach here already rewritten: an
    // address a message wrote is gone by then and what is left is a name served from this
    // application, or `none`. Without them a background could be named and never drawn, which is
    // how a logo became an empty box that no counter and no notice ever mentioned.
    "background-image",
    "background-position",
    "background-repeat",
    "background-size",
    "border",
    "border-bottom",
    "border-collapse",
    "border-color",
    "border-left",
    "border-radius",
    "border-right",
    "border-spacing",
    "border-style",
    "border-top",
    "border-width",
    "box-sizing",
    "clear",
    "color",
    "display",
    "float",
    "font",
    "font-family",
    "font-size",
    "font-style",
    "font-variant",
    "font-weight",
    "height",
    "letter-spacing",
    "line-height",
    "list-style",
    "list-style-type",
    "margin",
    "margin-bottom",
    "margin-left",
    "margin-right",
    "margin-top",
    "max-height",
    "max-width",
    "min-height",
    "min-width",
    "opacity",
    "overflow-wrap",
    "padding",
    "padding-bottom",
    "padding-left",
    "padding-right",
    "padding-top",
    "text-align",
];

/// The rest of what a message may say about how it looks.
///
/// A second list only because the first is as long as an array literal wants to be.
const MORE_STYLE_PROPERTIES: [&str; 8] = [
    "text-decoration",
    "text-transform",
    "vertical-align",
    "white-space",
    "width",
    "word-break",
    "table-layout",
    "text-indent",
];

/// A presentational attribute's value, when it is one this build passes on.
///
/// The attributes that predate CSS carry a number, a percentage, a colour or a keyword. Anything
/// longer, or carrying anything else, is not one of those.
pub(crate) fn plain_value(value: &str) -> Option<String> {
    let value = value.trim();

    let plain = value.len() <= 32
        && !value.is_empty()
        && value
            .chars()
            .all(|character| character.is_ascii_alphanumeric() || "#%. -".contains(character));

    plain.then(|| value.to_owned())
}

/// Whether a value is one this build will pass on.
///
/// Not a CSS parser — a refusal. What it looks for is the shapes that make a declaration something
/// other than a declaration: a thing to fetch, a thing to run, a comment that hides the rest of the
/// list from a reader's eye, an escape that spells one of those in another alphabet, a value kept in
/// another attribute, where nobody here has looked at it.
fn safe_value(value: &str) -> bool {
    let lowered = value.to_ascii_lowercase();

    // `url(` is refused unless every one of them is a name this build minted a moment ago —
    // `url(/` and sixty-four hex characters, which is what a picture served from here looks like
    // and what nothing a message can write looks like. The addresses were taken out and replaced
    // before this ran; anything still spelled as an address here was not, and is refused whole.
    if lowered.contains("url(") && !every_url_is_one_of_ours(&lowered) {
        return false;
    }

    !lowered.is_empty()
        && ![
            "expression(",
            "attr(",
            "javascript:",
            "image-set(",
            "-moz-binding",
            "behavior",
            "/*",
            "*/",
            "@",
            "\\",
            "<",
            ">",
            "&#",
        ]
        .iter()
        .any(|forbidden| lowered.contains(forbidden))
}

/// A value as the engine reads it, in small letters, without `!important` and without the words in
/// its quotes; or nothing where it is not one value.
///
/// A quote or a bracket left open, or a `;` outside both, is where this build and the engine would
/// part ways over what belongs to the declaration: `font-family:"(";float:left` is one declaration
/// to whoever counts brackets inside quotes and two to the engine.
pub(in crate::infrastructure::html) fn bare(value: &str) -> Option<String> {
    let mut bare = String::with_capacity(value.len());
    let mut quoted = None;
    let mut open = 0usize;

    for character in value.chars() {
        match (quoted, character) {
            (Some(quote), _) if character == quote => quoted = None,
            (Some(_), '\n' | '\r' | '\x0C') => return None,
            (Some(_), _) => {}
            (None, '"' | '\'') => quoted = Some(character),
            (None, ';' | '{' | '}' | '[' | ']') => return None,
            (None, _) => {
                match character {
                    '(' => open += 1,
                    ')' => open = open.checked_sub(1)?,
                    _ => {}
                }
                bare.push(character.to_ascii_lowercase());
            }
        }
    }

    if quoted.is_some() || open > 0 {
        return None;
    }

    let said = match bare.rsplit_once('!') {
        Some((said, important)) if important.trim() == "important" => said,
        Some(_) => return None,
        None => &bare,
    };

    Some(said.trim().to_owned())
}

/// What an element may say it is displayed as.
///
/// A grid is not among them: the engine lays out what is inside to tell how wide its columns are,
/// and again for every grid outside. Without its columns, which are not among what a message may
/// say, a grid is a stack of blocks, and a stack of blocks is what is left of it. Nor is what would
/// put an element where `look` does not count it: `contents`, whose parts the engine gives to the
/// table around, and the words that pass on what another element said.
const DISPLAYS: [&str; 18] = [
    "-webkit-box",
    "-webkit-inline-box",
    "block",
    "flex",
    "flow-root",
    "inline",
    "inline-block",
    "inline-flex",
    "inline-table",
    "list-item",
    "none",
    "table",
    "table-caption",
    "table-cell",
    "table-footer-group",
    "table-header-group",
    "table-row",
    "table-row-group",
];

/// Whether what it costs the engine is known here, however the boxes that say it lie in one another.
///
/// A height of as much as there is room for is not: the engine lays out what is inside to tell, and
/// again for every one of those outside.
fn at_a_known_cost(property: &str, bare: &str) -> bool {
    match property {
        "display" => DISPLAYS.contains(&bare),
        "float" => matches!(bare, "left" | "none" | "right"),
        "height" | "min-height" | "max-height" => {
            !(bare.contains("available") || bare.contains("stretch"))
        }
        _ => true,
    }
}

/// Whether a declaration has a picture or a gradient drawn under what the element holds.
pub(in crate::infrastructure::html) fn draws_under(property: &str, value: &str) -> bool {
    PROPERTIES_THAT_DRAW.contains(&property)
        && ["url(", "gradient("]
            .iter()
            .any(|drawn| value.to_ascii_lowercase().contains(drawn))
}

/// Whether a declaration says something of the face letters are set in.
pub(super) fn says_a_face(property: &str) -> bool {
    matches!(
        property,
        "font" | "font-family" | "font-size" | "font-style" | "font-weight"
    )
}

/// Whether a rule of a stylesheet may say it.
///
/// A rule falls on every element of a name at once, and `look` counts what the elements say
/// themselves. So what is counted there cannot be said here: a float, a room or a height given as a
/// share, that something is a table, whose height is, and that it stands in a line.
fn said_by_a_rule(property: &str, bare: &str) -> bool {
    match property {
        "display" => bare != "inline" && !bare.contains("table"),
        "float" => bare == "none",
        "height" | "min-height" | "max-height" => !bare.contains('%'),
        _ => !(property.starts_with("padding") && bare.contains('%')),
    }
}

/// What became of one address a stylesheet points at.
pub(crate) enum ThePicture {
    /// Served from here, under this name.
    ServedAs(String),
    /// Not fetched, and the reader may ask: a picture from a host, on a message opened without
    /// asking for them.
    NotAskedFor,
    /// Nothing will make this one appear: not an address this build fetches, or no name to be had.
    NeverArriving,
}

/// The longest stylesheet this build will walk looking for pictures.
///
/// A `<style>` block arrives as one text node and a message chooses how long it is, up to the whole
/// of `LARGEST_BODY`. A bound that is checked before the walk rather than inside it is the only kind
/// that bounds the walk.
pub(in crate::infrastructure::html) const LONGEST_STYLESHEET: usize = 64 * 1024;

/// The properties whose value names a picture this build serves.
///
/// Deliberately two, and deliberately not "every property that can hold a `url(`". `@import`,
/// `@font-face`'s `src`, a `cursor`, a `list-style-image` are all `url(` and none of them is a
/// picture: taking their addresses out would send this application to fetch a stylesheet, a font
/// or a pointer, hold the answer as a picture, and tell the reader a picture did not arrive. An
/// address anywhere else is refused with the value it is in.
const PROPERTIES_THAT_DRAW: [&str; 2] = ["background", "background-image"];

fn draws_a_picture(property: &str) -> bool {
    PROPERTIES_THAT_DRAW.contains(&property)
}

/// One of the two places where a message's own writing is put aside unread.
///
/// Neither moves a counter and neither reaches the screen, so from the outside they look exactly
/// like a message that had no pictures — which is the shape of every report that says the notice
/// and the window disagree.
pub(super) fn said_a_bound_was_crossed(event: &'static str, length: usize) {
    use crate::ports::journal::{Journal, Note, Value, Word};

    let journal = crate::infrastructure::journal::journal();
    if journal.keeps(Note::Detail) {
        journal.write_down(
            Note::Detail,
            event,
            &[
                ("why", Value::Word(Word::TooLongToRead)),
                ("bytes", Value::Bytes(length as u64)),
            ],
        );
    }
}

/// A declaration list, split where a declaration really ends.
///
/// Not on every `;`: one inside `url(...)` belongs to the address — `data:image/gif;base64,…` is a
/// picture a message carries, written with two of them — and splitting there leaves two fragments,
/// neither of which is a declaration and one of which is half a picture.
///
/// Brackets are counted rather than matched, because that is all this needs to know: every byte it
/// looks at is ASCII, so no index it hands out can land inside a character.
pub(in crate::infrastructure::html) fn declarations(style: &str) -> Vec<&str> {
    let mut found = Vec::new();
    let mut from = 0;
    let mut depth = 0usize;

    for (at, byte) in outside_quotes(style) {
        match byte {
            b'(' => depth += 1,
            b')' => depth = depth.saturating_sub(1),
            b';' if depth == 0 => {
                found.push(&style[from..at]);
                from = at + 1;
            }
            _ => {}
        }
    }

    found.push(&style[from..]);
    found
}

/// The declarations of a cleaned style, each its property and its value.
pub(in crate::infrastructure::html) fn properties_in(style: &str) -> Vec<(&str, &str)> {
    declarations(style)
        .into_iter()
        .filter_map(|declaration| declaration.split_once(':'))
        .collect()
}

/// What these declarations come to say of one thing, which any of the properties `spoken_of` may
/// speak of: of several the engine goes by the last, or by the last `!important` where there is one.
/// Nothing where none speaks of it.
pub(in crate::infrastructure::html) fn settled(
    style: &[(&str, &str)],
    spoken_of: &[&str],
) -> String {
    style
        .iter()
        .filter(|(property, _)| spoken_of.contains(property))
        .max_by_key(|(_, value)| value.contains('!'))
        .and_then(|(_, value)| bare(value))
        .unwrap_or_default()
}

/// Whether an element that says this of its look is not drawn, nor anything in it.
pub(in crate::infrastructure::html) fn is_hidden(style: &[(&str, &str)]) -> bool {
    settled(style, &["display"]) == "none" || in_pixels(&settled(style, &["opacity"])) == Some(0.0)
}

/// How many pixels a length comes to, where that is the same wherever it stands: none of any unit,
/// and so many of one that is told from nothing around it.
pub(in crate::infrastructure::html) fn in_pixels(length: &str) -> Option<f32> {
    let unit = length
        .find(|character: char| !"+-.0123456789".contains(character))
        .unwrap_or(length.len());
    let (number, unit) = length.split_at(unit);
    let number: f32 = number.parse().ok()?;
    let pixels = match unit {
        "px" => 1.0,
        "pt" => 4.0 / 3.0,
        "pc" | "rem" => 16.0,
        "in" => 96.0,
        "cm" => 96.0 / 2.54,
        "mm" => 9.6 / 2.54,
        "q" => 2.4 / 2.54,
        _ if number == 0.0 => 0.0,
        _ => return None,
    };

    Some(number * pixels)
}

/// The bytes of a stretch of CSS that stand outside its quotes and its addresses, each with its
/// place.
///
/// Inside quotes a `;`, a brace, or a bracket is a letter like any other, and so is a quote inside an
/// address written without them. A quote is closed by its like, or by the end of the line, where the
/// engine gives it up.
pub(super) fn outside_quotes(css: &str) -> impl Iterator<Item = (usize, u8)> + '_ {
    let bytes = css.as_bytes();
    let mut quoted = None;
    let mut at = 0;

    std::iter::from_fn(move || {
        while let Some(&byte) = bytes.get(at) {
            let here = at;
            at += 1;

            match (quoted, byte) {
                // What a backslash stands before is a letter, a quote among them.
                (_, b'\\') => at += 1,
                (Some(quote), _) if byte == quote || byte == b'\n' => quoted = None,
                (Some(_), _) => {}
                (None, b'"' | b'\'') => quoted = Some(byte),
                (None, b'(') if names_an_address(&bytes[..here]) => {
                    match one_url_token(&css[at..]) {
                        Some((_, past)) => at += past,
                        None => return Some((here, byte)),
                    }
                }
                (None, _) => return Some((here, byte)),
            }
        }

        None
    })
}

/// Whether what stands before a bracket makes it the bracket of an address.
fn names_an_address(before: &[u8]) -> bool {
    before
        .last_chunk::<3>()
        .is_some_and(|name| name.eq_ignore_ascii_case(b"url"))
}

/// Where one `url(` token ends and what it names, measured from the byte after `url(`.
///
/// The tokenizer's rule rather than "up to the first `)`". A quoted address runs to its matching
/// quote and the `)` comes after it, so `url("logo(1).png")` is one address and not a truncated
/// one — and truncating it was two faults at once: this application went and fetched
/// `https://host/logo(1`, an address nobody wrote, and what was left of the value re-opened a
/// string that swallowed every rule after it.
///
/// `None` where the shape is not one this build reads: an unclosed quote, a missing `)`, or a
/// backslash. Escapes are refused rather than resolved — CSS spells `url(` as `\75 rl(` and a
/// build that guesses at half of that is a build that reads an address one way and hands the
/// engine another. A token this returns nothing for is left as the message wrote it.
fn one_url_token(after: &str) -> Option<(&str, usize)> {
    let bytes = after.as_bytes();
    let mut at = 0;

    while at < bytes.len() && bytes[at].is_ascii_whitespace() {
        at += 1;
    }

    let (address, mut past) = match bytes.get(at)? {
        quote @ (b'"' | b'\'') => {
            let from = at + 1;
            let close = from + after[from..].find(char::from(*quote))?;
            (&after[from..close], close + 1)
        }
        _ => {
            // An unquoted address may not hold a bracket — the standard says so, and without this
            // `url(a(b))` would be read as `a(b` and leave the second bracket behind in a
            // declaration this build wrote. Looked for along with the end, so that a value of
            // nothing but `url(` is gone through once and not once for each.
            let close = at + after[at..].find(['(', ')'])?;
            if bytes[close] == b'(' {
                return None;
            }

            (after[at..close].trim_end(), close)
        }
    };

    while past < bytes.len() && bytes[past].is_ascii_whitespace() {
        past += 1;
    }

    if bytes.get(past) != Some(&b')') || address.contains('\\') {
        return None;
    }

    Some((address, past + 1))
}

/// Rewrites every picture one declaration's value points at to a name served from here.
///
/// The same road a picture in an `<img>` already travels, and for the same reason: a background
/// fetched from a host tells its owner the message was opened, the hour, and roughly where from.
/// So nothing is fetched by the frame — the address is taken out, this application fetches it if
/// the reader asked, and what goes into the stylesheet is a name that means nothing anywhere else.
///
/// An address that is not to be shown becomes `none`, which is a value every property that takes a
/// picture accepts. The declaration around it — the colour, the position, the repeat — is the
/// message's own and stays.
///
/// **The lowercase copy is made once.** Made inside the loop it was remade for every token, and the
/// walk cost the square of what it was handed: two megabytes of `url(` was minutes of one render
/// thread, there are four of those threads, and a thread that has begun cannot be stopped — four
/// such messages ended every message opened after them. What makes that safe now is the bound on
/// what is walked at all; this keeps the cost linear inside it, which is the difference between a
/// bound that has room to spare and one that is exactly as tight as it has to be.
/// `to_ascii_lowercase` maps only A–Z, one byte to one byte, so an offset found in the copy is the
/// same offset in the original.
fn pictures_a_value_points_at(
    value: &str,
    asked: &mut impl FnMut(&str) -> ThePicture,
) -> (String, u32, u32) {
    let lowered = value.to_ascii_lowercase();
    let mut written = String::with_capacity(value.len());
    let mut from = 0;
    let mut blocked = 0;
    let mut never = 0;

    while let Some(found) = lowered[from..].find("url(") {
        let at = from + found;
        let opens = at + "url(".len();

        written.push_str(&value[from..at]);

        let Some((address, past)) = one_url_token(&value[opens..]) else {
            // Not a shape this build reads. It stays as the message wrote it, and `safe_value`
            // refuses the whole value for it.
            written.push_str("url(");
            from = opens;
            continue;
        };

        match asked(address.trim()) {
            ThePicture::ServedAs(name) => {
                written.push_str("url(/");
                written.push_str(&name);
                written.push(')');
            }
            ThePicture::NotAskedFor => {
                blocked += 1;
                written.push_str("none");
            }
            ThePicture::NeverArriving => {
                never += 1;
                written.push_str("none");
            }
        }

        from = opens + past;
    }

    written.push_str(&value[from..]);

    (written, blocked, never)
}

/// Hands `asked` every picture a whole stylesheet draws: how the sheet of a message passed on in its
/// own form is read, which goes on as it was written. A sheet drawn here, `stylesheets` writes anew.
///
/// A stylesheet is not a declaration list, so the declarations are found before anything is read:
/// what sits between a `{` and the next brace is a declaration list, and everything else — the
/// selectors, `@import`, the head of an `@media` — is not. Nesting falls out of that on its own,
/// because the inner `{` ends the outer run.
pub(in crate::infrastructure::html) fn pictures_pointed_at(
    css: &str,
    mut asked: impl FnMut(&str) -> ThePicture,
) {
    if css.len() > LONGEST_STYLESHEET {
        // Left unread, so a picture nothing but this sheet draws stays a file beside the message.
        said_a_bound_was_crossed("stylesheet.tooLong", css.len());
        return;
    }

    let mut from = 0;
    let mut in_a_list = false;
    for (at, brace) in css.match_indices(['{', '}']) {
        if in_a_list {
            pictures_a_list_points_at(&css[from..at], &mut asked);
        }
        from = at + 1;
        in_a_list = brace == "{";
    }
    if in_a_list {
        pictures_a_list_points_at(&css[from..], &mut asked);
    }
}

/// The same for one list of declarations.
fn pictures_a_list_points_at(list: &str, asked: &mut impl FnMut(&str) -> ThePicture) {
    for declaration in declarations(list) {
        let Some((property, value)) = declaration.split_once(':') else {
            continue;
        };
        if draws_a_picture(&property.trim().to_ascii_lowercase()) {
            let _ = pictures_a_value_points_at(value, asked);
        }
    }
}

/// Whether every `url(` in this value names a picture served from here.
///
/// The one shape allowed: `url(/` then the name, then `)`. A name is thirty-two bytes of
/// randomness written as hex, minted for one render, so it cannot be spelled by a message and
/// cannot outlive the message it belongs to. No quotes, no spaces, no scheme, nothing else.
fn every_url_is_one_of_ours(lowered: &str) -> bool {
    let mut rest = lowered;

    while let Some(at) = rest.find("url(") {
        let after = &rest[at + "url(".len()..];
        let Some(close) = after.find(')') else {
            return false;
        };

        let inside = &after[..close];
        let Some(name) = inside.strip_prefix('/') else {
            return false;
        };

        if name.len() != NAME_HEX || !name.bytes().all(|byte| byte.is_ascii_hexdigit()) {
            return false;
        }

        rest = &after[close..];
    }

    true
}

/// How long a name written as hex is. Thirty-two bytes, two characters each.
const NAME_HEX: usize = 64;

/// Said out loud in a development build when a declaration that was going to draw a picture goes.
///
/// A picture a drawing property points at is counted like any other and the reader is told the
/// number. What this is for is the rest: a declaration dropped because its property is not one this
/// build passes on, or because its value carries something else that is refused. Such a picture
/// never becomes a picture as far as the rest of this application is concerned, so no counter
/// moves, no notice appears, and **Show pictures** cannot bring it back — a reader sees an empty
/// box where the message meant a logo and has nothing to press.
///
/// The declaration is not printed. It is written by whoever sent the message and can carry an
/// address, which section 6 keeps out of a log; what is said is that one went, which is the fact
/// that was missing.
fn a_picture_drawn_in_a_style_is_dropped(value: &str, property: &str) {
    if !value.to_ascii_lowercase().contains("url(") {
        return;
    }

    use crate::ports::journal::{Journal, Note, Value, Word};

    // The last of the quiet ways a picture goes. The declaration is dropped whole — its property is
    // not one this build passes on, or its value carries something else that is refused — and no
    // counter moves, so the reader is offered no number and no press. Which of the two it was is
    // the difference between "this build draws nothing with that property" and "the value had a
    // comment in it", and that is not a thing to work out by re-reading a message.
    let journal = crate::infrastructure::journal::journal();
    if journal.keeps(Note::Detail) {
        let known =
            STYLE_PROPERTIES.contains(&property) || MORE_STYLE_PROPERTIES.contains(&property);

        journal.write_down(
            Note::Detail,
            "picture.dropped",
            &[
                ("where", Value::Word(Word::InAStyleAttribute)),
                (
                    "why",
                    Value::Word(match known {
                        true => Word::NotAKindShownHere,
                        false => Word::NotFetchable,
                    }),
                ),
                ("knownProperty", Value::Yes(known)),
            ],
        );
    }
}

/// The declarations of a style attribute this build keeps, or nothing when it keeps none.
///
/// Rebuilt rather than trimmed: what leaves here is written by this function out of properties it
/// recognises and values it has looked at, so whatever shape the message wrote it in is gone.
pub(crate) fn filtered_style(
    style: &str,
    mut asked: impl FnMut(&str) -> ThePicture,
) -> (Option<String>, u32, u32) {
    // Before the walk and not after it. This is the bound on how much of a message's writing is
    // read at all, and a bound checked once the reading is done bounds nothing.
    if style.len() > LONGEST_STYLE {
        // Said out loud, because crossing it is otherwise the quietest way a picture disappears:
        // the whole attribute goes, nothing is counted, and the reader is told nothing at all.
        said_a_bound_was_crossed("style.tooLong", style.len());
        return (None, 0, 0);
    }

    what_is_kept(style, &mut asked, |_, _| true)
}

/// The declarations of one rule of a stylesheet this build keeps, or nothing when it keeps none.
///
/// The same filter a `style=` goes through, and `said_by_a_rule` after it.
pub(super) fn filtered_rule(
    declarations: &str,
    asked: &mut impl FnMut(&str) -> ThePicture,
) -> (Option<String>, u32, u32) {
    what_is_kept(declarations, asked, said_by_a_rule)
}

/// What this build keeps of a list of declarations, `allowed` having the last word on each.
fn what_is_kept(
    list: &str,
    asked: &mut impl FnMut(&str) -> ThePicture,
    allowed: impl Fn(&str, &str) -> bool,
) -> (Option<String>, u32, u32) {
    let mut kept: Vec<String> = Vec::new();
    let mut blocked = 0;
    let mut never = 0;

    for declaration in declarations(list) {
        let Some((property, value)) = declaration.split_once(':') else {
            continue;
        };
        let property = property.trim().to_ascii_lowercase();
        let value = value.trim();

        let known = STYLE_PROPERTIES.contains(&property.as_str())
            || MORE_STYLE_PROPERTIES.contains(&property.as_str());

        if !known {
            a_picture_drawn_in_a_style_is_dropped(value, &property);
            continue;
        }

        // Only a property that draws one, and the rewrite happens here rather than over the whole
        // attribute for a reason a reader is told about: what is counted has to be what survives.
        // Counted before this loop, a picture in a declaration the loop then dropped was a number
        // in front of somebody with nothing behind it and a press that could not help.
        let (value, went, gone) = match draws_a_picture(&property) {
            true => pictures_a_value_points_at(value, asked),
            false => (value.to_owned(), 0, 0),
        };

        let passes = safe_value(&value)
            && bare(&value)
                .is_some_and(|bare| at_a_known_cost(&property, &bare) && allowed(&property, &bare));
        if !passes {
            a_picture_drawn_in_a_style_is_dropped(&value, &property);
            continue;
        }

        blocked += went;
        never += gone;
        kept.push(format!("{property}:{value}"));
    }

    ((!kept.is_empty()).then(|| kept.join(";")), blocked, never)
}

#[cfg(test)]
#[path = "styling_tests.rs"]
mod tests;
