//! Which words of a message are read, shown, quoted, and searched, and in what letters.

use super::*;
use crate::infrastructure::html::serving::LINKS;

#[test]
fn a_document_that_is_not_one_is_shown_as_text_rather_than_parsed() {
    // Five thousand nested tags, nearly ten times deeper than an engine builds a document, and a
    // tree whose building costs the square of its depth. The refusal happens before a parser is
    // handed anything.
    let rendered = body_of(&named("hostile-deep-nesting.eml"), Viewing::plainly());

    assert_eq!(rendered.kind, BodyKind::PlainText);
    nothing_that_runs(&rendered.html, "deep-nesting");
}

#[test]
fn markup_a_message_stops_inside_gives_way_to_the_same_words_beside_it() {
    let shown = |text: &str, rest: &str| {
        let message = format!(
            "From: zeta@example.com\r\nContent-Type: multipart/alternative; boundary=alt\r\n\r\n\
             --alt\r\nContent-Type: text/plain\r\n\r\n{text}\r\n\
             --alt\r\nContent-Type: text/html\r\n{rest}"
        );
        body_of(message.as_bytes(), Viewing::plainly())
    };

    let whole = shown(
        "All the words.",
        "\r\n<p>All the <b>words</b>.</p>\r\n--alt--\r\n",
    );
    assert_eq!(whole.kind, BodyKind::Html);

    // Inside its words, right after its headers, and inside those.
    for rest in ["\r\n<p>All the", "\r\n", "X-Cut: "] {
        let cut = shown("All the words.", rest);
        assert_eq!(cut.kind, BodyKind::PlainText, "{rest:?}");
        assert!(cut.html.contains("All the words."), "{rest:?}");
    }

    // With nothing said beside it, it is shown as far as it goes.
    for nothing in ["", "  \r\n "] {
        let alone = shown(nothing, "\r\n<p>All the");
        assert_eq!(alone.kind, BodyKind::Html, "{nothing:?}");
        assert!(alone.html.contains("All the"), "{nothing:?}");
    }
}

#[test]
fn a_part_with_nothing_in_it_does_not_stand_for_the_message() {
    // Each boundary written twice, as a broken relay leaves them: a part of no bytes comes first.
    for (kind, written, is_shown_as) in [
        ("plain", "The words.", BodyKind::PlainText),
        ("html", "<p>The words.</p>", BodyKind::Html),
    ] {
        let headers = format!("Content-Type: text/{kind}\r\n");
        let message = format!(
            "From: zeta@example.com\r\nContent-Type: multipart/mixed; boundary=m\r\n\r\n\
             --m\r\n{headers}--m\r\n{headers}\r\n{written}\r\n--m--\r\n"
        );
        let shown = body_of(message.as_bytes(), Viewing::plainly());

        assert_eq!(shown.kind, is_shown_as, "{kind}");
        assert!(shown.html.contains("The words."), "{kind}");
    }
}

#[test]
fn a_file_sent_with_no_words_beside_it_comes_in_an_empty_message() {
    // Said to have nothing that can be shown, it would read as a message nobody could make safe.
    for (kind, blank, is_shown_as) in [
        ("plain", "", BodyKind::PlainText),
        ("plain", "\r\n \r\n", BodyKind::PlainText),
        ("html", "", BodyKind::PlainText),
    ] {
        let raw = format!(
            "From: zeta@example.com\r\nContent-Type: multipart/mixed; boundary=m\r\n\r\n\
             --m\r\nContent-Type: text/{kind}\r\n\r\n{blank}\r\n\
             --m\r\nContent-Type: application/pdf\r\n\
             Content-Disposition: attachment; filename=\"report.pdf\"\r\n\r\n%PDF-1.7\r\n--m--\r\n"
        );
        let shown = body_of(raw.as_bytes(), Viewing::plainly());

        assert_eq!(shown.kind, is_shown_as, "{kind} {blank:?}");
        assert_eq!(shown.attachments.len(), 1, "{kind} {blank:?}");
        assert_eq!(text_to_index(raw.as_bytes()), Read::SaidNothing);
    }
}

#[test]
fn a_message_that_stops_in_the_middle_still_gives_back_what_it_had() {
    // Naming the words rather than the shape. A kind other than `Nothing` is satisfied by an empty
    // body, because an empty string renders as a paragraph like any other — so the assertion said
    // "something came back" while the test was named for what came back.
    for (name, words) in [
        // Its HTML alternative is the part that never closes, so what survives is the text one —
        // which is the right answer and not the obvious one, and worth naming for that reason.
        ("hostile-broken-boundary.eml", "The text part."),
        (
            "hostile-truncated-base64.eml",
            "This is a paragraph that was cut off in the mid",
        ),
    ] {
        let rendered = body_of(&named(name), Viewing::plainly());

        assert_ne!(rendered.kind, BodyKind::Nothing, "{name} gave back nothing");
        assert!(
            rendered.html.contains(words),
            "{name} lost the part it had:\n{}",
            rendered.html
        );
        nothing_that_runs(&rendered.html, name);
    }
}

#[test]
fn a_body_written_in_another_charset_arrives_as_words() {
    let rendered = body_of(&named("hostile-koi8r-body.eml"), Viewing::plainly());

    assert_eq!(rendered.kind, BodyKind::PlainText);
    assert!(
        rendered.html.contains("письмо"),
        "KOI8-R was not decoded:\n{}",
        rendered.html
    );
}

#[test]
fn a_message_that_renders_as_nothing_can_still_be_looked_at() {
    // The mXSS message comes out almost empty, and that is the right outcome for it. What
    // would not be right is leaving the reader with no way to see what arrived.
    let raw = named("hostile-mxss.eml");

    let sent = body_of(&raw, Viewing::plainly());
    let source = body_of(
        &raw,
        Viewing {
            form: BodyForm::Source,
            pictures: Pictures::Blocked,
        },
    );

    assert!(
        sent.html.len() < 200,
        "the message rendered as more than nothing"
    );
    assert!(
        source.html.contains("Subject:") && source.html.contains("&lt;svg&gt;"),
        "the source does not show the message:\n{}",
        source.html
    );
    nothing_that_runs(&source.html, "source");
}

#[test]
fn the_source_is_shown_as_text_and_never_parsed() {
    // Nothing is parsed to show it — which is the point of offering it at all: it is what to
    // look at when parsing produced nothing worth seeing.
    let raw = html_message(&["<script>alert('x')</script><p>Hello.</p>"]);

    let source = body_of(
        &raw,
        Viewing {
            form: BodyForm::Source,
            pictures: Pictures::Blocked,
        },
    );

    assert_eq!(source.kind, BodyKind::PlainText);
    assert!(source.html.contains("&lt;script&gt;"));
    nothing_that_runs(&source.html, "source of a script");
}

#[test]
fn a_letter_somebody_typed_keeps_its_lines_outside_the_block_set_in_the_letters_of_code() {
    // The frame sets `pre` in the letters of code, and a letter somebody typed read inside one
    // reads like a program. Its lines are kept all the same, outside where its columns matter
    // (`columns`); the source keeps `pre`, because there every column counts.
    let only_text = body_of(&named("plain-text.eml"), Viewing::plainly()).html;
    assert!(
        only_text.starts_with("<div style=\"white-space:pre-wrap\">")
            && !only_text.contains("<pre"),
        "a message of text alone, with no table, patch or drawing in it, is read in the letters \
         of code: {only_text}"
    );

    let raw = named("html-and-text.eml");
    let as_text = |form| {
        body_of(
            &raw,
            Viewing {
                form,
                pictures: Pictures::Blocked,
            },
        )
        .html
    };

    let text = as_text(BodyForm::Text);
    assert!(
        text.starts_with("<div style=\"white-space:pre-wrap\">") && text.ends_with("</div>"),
        "a typed letter is not in the reading letters with its lines kept: {text}"
    );
    assert!(
        !text.contains("<pre"),
        "no table, patch or drawing in it: {text}"
    );

    let source = as_text(BodyForm::Source);
    assert!(
        source.starts_with("<pre style=\"margin:0\">") && source.ends_with("</pre>"),
        "the source lost the letters of code: {source}"
    );
}

#[test]
fn a_table_in_a_letter_is_set_in_the_letters_of_code_where_it_stands() {
    let rendered = body_of(
        &text_message(&[
            "Here is the order, see https://example.com:",
            "Item      Qty   Price",
            "Pens      12    3.50",
            "Docs      www.example.org   1",
            "Paper     500   9.00",
            "Write to kappa@example.net with questions.",
        ]),
        Viewing::plainly(),
    );
    let html = &rendered.html;

    // With no room of its own above and below it, which would part it from the lines it stands
    // among.
    let table = html
        .find("<pre style=\"margin:0\">Item      Qty")
        .expect("the table in the letters of code");
    let letter_opens = html
        .find("<div style=\"white-space:pre-wrap\">Here is the order")
        .expect("the letter around it");
    let letter_resumes = html
        .rfind("<div style=\"white-space:pre-wrap\">Write to")
        .expect("and after it");
    assert!(letter_opens < table && table < letter_resumes, "{html}");

    // An address in either letters is still a link, and the links come in the text's order.
    let opened: Vec<&str> = rendered
        .links
        .iter()
        .map(|link| link.url.as_str())
        .collect();
    assert_eq!(
        opened,
        [
            "https://example.com/",
            "https://www.example.org/",
            "mailto:kappa@example.net"
        ],
        "{html}"
    );
    let in_the_table = &html[table..letter_resumes];
    assert!(
        in_the_table.contains(&format!(
            "<a href=\"/{LINKS}/{}\" dir=\"ltr\" style=\"unicode-bidi:isolate\">\
             www.example.org</a>   1",
            rendered.links[1].name
        )) && in_the_table.ends_with("</pre>"),
        "{html}"
    );
}

#[test]
fn a_patch_is_set_in_the_letters_of_code_whole() {
    let rendered = body_of(
        &text_message(&[
            "The fix, from https://example.com/fix:",
            "--- a/notes",
            "+++ b/notes",
            "-one",
            "+two",
        ]),
        Viewing::plainly(),
    );

    assert!(
        rendered
            .html
            .starts_with("<pre style=\"margin:0\">The fix, from <a href="),
        "{}",
        rendered.html
    );
    assert!(rendered.html.ends_with("</pre>"), "{}", rendered.html);
    assert!(!rendered.html.contains("<div"), "{}", rendered.html);
    assert_eq!(rendered.links.len(), 1, "{}", rendered.html);
}

#[test]
fn a_blank_line_a_block_of_code_starts_with_is_kept() {
    // Whatever reads the markup drops a line end right after the tag that opens a block of code;
    // the text's own is written after it, to be kept.
    for (text, addresses) in [
        ("\n--- a/notes\n+++ b/notes\n-one\n+two", Addresses::Linked),
        ("\r\n--- a/notes\r\n+++ b/notes\r\n-one", Addresses::Linked),
        (
            "\nFrom: zeta@example.com\nSubject: Hi",
            Addresses::AsWritten,
        ),
    ] {
        let html = from_text(text, addresses).html;
        let read = dom_query::Document::from(html.as_str())
            .select("pre")
            .text()
            .to_string();

        assert_eq!(read, text.replace("\r\n", "\n"), "{html:?}");
    }
}

#[test]
fn the_text_of_a_message_can_be_read_on_its_own() {
    // A message that carries both wrote the text for a client that shows no HTML. A reader
    // whose HTML came out empty is in the same position.
    let raw = named("html-and-text.eml");

    let text = body_of(
        &raw,
        Viewing {
            form: BodyForm::Text,
            pictures: Pictures::Blocked,
        },
    );

    assert_eq!(text.kind, BodyKind::PlainText);
    assert!(text.parts.is_empty() && text.links.is_empty());
    assert_ne!(body_of(&raw, Viewing::plainly()).kind, BodyKind::PlainText);
    nothing_that_runs(&text.html, "text form");
}

/// Three answers reach the reader as three, not as two.
///
/// "There was nowhere to read it" used to arrive as "there is nothing in it to show". The person
/// was then told their message was empty when the machine had simply been busy with other
/// messages, and went to argue with a message that was fine.
#[test]
fn a_message_nobody_could_look_at_is_not_a_message_with_nothing_in_it() {
    use crate::infrastructure::html::cost::guards::Guarded;
    use crate::ports::body::BodyKind;

    assert_eq!(shown(Guarded::Busy).kind, BodyKind::Busy);
    assert_eq!(shown(Guarded::Refused).kind, BodyKind::Nothing);
    assert_eq!(
        shown(Guarded::Answered(RenderedBody::nothing())).kind,
        BodyKind::Nothing,
        "what the reading itself said is what the reader is told"
    );
}

/// A message written only in markup is still something an answer can quote.
///
/// Most of what a person is sent carries no text part, so refusing here opened an answer on a
/// blank page with nothing on it to say why — indistinguishable from a window that had failed.
/// The conversion happens behind the guards every whole message goes through, and what comes back
/// is words rather than markup.
#[test]
fn a_message_written_only_in_markup_can_still_be_quoted() {
    let raw = b"From: a@x.test\r\n\
                To: b@x.test\r\n\
                Subject: Tuesday\r\n\
                Content-Type: text/html; charset=utf-8\r\n\
                \r\n\
                <html><body><p>The first line.</p><p>And the second.</p></body></html>";

    let quoted = text_of(raw).expect("a message with words in it has words to quote");

    assert!(quoted.contains("The first line."), "{quoted}");
    assert!(quoted.contains("And the second."), "{quoted}");
    assert!(
        !quoted.contains("<p>"),
        "markup reached the answer: {quoted}"
    );
    assert!(
        quoted
            .lines()
            .filter(|line| !line.trim().is_empty())
            .count()
            > 1,
        "two paragraphs arrived as one run of words: {quoted}"
    );
}

/// A message with a text part is quoted from it, and never from a conversion.
#[test]
fn a_message_that_wrote_text_is_quoted_from_what_it_wrote() {
    let raw = named("html-and-text.eml");
    let quoted = text_of(&raw).expect("it wrote a text part");

    assert!(!quoted.contains('<'), "{quoted}");
}

#[test]
fn a_message_with_no_text_part_says_so_rather_than_showing_markup_as_words() {
    let raw = html_message(&["<p>Only HTML here.</p>"]);

    assert_eq!(
        body_of(
            &raw,
            Viewing {
                form: BodyForm::Text,
                pictures: Pictures::Blocked
            }
        )
        .kind,
        BodyKind::Nothing
    );
}

#[test]
fn text_is_shown_as_text_and_not_as_the_markup_it_spells() {
    let raw = message(
        &[
            "From: someone@example.com",
            "Subject: A message",
            "Content-Type: text/plain; charset=utf-8",
        ],
        &["I wrote <b>bold</b> and <script>alert(1)</script> on purpose."],
    );

    let rendered = body_of(&raw, Viewing::plainly());

    assert_eq!(rendered.kind, BodyKind::PlainText);
    assert!(rendered.html.contains("&lt;b&gt;bold&lt;/b&gt;"));
    nothing_that_runs(&rendered.html, "plain text");
}

#[test]
fn the_html_part_is_preferred_over_the_text_one() {
    let raw = named("html-and-text.eml");

    assert_eq!(body_of(&raw, Viewing::plainly()).kind, BodyKind::Html);
}

#[test]
fn a_name_on_the_markup_of_a_message_makes_no_file_of_it() {
    let written_as = |markup: &[&str]| {
        let mut parts = vec![
            "--alt",
            "Content-Type: text/plain; charset=utf-8",
            "",
            "The words.",
            "--alt",
        ];
        parts.extend_from_slice(markup);
        parts.extend_from_slice(&["", "<p>The <b>words</b>.</p>", "--alt--"]);
        let raw = message(
            &[
                "From: zeta@example.com",
                "MIME-Version: 1.0",
                "Content-Type: multipart/alternative; boundary=\"alt\"",
            ],
            &parts,
        );
        let shown = body_of(&raw, Viewing::plainly());
        let files: Vec<String> = shown
            .attachments
            .into_iter()
            .map(|file| file.name)
            .collect();
        (shown.kind, files)
    };

    for markup in [
        &["Content-Type: text/html; name=\"letter.html\""][..],
        &[
            "Content-Type: text/html",
            "Content-Disposition: inline; filename=\"letter.html\"",
        ],
    ] {
        assert_eq!(written_as(markup), (BodyKind::Html, vec![]), "{markup:?}");
    }

    // Saying that it is an attachment does.
    assert_eq!(
        written_as(&[
            "Content-Type: text/html",
            "Content-Disposition: attachment; filename=\"letter.html\"",
        ]),
        (BodyKind::PlainText, vec!["letter.html".to_owned()])
    );
}

#[test]
fn a_message_is_read_as_text_from_all_of_it_that_says_anything() {
    let blank = "Content-Type: text/plain\n\n\n\n";
    let page = "Content-Type: text/html\n\n<p>The page.</p>";
    let photograph = "Content-Type: image/png; name=\"a.png\"\nContent-Disposition: inline; filename=\"a.png\"\n\nPNG";

    for (kind, parts, says) in [
        ("mixed", vec![photograph, page], "The page."),
        // A list adds its footer under the page it passes on.
        (
            "mixed",
            vec![
                page,
                "Content-Type: text/plain\n\nTo leave the list, write to it.",
            ],
            "The page.\n\nTo leave the list, write to it.",
        ),
        // A telephone puts two empty lines above a photograph, and goes on under it.
        (
            "mixed",
            vec![blank, photograph, "Content-Type: text/plain\n\nThe words."],
            "The words.",
        ),
        (
            "mixed",
            vec![
                "Content-Type: text/plain\n\nBefore it.\n\n\n",
                photograph,
                "Content-Type: text/plain\n\n\n\n  After it.",
            ],
            "Before it.\n\n  After it.",
        ),
        // A sender of pages leaves the text beside one empty.
        ("alternative", vec![blank, page], "The page."),
    ] {
        let parts: String = parts.iter().map(|part| format!("--b\n{part}\n")).collect();
        let raw = format!(
            "From: zeta@example.com\nMIME-Version: 1.0\n\
             Content-Type: multipart/{kind}; boundary=b\n\n{parts}--b--\n"
        );
        let raw = raw.as_bytes();

        assert_eq!(
            text_of(raw).as_deref().map(str::trim),
            Some(says),
            "quoted: {parts}"
        );
        let words: Vec<&str> = says.split_whitespace().collect();
        assert_eq!(
            text_to_index(raw),
            Read::Said(words.join(" ")),
            "searched: {parts}"
        );
        let shown = body_of(raw, Viewing::plainly()).html;
        for line in says.lines() {
            assert!(shown.contains(line), "shown: {parts}");
        }
    }
}

#[test]
fn words_sent_under_a_base64_nobody_applied_are_read_as_they_are_written() {
    let raw = |kind: &str, written: &str| {
        format!(
            "From: zeta@example.com\r\nContent-Type: {kind}\r\n\
             Content-Transfer-Encoding: base64\r\n\r\n{written}\r\n"
        )
    };
    let shown = |raw: &str| body_of(raw.as_bytes(), Viewing::plainly());

    for words in [
        "Hi Zeta, see you at 14:00.",
        "Привет, Зета! Встреча в 14:00.",
    ] {
        let raw = raw("text/plain; charset=utf-8", words);

        assert!(shown(&raw).html.contains(words), "shown: {words}");
        assert_eq!(
            text_of(raw.as_bytes()).as_deref().map(str::trim),
            Some(words)
        );
        assert_eq!(text_to_index(raw.as_bytes()), Read::Said(words.to_owned()));
    }
    let page = shown(&raw(
        "text/html; charset=utf-8",
        "<p>See you <b>soon</b>.</p>",
    ));
    assert_eq!(page.kind, BodyKind::Html);
    assert!(page.html.contains("<b>soon</b>"), "{}", page.html);

    // In the charset the part names, whichever it is.
    let mut cyrillic = raw("text/plain; charset=windows-1251", "").into_bytes();
    cyrillic.extend([
        0xC7, 0xE5, 0xF2, 0xE0, b' ', 0xEA, b' ', 0xE4, 0xE2, 0xF3, 0xEC,
    ]);
    assert!(body_of(&cyrillic, Viewing::plainly())
        .html
        .contains("Зета к двум"));

    // Base64 that a list wrote its footer under is base64.
    let under_a_footer = shown(&raw(
        "text/plain; charset=utf-8",
        "SGkgWmV0YSwgc2VlIHlvdSBhdCAxNDowMC4h\r\n\r\n--\r\nTo leave the list, write to it.",
    ));
    assert!(
        under_a_footer.html.contains("Hi Zeta, see you at 14:00."),
        "{}",
        under_a_footer.html
    );
}
