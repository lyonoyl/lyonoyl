//! What the lines of a message cost.
//!
//! A line is made once for the block it lies in and once more for every inline element around its
//! letters, each of those against all the rest. So two hundred `<b>`, one in another, round twenty
//! thousand words take the engine more than half a second, and nothing about any one of them is
//! unusual.

use super::look::Placed;

/// What a line comes to for each of the boxes it is made in, beside what each comes to for the rest.
const A_BOX: u64 = 35;

/// What every letter comes to for every other in an element that draws a picture or a gradient under
/// its lines, in fifths of a step: where each line stands in the picture is told from all the lines
/// before it.
const UNDER_A_LETTER: u64 = 6;

/// What making the lines of these elements comes to, in the steps `look` counts, `pictured` telling
/// whether an element has something drawn under its lines.
///
/// Every letter is taken for a line of its own, and so is every element: that is what each is in a box
/// no wider than one letter, and how wide a box comes out nobody here knows. In a box of ordinary
/// width the lines cost a small part of what is counted for them.
pub(super) fn steps(
    elements: &[Placed],
    from_the_outside: &[usize],
    pictured: impl Fn(&Placed) -> bool,
) -> u64 {
    let mut boxes = vec![1u64; elements.len()];
    let mut lines: Vec<u64> = elements
        .iter()
        .map(|element| element.letters.many)
        .collect();

    for &at in from_the_outside {
        if let Some(around) = elements[at].lies_in {
            lines[around] += 1;
            if elements[at].look.inline {
                boxes[at] = boxes[around] + 1;
            }
        }
    }

    let mut steps = lines
        .iter()
        .zip(&boxes)
        .map(|(lines, boxes)| lines.saturating_mul(boxes * (A_BOX + boxes)))
        .fold(0, u64::saturating_add);

    // From the inside out, so that all an element holds is counted by the time it is reached.
    for &at in from_the_outside.iter().rev() {
        let inside = lines[at];
        if elements[at].look.inline && pictured(&elements[at]) {
            steps = steps.saturating_add(inside.saturating_mul(inside) / 5 * UNDER_A_LETTER);
        }
        if let Some(around) = elements[at].lies_in {
            lines[around] += inside;
        }
    }

    steps
}

#[cfg(test)]
#[path = "lines_tests.rs"]
mod tests;
