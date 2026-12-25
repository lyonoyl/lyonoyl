//! A message's own stylesheet, written anew out of the rules that can do anything.
//!
//! Cleaned, a message holds no class and no identifier, so the rules of its stylesheet with any work
//! left are those about elements by their names: `td`, `a:hover`, `table p`. They are read out of the
//! sheet and written again, every declaration through the filter a `style=` goes through. The rest
//! stays behind: a rule nothing answers to, whatever a sheet brings in, names, or animates, and what
//! is written in a way this build does not read.
//!
//! A sheet passed on as it came would be a program for the engine to run, on the thread the window
//! answers on, and nothing in its length would say what running it costs.

use super::styling::{
    declarations, filtered_rule, outside_quotes, said_a_bound_was_crossed, says_a_face, ThePicture,
    LONGEST_STYLESHEET,
};

/// How many selectors a message's stylesheets may come to, all of them together.
///
/// The engine tries every one on every element, so this many on as many elements as a message may
/// hold is a quarter of a second. A newsletter's rules about elements by their names run to a few
/// tens.
const MOST_SELECTORS: usize = 500;

/// How many names a selector may string together, `table tr td p` being four.
const LONGEST_SELECTOR: usize = 4;

/// The longest condition of an `@media` this build passes on.
const LONGEST_QUERY: usize = 256;

/// What an element may be asked for beside its name. Each is answered from the element itself or
/// from its place among its neighbors, and none from what lies inside it.
const STATES: [&str; 9] = [
    "active",
    "first-child",
    "focus",
    "hover",
    "last-child",
    "link",
    "nth-child(even)",
    "nth-child(odd)",
    "visited",
];

/// What is left of how much of one message's stylesheets is written anew.
pub(in crate::infrastructure::html) struct Room {
    selectors: usize,
    /// How many bytes of declarations are gone through, those of the rules that are kept.
    declarations: usize,
}

impl Room {
    pub(in crate::infrastructure::html) fn whole() -> Self {
        Self {
            selectors: MOST_SELECTORS,
            declarations: LONGEST_STYLESHEET,
        }
    }
}

/// What is kept of a sheet, and how many of the pictures it draws were left out: those the reader
/// may ask for, and those that never arrive.
#[derive(Default)]
struct Kept {
    css: String,
    blocked: u32,
    never: u32,
}

/// A stylesheet written anew, with the pictures it draws served from here, and how many of them were
/// left out: those the reader may ask for, and those that never arrive.
pub(in crate::infrastructure::html) fn rebuilt(
    css: &str,
    room: &mut Room,
    asked: &mut impl FnMut(&str) -> ThePicture,
) -> (String, u32, u32) {
    let mut kept = Kept::default();
    rules_into(
        &mut kept,
        &without_comments(css),
        Media::MayBegin,
        room,
        asked,
    );

    (kept.css, kept.blocked, kept.never)
}

/// Whether an `@media` may begin where a rule is read. Inside one, another may not.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Media {
    MayBegin,
    Within,
}

/// Every rule of a stretch of CSS that this build keeps, written after what is kept already.
fn rules_into<A: FnMut(&str) -> ThePicture>(
    kept: &mut Kept,
    css: &str,
    media: Media,
    room: &mut Room,
    asked: &mut A,
) {
    let mut rest = css;

    while let Some(rule) = next_rule(rest) {
        rest = rule.after;

        if let Some(query) = after_name(rule.head, "@media") {
            let Some(query) = query_passed_on(query).filter(|_| media == Media::MayBegin) else {
                continue;
            };

            let mut within = Kept::default();
            rules_into(&mut within, rule.block, Media::Within, room, asked);
            if !within.css.is_empty() {
                kept.css
                    .push_str(&format!("@media {query}{{{}}}", within.css));
                kept.blocked += within.blocked;
                kept.never += within.never;
            }
            continue;
        }

        let mut selectors: Vec<String> = rule
            .head
            .split(',')
            .filter_map(selector_passed_on)
            .collect();
        if selectors.is_empty() {
            continue;
        }
        if selectors.len() > room.selectors || rule.block.len() > room.declarations {
            said_a_bound_was_crossed("stylesheet.tooLong", rule.block.len());
        }
        selectors.truncate(room.selectors);
        if selectors.is_empty() || rule.block.len() > room.declarations {
            continue;
        }
        room.selectors -= selectors.len();
        room.declarations -= rule.block.len();

        let (said, blocked, never) = filtered_rule(rule.block, asked);
        let Some(said) = said else { continue };
        kept.blocked += blocked;
        kept.never += never;

        // What a rule says of the face counts in `faces`, by the names alone: where it holds by an
        // element's place or state, or by how wide the window is, that much is left out of it.
        let (by_name, otherwise): (Vec<String>, Vec<String>) = selectors
            .into_iter()
            .partition(|selector| media == Media::MayBegin && !selector.contains([':', '+']));
        rule_into(&mut kept.css, &by_name, &said);
        rule_into(&mut kept.css, &otherwise, &without_a_face(&said));
    }
}

/// One rule, where there is anything it falls on and anything it says.
fn rule_into(css: &mut String, selectors: &[String], said: &str) {
    if !selectors.is_empty() && !said.is_empty() {
        css.push_str(&format!("{}{{{said}}}", selectors.join(",")));
    }
}

/// These declarations without those that say something of the face.
fn without_a_face(said: &str) -> String {
    declarations(said)
        .into_iter()
        .filter(|declaration| {
            !declaration
                .split_once(':')
                .is_some_and(|(property, _)| says_a_face(property))
        })
        .collect::<Vec<&str>>()
        .join(";")
}

/// Every rule of a sheet `rebuilt` wrote, those in an `@media` among them: each selector of it, with
/// what it says.
pub(in crate::infrastructure::html) fn written_rules<'a>(
    css: &'a str,
    each: &mut impl FnMut(&'a str, &'a str),
) {
    let mut rest = css;

    while let Some(rule) = next_rule(rest) {
        rest = rule.after;
        match after_name(rule.head, "@media") {
            Some(_) => written_rules(rule.block, each),
            None => {
                for selector in rule.head.split(',') {
                    each(selector, rule.block);
                }
            }
        }
    }
}

/// One rule as it stands in a sheet: what is before its braces, what is in them, and what follows.
struct Rule<'a> {
    head: &'a str,
    block: &'a str,
    after: &'a str,
}

/// The first rule of a stretch of CSS that has a block, past every statement without one.
fn next_rule(css: &str) -> Option<Rule<'_>> {
    let mut rest = css;

    loop {
        rest = past_what_means_nothing(rest);
        let a_statement = rest.starts_with('@');
        let (at, ends) = outside_quotes(rest)
            .find(|(_, byte)| *byte == b'{' || (*byte == b';' && a_statement))?;
        let after = &rest[at + 1..];

        if ends == b';' {
            rest = after;
            continue;
        }

        let mut open = 1usize;
        let closes = outside_quotes(after)
            .find(|(_, byte)| {
                match byte {
                    b'{' => open += 1,
                    b'}' => open -= 1,
                    _ => {}
                }
                open == 0
            })
            .map_or(after.len(), |(at, _)| at);

        return Some(Rule {
            head: rest[..at].trim(),
            block: &after[..closes],
            after: after.get(closes + 1..).unwrap_or(""),
        });
    }
}

/// A stretch of CSS from its first word on. `<!--` and `-->` are left around a sheet by programs
/// that hid it from browsers without stylesheets, and mean nothing in one.
fn past_what_means_nothing(css: &str) -> &str {
    let mut rest = css.trim_start();
    while let Some(after) = ["<!--", "-->"]
        .iter()
        .find_map(|mark| rest.strip_prefix(mark))
    {
        rest = after.trim_start();
    }

    rest
}

/// What follows the name of an at-rule, where this is that one.
fn after_name<'a>(head: &'a str, name: &str) -> Option<&'a str> {
    let (written, rest) = head.split_at_checked(name.len())?;

    (written.eq_ignore_ascii_case(name)
        && !rest.starts_with(|next: char| next.is_ascii_alphanumeric() || next == '-'))
    .then(|| rest.trim())
}

/// The condition of an `@media`, where it is made of nothing but words, numbers, and brackets.
fn query_passed_on(query: &str) -> Option<&str> {
    let plain = query.len() <= LONGEST_QUERY
        && query.chars().all(|character| {
            character.is_ascii_alphanumeric()
                || character.is_ascii_whitespace()
                || "():,.-".contains(character)
        });
    let opened = query.matches('(').count();

    (plain && opened == query.matches(')').count()).then_some(query)
}

/// One selector, where it is made of nothing but the names of elements and `STATES`, one inside
/// another, right inside it, or right after it.
fn selector_passed_on(written: &str) -> Option<String> {
    let apart = written.replace('>', " > ").replace('+', " + ");
    let mut kept = String::new();
    let mut names = 0;
    let mut joined_by = None;

    for word in apart.split_ascii_whitespace() {
        if matches!(word, ">" | "+") {
            if names == 0 || joined_by.is_some() {
                return None;
            }
            joined_by = Some(word);
            continue;
        }

        if names == LONGEST_SELECTOR || !names_an_element(word) {
            return None;
        }
        if names > 0 {
            kept.push_str(joined_by.take().unwrap_or(" "));
        }
        kept.push_str(&word.to_ascii_lowercase());
        names += 1;
    }

    (names > 0 && joined_by.is_none()).then_some(kept)
}

/// Whether a word of a selector is the name of an element, any element, or either in a state.
fn names_an_element(word: &str) -> bool {
    let mut parts = word.split(':');
    let name = parts.next().unwrap_or_default();

    let named = matches!(name, "" | "*")
        || (name.starts_with(|first: char| first.is_ascii_alphabetic())
            && name.bytes().all(|byte| byte.is_ascii_alphanumeric()));

    named && parts.all(|state| STATES.contains(&state.to_ascii_lowercase().as_str()))
}

/// The sheet with a space where each comment stands, one never closed running to the end.
fn without_comments(css: &str) -> String {
    let mut kept = String::with_capacity(css.len());
    let mut rest = css;

    while let Some((at, _)) =
        outside_quotes(rest).find(|(at, byte)| *byte == b'/' && rest[at + 1..].starts_with('*'))
    {
        kept.push_str(&rest[..at]);
        kept.push(' ');
        rest = match rest[at + 2..].find("*/") {
            Some(ends) => &rest[at + 2 + ends + 2..],
            None => "",
        };
    }

    kept.push_str(rest);
    kept
}

#[cfg(test)]
#[path = "stylesheets_tests.rs"]
mod tests;
