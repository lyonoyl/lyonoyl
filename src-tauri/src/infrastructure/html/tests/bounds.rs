//! How much of a message is read and drawn, and what is shown past that.

use super::*;
use crate::infrastructure::html::cost::nesting::{cut_at_character, MOST_ELEMENTS};

#[test]
fn a_word_no_line_can_hold_is_given_somewhere_to_break() {
    let word = "x".repeat(50_000);

    for (kind, raw) in [
        (BodyKind::Html, html_message(&[&format!("<p>{word}</p>")])),
        (
            BodyKind::PlainText,
            format!("Content-Type: text/plain\r\n\r\n{word}").into_bytes(),
        ),
    ] {
        let shown = body_of(&raw, Viewing::plainly());

        assert_eq!(shown.kind, kind);
        assert_eq!(shown.html.matches("<wbr>").count(), 24);
        assert!(shown.html.replace("<wbr>", "").contains(&word));
    }
}

#[test]
fn a_size_the_index_recorded_decides_before_the_message_is_fetched() {
    assert!(!too_large_to_read(Some(0)));
    assert!(!too_large_to_read(Some(LARGEST_MESSAGE as u64)));
    assert!(too_large_to_read(Some(LARGEST_MESSAGE as u64 + 1)));
    // A message the index never measured is fetched and meets the limit one step later,
    // rather than being refused on a number nobody has.
    assert!(!too_large_to_read(None));
}

#[test]
fn a_message_larger_than_this_build_reads_is_refused_rather_than_parsed() {
    let mut raw = html_message(&["<p>The beginning.</p>"]);
    raw.resize(LARGEST_MESSAGE + 1, b'.');

    assert_eq!(body_of(&raw, Viewing::plainly()).kind, BodyKind::Nothing);
    assert_eq!(text_of(&raw), None, "its markup was read for a quotation");
}

#[test]
fn nothing_at_all_is_nothing_rather_than_an_empty_document() {
    assert_eq!(body_of(b"", Viewing::plainly()).kind, BodyKind::Nothing);
    assert_eq!(
        body_of(b"not a message", Viewing::plainly()).kind,
        BodyKind::Nothing
    );
}

#[test]
fn a_body_longer_than_this_build_shows_is_cut_and_says_so() {
    let long = "a ".repeat(LARGEST_BODY / 2 + 500);
    let raw = html_message(&[&format!("<p>{long}</p>")]);

    let rendered = body_of(&raw, Viewing::plainly());

    assert!(rendered.truncated);
    assert!(rendered.html.len() <= LARGEST_BODY + 64);
}

#[test]
fn cutting_a_body_never_cuts_a_character_in_half() {
    // Every multi-byte character would otherwise be a chance to produce something that is not
    // text at all, at a length an attacker picks.
    let text = "ζ".repeat(100);

    for at in 0..text.len() {
        let cut = cut_at_character(&text, at);
        assert!(text.starts_with(cut));
    }
}

#[test]
fn ordinary_mail_is_not_mistaken_for_a_document_that_is_not_one() {
    // The mistake that costs a reader something: a newsletter shown as plain text because its
    // paragraphs were counted as depth.
    for name in [
        "newsletter-heavy-layout.eml",
        "html-and-text.eml",
        "hostile-remote-content.eml",
    ] {
        let rendered = body_of(&named(name), Viewing::plainly());

        assert_eq!(rendered.kind, BodyKind::Html, "{name} was shown as text");
    }

    // The shapes real mail is full of: paragraphs, line breaks and items that never close.
    for shape in [
        "<p>a line",
        "<br>",
        "<li>an item",
        "<table><tr><td>a cell</table>",
    ] {
        let long = body_of(&html_message(&[&shape.repeat(1_500)]), Viewing::plainly());

        assert_eq!(long.kind, BodyKind::Html, "{shape} was shown as text");
    }
}

#[test]
fn a_message_of_tens_of_thousands_of_elements_is_shown_as_text() {
    // Bytes were bounded and depth was bounded; what it costs to lay out was not. Measured on
    // WKWebView with the frame served under the production policy inside the window that holds it:
    // 46,000 elements stopped the window answering for as long as the message was open -- no
    // sidebar, no list, no way to leave. The bytes were inside the cap and the depth was one.
    let flat = format!(
        "<html><body>{}</body></html>",
        "<i style=\"padding:3000px;display:table\">x</i>".repeat(MOST_ELEMENTS + 1)
    );

    let shown = body_of(
        &html_message(&[&flat]),
        Viewing {
            form: BodyForm::Sent,
            pictures: Pictures::Blocked,
        },
    );

    assert_eq!(
        shown.kind,
        crate::ports::body::BodyKind::PlainText,
        "a message that costs the window its thread was drawn anyway"
    );
    assert!(shown.html.contains('x'), "and its words were lost with it");
}

#[test]
fn a_message_that_takes_too_long_to_write_out_is_shown_as_its_words() {
    // Within every bound on the tree: one paragraph, half of what a body may hold. Writing it out
    // goes through the rest of the paragraph for each of its characters.
    let costly = format!(
        "<p>First words</p><p>{}</p>",
        "\u{b0}".repeat(LARGEST_BODY / 4)
    );
    assert_eq!(bound_passed(&costly, ReadAs::Body), None);

    let shown =
        guards::given_a_moment(|| rendered_from(&html_message(&[&costly]), Viewing::plainly()));

    assert_eq!(shown.kind, crate::ports::body::BodyKind::PlainText);
    assert!(shown.html.contains("First words"));
}

#[test]
fn a_message_that_is_merely_long_is_still_drawn_as_it_was_written() {
    // The limit is not a limit on ordinary mail. The ordinary messages in the corpus run from 3 to
    // 549 elements and the one written to be hostile about depth has 5,000; a newsletter with a
    // thousand rows is still a newsletter.
    let ordinary = format!(
        "<html><body><table>{}</table></body></html>",
        "<tr><td>Row</td></tr>".repeat(1_000)
    );

    let shown = body_of(
        &html_message(&[&ordinary]),
        Viewing {
            form: BodyForm::Sent,
            pictures: Pictures::Blocked,
        },
    );

    assert_eq!(shown.kind, crate::ports::body::BodyKind::Html);
    assert!(shown.html.contains("<table>"));
}
