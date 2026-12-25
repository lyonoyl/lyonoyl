use mail_parser::MessageParser;

use super::*;

const TEXT: &str = "Content-Type: text/plain; charset=utf-8";
const PAGE: &str = "Content-Type: text/html; charset=utf-8";
const PHOTOGRAPH: &str = "Content-Type: image/jpeg; name=\"photograph.jpg\"\r\n\
     Content-Disposition: inline; filename=\"photograph.jpg\"";
const ATTACHED: &str = "Content-Type: image/jpeg; name=\"photograph.jpg\"\r\n\
     Content-Disposition: attachment; filename=\"photograph.jpg\"";

/// A part of a message: its header lines, and what it holds.
fn part(headers: &str, holds: &str) -> String {
    format!("{headers}\r\n\r\n{holds}")
}

/// Parts in one, under a boundary none of them holds.
fn holding(kind: &str, parts: &[String]) -> String {
    let boundary = format!("b{}", parts.concat().len());
    let inside: String = parts
        .iter()
        .map(|part| format!("--{boundary}\r\n{part}\r\n"))
        .collect();

    format!(
        "Content-Type: multipart/{kind}; boundary=\"{boundary}\"\r\n\r\n{inside}--{boundary}--\r\n"
    )
}

/// What a message of this comes to: what is shown and what is read, a piece at a time.
fn body_of(whole: &str) -> (Vec<String>, Vec<String>, bool) {
    let raw = format!("From: zeta@example.com\r\nMIME-Version: 1.0\r\n{whole}");
    let parsed = MessageParser::default()
        .parse(raw.as_bytes())
        .expect("it is a message");
    let body = Body::of(&parsed);
    let said = |pieces: &[Piece<'_>]| {
        pieces
            .iter()
            .map(|piece| match piece {
                Piece::Picture(part) => part.attachment_name().unwrap_or("a picture").to_owned(),
                Piece::Page(part) | Piece::Text(part) => {
                    said_in(part).unwrap_or_default().trim().to_owned()
                }
            })
            .collect()
    };

    (said(&body.shown), said(&body.read), body.blank)
}

/// What is shown and what is read, neither of which is blank.
fn shown_and_read(whole: &str) -> (Vec<String>, Vec<String>) {
    let (shown, read, _) = body_of(whole);
    (shown, read)
}

fn pieces(said: &[&str]) -> Vec<String> {
    said.iter().map(|said| (*said).to_owned()).collect()
}

#[test]
fn words_around_a_photograph_are_all_shown_and_read_in_their_order() {
    let telephone = holding(
        "mixed",
        &[
            part(TEXT, "Before it."),
            part(PHOTOGRAPH, "JPEG"),
            part(TEXT, "Between."),
            part(PHOTOGRAPH, "JPEG"),
            part(TEXT, "After it."),
        ],
    );

    assert_eq!(
        shown_and_read(&telephone),
        (
            pieces(&[
                "Before it.",
                "photograph.jpg",
                "Between.",
                "photograph.jpg",
                "After it."
            ]),
            pieces(&["Before it.", "Between.", "After it."])
        )
    );
}

#[test]
fn one_thing_written_several_ways_is_shown_one_way() {
    let text = part(TEXT, "The words.");
    let page = part(PAGE, "<p>The words.</p>");
    let other = part(PAGE, "<p>The words again.</p>");
    let blank = part(TEXT, " ");
    let calendar = part(
        "Content-Type: text/calendar; method=REQUEST",
        "BEGIN:VCALENDAR",
    );

    for (ways, shown, read) in [
        (vec![&text, &page], "<p>The words.</p>", "The words."),
        (vec![&page, &text], "<p>The words.</p>", "The words."),
        (
            vec![&text, &page, &other],
            "<p>The words.</p>",
            "The words.",
        ),
        (
            vec![&text, &page, &calendar],
            "<p>The words.</p>",
            "The words.",
        ),
        (
            vec![&blank, &page],
            "<p>The words.</p>",
            "<p>The words.</p>",
        ),
        (vec![&page], "<p>The words.</p>", "<p>The words.</p>"),
        (vec![&text], "The words.", "The words."),
        (vec![&text, &blank], "The words.", "The words."),
    ] {
        let ways: Vec<String> = ways.into_iter().cloned().collect();

        assert_eq!(
            shown_and_read(&holding("alternative", &ways)),
            (pieces(&[shown]), pieces(&[read])),
            "{ways:?}"
        );
    }
}

#[test]
fn a_page_in_two_halves_is_shown_whole_and_read_from_the_one_text_beside_it() {
    // How Apple Mail sends a formatted message with a photograph in the middle of it.
    let halves = holding(
        "mixed",
        &[
            part(PAGE, "<p>Before it.</p>"),
            part(PHOTOGRAPH, "JPEG"),
            part(PAGE, "<p>After it.</p>"),
        ],
    );
    let whole = holding("alternative", &[part(TEXT, "Before it. After it."), halves]);

    assert_eq!(
        shown_and_read(&whole),
        (
            pieces(&["<p>Before it.</p>", "photograph.jpg", "<p>After it.</p>"]),
            pieces(&["Before it. After it."])
        )
    );

    // And the other way about: the text in halves, and the page in one.
    let halves = holding(
        "mixed",
        &[
            part(TEXT, "Before it."),
            part(PHOTOGRAPH, "JPEG"),
            part(TEXT, "After it."),
        ],
    );
    let whole = holding("alternative", &[halves, part(PAGE, "<p>All of it.</p>")]);

    assert_eq!(
        shown_and_read(&whole),
        (
            pieces(&["<p>All of it.</p>"]),
            pieces(&["Before it.", "After it."])
        )
    );
}

#[test]
fn a_page_and_what_a_list_writes_under_it_are_both_the_body() {
    let footer = part(TEXT, "To leave the list, write to it.");
    let page = part(PAGE, "<p>The page.</p>");
    let both = holding("alternative", &[part(TEXT, "The page."), page.clone()]);

    for (sent, read) in [(page, "<p>The page.</p>"), (both, "The page.")] {
        assert_eq!(
            shown_and_read(&holding("mixed", &[sent, footer.clone()])),
            (
                pieces(&["<p>The page.</p>", "To leave the list, write to it."]),
                pieces(&[read, "To leave the list, write to it."])
            )
        );
    }
}

#[test]
fn words_after_a_page_are_shown_even_where_the_page_is_one_way_of_several() {
    // The parser puts such a text in none of its lists.
    let page = holding(
        "mixed",
        &[
            part(PAGE, "<p>The page.</p>"),
            part(PHOTOGRAPH, "JPEG"),
            part(TEXT, "Under it."),
        ],
    );
    let whole = holding("alternative", &[part(TEXT, "All of it."), page]);

    assert_eq!(
        shown_and_read(&whole),
        (
            pieces(&["<p>The page.</p>", "photograph.jpg", "Under it."]),
            pieces(&["All of it."])
        )
    );
}

#[test]
fn a_part_is_blank_by_what_its_encoding_stands_for() {
    let page = part(PAGE, "<p>The page.</p>");

    for (encoding, written) in [
        ("base64", "DQo="),
        ("base64", "DQogDQo="),
        ("quoted-printable", "=20=0D=0A"),
        ("7bit", " \r\n\t"),
    ] {
        let blank = part(
            &format!("{TEXT}\r\nContent-Transfer-Encoding: {encoding}"),
            written,
        );

        assert_eq!(
            body_of(&holding("alternative", &[blank.clone(), page.clone()])),
            (
                pieces(&["<p>The page.</p>"]),
                pieces(&["<p>The page.</p>"]),
                true
            ),
            "{encoding} {written:?}"
        );
        assert_eq!(body_of(&blank), (vec![], vec![], true), "{encoding}");
    }

    // Words under a base64 nobody applied are words.
    let said = part(
        &format!("{TEXT}\r\nContent-Transfer-Encoding: base64"),
        "Hi.",
    );
    assert_eq!(body_of(&said), (pieces(&["Hi."]), pieces(&["Hi."]), false));
}

#[test]
fn a_page_in_halves_gives_way_to_the_text_beside_it_where_the_message_stops_inside_it() {
    let whole = holding(
        "alternative",
        &[
            part(TEXT, "All of the words."),
            holding(
                "mixed",
                &[
                    part(PAGE, "<p>All of</p>"),
                    part(PHOTOGRAPH, "JPEG"),
                    part(PAGE, "<p>the words.</p>"),
                ],
            ),
        ],
    );
    let cut = &whole[..whole.find("words.</p>").expect("the second half")];

    assert_eq!(
        shown_and_read(cut),
        (
            pieces(&["All of the words."]),
            pieces(&["All of the words."])
        )
    );
}

#[test]
fn a_text_in_halves_shown_for_a_page_cut_short_keeps_its_photograph() {
    let halves = holding(
        "mixed",
        &[
            part(TEXT, "Before it."),
            part(PHOTOGRAPH, "JPEG"),
            part(TEXT, "After it."),
        ],
    );
    let whole = holding(
        "alternative",
        &[halves, part(PAGE, "<p>All of the words.</p>")],
    );
    let cut = &whole[..whole.find("words.</p>").expect("the page")];

    assert_eq!(
        shown_and_read(cut).0,
        pieces(&["Before it.", "photograph.jpg", "After it."])
    );
}

#[test]
fn a_picture_stands_in_the_body_only_where_it_was_sent_to_be_seen() {
    let words = part(TEXT, "The words.");
    let page = part(PAGE, "<p>The page.</p>");

    for (kind, parts, shown) in [
        (
            "mixed",
            [&words, &part(PHOTOGRAPH, "JPEG")],
            vec!["The words.", "photograph.jpg"],
        ),
        (
            "mixed",
            [&words, &part(ATTACHED, "JPEG")],
            vec!["The words."],
        ),
        // What a page points at, and one more way of saying the same.
        (
            "related",
            [&page, &part(PHOTOGRAPH, "JPEG")],
            vec!["<p>The page.</p>"],
        ),
        (
            "alternative",
            [&words, &part(PHOTOGRAPH, "JPEG")],
            vec!["The words."],
        ),
        // Heard, and not seen.
        (
            "mixed",
            [&words, &part("Content-Type: audio/wav", "RIFF")],
            vec!["The words."],
        ),
    ] {
        let parts = parts.map(String::clone);

        assert_eq!(
            shown_and_read(&holding(kind, &parts)).0,
            pieces(&shown),
            "{kind} {parts:?}"
        );
    }

    // The whole of a message, and the whole of one way of writing it.
    assert_eq!(
        body_of(&part(PHOTOGRAPH, "JPEG")),
        (pieces(&["photograph.jpg"]), vec![], false)
    );
    let alone = holding("mixed", &[part(PHOTOGRAPH, "JPEG")]);
    let calendar = part("Content-Type: text/calendar", "BEGIN:VCALENDAR");
    for ways in [vec![alone.clone()], vec![calendar, alone]] {
        assert_eq!(
            body_of(&holding("alternative", &ways)),
            (pieces(&["photograph.jpg"]), vec![], false),
            "{ways:?}"
        );
    }
}

#[test]
fn a_text_with_a_name_of_its_own_is_a_file_unless_it_comes_first() {
    let named = part(
        "Content-Type: text/plain; name=\"notes.txt\"\r\n\
         Content-Disposition: inline; filename=\"notes.txt\"",
        "The notes.",
    );
    let words = part(TEXT, "The words.");
    let attached = part(
        &format!("{TEXT}\r\nContent-Disposition: attachment"),
        "Attached.",
    );

    for (parts, says) in [
        ([&words, &named], vec!["The words."]),
        ([&named, &words], vec!["The notes.", "The words."]),
        ([&words, &attached], vec!["The words."]),
        ([&attached, &words], vec!["The words."]),
    ] {
        let parts = parts.map(String::clone);
        assert_eq!(
            shown_and_read(&holding("mixed", &parts)),
            (pieces(&says), pieces(&says)),
            "{parts:?}"
        );
    }
}

#[test]
fn what_a_message_carried_inside_says_is_not_said_by_this_one() {
    let inside = format!("From: kappa@example.net\r\n{}", part(TEXT, "Its words."));
    let whole = holding(
        "mixed",
        &[
            part(TEXT, "The words."),
            part("Content-Type: message/rfc822", &inside),
            part(TEXT, "Under it."),
        ],
    );

    assert_eq!(
        shown_and_read(&whole).0,
        pieces(&["The words.", "Under it."])
    );
}

#[test]
fn a_message_with_no_words_says_whether_any_were_meant() {
    let document = part(
        "Content-Type: application/pdf; name=\"report.pdf\"",
        "%PDF-1.7",
    );

    assert_eq!(body_of(&document), (vec![], vec![], false));
    assert_eq!(
        body_of(&holding("mixed", &[part(TEXT, ""), document.clone()])),
        (vec![], vec![], true)
    );
    assert_eq!(
        body_of(&holding("mixed", &[part(PAGE, ""), document])),
        (vec![], vec![], true)
    );
}

#[test]
fn a_body_as_deep_and_in_as_many_parts_as_the_parser_follows_is_read() {
    let mut deep = part(TEXT, "At the bottom.");
    for level in 0..80 {
        let kind = ["mixed", "alternative", "related"][level % 3];
        deep = holding(kind, &[deep]);
    }
    // As deep as the parser goes, and what is below that is no part of anything.
    let _ = body_of(&deep);

    let many: Vec<String> = (0..12_000).map(|at| part(TEXT, &at.to_string())).collect();
    let (shown, read, _) = body_of(&holding("mixed", &many));
    assert!(shown.len() > 9_000, "{}", shown.len());
    assert_eq!(shown, read);
}

#[test]
fn a_body_is_read_as_far_as_one_page_is_whatever_it_is_written_in() {
    let half = "x".repeat(LARGEST_BODY / 2);
    let read = |parts: &[String]| {
        let raw = format!("From: zeta@example.com\r\n{}", holding("mixed", parts));
        let parsed = MessageParser::default()
            .parse(raw.as_bytes())
            .expect("it is a message");
        let (written, cut) = as_much_as_is_read(&Body::of(&parsed).shown);
        let sizes: Vec<usize> = written
            .iter()
            .map(|piece| match piece {
                Written::Page(said) | Written::Text(said) => said.len(),
                Written::Picture(_) => 0,
            })
            .collect();
        (sizes, cut)
    };

    let two = [part(PAGE, &half), part(TEXT, &half)];
    assert_eq!(read(&two), (vec![half.len(), half.len()], false));

    // One letter more is one letter too many, whichever part it is in.
    let longer = [part(PAGE, &half), part(TEXT, &format!("{half}x"))];
    assert_eq!(read(&longer), (vec![half.len(), half.len()], true));
    let third = [part(PAGE, &half), part(TEXT, &half), part(TEXT, "x")];
    assert_eq!(read(&third), (vec![half.len(), half.len()], true));

    // Cut between letters rather than inside one.
    let cyrillic = [
        part(TEXT, &"x".repeat(LARGEST_BODY - 1)),
        part(TEXT, "\u{44f}"),
    ];
    assert_eq!(read(&cyrillic), (vec![LARGEST_BODY - 1], true));
}
