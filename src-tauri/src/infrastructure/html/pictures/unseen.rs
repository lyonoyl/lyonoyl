//! Which pictures of a page nobody can see.
//!
//! One pixel in size, or in something that is not drawn, a picture shows a person nothing, and all
//! that loading it does is tell its owner that the message was opened. It is told by its shape: the
//! size its element says it has, and whether that element is drawn at all.
//!
//! Where the shape is not plain, the picture is one somebody can see. A tracker taken for one of
//! those still waits to be asked for with the others, and a picture taken for a tracker could be
//! brought back by nobody. So a size this build cannot tell in pixels hides nothing, and neither does
//! a stylesheet: what one says is not asked, and what one draws counts as seen.

use std::collections::HashSet;

use crate::infrastructure::html::cost::look::stands_in_a_line;
use crate::infrastructure::html::serving::names_in;
use crate::infrastructure::html::styles::styling::{
    bare, in_pixels, is_hidden, properties_in, settled,
};
use crate::infrastructure::html::tags::{steps, Step, Tag};

/// A side of a box, as the properties that say how long it is, how long at least, and at most.
type Side = [&'static str; 3];

const WIDTH: Side = ["width", "min-width", "max-width"];
const HEIGHT: Side = ["height", "min-height", "max-height"];

/// How long a side is, in pixels, that is drawn as more than one.
const MORE_THAN_ONE: f32 = 1.5;

/// How long a side is that does not say, or says so in a way that depends on what is around it.
const UNKNOWN: f32 = f32::INFINITY;

/// Those of `names` that a cleaned page draws, or would, where nobody can see it.
pub(super) fn on_a_page<'a>(page: &str, names: &HashSet<&'a str>) -> HashSet<&'a str> {
    let mut unseen = HashSet::new();
    let mut hidden: Vec<bool> = Vec::new();

    for step in steps(page) {
        match step {
            Step::Opens(tag) => {
                let said = tag.says("style");
                let style = properties_in(&said);
                let not_drawn = hidden.last() == Some(&true) || is_hidden(&style);
                let mut add = |held: &str| {
                    unseen.extend(names_in(held).iter().filter_map(|name| names.get(*name)));
                };

                if not_drawn || is_a_dot(&tag, &style) {
                    add(&tag.says("src"));
                }
                if not_drawn || draws_on_a_dot(&tag, &style) {
                    add(&said);
                }
                if tag.holds_something() {
                    hidden.push(not_drawn);
                }
            }
            Step::Closes => {
                hidden.pop();
            }
            Step::Text(_) => {}
        }
    }

    unseen
}

/// Whether what an element holds is drawn on one pixel or on none.
fn is_a_dot(tag: &Tag<'_>, style: &[(&str, &str)]) -> bool {
    let (wide, high) = (long(tag, style, WIDTH), long(tag, style, HEIGHT));

    wide == 0.0 || high == 0.0 || wide.max(high) < MORE_THAN_ONE
}

/// Whether what the style of an element draws under it is drawn on one pixel or on none.
///
/// Told only of an element that is as large as it says and has nothing around what it holds. A stretch
/// of a line is as large as its words, and a table as what is in it, whatever either says; and what is
/// drawn under an element reaches under its padding and its border.
fn draws_on_a_dot(tag: &Tag<'_>, style: &[(&str, &str)]) -> bool {
    let display = settled(style, &["display"]);
    let sized_by_its_own = tag.name == "img"
        || !(stands_in_a_line(tag.name, &display)
            || is_of_a_table(tag.name)
            || display.contains("table"));
    let nothing_around = style
        .iter()
        .filter(|(property, _)| property.starts_with("padding") || property.starts_with("border"))
        .all(|(_, value)| bare(value).is_some_and(|said| comes_to_nothing(&said)));

    sized_by_its_own && nothing_around && is_a_dot(tag, style)
}

/// Whether an element of this name is a table or a part of one.
fn is_of_a_table(name: &str) -> bool {
    matches!(
        name,
        "caption" | "table" | "tbody" | "td" | "tfoot" | "th" | "thead" | "tr"
    )
}

/// Whether every word of a padding or a border is none, or a length of none.
fn comes_to_nothing(said: &str) -> bool {
    said.split_ascii_whitespace()
        .all(|word| word == "none" || in_pixels(word) == Some(0.0))
}

/// How long a side of an element is, in pixels. Its style has the first word, as it has in the
/// engine, and its attribute the next.
fn long(tag: &Tag<'_>, style: &[(&str, &str)], [side, at_least, at_most]: Side) -> f32 {
    let said = settled(style, &[side]);
    let long = match &*said {
        "" => written(&tag.says(side)),
        said => pixels(said),
    };
    let at_least = match &*settled(style, &[at_least]) {
        "" | "auto" => 0.0,
        said => pixels(said),
    };

    long.min(pixels(&settled(style, &[at_most]))).max(at_least)
}

/// How long something is that a style says, in pixels. A number and nothing more is read as pixels:
/// the engine passes it over, and whoever wrote it meant them.
fn pixels(said: &str) -> f32 {
    in_pixels(said)
        .or_else(|| said.parse().ok())
        .filter(|pixels| *pixels >= 0.0)
        .unwrap_or(UNKNOWN)
}

/// How long something is that an attribute says, in pixels: the number it begins with, as the engine
/// reads it, where that is not a share of something.
fn written(said: &str) -> f32 {
    let ends = said
        .find(|character: char| !(character.is_ascii_digit() || character == '.'))
        .unwrap_or(said.len());
    let (number, after) = said.split_at(ends);

    match number.starts_with('.') || after.starts_with('%') {
        true => UNKNOWN,
        false => number.parse().unwrap_or(UNKNOWN),
    }
}

#[cfg(test)]
#[path = "unseen_tests.rs"]
mod tests;
