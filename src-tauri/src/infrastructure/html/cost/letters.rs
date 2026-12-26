//! What the letters of a message cost the engine.
//!
//! Most writing is set as it comes, at next to nothing. The rest is not: letters that join or stack
//! are worked out by what stands beside them, a line that turns to run the other way is put in order
//! turn by turn, and a letter the face does not hold is looked for through the fonts there are. A
//! megabyte of Arabic or of Hindi keeps the window still for two seconds, and one of words that run
//! now one way and now the other for far longer, in plain text as in markup. So what each letter comes
//! to is told here for both, in the steps `look` counts.

use std::collections::HashSet;

use super::look::MOST_STEPS;

/// What letters have in common, to the engine that sets them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::infrastructure::html) enum Kind {
    /// Those the faces mail is read in hold themselves: Latin, Greek, Cyrillic, and the points
    /// between words.
    Plain,
    /// Those that stand each by itself, held by a font or two of every system: Chinese, Japanese,
    /// Korean, and the alphabets that do not join.
    Apart,
    /// Those that join or stack, in words with spaces between them.
    Joined,
    /// Those that stack in words with no spaces between them, which the engine tells apart itself.
    RunOn,
    /// Those that stand each by itself in a font of their own: signs, pictures, and the letters of
    /// writings few fonts hold.
    Sign,
    /// The rest: those that join or stack and few fonts hold, and those none does.
    Rare,
}

impl Kind {
    pub(in crate::infrastructure::html) fn of(letter: char) -> Self {
        match letter {
            '\0'..='\u{23f}'
            | '\u{250}'..='\u{2ff}'
            | '\u{384}'..='\u{38a}'
            | '\u{38c}'
            | '\u{38e}'..='\u{3a1}'
            | '\u{3a3}'..='\u{3ce}'
            | '\u{400}'..='\u{45f}'
            | '\u{490}'..='\u{4ff}'
            | '\u{1e00}'..='\u{1e99}'
            | '\u{1e9e}'
            | '\u{1ea0}'..='\u{1ef9}'
            | '\u{2010}'..='\u{2027}'
            | '\u{2030}'..='\u{205e}'
            | '\u{20a0}'..='\u{20af}' => Self::Plain,
            '\u{531}'..='\u{58f}'
            | '\u{10a0}'..='\u{10ff}'
            | '\u{1200}'..='\u{139f}'
            | '\u{3000}'..='\u{9fff}'
            | '\u{ac00}'..='\u{d7a3}'
            | '\u{fb00}'..='\u{fb06}'
            | '\u{ff01}'..='\u{ff9f}'
            | '\u{ffe0}'..='\u{ffe6}' => Self::Apart,
            '\u{300}'..='\u{36f}'
            | '\u{590}'..='\u{6ff}'
            | '\u{750}'..='\u{77f}'
            | '\u{900}'..='\u{dff}'
            | '\u{1100}'..='\u{11ff}' => Self::Joined,
            '\u{e00}'..='\u{109f}' | '\u{1780}'..='\u{17ff}' => Self::RunOn,
            '\u{13a0}'..='\u{16ff}'
            | '\u{1f00}'..='\u{2fff}'
            | '\u{a000}'..='\u{a63f}'
            | '\u{fe00}'..='\u{fe0f}'
            | '\u{feff}'
            | '\u{1f000}'..='\u{1faff}' => Self::Sign,
            _ => Self::Rare,
        }
    }

    /// What setting one more of them comes to, in a word no longer than `long_words` leaves it.
    fn to_set(self) -> u64 {
        match self {
            Self::Plain => 4,
            Self::Apart => 70,
            Self::Joined | Self::RunOn => 600,
            Self::Sign => 800,
            Self::Rare => 3_000,
        }
    }

    /// What finding one of them comes to, once in every face it is set in.
    fn to_find(self) -> u64 {
        match self {
            Self::Plain => 0,
            Self::Apart => 500,
            Self::Joined | Self::RunOn => 2_000,
            Self::Sign | Self::Rare => 40_000,
        }
    }
}

/// What a mark comes to on a letter of another writing: the two stand for one letter, which few fonts
/// hold or none does, and all of them are gone through to tell.
const ON_ANOTHER_WRITING: u64 = 12_000;

/// What a character comes to that turns the writing about it, or keeps it from being turned.
const A_DIRECTION: u64 = 10_000;

/// What one turn of the writing comes to by itself, and how many of them come to one step more for
/// each: the engine looks for the place of every turn among all of them.
const A_TURN: u64 = 640;
const TURNS_PASSED: u64 = 37;

/// Letters as they stand one after another, and what they come to.
#[derive(Debug, Default)]
pub(super) struct Letters {
    /// How many there are, spaces among them.
    pub(super) many: u64,
    /// Those a face may not hold, each of them once.
    pub(super) looked_for: HashSet<char>,
    /// What finding those comes to in one face.
    to_find: u64,
    /// What setting all of them comes to, but for the turns.
    to_set: u64,
    /// How many times the writing turns from running one way to running the other.
    turns: u64,
    /// Whether the last letter with a way of its own runs from right to left.
    leftwards: bool,
    /// The writing the letter before is of, where there is no space after it.
    before: Option<u32>,
}

impl Letters {
    pub(super) fn write(&mut self, text: &str) {
        for letter in text.chars() {
            self.add(letter);
        }
    }

    fn add(&mut self, letter: char) {
        self.many += 1;

        if letter.is_control() || letter == ' ' {
            self.to_set += match letter {
                ' ' => 4,
                '\n' | '\r' => 40,
                '\t' => 160,
                _ => 300,
            };
            self.before = None;
            return;
        }

        let kind = Kind::of(letter);
        self.to_set += kind.to_set();
        if kind != Kind::Plain && self.looked_for.insert(letter) {
            self.to_find += kind.to_find();
        }

        if !joins(letter) {
            let writing = writing_of(letter);
            let on_another = self.before.is_some_and(|before| before != writing);
            let as_plain = is_an_accent(letter) && self.before == Some(PLAIN);
            if on_another && !as_plain && may_be_a_mark(letter) {
                self.to_set += ON_ANOTHER_WRITING;
            }
            self.before = Some(writing);
        }

        if directs(letter) {
            self.to_set += A_DIRECTION;
        } else if let Some(leftwards) = runs_leftwards(letter) {
            self.turns += u64::from(leftwards != self.leftwards);
            self.leftwards = leftwards;
        }
    }

    /// Takes these for its own, as written after them.
    pub(super) fn join(&mut self, others: Self) {
        self.many += others.many;
        self.to_set += others.to_set;
        self.turns += others.turns;
        for letter in others.looked_for {
            if self.looked_for.insert(letter) {
                self.to_find += Kind::of(letter).to_find();
            }
        }
    }

    /// What setting all of these comes to, wherever each of them stands.
    pub(super) fn to_set<'a>(all: impl Iterator<Item = &'a Self>) -> u64 {
        let (to_set, turns) = all.fold((0u64, 0u64), |(to_set, turns), letters| {
            (to_set + letters.to_set, turns + letters.turns)
        });

        to_set.saturating_add(to_turn(turns))
    }
}

fn to_turn(turns: u64) -> u64 {
    turns
        .saturating_mul(A_TURN)
        .saturating_add(turns.saturating_mul(turns) / TURNS_PASSED)
}

/// What finding these letters in one face comes to.
pub(super) fn to_find(letters: &HashSet<char>) -> u64 {
    letters
        .iter()
        .map(|letter| Kind::of(*letter).to_find())
        .sum()
}

/// As much of a text as can be set and found in the steps a message may come to.
pub(in crate::infrastructure::html) fn as_much_as_is_set(text: &str) -> &str {
    let mut letters = Letters::default();

    for (at, letter) in text.char_indices() {
        letters.add(letter);
        if letters.to_set + letters.to_find + to_turn(letters.turns) > MOST_STEPS {
            return &text[..at];
        }
    }

    text
}

/// The writing every plain letter is of, and those of kana and of signs, which fill more than one of
/// the stretches the others are told apart by.
const PLAIN: u32 = 0;
const KANA: u32 = 1;
const SIGNS: u32 = 2;

/// Which writing a letter is of, as far as telling two apart takes: the stretch of 128 it stands in.
fn writing_of(letter: char) -> u32 {
    match letter {
        '\u{3040}'..='\u{30ff}' | '\u{ff66}'..='\u{ff9f}' => KANA,
        '\u{2000}'..='\u{2fff}' | '\u{fe00}'..='\u{fe0f}' | '\u{1f000}'..='\u{1faff}' => SIGNS,
        _ if Kind::of(letter) == Kind::Plain => PLAIN,
        _ => match letter as u32 >> 7 {
            // Three more fill two: Arabic, Tibetan, and the parts of Korean syllables.
            0x0d => 0x0c,
            0x1f => 0x1e,
            0x23 => 0x22,
            stretch => stretch,
        },
    }
}

/// Whether a character may be a mark, written after the letter it stands on. Among those that join
/// or stack each is taken for one, since most of the marks there are stand there.
fn may_be_a_mark(letter: char) -> bool {
    matches!(Kind::of(letter), Kind::Joined | Kind::RunOn | Kind::Rare)
        || matches!(
            letter,
            '\u{135d}'..='\u{135f}'
                | '\u{20d0}'..='\u{20ff}'
                | '\u{2cef}'..='\u{2cf1}'
                | '\u{2d7f}'
                | '\u{2de0}'..='\u{2dff}'
                | '\u{302a}'..='\u{302f}'
                | '\u{3099}'..='\u{309a}'
                | '\u{fe00}'..='\u{fe0f}'
                | '\u{ff9e}'..='\u{ff9f}'
                | '\u{1f3fb}'..='\u{1f3ff}'
        )
}

/// Whether a character is an accent of the plain letters, written after the letter it stands over.
fn is_an_accent(letter: char) -> bool {
    matches!(letter, '\u{300}'..='\u{36f}')
}

/// Whether a character draws nothing and says only whether those beside it join.
fn joins(character: char) -> bool {
    matches!(character, '\u{200b}'..='\u{200d}' | '\u{2060}' | '\u{feff}')
}

/// Whether a character says which way what stands about it runs.
fn directs(character: char) -> bool {
    matches!(
        character,
        '\u{61c}' | '\u{200e}' | '\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}'
    )
}

/// Whether a letter runs from right to left, or nothing where it takes the way of its neighbors.
fn runs_leftwards(letter: char) -> Option<bool> {
    if !letter.is_alphanumeric() {
        return None;
    }

    // A number runs from left to right in every writing.
    Some(
        !letter.is_numeric()
            && matches!(
                letter,
                '\u{590}'..='\u{8ff}'
                    | '\u{fb1d}'..='\u{fdff}'
                    | '\u{fe70}'..='\u{feff}'
                    | '\u{10800}'..='\u{10fff}'
                    | '\u{1e800}'..='\u{1efff}'
            ),
    )
}

#[cfg(test)]
#[path = "letters_tests.rs"]
mod tests;
