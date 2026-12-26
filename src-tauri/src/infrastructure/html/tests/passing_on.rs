//! A message read to be passed on to somebody else: what it says, and every file it carries.

use super::*;
use crate::ports::message_parts::{MessageParts, PassedOn};

fn passed(raw: &[u8]) -> PassedOn {
    MimeParts
        .passed_on(raw)
        .expect("nothing else is reading a message")
}

fn names(passed: &PassedOn) -> Vec<&str> {
    passed.files.iter().map(|(name, _)| name.as_str()).collect()
}

#[test]
fn every_file_beside_its_text_goes_with_it_in_the_order_it_carries_them() {
    let passed = passed(&named("two-files.eml"));

    assert_eq!(passed.text, "Both of them are attached.");
    assert_eq!(names(&passed), vec!["invoice.pdf", "photo.jpg"]);
    assert!(passed.files[0].1.starts_with(b"%PDF"));
    assert_eq!(passed.files[0].1.len(), 78);
    assert_eq!(
        &passed.files[1].1[..2],
        b"\xff\xd8",
        "and the photograph itself"
    );
    assert_eq!(passed.files[1].1.len(), 331);
}

#[test]
fn the_words_on_both_sides_of_a_photograph_go_and_the_photograph_is_a_file() {
    let passed = passed(&named("words-around-a-photograph.eml"));

    assert!(passed.original.is_none(), "text goes as text");
    assert!(
        passed
            .text
            .contains("kitchen window:\n\nCome and see it before the weekend"),
        "{:?}",
        passed.text
    );
    assert_eq!(names(&passed), vec!["IMG_0001.png"]);
}

#[test]
fn every_file_goes_whatever_name_a_body_could_draw_it_by() {
    let passed = passed(&named("files-named-as-pictures-are.eml"));

    assert_eq!(names(&passed), vec!["report.pdf", "hill.png"]);
}

#[test]
fn what_is_left_of_a_damaged_file_goes_with_it() {
    let passed = passed(
        b"From: zeta@example.com\r\nContent-Type: multipart/mixed; boundary=b\r\n\r\n\
          --b\r\nContent-Type: text/plain\r\n\r\nIt is attached.\r\n\
          --b\r\nContent-Type: application/pdf\r\n\
          Content-Disposition: attachment; filename=Statement.pdf\r\n\
          Content-Transfer-Encoding: base64\r\n\r\nJVBERi0x!Ljc=\r\n--b--\r\n",
    );

    assert_eq!(
        passed.files,
        vec![("Statement.pdf".to_owned(), b"%PDF-1.7".to_vec())]
    );
}

#[test]
fn a_message_that_stops_inside_its_markup_goes_as_the_text_beside_it() {
    let passed = passed(
        b"From: zeta@example.com\r\nContent-Type: multipart/alternative; boundary=alt\r\n\r\n\
          --alt\r\nContent-Type: text/plain\r\n\r\nAll the words.\r\n\
          --alt\r\nContent-Type: text/html\r\n\r\n<p>All the",
    );

    assert_eq!(passed.text, "All the words.");
    assert!(passed.original.is_none(), "it goes as what was seen of it");
}

#[test]
fn a_picture_drawn_inside_the_message_goes_inside_it_rather_than_beside_it() {
    // Passed on in its own form, the message draws its chart where it drew it: listed as a
    // file as well, the chart would arrive twice.
    let passed = passed(&named("inline-image.eml"));
    let original = passed.original.as_ref().expect("markup to draw");

    assert!(names(&passed).is_empty(), "{:?}", names(&passed));
    assert_eq!(original.pictures.len(), 1);
    assert_eq!(original.pictures[0].named, "chart@example.com");
    assert!(original.pictures[0].bytes.starts_with(b"\x89PNG"));
    assert!(
        passed.text.is_empty(),
        "its text went into the field as well"
    );
    assert!(
        original.text.contains("Here is the chart we talked about"),
        "the words of the markup were not passed on: {:?}",
        original.text
    );
    assert!(!original.text.contains('<'), "markup was passed on as text");
}

#[test]
fn an_attachment_carrying_a_name_its_markup_never_draws_goes_as_a_file() {
    let raw = message(
        &[
            "From: zeta@example.com",
            "To: kappa@example.net",
            "Subject: A photograph",
            "MIME-Version: 1.0",
            "Content-Type: multipart/mixed; boundary=\"outer\"",
        ],
        &[
            "--outer",
            "Content-Type: text/html; charset=utf-8",
            "",
            "<p>No chart here</p>",
            "--outer",
            "Content-Type: image/png",
            "Content-ID: <photo@example.com>",
            "Content-Disposition: attachment; filename=\"photo.png\"",
            "Content-Transfer-Encoding: base64",
            "",
            "iVBORw0KGgo=",
            "--outer--",
        ],
    );
    let passed = passed(&raw);

    assert_eq!(names(&passed), vec!["photo.png"]);
    assert!(passed
        .original
        .as_ref()
        .is_some_and(|original| original.pictures.is_empty()));
}

#[test]
fn a_picture_in_a_message_with_nowhere_to_draw_it_goes_as_a_file() {
    // A page of frames has no body to draw in, so it is passed on as text, which draws
    // nothing: a chart somebody saw in it would be lost on the way rather than go beside it.
    let raw = message(
        &[
            "From: zeta@example.com",
            "To: kappa@example.net",
            "Subject: The chart in a frame",
            "MIME-Version: 1.0",
            "Content-Type: multipart/related; boundary=\"inner\"",
        ],
        &[
            "--inner",
            "Content-Type: text/html; charset=utf-8",
            "",
            "<html><frameset><frame src=\"cid:chart@example.com\"></frameset></html>",
            "--inner",
            "Content-Type: image/png",
            "Content-ID: <chart@example.com>",
            "Content-Disposition: inline; filename=\"chart.png\"",
            "Content-Transfer-Encoding: base64",
            "",
            "iVBORw0KGgo=",
            "--inner--",
        ],
    );
    let passed = passed(&raw);

    assert!(passed.original.is_none());
    assert_eq!(names(&passed), vec!["chart.png"]);
    assert!(passed.files[0].1.starts_with(b"\x89PNG"));
}

#[test]
fn files_written_in_text_go_too_and_the_text_is_only_the_message() {
    let passed = passed(&named("text-files.eml"));

    assert_eq!(
        passed.text,
        "The figures are in the table, and the notes beside them."
    );
    assert_eq!(
        passed.files,
        vec![
            (
                "figures.csv".to_owned(),
                b"month,total\nOctober,12\nNovember,15\n".to_vec()
            ),
            (
                "notes.txt".to_owned(),
                "Ask Kappa about the totals \u{2014} the November one looks high.\n"
                    .as_bytes()
                    .to_vec()
            ),
            (
                "summary.html".to_owned(),
                b"<p>Totals: <b>27</b></p>\n".to_vec()
            ),
        ]
    );
}

#[test]
fn its_pictures_and_files_go_in_the_order_it_carries_them() {
    // A chart of a kind this build does not draw, and an invoice after it, go as the chart and
    // then the invoice, not as every file first and every picture after.
    let raw = message(
        &[
            "From: zeta@example.com",
            "To: kappa@example.net",
            "Subject: The chart and the invoice",
            "MIME-Version: 1.0",
            "Content-Type: multipart/mixed; boundary=\"outer\"",
        ],
        &[
            "--outer",
            "Content-Type: multipart/related; boundary=\"inner\"",
            "",
            "--inner",
            "Content-Type: text/html; charset=utf-8",
            "",
            "<p>The chart:</p><img src=\"cid:chart@example.com\">",
            "--inner",
            "Content-Type: image/tiff",
            "Content-ID: <chart@example.com>",
            "Content-Disposition: inline; filename=\"chart.tiff\"",
            "Content-Transfer-Encoding: base64",
            "",
            "SUkqAA==",
            "--inner--",
            "--outer",
            "Content-Type: application/pdf; name=\"invoice.pdf\"",
            "Content-Disposition: attachment; filename=\"invoice.pdf\"",
            "Content-Transfer-Encoding: base64",
            "",
            "JVBERi0xLjQK",
            "--outer--",
        ],
    );
    let passed = passed(&raw);

    assert_eq!(names(&passed), vec!["chart.tiff", "invoice.pdf"]);
    assert!(
        passed
            .original
            .as_ref()
            .is_some_and(|original| original.pictures.is_empty()),
        "a picture this build does not draw went inside"
    );
}

#[test]
fn its_lines_end_as_a_text_box_ends_them() {
    // A line ending in a return as well is one a window rewrites the moment it shows it, and
    // the text it was handed is then not the text on screen.
    let raw = [
        "From: zeta@example.com",
        "To: kappa@example.net",
        "Subject: Three lines",
        "",
        "One,",
        "two,",
        "three.",
    ]
    .join("\r\n");

    assert_eq!(passed(raw.as_bytes()).text, "One,\ntwo,\nthree.");
}

#[test]
fn a_message_of_markup_alone_goes_as_its_words() {
    let passed = passed(&html_message(&[
        "<p>The <b>first</b> line.</p>",
        "<p>The second.</p>",
    ]));

    let original = passed.original.as_ref().expect("markup to draw");

    assert!(original.text.contains("first"), "{:?}", original.text);
    assert!(original.text.contains("The second."), "{:?}", original.text);
    assert!(!original.text.contains('<'), "markup was passed on as text");
    assert!(
        passed.text.is_empty(),
        "its text went into the field as well"
    );
    assert!(passed.files.is_empty());
}

#[test]
fn a_name_written_to_read_backwards_goes_as_what_it_is() {
    let passed = passed(&named("hostile-rtlo-filename.eml"));

    assert_eq!(names(&passed), vec!["holidaygnp.exe"]);
}

#[test]
fn a_message_nowhere_could_read_is_not_passed_on_as_one_that_says_nothing() {
    // "Could not look" is not said as "there is nothing to see": passed on empty, it would go
    // to somebody as a message saying nothing.
    use crate::infrastructure::html::cost::guards::Guarded;
    use crate::infrastructure::html::parts::files::passed_as;

    let read = PassedOn {
        text: "Shall we?".to_owned(),
        files: vec![("invoice.pdf".to_owned(), b"%PDF".to_vec())],
        original: None,
    };

    assert_eq!(passed_as(Guarded::Busy), None);
    assert_eq!(passed_as(Guarded::Refused), Some(PassedOn::default()));
    assert_eq!(passed_as(Guarded::Answered(read.clone())), Some(read));
}

#[test]
fn nothing_at_all_is_passed_on_as_nothing() {
    // What the reader shows of it too. Refused rather than read, which is not the machine
    // being busy and is not said as that.
    assert_eq!(MimeParts.passed_on(b""), Some(PassedOn::default()));
}
