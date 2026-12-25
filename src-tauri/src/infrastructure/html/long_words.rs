//! Somewhere to break a word no line can hold.
//!
//! An engine ends a line where a word does. In a stretch with no space in it there is no such place,
//! and it goes through the letters again for every line it makes of them: a megabyte of them, such as a
//! file pasted into a message, stops the window for six seconds. With somewhere to break every couple
//! of thousand letters twice as much is laid out in a third of one, looks the same, and is copied as
//! it was written.
//!
//! Where letters join or stack, going through them costs a hundred times as much: twenty thousand of
//! them stop the window for two seconds, and one of them slows the whole word it is in. Such a word is
//! given somewhere to break much sooner. The longest anybody writes in Arabic, in Hindi, or with an
//! accent is a third of that.

use super::letters::Kind;
use super::style_ends;

/// How many letters may run on with no space among them before they are given somewhere to break.
/// An address somebody is sent runs to a few hundred.
const LONGEST_WORD: usize = 2_000;

/// The same for a word with any letter in it that joins or stacks.
const LONGEST_JOINED_WORD: usize = 60;

/// What gives a line somewhere to break. It draws nothing and is not part of the text.
const PLACE_TO_BREAK: &str = "<wbr>";

/// A cleaned document with somewhere to break in every stretch of letters longer than a line takes.
///
/// A tag is neither a letter nor a space: letters run on through it, because which elements begin a
/// line of their own is the message's to say. What a stylesheet says is not text.
pub(super) fn with_places_to_break(document: String) -> String {
    let places = places_to_break(&document);
    if places.is_empty() {
        return document;
    }

    let mut broken = String::with_capacity(document.len() + places.len() * PLACE_TO_BREAK.len());
    let mut from = 0;
    for at in places {
        broken.push_str(&document[from..at]);
        broken.push_str(PLACE_TO_BREAK);
        from = at;
    }
    broken.push_str(&document[from..]);
    broken
}

/// Before which letters of a document there has to be somewhere to break.
fn places_to_break(document: &str) -> Vec<usize> {
    let mut places = Vec::new();
    let mut word = Word::default();
    let mut at = 0;

    while let Some(letter) = document[at..].chars().next() {
        match letter {
            '<' => {
                let past = tag_ends(document, at);
                at = match is_a_style(&document[at..past]) {
                    true => style_ends(document, past),
                    false => past,
                };
                continue;
            }
            _ if letter.is_ascii_whitespace() => word.ends(&mut places),
            _ => word.add(at, letter),
        }

        at += match letter {
            // `&amp;` is one letter, and there is no breaking inside it.
            '&' => document[at..].find(';').map_or(1, |end| end + 1),
            _ => letter.len_utf8(),
        };
    }

    word.ends(&mut places);
    places
}

/// The letters since the last space.
#[derive(Default)]
struct Word {
    /// Where each of them begins.
    letters: Vec<usize>,
    /// The same of those the engine finds no place to break between by itself.
    held: Vec<usize>,
    /// Whether any of them joins or stacks.
    joined: bool,
}

impl Word {
    fn add(&mut self, at: usize, letter: char) {
        let kind = Kind::of(letter);

        self.letters.push(at);
        if matches!(kind, Kind::Plain | Kind::Joined | Kind::Rare) {
            self.held.push(at);
        }
        self.joined |= !matches!(kind, Kind::Plain | Kind::Apart);
    }

    /// Adds the letters of this word there has to be somewhere to break before, and begins the next
    /// in the room this one took: a message is mostly words, and room made anew for every one of them
    /// is most of what going through it costs.
    fn ends(&mut self, places: &mut Vec<usize>) {
        let (letters, longest) = match self.joined {
            true => (&self.held, LONGEST_JOINED_WORD),
            false => (&self.letters, LONGEST_WORD),
        };
        places.extend(letters.iter().copied().step_by(longest).skip(1));

        self.letters.clear();
        self.held.clear();
        self.joined = false;
    }
}

/// Where the tag that opens at `opens` is over: past the bracket that closes it outside quotes.
pub(super) fn tag_ends(html: &str, opens: usize) -> usize {
    let mut quoted = None;

    for (at, byte) in html.bytes().enumerate().skip(opens + 1) {
        match (quoted, byte) {
            (None, b'>') => return at + 1,
            (None, b'"' | b'\'') => quoted = Some(byte),
            (Some(quote), _) if byte == quote => quoted = None,
            _ => {}
        }
    }

    html.len()
}

/// Whether a tag opens a style element, whose text is a stylesheet.
pub(super) fn is_a_style(tag: &str) -> bool {
    tag.get(1..6)
        .is_some_and(|name| name.eq_ignore_ascii_case("style"))
        && tag[6..].starts_with(|after: char| after.is_whitespace() || matches!(after, '/' | '>'))
}

#[cfg(test)]
#[path = "long_words_tests.rs"]
mod tests;
