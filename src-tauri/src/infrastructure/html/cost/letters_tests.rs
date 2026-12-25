use super::super::nesting::{bound_passed, steps_of, Bound, ReadAs};
use super::*;
use crate::infrastructure::html::{body_of, BodyKind, Viewing};

/// What setting this comes to, and finding its letters in one face.
fn set_and_found(text: &str) -> (u64, u64) {
    let mut letters = Letters::default();
    letters.write(text);

    (
        Letters::to_set(std::iter::once(&letters)),
        to_find(&letters.looked_for),
    )
}

/// What setting this comes to.
fn set(text: &str) -> u64 {
    set_and_found(text).0
}

#[test]
fn the_letters_mail_is_written_in_are_of_the_kind_they_cost_as() {
    for (kind, written) in [
        (
            Kind::Plain,
            "Az09 «Żółć» Straße STRAẞE, Şırnak — Ελληνικά, Україна й Ґанок, Қазақша, Tiếng Việt… „1 000 €” ʻokina",
        ),
        (Kind::Apart, "汉字、かなカナ한글ㅋ㎡㈜。Հայերենქართულიአማርኛﬁ１２３￥"),
        (Kind::Joined, "العربيةעבריתहिन्दीবাংলাதமிழ்తెలుగుසිංහල\u{301}\u{34f}"),
        (Kind::RunOn, "ภาษาไทยລາວខ្មែរမြန်မာབོད"),
        (Kind::Sign, "→✓★☎─●😀🇺Ꮳᐃᚠἀⴰꀀ\u{fe0f}\u{200b}\u{200d}\u{feff}"),
        (Kind::Rare, "ܫߊࢠѠᠮ𓀀\u{e000}\u{10ffff}"),
    ] {
        for letter in written.chars() {
            assert_eq!(Kind::of(letter), kind, "{letter:?}");
        }
    }
}

#[test]
fn a_kind_ends_where_the_faces_mail_is_read_in_have_no_more_letters() {
    for (last_of_one, first_of_another) in [
        ('\u{23f}', '\u{240}'),
        ('\u{2ff}', '\u{300}'),
        ('\u{45f}', '\u{460}'),
        ('\u{4ff}', '\u{500}'),
        ('\u{1ef9}', '\u{1efa}'),
        ('\u{205e}', '\u{205f}'),
    ] {
        assert_eq!(Kind::of(last_of_one), Kind::Plain, "{last_of_one:?}");
        assert_ne!(
            Kind::of(first_of_another),
            Kind::Plain,
            "{first_of_another:?}"
        );
    }
}

#[test]
fn plain_letters_cost_next_to_nothing_and_are_looked_for_nowhere() {
    assert_eq!(set_and_found(""), (0, 0));
    assert_eq!(set_and_found("Words, words."), (13 * 4, 0));
    assert_eq!(set("a\r\nb\tc\u{1}"), 3 * 4 + 2 * 40 + 160 + 300);
}

#[test]
fn a_letter_is_looked_for_once_however_often_it_is_set() {
    assert_eq!(set_and_found("字字 字"), (3 * 70 + 4, 500));
    assert_eq!(set_and_found("字体"), (2 * 70, 2 * 500));
    assert_eq!(set_and_found("★"), (800, 40_000));

    let mut one = Letters::default();
    one.write("字★");
    let mut other = Letters::default();
    other.write("字体");
    one.join(other);
    assert_eq!(one.many, 4);
    assert_eq!(to_find(&one.looked_for), 2 * 500 + 40_000);
    assert_eq!(one.to_find, to_find(&one.looked_for));
    assert_eq!(Letters::to_set(std::iter::once(&one)), 3 * 70 + 800);
}

#[test]
fn a_letter_right_on_one_of_another_writing_is_gone_through_for_both() {
    let apart = |text: &str| -> u64 { text.chars().map(|letter| Kind::of(letter).to_set()).sum() };

    for (together, times) in [
        // A sign of one alphabet over a letter of another.
        ("a\u{93f}", 1),
        ("क\u{e34}", 1),
        ("字\u{301}", 1),
        ("字\u{3099}", 1),
        ("★\u{301}", 1),
        ("1\u{fe0f}\u{20e3}", 1),
        ("a\u{93f}\u{e34}", 2),
        // What stands between the two and is not a letter keeps nothing apart.
        ("a\u{200d}\u{93f}", 1),
        // An accent on a plain letter is as plain, and so is a word all in one alphabet.
        ("e\u{301}\u{323}", 0),
        ("и\u{306}", 0),
        ("हिन्दी", 0),
        ("हिन्\u{200d}दी", 0),
        ("か\u{3099}ｶ\u{ff9e}", 0),
        ("👍\u{1f3fd}\u{200d}❤\u{fe0f}", 0),
        // Letters that only stand beside one another do not stand on one another.
        ("a字b→c1", 0),
        ("ཀ\u{f90}", 0),
        ("\u{1112}\u{1161}\u{11ab}", 0),
        // A space keeps them apart.
        ("a \u{93f}", 0),
        ("\u{93f}", 0),
    ] {
        let extra = set(together) - apart(together);
        assert_eq!(extra, times * ON_ANOTHER_WRITING, "{together:?}");
    }

    // Persian has letters in two of the stretches writings are told apart by, and turns once.
    let persian = "می\u{200c}پچ\u{64e}";
    assert_eq!(set(persian), apart(persian) + A_TURN);
}

#[test]
fn writing_that_turns_to_run_the_other_way_is_counted_by_the_turn() {
    let turns = |text: &str| {
        let mut letters = Letters::default();
        letters.write(text);
        letters.turns
    };

    assert_eq!(turns("one two 3"), 0);
    assert_eq!(turns("שלום"), 1);
    assert_eq!(turns("one שלום two"), 2);
    assert_eq!(turns("שלום 12 שלום"), 3, "a number runs its own way");
    assert_eq!(turns("سلام ١٢ سلام"), 3, "in whatever digits");
    assert_eq!(
        turns("one, שלום - שלום!"),
        1,
        "signs run with their neighbors"
    );

    // Each by itself, and all of them together by their square, wherever they stand.
    let mut one = Letters {
        turns: 37,
        ..Letters::default()
    };
    one.write("a");
    let other = Letters {
        turns: 37,
        ..Letters::default()
    };
    assert_eq!(
        Letters::to_set([&one, &other].into_iter()),
        4 + 74 * A_TURN + 74 * 74 / TURNS_PASSED
    );
    one.join(other);
    assert_eq!(one.turns, 74);
}

#[test]
fn what_turns_the_writing_about_it_costs_as_many_turns() {
    for direction in ['\u{200f}', '\u{202e}', '\u{2067}', '\u{2069}', '\u{61c}'] {
        let text = format!("a{direction}a");
        assert!(set(&text) >= A_DIRECTION, "{direction:?}");
    }
    assert!(set("a\u{200b}a") < A_DIRECTION);
}

#[test]
fn as_much_of_a_text_is_shown_as_is_set_in_the_time_there_is() {
    for whole in [
        String::new(),
        "Words\r\n".repeat(200_000),
        "汉字，".repeat(200_000),
    ] {
        assert_eq!(as_much_as_is_set(&whole), whole);
    }

    for (over, most) in [
        // Each comes to six hundred, and finding the two of them to four thousand.
        ("ال", 83_325),
        ("字", 714_278),
        ("\u{202e}", 4_625),
        ("a\u{93f}", 7_933),
        ("\u{e000}", 16_653),
        ("a א ", 57_870),
    ] {
        let text = over.repeat(1_000_000);
        let shown = as_much_as_is_set(&text);
        assert_eq!(shown.chars().count(), most, "of {over:?}");
        assert!(text.starts_with(shown));
    }
}

#[test]
fn a_text_that_takes_too_long_to_set_is_cut_and_says_so() {
    let shown_of = |text: &str| {
        let raw = format!("Content-Type: text/plain; charset=utf-8\r\n\r\n{text}");
        body_of(raw.as_bytes(), Viewing::plainly())
    };

    let long = shown_of(&"सब ठीक है\n".repeat(20_000));
    assert!(long.truncated);
    assert!(long.html.contains("सब ठीक है"));

    let ordinary = shown_of(&"सब ठीक है\n".repeat(2_000));
    assert!(!ordinary.truncated);
}

#[test]
fn a_page_whose_letters_take_too_long_to_set_is_shown_as_its_text() {
    let page = |many: usize| format!("<p>{}</p>", "सब ठीक है ".repeat(many));

    assert_eq!(bound_passed(&page(5_000), ReadAs::Cleaned), None);
    assert_eq!(
        bound_passed(&page(12_000), ReadAs::Cleaned),
        Some(Bound::Look)
    );

    let raw = format!(
        "Content-Type: text/html; charset=utf-8\r\n\r\n{}",
        page(20_000)
    );
    let shown = body_of(raw.as_bytes(), Viewing::plainly());
    assert_eq!(shown.kind, BodyKind::PlainText);
    assert!(shown.truncated);
}

#[test]
fn letters_are_counted_where_the_parser_leaves_them() {
    // The parser opens the `b` again inside the paragraph and puts what was there into it.
    let moved = steps_of("<b>1<p>字</b>2</p>");
    assert_eq!(moved, steps_of("<b>1</b><p><b>字</b>2</p>"));
    assert_ne!(moved, steps_of("<b>1</b><p>字<b></b>2</p>"));

    // What a stylesheet says is not set.
    let sheet = |inside: &str| steps_of(&format!("<style>{inside}</style><p>x</p>"));
    assert_eq!(sheet("字"), sheet(""));
}
