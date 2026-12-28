//! What a person reads on the links of a page.
//!
//! The words of a link are its text as it stands on the screen: without what is not drawn, and
//! parted only where the page parts them. Where an element begins or ends within a line the word
//! goes on, and [`CUT`] marks the place, because what reads as one word there may be written as two.

use std::borrow::Cow;
use std::collections::HashMap;

use lyonoyl_domain::attachment::reorders_text;
use lyonoyl_domain::correspondent::takes_no_room;

use crate::infrastructure::html::cost::look::stands_in_a_line;
use crate::infrastructure::html::serving::LINKS;
use crate::infrastructure::html::styles::styling::{in_pixels, is_hidden, properties_in, settled};
use crate::infrastructure::html::tags::{as_it_reads, steps, Step, Tag};

/// Where an element begins or ends within a line. No document holds this character.
pub(super) const CUT: char = '\0';

/// The character that turns around every letter after it, those of a Latin word among them.
pub(super) const TURNS_AROUND: char = '\u{202E}';

/// The smallest letters somebody can make out, in pixels.
const SMALLEST_SEEN: f32 = 2.0;

/// What lies around a place on the page.
#[derive(Debug, Clone, Copy, Default)]
struct Around<'a> {
    /// The link that is followed there, by its name.
    link: Option<&'a str>,
    /// Whether nothing there is drawn.
    hidden: bool,
    /// Whether the letters there are too small to be read.
    tiny: bool,
    /// Whether the element there stands apart from the line it is written in.
    apart: bool,
}

/// The words of every link of a cleaned page, by the name the link is offered under.
///
/// A link in a table inside another link is a link of its own: it is the one followed there, and
/// its words are not the other's.
pub(super) fn on_links(page: &str) -> HashMap<&str, String> {
    let mut words = HashMap::new();
    let mut around: Vec<Around> = Vec::new();

    for step in steps(page) {
        let here = around.last().copied().unwrap_or_default();
        match step {
            // Where a long word may break it is still one word.
            Step::Opens(tag) if tag.name == "wbr" => {}
            Step::Opens(tag) => {
                let within = here.within(&tag);
                part(&mut words, here.link, within.apart);
                if tag.holds_something() {
                    around.push(within);
                }
            }
            Step::Closes => {
                around.pop();
                let outside = around.last().and_then(|outside| outside.link);
                part(&mut words, outside, here.apart);
            }
            Step::Text(text) => {
                if !here.hidden && !here.tiny {
                    say(&mut words, here.link, &as_it_reads(text));
                }
            }
        }
    }

    words
}

/// Text on a link, without the characters that draw nothing.
fn say<'a>(words: &mut HashMap<&'a str, String>, link: Option<&'a str>, text: &str) {
    if let Some(link) = link {
        words
            .entry(link)
            .or_default()
            .extend(text.chars().filter(|&character| {
                character == TURNS_AROUND || !(reorders_text(character) || takes_no_room(character))
            }));
    }
}

/// Where an element begins or ends on a link: apart from the line, a word is over there.
fn part<'a>(words: &mut HashMap<&'a str, String>, link: Option<&'a str>, apart: bool) {
    if let Some(link) = link {
        words
            .entry(link)
            .or_default()
            .push(if apart { ' ' } else { CUT });
    }
}

impl<'a> Around<'a> {
    /// What lies around everything in this element, which stands here.
    fn within(self, tag: &Tag<'a>) -> Self {
        let said = tag.says("style");
        let style = properties_in(&said);
        let display = &*settled(&style, &["display"]);
        let floats = !matches!(&*settled(&style, &["float"]), "" | "none");

        Self {
            link: followed_in(tag).or(self.link),
            hidden: self.hidden || is_hidden(&style),
            tiny: too_small(&style).unwrap_or(self.tiny),
            // One that is not there parts nothing.
            apart: display != "none" && (floats || !reads_on(tag.name, display)),
        }
    }
}

/// Whether a line is read on through an element of this name and `display`: a picture and a box that
/// stand in it leave no more room around them than a letter does.
fn reads_on(name: &str, display: &str) -> bool {
    let a_picture = name == "img" && display.is_empty();

    a_picture || display.contains("inline") || stands_in_a_line(name, display)
}

/// The name of the link this element is, if it is one.
fn followed_in<'a>(tag: &Tag<'a>) -> Option<&'a str> {
    match tag.says("href") {
        Cow::Borrowed(leads) => leads
            .strip_prefix('/')?
            .strip_prefix(LINKS)?
            .strip_prefix('/'),
        Cow::Owned(_) => None,
    }
}

/// Whether letters of the size this style says are too small to be read, or nothing where it says
/// no size, or one told from the letters around.
fn too_small(style: &[(&str, &str)]) -> Option<bool> {
    let size = settled(style, &["font", "font-size"]);

    // In `font` the size is the first of its words that is a length, and after a slash the height of
    // a line may follow it.
    size.split_ascii_whitespace()
        .find_map(|word| in_pixels(word.split('/').next().unwrap_or_default()))
        .map(|pixels| pixels < SMALLEST_SEEN)
        .or_else(|| {
            ["small", "medium", "large"]
                .iter()
                .any(|named| size.contains(named))
                .then_some(false)
        })
}

#[cfg(test)]
#[path = "words_tests.rs"]
mod tests;
