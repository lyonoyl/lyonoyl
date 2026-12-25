//! What a cleaned message costs to lay out and draw, by what its elements say of their look.
//!
//! How many elements there are, `nesting` bounds. What they say of their look can have the engine go
//! over each of them again and again, on the thread the window answers on, and that goes by how much
//! of it there is together: a float costs by what stands beside it, a cell by the rows it reaches
//! over and by every other that does. No one element can be told from an ordinary one, so all of it
//! is added up here, in the engine's own small steps, before the window has the message.

use html5ever::{local_name, Attribute, LocalName, QualName};

use super::faces::{self, Said};
use super::letters::Letters;
use super::lines;
use super::tables::{self, Part, Widths};
use crate::infrastructure::html::styles::stylesheets::written_rules;
use crate::infrastructure::html::styles::styling::{bare, declarations, draws_under};

/// How many of the engine's small steps a message may come to before it is shown as text instead.
///
/// WKWebView makes this many in about a second, whatever they are made of: every price here was set
/// by the time pages take it that come to just this much. The longest seen to take it is two, for a
/// letter no font holds in scores of weights of the system's own.
///
/// The heaviest message of the corpus comes to less than a tenth of it, and so do a list of 250 goods
/// set side by side as floats and a report of 3,000 rows grouped by ten with a border at every cell.
/// A newsletter whose tables are given the whole height six deep, with a thousand elements inside,
/// comes to a seventh; one of thirty blocks to a tenth in English, and to half in Thai, whose letters
/// cost the most.
pub(in crate::infrastructure::html) const MOST_STEPS: u64 = 50_000_000;

/// How many of those steps laying one element out once comes to.
const LAID_OUT: u64 = 100;

/// How many of them taking one element past one float comes to.
const PAST_A_FLOAT: u64 = 16;

/// What an element says of its look that costs more than the element does.
#[derive(Debug, Default)]
pub(super) struct Look {
    /// Whether all it holds is laid out twice: a box whose room inside, or a table whose height, is a
    /// share of what is around it. One in another is twice that again, so twenty of them, one in
    /// another, are a million layouts out of a kilobyte.
    pub(super) twice: bool,
    /// Whether it is a float. What comes after a float is taken past it, and past everything between
    /// the two in the same box.
    floats: bool,
    /// What it is to the table it lies in.
    pub(super) part: Part,
    /// Whether there can be words directly beside it. Beside what is a group, a row, or a cell by its
    /// name there are none: the parser takes them out of the table.
    pub(super) words_beside: bool,
    /// How wide it wants its borders.
    pub(super) borders: Widths,
    /// Whether it stands in the lines of what is around it, and its letters with it.
    pub(super) inline: bool,
    /// Whether it draws a picture or a gradient under what it holds.
    draws_under: bool,
    /// What it says of the face its letters are set in.
    pub(super) face: Said,
}

/// The elements that stand in a line unless they say otherwise, of those a message is left with.
const IN_A_LINE: [&str; 13] = [
    "a", "abbr", "b", "code", "em", "i", "s", "small", "span", "strong", "sub", "sup", "u",
];

impl Look {
    /// What an element of this name says with these attributes, as `styling` leaves them.
    pub(super) fn of(name: &QualName, attributes: &[Attribute]) -> Self {
        let said = |wanted: &str| {
            attributes
                .iter()
                .find(|attribute| &*attribute.name.local == wanted)
                .map_or("", |attribute| &*attribute.value)
        };
        let style: Vec<(&str, &str)> = declarations(said("style"))
            .into_iter()
            .filter_map(|declaration| declaration.split_once(':'))
            .collect();
        // Of several, the engine goes by the last, or by the last `!important` where there is one.
        let settled = |wanted: &str| {
            style
                .iter()
                .filter(|(property, _)| *property == wanted)
                .max_by_key(|(_, value)| value.contains('!'))
                .and_then(|(_, value)| bare(value))
                .unwrap_or_default()
        };
        let a_share_of = |wanted: fn(&str) -> bool| {
            style
                .iter()
                .any(|(property, value)| wanted(property) && value.contains('%'))
        };

        let display = settled("display");
        let a_table = match &*display {
            "" => name.local == local_name!("table"),
            said => said.contains("table"),
        };
        let named = Part::named(&name.local, said("colspan"), said("rowspan"));
        let floats = match &*settled("float") {
            "" => {
                matches!(name.local, local_name!("table") | local_name!("img"))
                    && ["left", "right"]
                        .iter()
                        .any(|side| said("align").trim().eq_ignore_ascii_case(side))
            }
            side => side != "none",
        };

        Self {
            twice: a_share_of(|property| property.starts_with("padding"))
                || (a_table
                    && a_share_of(|property| {
                        matches!(property, "height" | "min-height" | "max-height")
                    })),
            floats,
            part: named.displayed(&display),
            words_beside: matches!(named, Part::Other | Part::Table),
            borders: Widths::of(&style),
            inline: !floats
                && match &*display {
                    "" => IN_A_LINE.contains(&&*name.local),
                    said => said == "inline",
                },
            draws_under: style
                .iter()
                .any(|(property, value)| draws_under(property, value)),
            face: faces::said_in(&style),
        }
    }
}

/// An element with its look, as `steps` asks for it.
pub(super) struct Placed<'a> {
    pub(super) name: &'a LocalName,
    pub(super) look: &'a Look,
    /// The letters directly in it.
    pub(super) letters: &'a Letters,
    /// The element it lies directly in, by its place among them.
    pub(super) lies_in: Option<usize>,
    /// How many elements it lies in, itself among them.
    pub(super) deep: usize,
    /// How many of those have all they hold laid out twice.
    pub(super) twice: usize,
}

/// What laying these elements out and drawing them comes to, in steps, with the rules of the
/// message's sheet.
pub(super) fn steps(elements: &[Placed], sheet: &str) -> u64 {
    let mut from_the_outside: Vec<usize> = (0..elements.len()).collect();
    from_the_outside.sort_by_key(|&at| elements[at].deep);

    // The elements a rule draws under, by the last name of its selector.
    let mut drawn_under = Vec::new();
    written_rules(sheet, &mut |selector, block| {
        if declarations(block)
            .into_iter()
            .filter_map(|declaration| declaration.split_once(':'))
            .any(|(property, value)| draws_under(property, value))
        {
            let name = selector.rsplit([' ', '>', '+']).next().unwrap_or_default();
            drawn_under.push(name.split(':').next().unwrap_or_default());
        }
    });
    let pictured = |element: &Placed| {
        element.look.draws_under
            || drawn_under
                .iter()
                .any(|name| matches!(*name, "" | "*") || **element.name == **name)
    };

    [
        around_floats(elements),
        tables::steps(elements),
        lines::steps(elements, &from_the_outside, pictured),
        faces::steps(elements, &from_the_outside, sheet),
        Letters::to_set(elements.iter().map(|element| element.letters)),
    ]
    .into_iter()
    .fold(0, u64::saturating_add)
}

/// What laying out each element comes to, as many times as it is, and taking it past the floats.
fn around_floats(elements: &[Placed]) -> u64 {
    let mut floats_before = elements
        .iter()
        .filter(|element| element.look.floats)
        .count() as u64;
    let mut after_in = vec![0; elements.len()];
    let mut steps = 0u64;

    // From the last to the first, so that what comes after an element is counted when it is reached.
    for element in elements.iter().rev() {
        let times = 1u64 << element.twice.min(63);
        let mut past_each_float = PAST_A_FLOAT;

        if element.look.floats {
            floats_before -= 1;
        } else if let Some(around) = element.lies_in {
            past_each_float += after_in[around];
            after_in[around] += 1;
        }

        steps = steps
            .saturating_add(times.saturating_mul(LAID_OUT))
            .saturating_add(floats_before * past_each_float);
    }

    steps
}

#[cfg(test)]
#[path = "look_tests.rs"]
mod tests;
