//! What the faces a message sets its letters in cost.
//!
//! A face is a family, a size, a weight, and a slope. The engine makes each ready on its own, and
//! looks in each anew for every letter its family does not hold, through the fonts there are: one
//! letter of another alphabet in a thousand sizes is a thousand searches. So the faces are told
//! apart here as the engine does it, from what the elements say, what the rules of the message's
//! sheet say of them, and what lies around them.

use std::collections::{HashMap, HashSet};

use html5ever::LocalName;

use super::letters;
use super::look::Placed;
use crate::infrastructure::html::styles::stylesheets::written_rules;
use crate::infrastructure::html::styles::styling::declarations;

/// What making one more face ready comes to, in the steps `look` counts.
const A_FACE: u64 = 100_000;

/// What the first letter a family does not hold comes to in each face, beside the letter itself: the
/// fonts there are gone through for that face, and where none holds the letter, all of them.
const A_SEARCH: u64 = 500_000;

/// What one more name of a font comes to, whether there is such a font or not.
const A_NAME: u64 = 100_000;

/// What one name comes to each time a letter is looked for in a face that names it.
const A_NAME_SEARCHED: u64 = 5_000;

/// What tells one face from another, in the order it is kept in everywhere here.
const TOLD_BY: [&str; 4] = ["font-family", "font-size", "font-weight", "font-style"];

/// What an element or a rule says of the face, for each of `TOLD_BY`.
pub(super) type Said = [Option<String>; 4];

/// What these declarations say of the face. Where several speak of the same, all of it is kept as
/// one: two that differ in what the engine passes over count as two faces, never the other way.
pub(super) fn said_in(style: &[(&str, &str)]) -> Said {
    TOLD_BY.map(|told_by| {
        let said: Vec<String> = style
            .iter()
            .filter(|(property, _)| *property == told_by || *property == "font")
            .map(|(_, value)| value.to_ascii_lowercase())
            .collect();

        (!said.is_empty()).then(|| said.join(";"))
    })
}

/// What an element of this name says of the face by being one.
fn said_by_name(name: &str) -> [Option<&str>; 4] {
    match name {
        "h1" | "h2" | "h3" | "h4" | "h5" | "h6" => [None, Some(name), Some("bold"), None],
        "small" | "sub" | "sup" => [None, Some("smaller"), None, None],
        "b" | "strong" | "th" => [None, None, Some("bold"), None],
        "em" | "i" => [None, None, None, Some("italic")],
        "code" | "pre" => [Some("monospace"), None, None, None],
        _ => [None; 4],
    }
}

/// What making the faces of these elements ready comes to, and finding their letters in each.
pub(super) fn steps(elements: &[Placed], from_the_outside: &[usize], sheet: &str) -> u64 {
    let rules = Rules::of(sheet);
    let ruled = rules.on(elements, from_the_outside);
    let mut values = Values::default();
    let mut faces = vec![[0; 4]; elements.len()];
    let mut letters: HashMap<[usize; 4], HashSet<char>> = HashMap::new();

    for &at in from_the_outside {
        let element = &elements[at];
        let around = element.lies_in.map_or([0; 4], |around| faces[around]);
        let by_name = said_by_name(element.name);

        faces[at] = std::array::from_fn(|told| {
            let own = element.look.face[told].as_deref();
            let ruled = ruled[at][told].map(|(_, rule)| rules.said(rule, told));
            let settled = [own, ruled]
                .into_iter()
                .flatten()
                .find(|value| value.contains('!'))
                .or(own)
                .or(ruled)
                .or(by_name[told]);

            settled.map_or(around[told], |value| {
                values.number(told, value, around[told])
            })
        });
        letters
            .entry(faces[at])
            .or_default()
            .extend(&element.letters.looked_for);
    }

    let searched = letters.iter().filter(|(_, letters)| !letters.is_empty());

    letters.len() as u64 * A_FACE
        + values.names.len() as u64 * A_NAME
        + searched
            .map(|(face, letters)| {
                A_SEARCH + values.names_in(face[0]) * A_NAME_SEARCHED + letters::to_find(letters)
            })
            .sum::<u64>()
}

/// Every value met, by its number. One that is told from the element around is another value in
/// another element around.
#[derive(Default)]
struct Values {
    numbers: HashMap<(usize, usize, String), usize>,
    /// How many names each family holds, by the number of the family.
    held: HashMap<usize, u64>,
    names: HashSet<String>,
}

impl Values {
    fn number(&mut self, told: usize, value: &str, around: usize) -> usize {
        let around = match stands_alone(TOLD_BY[told], value) {
            true => 0,
            false => around,
        };
        let next = self.numbers.len() + 1;
        let number = *self
            .numbers
            .entry((told, around, value.to_owned()))
            .or_insert(next);

        if told == 0 && number == next {
            let names = value.split([',', ';']).map(|name| name.trim().to_owned());
            self.held.insert(number, names.clone().count() as u64);
            self.names.extend(names);
        }

        number
    }

    fn names_in(&self, family: usize) -> u64 {
        self.held.get(&family).copied().unwrap_or(1)
    }
}

/// The words that say what is around an element, or what it would have had, in place of a value.
const PASSED_ON: [&str; 4] = ["inherit", "initial", "revert", "unset"];

/// The sizes said in a word.
const SIZES: [&str; 8] = [
    "xx-small",
    "x-small",
    "small",
    "medium",
    "large",
    "x-large",
    "xx-large",
    "xxx-large",
];

/// The units of a length that is the same wherever it stands.
const UNITS: [&str; 8] = ["cm", "in", "mm", "pc", "pt", "px", "q", "rem"];

/// Whether a value is the same wherever it is said, and not told from the element around.
fn stands_alone(told_by: &str, value: &str) -> bool {
    if PASSED_ON.iter().any(|word| value.contains(word)) {
        return false;
    }

    match told_by {
        "font-size" => {
            // In `font` the size is the first of its words that can be one: before it there are
            // only words of other kinds, and weights, which are numbers without a unit.
            let size = value
                .split_ascii_whitespace()
                .filter_map(|word| word.split(['/', '!']).next())
                .find(|word| {
                    matches!(*word, "larger" | "smaller")
                        || SIZES.contains(word)
                        || (word.starts_with(|first: char| "+.0123456789".contains(first))
                            && !unit_of(word).is_empty())
                });

            !value.contains(['(', ';'])
                && size.is_some_and(|size| SIZES.contains(&size) || UNITS.contains(&unit_of(size)))
        }
        "font-weight" => !value.contains("bolder") && !value.contains("lighter"),
        _ => true,
    }
}

/// What follows the number in a length.
fn unit_of(length: &str) -> &str {
    length.trim_start_matches(|character: char| "+.0123456789".contains(character))
}

/// The rules of a sheet that say something of the face.
struct Rules<'a> {
    rules: Vec<(&'a str, Said)>,
}

/// How strong a rule is beside another, and which it is. Of two as strong the later holds.
type Ruled = Option<((bool, usize), usize)>;

impl<'a> Rules<'a> {
    fn of(sheet: &'a str) -> Self {
        let mut rules = Vec::new();

        written_rules(sheet, &mut |selector, block| {
            let style: Vec<(&str, &str)> = declarations(block)
                .into_iter()
                .filter_map(|declaration| declaration.split_once(':'))
                .collect();
            let said = said_in(&style);
            if said.iter().any(Option::is_some) {
                rules.push((selector, said));
            }
        });

        Self { rules }
    }

    fn said(&self, rule: usize, told: usize) -> &str {
        self.rules[rule].1[told].as_deref().unwrap_or_default()
    }

    /// Which rule holds for each element, for each of `TOLD_BY`.
    fn on(&self, elements: &[Placed], from_the_outside: &[usize]) -> Vec<[Ruled; 4]> {
        let mut ruled = vec![[None; 4]; elements.len()];

        for (rule, (selector, said)) in self.rules.iter().enumerate() {
            let names = selector
                .split([' ', '>'])
                .filter(|name| *name != "*")
                .count();
            let fallen_on = fallen_on(selector, elements, from_the_outside);

            for at in (0..elements.len()).filter(|&at| fallen_on[at]) {
                for (told, value) in said.iter().enumerate() {
                    let Some(value) = value else { continue };
                    let strength = (value.contains('!'), names);

                    if ruled[at][told].is_none_or(|(held, _)| strength >= held) {
                        ruled[at][told] = Some((strength, rule));
                    }
                }
            }
        }

        ruled
    }
}

/// Which elements a selector falls on, one made of names, each inside the one before it or right
/// inside it, as `stylesheets` leaves of a rule that says something of the face.
fn fallen_on(selector: &str, elements: &[Placed], from_the_outside: &[usize]) -> Vec<bool> {
    let mut fallen_on = vec![false; elements.len()];
    let mut joined_by = None;

    for name in selector.split_inclusive([' ', '>']) {
        let (name, joins_next) = match name.strip_suffix([' ', '>']) {
            Some(bare) => (bare, name.chars().last()),
            None => (name, None),
        };
        let named = LocalName::from(name);
        // Whether an element lies in one the names so far have fallen on.
        let mut within = vec![false; elements.len()];
        let mut now = vec![false; elements.len()];

        for &at in from_the_outside {
            let around = elements[at].lies_in;
            within[at] = around.is_some_and(|around| fallen_on[around] || within[around]);
            now[at] = (name == "*" || *elements[at].name == named)
                && match joined_by {
                    None => true,
                    Some('>') => around.is_some_and(|around| fallen_on[around]),
                    Some(_) => within[at],
                };
        }

        fallen_on = now;
        joined_by = joins_next;
    }

    fallen_on
}

#[cfg(test)]
#[path = "faces_tests.rs"]
mod tests;
