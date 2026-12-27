//! A body in several parts, as it is drawn: what stands where, what is served beside it, and what is
//! listed as a file.

use super::*;
use crate::infrastructure::html::cost::look::MOST_STEPS;
use crate::infrastructure::html::cost::nesting::{steps_of, DEEPEST_NESTING, MOST_ELEMENTS};
use crate::infrastructure::html::serving::LINKS;

const TEXT: &str = "Content-Type: text/plain; charset=utf-8";
const PAGE: &str = "Content-Type: text/html; charset=utf-8";
/// The smallest picture there is, of one point.
const PICTURE: &str = "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNk+M9QDwADhgGAWjR9awAAAABJRU5ErkJggg==";

/// A picture of the sender's, under these header lines.
fn picture(kind: &str, headers: &str) -> String {
    format!("Content-Type: {kind}\r\nContent-Transfer-Encoding: base64{headers}\r\n\r\n{PICTURE}")
}

/// A photograph sent among the words.
fn photograph(name: &str) -> String {
    picture(
        "image/png",
        &format!("\r\nContent-Disposition: inline; filename=\"{name}\""),
    )
}

fn part(headers: &str, holds: &str) -> String {
    format!("{headers}\r\n\r\n{holds}")
}

/// A message of these parts, one after another.
fn message_of(kind: &str, parts: &[String]) -> Vec<u8> {
    let inside: String = parts
        .iter()
        .map(|part| format!("--b\r\n{part}\r\n"))
        .collect();

    format!(
        "From: zeta@example.com\r\nMIME-Version: 1.0\r\n\
         Content-Type: multipart/{kind}; boundary=b\r\n\r\n{inside}--b--\r\n"
    )
    .into_bytes()
}

fn drawn_of(kind: &str, parts: &[String]) -> RenderedBody {
    body_of(&message_of(kind, parts), Viewing::plainly())
}

fn from_the_corpus(name: &str) -> Vec<u8> {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../tests/fixtures/eml")
        .join(name);
    std::fs::read(&path).unwrap_or_else(|_| panic!("{name} is in the corpus"))
}

fn names(files: &[Attached]) -> Vec<&str> {
    files.iter().map(|file| file.name.as_str()).collect()
}

/// Where each of these stands in a body, which has to hold them all.
fn places(html: &str, of: &[&str]) -> Vec<usize> {
    of.iter()
        .map(|words| {
            html.find(words)
                .unwrap_or_else(|| panic!("{words} in {html}"))
        })
        .collect()
}

#[test]
fn a_message_written_around_a_photograph_is_shown_whole() {
    let raw = from_the_corpus("words-around-a-photograph.eml");
    let shown = body_of(&raw, Viewing::plainly());

    assert_eq!(shown.parts.len(), 1, "the photograph is served beside it");
    let source = format!(
        "<img src=\"/{}\" alt=\"IMG_0001.png\">",
        shown.parts[0].name
    );
    let stand = places(
        &shown.html,
        &[
            "The first rose",
            &source,
            "Come and see it before the weekend",
        ],
    );
    assert!(stand.is_sorted(), "{stand:?} in {}", shown.html);
    assert_eq!(shown.parts[0].content_type, "image/png");
    assert!(shown.parts[0].bytes.starts_with(b"\x89PNG"));

    // Somebody sent it to be kept as well as seen.
    assert_eq!(names(&shown.attachments), ["IMG_0001.png"]);
    assert_eq!((shown.remote_blocked, shown.remote_not_shown), (0, 0));
    // It says nothing of colour, so it wears the window's.
    assert!(!shown.declares_colours);

    // Searched and quoted by the words on both sides, and there is no picture in its text.
    let Read::Said(searched) = text_to_index(&raw) else {
        panic!("it says something");
    };
    let quoted = text_of(&raw).expect("it says something");
    let text = body_of(
        &raw,
        Viewing {
            form: BodyForm::Text,
            pictures: Pictures::Blocked,
        },
    );
    for words in ["kitchen window:", "Come and see it", "Sent from my"] {
        assert!(searched.contains(words), "searched: {searched}");
        assert!(quoted.contains(words), "quoted: {quoted}");
        assert!(text.html.contains(words), "as text: {}", text.html);
    }
    assert!(
        quoted.contains("kitchen window:\n\nCome and see it"),
        "{quoted}"
    );
    assert_eq!(text.kind, BodyKind::PlainText);
    assert!(!text.html.contains("<img") && text.parts.is_empty());
}

#[test]
fn a_message_in_one_part_is_that_part_with_nothing_around_it() {
    for (sent, shown) in [
        (part(PAGE, "<p>The page.</p>"), "<p>The page.</p>"),
        (
            part(TEXT, "The words."),
            "<div style=\"white-space:pre-wrap\">The words.</div>",
        ),
    ] {
        assert_eq!(drawn_of("mixed", &[sent]).html, shown);
    }
}

#[test]
fn a_picture_a_page_points_at_is_drawn_there_and_nowhere_else() {
    let page = part(
        PAGE,
        "<p>Under this: <img src=\"cid:hill@example.com\"> it goes on.</p>",
    );
    let pointed_at = picture(
        "image/png",
        "\r\nContent-Disposition: inline; filename=\"hill.png\"\r\nContent-ID: <hill@example.com>",
    );

    // Before the page as well as after it, since a page can point back.
    for parts in [
        [page.clone(), pointed_at.clone(), photograph("other.png")],
        [pointed_at, photograph("other.png"), page],
    ] {
        let shown = drawn_of("mixed", &parts);

        assert_eq!(shown.html.matches("<img").count(), 2, "{}", shown.html);
        assert_eq!(shown.parts.len(), 2);
        for held in &shown.parts {
            assert_eq!(shown.html.matches(&held.name).count(), 1, "{}", shown.html);
        }
        // The one drawn where the page wants it belongs to the page, and the other is a file too.
        assert_eq!(names(&shown.attachments), ["other.png"]);
    }
}

#[test]
fn what_a_part_leaves_open_ends_with_it() {
    let shown = drawn_of(
        "mixed",
        &[
            part(
                PAGE,
                "<table><tr><td><b><i><p style=\"float:left\">Left open",
            ),
            part(TEXT, "Under it, </div></b> as it was typed."),
            part(PAGE, "</div></table><p>And a page.</p>"),
        ],
    );

    let reread = ammonia::Builder::default()
        .generic_attributes(HashSet::from(["style"]))
        .clean(&shown.html)
        .to_string();
    for (html, from) in [(&shown.html, "as written"), (&reread, "as read again")] {
        assert_eq!(html.matches(A_PIECE).count(), 3, "{from}: {html}");
        let stand = places(
            html,
            &["Left open", "Under it, &lt;/div&gt;", "And a page."],
        );
        assert!(stand.is_sorted(), "{from}: {html}");
        // Between the pieces everything is closed: the second begins right after the first ends.
        let second = html[..stand[1]].rfind(A_PIECE).expect("the second piece");
        let before = &html[..second];
        for tag in ["b", "i", "table", "div"] {
            assert_eq!(
                before.matches(&format!("<{tag}>")).count()
                    + before.matches(&format!("<{tag} ")).count(),
                before.matches(&format!("</{tag}>")).count(),
                "{from}: <{tag}> reaches into the next: {html}"
            );
        }
    }
}

#[test]
fn a_name_given_to_a_photograph_is_words_and_nothing_else() {
    let shown = drawn_of(
        "mixed",
        &[
            part(TEXT, "Look:"),
            photograph("'a' &amp; b onerror=alert(1) c.png"),
        ],
    );

    let picture = shown
        .html
        .split("<img ")
        .nth(1)
        .and_then(|rest| rest.split('>').next())
        .expect("the photograph is drawn");
    assert!(
        picture.ends_with("alt=\"&#39;a&#39; &amp;amp; b onerror=alert(1) c.png\""),
        "{picture}"
    );
}

#[test]
fn a_picture_this_build_does_not_draw_is_a_file_and_leaves_no_gap() {
    let heavy = format!(
        "Content-Type: image/png; name=\"heavy.png\"\r\nContent-Disposition: inline\r\n\r\n{}",
        "x".repeat(LARGEST_PICTURE + 1)
    );
    let unknown = part(
        "Content-Type: image/heic; name=\"photograph.heic\"\r\nContent-Disposition: inline",
        "HEIC",
    );

    for (sent, name) in [(heavy, "heavy.png"), (unknown, "photograph.heic")] {
        let shown = drawn_of(
            "mixed",
            &[
                part(TEXT, "Before it."),
                sent.clone(),
                part(TEXT, "After it."),
            ],
        );

        assert_eq!(
            shown.html,
            "<div style=\"white-space:pre-wrap\">Before it.\n\nAfter it.</div>"
        );
        assert_eq!(shown.kind, BodyKind::PlainText, "{name}");
        assert_eq!(names(&shown.attachments), [name]);

        // With no words either, there is nothing to show and still something to save.
        let alone = drawn_of("mixed", &[sent]);
        assert_eq!(alone.kind, BodyKind::Nothing, "{name}");
        assert_eq!(names(&alone.attachments), [name]);
    }
}

#[test]
fn a_photograph_with_no_words_is_shown() {
    let shown = drawn_of("mixed", &[photograph("hill.png")]);

    assert_eq!(shown.kind, BodyKind::Html);
    assert_eq!(
        shown.html,
        format!("<img src=\"/{}\" alt=\"hill.png\">", shown.parts[0].name)
    );
    assert_eq!(names(&shown.attachments), ["hill.png"]);
}

#[test]
fn an_address_in_any_part_is_a_link_that_is_offered() {
    let shown = drawn_of(
        "mixed",
        &[
            part(TEXT, "See https://example.com/first for it."),
            photograph("hill.png"),
            part(
                PAGE,
                "<p>And <a href=\"https://example.com/second\">this</a>.</p>",
            ),
            part(TEXT, "Or https://example.com/third at last."),
        ],
    );

    let mut offered: Vec<&str> = shown.links.iter().map(|link| link.url.as_str()).collect();
    offered.sort_unstable();
    assert_eq!(
        offered,
        [
            "https://example.com/first",
            "https://example.com/second",
            "https://example.com/third"
        ]
    );
    for link in &shown.links {
        assert_eq!(
            shown
                .html
                .matches(&format!("/{LINKS}/{}", link.name))
                .count(),
            1,
            "{}",
            shown.html
        );
    }
}

#[test]
fn the_text_of_a_message_is_every_text_in_it_and_no_page() {
    let as_text = |parts: &[String]| {
        body_of(
            &message_of("mixed", parts),
            Viewing {
                form: BodyForm::Text,
                pictures: Pictures::Blocked,
            },
        )
    };

    let shown = as_text(&[
        part(TEXT, "Before it."),
        photograph("hill.png"),
        part(PAGE, "<p>A page.</p>"),
        part(TEXT, "After it."),
    ]);
    assert_eq!(shown.kind, BodyKind::PlainText);
    assert_eq!(
        shown.html,
        "<div style=\"white-space:pre-wrap\">Before it.\n\nAfter it.</div>"
    );

    assert_eq!(
        as_text(&[part(PAGE, "<p>A page.</p>")]).kind,
        BodyKind::Nothing
    );
    assert_eq!(as_text(&[part(TEXT, " ")]).kind, BodyKind::PlainText);
}

/// Each of these is drawn beside a few words, and is past a bound beside another like it.
#[test]
fn a_body_is_bounded_whole_however_many_parts_it_is_written_in() {
    let many = "<i>x</i>".repeat(MOST_ELEMENTS * 2 / 3);
    // Letters inside three elements of a line, which the engine goes through once for each.
    let set = |letters: usize| format!("<b><i><u>{}</u></i></b>", "x ".repeat(letters));
    let steps_each = steps_of(&set(10_000)) / 10_000;
    let costly = set((MOST_STEPS * 2 / 3 / steps_each) as usize);
    // Left open, it is made again in every paragraph after it, with all it carries.
    let carrying = format!("<p><b title=\"{}\">x", "x".repeat(20_000)) + &"<p>x".repeat(60);

    for (page, what) in [
        (many, "elements"),
        (costly, "its look"),
        (carrying, "what they carry"),
    ] {
        let page = part(PAGE, &page);
        let one = drawn_of("mixed", &[part(TEXT, "First."), page.clone()]);
        assert_eq!(one.kind, BodyKind::Html, "{what}");

        let two = drawn_of(
            "mixed",
            &[
                part(TEXT, "First."),
                page.clone(),
                photograph("hill.png"),
                page,
            ],
        );
        assert_eq!(two.kind, BodyKind::PlainText, "{what}");
        assert!(two.html.contains("First."), "{what}");
        assert_eq!(names(&two.attachments), ["hill.png"], "{what}");
    }
}

#[test]
fn the_pages_of_a_body_have_as_many_rules_as_one_page_would() {
    // The engine tries every rule on every element of the body, whichever page it came in.
    let page = part(
        PAGE,
        &format!("<style>{}</style><p>x</p>", "p{color:red}".repeat(400)),
    );
    let rules = |shown: &RenderedBody| {
        assert_eq!(shown.kind, BodyKind::Html);
        shown.html.matches("p{color:red}").count()
    };

    let one = rules(&drawn_of("mixed", std::slice::from_ref(&page)));
    assert_eq!(one, 400);
    let three = rules(&drawn_of("mixed", &[page.clone(), page.clone(), page]));
    assert!(one < three && three < 2 * one, "{three}");
}

#[test]
fn a_body_is_cut_where_one_page_would_be_and_says_so() {
    let page = part(
        PAGE,
        &format!(
            "<p>In it.</p><p title=\"{}\"></p>",
            "x".repeat(LARGEST_BODY * 2 / 3)
        ),
    );
    let whole = drawn_of("mixed", &[part(TEXT, "First."), page.clone()]);
    assert_eq!((whole.kind, whole.truncated), (BodyKind::Html, false));

    let cut = drawn_of(
        "mixed",
        &[
            part(TEXT, "First."),
            page.clone(),
            page,
            part(TEXT, "Past the end."),
            photograph("hill.png"),
        ],
    );
    assert_eq!((cut.kind, cut.truncated), (BodyKind::Html, true));
    assert_eq!(cut.html.matches("In it.").count(), 2);
    assert!(!cut.html.contains("Past the end."));
    // What is not drawn is still a file.
    assert!(cut.parts.is_empty());
    assert_eq!(names(&cut.attachments), ["hill.png"]);
}

#[test]
fn a_text_that_takes_too_long_to_set_is_cut_beside_a_photograph_too() {
    // Letters under two marks, which cost the engine over a hundred times what others do.
    let costly = "\u{e01}\u{e49}\u{e34} ".repeat(150_000);
    let shown = drawn_of("mixed", &[part(TEXT, &costly), photograph("hill.png")]);

    assert!(shown.truncated);
    assert!(shown.html.len() < costly.len());
    assert_eq!(names(&shown.attachments), ["hill.png"]);
}

#[test]
fn a_body_past_a_bound_gives_the_words_of_all_its_parts() {
    let deep = format!("{}In a page.", "<div>".repeat(DEEPEST_NESTING + 1));
    let shown = drawn_of(
        "mixed",
        &[
            part(TEXT, "Before it."),
            part(PAGE, &deep),
            photograph("hill.png"),
            part(TEXT, "After it."),
        ],
    );

    assert_eq!(shown.kind, BodyKind::PlainText);
    assert_eq!(
        shown.html,
        "<div style=\"white-space:pre-wrap\">Before it.\n\nIn a page.\n\nAfter it.</div>"
    );
    assert_eq!(names(&shown.attachments), ["hill.png"]);
    assert!(shown.parts.is_empty());
}

#[test]
fn a_file_is_listed_whatever_name_a_body_could_draw_it_by() {
    // Some senders give such a name to every file they attach.
    let shown = body_of(
        &from_the_corpus("files-named-as-pictures-are.eml"),
        Viewing::plainly(),
    );
    assert_eq!(shown.kind, BodyKind::Html);
    assert_eq!(names(&shown.attachments), ["report.pdf", "hill.png"]);
    assert!(shown.parts.is_empty(), "nothing points at the picture");

    // Beside text, in a file written as text, and where the name is all there is.
    let shown = drawn_of(
        "mixed",
        &[
            part(TEXT, "Three of them."),
            part(
                "Content-Type: text/csv; name=\"table.csv\"\r\nContent-ID: <f_1>\r\n\
                 Content-Disposition: attachment",
                "month,total",
            ),
            part(
                "Content-Type: application/pdf; name=\"report.pdf\"\r\nContent-ID: <f_2>",
                "%PDF-1.7",
            ),
            part(
                "Content-Type: application/pdf\r\nContent-ID: <f_3>",
                "%PDF-1.7",
            ),
        ],
    );
    assert_eq!(
        names(&shown.attachments),
        ["table.csv", "report.pdf", "attachment"]
    );
}

#[test]
fn a_part_that_is_the_message_said_another_way_is_no_file_for_the_name_it_has() {
    let shown = drawn_of(
        "alternative",
        &[
            part(&format!("{TEXT}\r\nContent-ID: <text>"), "The words."),
            part(
                &format!("{PAGE}\r\nContent-ID: <page>"),
                "<p>The words.</p>",
            ),
            part(
                "Content-Type: text/calendar; method=REQUEST\r\nContent-ID: <calendar>",
                "BEGIN:VCALENDAR",
            ),
        ],
    );

    assert!(shown.attachments.is_empty(), "{:?}", shown.attachments);
}

#[test]
fn a_picture_sent_with_nothing_to_say_so_is_listed_all_the_same() {
    for (kind, headers) in [
        ("image/png", ""),
        ("image/heic", ""),
        ("audio/wav", ""),
        ("video/mp4", "\r\nContent-Disposition: inline"),
    ] {
        let shown = drawn_of(
            "mixed",
            &[part(TEXT, "Listen, or look."), picture(kind, headers)],
        );
        assert_eq!(names(&shown.attachments), ["attachment"], "{kind}");
    }

    // What is neither says nothing of itself, and nothing is said of it.
    let shown = drawn_of(
        "report",
        &[
            part(TEXT, "It did not arrive."),
            part("Content-Type: message/delivery-status", "Status: 5.1.1"),
        ],
    );
    assert!(shown.attachments.is_empty(), "{:?}", shown.attachments);
}

#[test]
fn a_picture_a_page_points_at_and_nothing_draws_is_counted_and_listed() {
    let shown = drawn_of(
        "related",
        &[
            part(PAGE, "<p>Here: <img src=\"cid:it@example.com\"></p>"),
            part(
                "Content-Type: image/heic; name=\"photograph.heic\"\r\nContent-ID: <it@example.com>",
                "HEIC",
            ),
        ],
    );

    assert_eq!(shown.remote_not_shown, 1);
    assert_eq!(names(&shown.attachments), ["photograph.heic"]);
}

#[test]
fn of_two_pictures_under_one_name_the_one_not_drawn_is_a_file() {
    let under_one_name = |name: &str| {
        picture(
            &format!("image/png; name=\"{name}\""),
            "\r\nContent-ID: <it@example.com>",
        )
    };
    let shown = drawn_of(
        "related",
        &[
            part(PAGE, "<p>Here: <img src=\"cid:it@example.com\"></p>"),
            under_one_name("first.png"),
            under_one_name("second.png"),
        ],
    );

    assert_eq!(shown.parts.len(), 1);
    assert_eq!(names(&shown.attachments), ["first.png"]);
}
