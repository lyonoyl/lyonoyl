use super::*;

fn broken(document: &str) -> String {
    with_places_to_break(document.to_owned())
}

#[test]
fn a_word_as_long_as_a_line_takes_is_left_alone_and_a_longer_one_is_not() {
    let word = "x".repeat(LONGEST_WORD);

    for document in [
        String::new(),
        "<p>x</p>".to_owned(),
        format!("<p>{word}</p>"),
        format!("<p>{word} {word}\n{word}\t{word}</p>"),
    ] {
        assert_eq!(broken(&document), document);
    }

    assert_eq!(
        broken(&format!("<p>{word}x</p>")),
        format!("<p>{word}<wbr>x</p>")
    );
    assert_eq!(
        broken(&format!("{word}{word}x")),
        format!("{word}<wbr>{word}<wbr>x")
    );
}

#[test]
fn letters_run_on_through_a_tag_and_a_space_that_does_not_break() {
    let half = "x".repeat(LONGEST_WORD / 2);

    assert_eq!(
        broken(&format!("<b>{half}</b><i>{half}</i>x")),
        format!("<b>{half}</b><i>{half}</i><wbr>x")
    );
    // `&nbsp;` is a letter here, as it is to the engine, and so is the character it stands for.
    let held = "x\u{a0}".repeat(LONGEST_WORD / 2);
    assert_eq!(broken(&format!("{held}x")), format!("{held}<wbr>x"));
    let named = "x&nbsp;".repeat(LONGEST_WORD / 2);
    assert_eq!(broken(&format!("{named}x")), format!("{named}<wbr>x"));
}

#[test]
fn a_letter_is_counted_once_and_never_broken_inside() {
    let letters = "я".repeat(LONGEST_WORD);
    assert_eq!(broken(&letters), letters);
    assert_eq!(broken(&format!("{letters}я")), format!("{letters}<wbr>я"));

    let named = "&amp;".repeat(LONGEST_WORD);
    assert_eq!(broken(&named), named);
    assert_eq!(broken(&format!("{named}&lt;")), format!("{named}<wbr>&lt;"));
}

#[test]
fn a_word_with_a_letter_that_joins_is_given_somewhere_to_break_much_sooner() {
    let word = "ع".repeat(LONGEST_JOINED_WORD);
    assert_eq!(broken(&word), word);
    assert_eq!(
        broken(&format!("{word}{word}ع")),
        format!("{word}<wbr>{word}<wbr>ع")
    );

    // One of them is enough, and so is an accent or a sign, wherever in the word it stands.
    let plain = "x".repeat(LONGEST_JOINED_WORD);
    for one in ["क", "e\u{301}", "→", "\u{200d}", "\u{e000}"] {
        for document in [format!("{plain}xx{one}"), format!("{one}{plain}xx")] {
            assert_eq!(broken(&document).matches("<wbr>").count(), 1, "{document}");
        }
    }
    // A space ends the word, and the next is as long as any.
    let apart = format!("क {}", "x".repeat(LONGEST_WORD));
    assert_eq!(broken(&apart), apart);
}

#[test]
fn where_the_engine_ends_a_line_by_itself_no_place_is_given() {
    // It tells the words of these apart, or breaks between any two letters.
    for run in ["ก", "ខ", "မ", "ཀ", "字", "→"] {
        let run = run.repeat(LONGEST_WORD);
        assert_eq!(broken(&format!("{run}क")), format!("{run}क"));
    }

    // Nor among those that stand between letters there is such a place for.
    let letters = "x".repeat(LONGEST_JOINED_WORD);
    let mixed = format!("{letters}{}x", "ก".repeat(500));
    assert_eq!(
        broken(&mixed),
        format!("{letters}{}<wbr>x", "ก".repeat(500))
    );
}

#[test]
fn what_is_not_text_is_left_as_it_is() {
    let long = "x".repeat(3 * LONGEST_WORD);

    for document in [
        format!("<a title=\"a > {long}\">word</a>"),
        format!("<style>p{{font-family:{long}}}</style><p>word</p>"),
        format!("<STYLE title=\"a\">{long}</STYLE >word"),
        format!("<p {long}"),
        format!("<style>{long}"),
    ] {
        assert_eq!(broken(&document), document);
    }

    assert_ne!(
        broken(&format!("<styles>{long}</styles>")),
        format!("<styles>{long}</styles>")
    );
}
