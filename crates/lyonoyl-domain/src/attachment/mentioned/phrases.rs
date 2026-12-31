//! The words that hand a file over, and how they are looked for in a text.
//!
//! A line of a file in `words/` is a word or a phrase, looked for whole:
//!
//! - `*` before a word or after it lets the word go on there: `attach*` finds "attached" as well;
//! - `/` between words is either of them: `schicke/sende ich` finds "sende ich" too;
//! - `…` stands for the words between two parts of it, within one clause: `hänge … an` finds "ich
//!   hänge dir den Vertrag an". The mark that ends the clause may begin the second of them, as in
//!   `here is … : http*`;
//! - `|` after it asks for the clause to end there: `hänge … an|` finds nothing in "ich hänge den
//!   Mantel an den Haken";
//! - `!` before it makes it an exception: whatever shares a letter with a place where it is found
//!   counts for nothing there. `!attachment you sent` is how "I read the attachment you sent" is
//!   no promise of a file.
//!
//! A line `{files} = file/document` gives several words one name, which stands for them on the lines
//! after it in the same file.
//!
//! Text and words are compared as people type them rather than letter for letter: [`folded`] says
//! what is taken for the same.

use std::collections::HashMap;
use std::ops::Range;
use std::sync::LazyLock;

/// The words of every language the application speaks, a file for each of its catalogs.
const WORDS: [&str; 17] = [
    include_str!("words/ar.txt"),
    include_str!("words/bn.txt"),
    include_str!("words/de.txt"),
    include_str!("words/en.txt"),
    include_str!("words/es.txt"),
    include_str!("words/fr.txt"),
    include_str!("words/hi.txt"),
    include_str!("words/id.txt"),
    include_str!("words/ja.txt"),
    include_str!("words/ko.txt"),
    include_str!("words/pt-BR.txt"),
    include_str!("words/ru.txt"),
    include_str!("words/th.txt"),
    include_str!("words/tr.txt"),
    include_str!("words/ur.txt"),
    include_str!("words/vi.txt"),
    include_str!("words/zh-Hans.txt"),
];

/// How many characters may stand between two parts of a phrase. A clause is seldom half as long.
const APART: usize = 200;

static KNOWN: LazyLock<Known> = LazyLock::new(|| Known::read(&WORDS));

/// The words found in the text that hand a file over, each as its file writes it.
pub(super) fn promises_in(text: &str) -> Vec<&'static str> {
    KNOWN.promises_in(&folded(text))
}

/// Every phrase, those that promise a file and those that say none is meant.
#[derive(Default)]
struct Known {
    promises: Phrases,
    exceptions: Phrases,
}

impl Known {
    fn read(files: &[&'static str]) -> Self {
        let mut known = Self::default();
        for file in files {
            let mut named: Vec<(String, String)> = Vec::new();
            for line in file.lines() {
                let whole = named.iter().fold(line.to_owned(), |whole, (name, words)| {
                    whole.replace(name, words)
                });
                if let Some((name, words)) = whole.split_once(" = ") {
                    named.push((name.to_owned(), words.to_owned()));
                } else if let Some(exception) = whole.strip_prefix('!') {
                    known.exceptions.add(line, exception);
                } else {
                    known.promises.add(line, &whole);
                }
            }
        }
        known
    }

    fn promises_in(&self, text: &[char]) -> Vec<&'static str> {
        let promises = self.promises.found_in(text);
        if promises.is_empty() {
            return Vec::new();
        }

        let mut excepted = vec![false; text.len()];
        for (_, at) in self.exceptions.found_in(text) {
            excepted[at].fill(true);
        }
        promises
            .into_iter()
            .filter(|(_, at)| !excepted[at.clone()].contains(&true))
            .map(|(line, _)| line)
            .collect()
    }
}

/// Phrases by the two characters they begin with, so that a long text is read once rather than
/// once for each of them.
#[derive(Default)]
struct Phrases {
    all: Vec<Phrase>,
    beginning: HashMap<[char; 2], Vec<usize>>,
}

impl Phrases {
    fn add(&mut self, line: &'static str, whole: &str) {
        let phrase = Phrase::read(line, whole);
        for words in &phrase.parts[0] {
            if let [first, second, ..] = words.letters[..] {
                let with = self.beginning.entry([first, second]).or_default();
                if with.last() != Some(&self.all.len()) {
                    with.push(self.all.len());
                }
            }
        }
        self.all.push(phrase);
    }

    fn found_in(&self, text: &[char]) -> Vec<(&'static str, Range<usize>)> {
        text.windows(2)
            .enumerate()
            .filter_map(|(at, pair)| Some((at, self.beginning.get(&[pair[0], as_space(pair[1])])?)))
            .flat_map(|(at, begun)| begun.iter().map(move |nth| (at, &self.all[*nth])))
            .filter_map(|(at, phrase)| Some((phrase.line, at..phrase.ends_from(text, at)?)))
            .collect()
    }
}

struct Phrase {
    /// As its file writes it.
    line: &'static str,
    /// What is looked for, one part after another where words may stand between, each in every way
    /// it may be written.
    parts: Vec<Vec<Words>>,
    /// Whether the clause has to end with the phrase.
    ends_clause: bool,
}

impl Phrase {
    fn read(line: &'static str, whole: &str) -> Self {
        Self {
            line,
            parts: whole.trim_end_matches('|').split('…').map(ways).collect(),
            ends_clause: whole.ends_with('|'),
        }
    }

    /// Where the phrase ends when it begins here.
    fn ends_from(&self, text: &[char], at: usize) -> Option<usize> {
        self.parts
            .iter()
            .enumerate()
            .try_fold(at, |at, (nth, part)| {
                let closes = self.ends_clause && nth == self.parts.len() - 1;
                let ends = |at: usize| {
                    part.iter()
                        .filter_map(|words| words.end_from(text, at))
                        .find(|end| !closes || clause_ends(text, *end))
                };

                if nth == 0 {
                    return ends(at);
                }
                rest_of_clause(text, at).find_map(ends)
            })
    }
}

/// Every way of writing a part of a phrase, with one word or another where it has several.
fn ways(part: &str) -> Vec<Words> {
    part.split_whitespace()
        .fold(vec![String::new()], |ways, word| {
            ways.iter()
                .flat_map(|way| word.split('/').map(move |either| format!("{way} {either}")))
                .collect()
        })
        .iter()
        .map(|way| Words::read(way.trim()))
        .collect()
}

/// Words that stand one after another, as they are looked for.
struct Words {
    /// Folded as the text is.
    letters: Vec<char>,
    /// Whether the first word may have begun before.
    begun: bool,
    /// Whether the last word may go on after.
    goes_on: bool,
}

impl Words {
    fn read(written: &str) -> Self {
        Self {
            letters: folded(written.trim_matches('*')),
            begun: written.starts_with('*'),
            goes_on: written.ends_with('*'),
        }
    }

    /// Where the words end when they begin here.
    fn end_from(&self, text: &[char], at: usize) -> Option<usize> {
        let end = at + self.letters.len();
        (stands_at(text, at, &self.letters)
            && (self.begun || word_ends(text, at))
            && (self.goes_on || word_ends(text, end)))
        .then_some(end)
    }
}

/// Whether the text has these letters here, a line's end where they have a space.
fn stands_at(text: &[char], at: usize, letters: &[char]) -> bool {
    text.get(at..at + letters.len()).is_some_and(|written| {
        written
            .iter()
            .zip(letters)
            .all(|(written, sought)| as_space(*written) == *sought)
    })
}

/// Whether one word ends here and another begins, or neither side is a word. Chinese, Japanese and
/// Thai put nothing between their words, so between their letters one always may.
fn word_ends(text: &[char], at: usize) -> bool {
    let (Some(before), Some(after)) = (
        at.checked_sub(1).and_then(|before| text.get(before)),
        text.get(at),
    ) else {
        return true;
    };

    !(before.is_alphanumeric() && after.is_alphanumeric()) || unspaced(*before) || unspaced(*after)
}

/// Whether no word of the same clause follows on the line.
fn clause_ends(text: &[char], at: usize) -> bool {
    let next = match text.get(at) {
        Some(' ') => text.get(at + 1),
        next => next,
    };
    next.is_none_or(|next| !next.is_alphanumeric())
}

/// Every place from here to the end of the clause, the mark it stops at among them.
fn rest_of_clause(text: &[char], at: usize) -> Range<usize> {
    let far = text.len().min(at + APART);
    let end = (at..far).find(|at| stops(text, *at));
    at..end.map_or(far, |mark| mark + 1)
}

/// Whether the clause stops here: at a mark that parts two of them, and not at the one inside
/// `contract.pdf` or `1,5`.
fn stops(text: &[char], at: usize) -> bool {
    match text[at] {
        '.' | ',' | ':' => text.get(at + 1).is_none_or(|next| !next.is_alphanumeric()),
        ';' | '!' | '?' | '(' | ')' | '–' | '—' | '。' | '、' | '،' | '؛' | '؟' | '۔' | '।' => {
            true
        }
        _ => false,
    }
}

/// Whether the character belongs to a script written with nothing between its words: Thai,
/// Chinese, Japanese.
fn unspaced(character: char) -> bool {
    matches!(
        character,
        '\u{0E00}'..='\u{0E7F}'
            | '\u{3000}'..='\u{30FF}'
            | '\u{31F0}'..='\u{31FF}'
            | '\u{3400}'..='\u{9FFF}'
            | '\u{F900}'..='\u{FAFF}'
            | '\u{20000}'..='\u{3FFFF}'
    )
}

fn as_space(character: char) -> char {
    if character == '\n' {
        ' '
    } else {
        character
    }
}

/// The text as it is compared, taking for the same what people type for the same.
///
/// Capitals are as small letters, and the four letters Turkish makes of `i` are one, since a
/// capital says which of them is meant only to somebody who knows the language of the word. Spaces
/// of any kind and number are one, a line's end among them; between two letters of a script with no
/// spaces it is nothing, for a line broken there is broken inside a sentence. Characters that draw
/// nothing are passed over, and so are the vowel marks of Arabic, which hardly anybody types, and
/// the dot Hindi writes under a letter, which many leave out.
fn folded(text: &str) -> Vec<char> {
    let mut folded: Vec<char> = Vec::with_capacity(text.len());
    let mut space: Option<char> = None;

    for character in text.chars().filter(|character| !passed_over(*character)) {
        if character.is_whitespace() {
            let line_ends = character == '\n' || space == Some('\n');
            space = Some(if line_ends { '\n' } else { ' ' });
            continue;
        }

        let last = folded.last().copied();
        if let (Some(space), Some(last)) = (space.take(), last) {
            if !(space == '\n' && unspaced(last) && unspaced(character)) {
                folded.push(space);
            }
        }

        // Two of Thai's เ are drawn as its แ is, and typed for it.
        if (character, folded.last()) == ('เ', Some(&'เ')) {
            folded.pop();
            folded.push('แ');
            continue;
        }
        folded.extend(small(character).map(as_typed));
    }

    folded
}

fn passed_over(character: char) -> bool {
    matches!(
        character,
        '\u{00AD}'
            | '\u{061C}'
            | '\u{200B}'..='\u{200F}'
            | '\u{2060}'
            | '\u{FEFF}'
            | '\u{0640}'
            | '\u{064B}'..='\u{0652}'
            | '\u{0670}'
            | '\u{093C}'
    )
}

/// The small letter, and the ordinary width of what Japanese and Chinese keyboards type wide.
fn small(character: char) -> impl Iterator<Item = char> {
    let character = match character {
        'İ' => 'i',
        '！'..='～' => char::from_u32(u32::from(character) - 0xFEE0).unwrap_or(character),
        other => other,
    };
    character.to_lowercase()
}

/// The one letter written for several that are typed for one another: apostrophes, Turkish `ı`,
/// Russian `ё`, the alefs of Arabic, and the letters Arabic and Urdu keyboards each have their own
/// shape of.
fn as_typed(character: char) -> char {
    match character {
        '‘' | '’' | 'ʼ' | '`' | '´' => '\'',
        'ı' => 'i',
        'ё' => 'е',
        'أ' | 'إ' | 'آ' | 'ٱ' => 'ا',
        'ى' | 'ی' => 'ي',
        'ک' => 'ك',
        'ہ' | 'ھ' | 'ە' | 'ة' => 'ه',
        other => other,
    }
}
