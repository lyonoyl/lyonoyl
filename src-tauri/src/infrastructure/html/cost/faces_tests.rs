use super::super::look::MOST_STEPS;
use super::super::nesting::{bound_passed, steps_of, Bound, ReadAs};
use super::*;

/// How many faces the plain letters of this are set in, and names of fonts it says, together: each is
/// so many steps, and all else a few elements come to is less than one of them.
fn faces_in(html: &str) -> u64 {
    assert_eq!(A_FACE, A_NAME);
    steps_of(html) / A_FACE
}

/// A paragraph for each of these styles, one after another.
fn apart(styles: &[&str]) -> String {
    styles
        .iter()
        .map(|style| format!("<p style=\"{style}\">x</p>"))
        .collect()
}

/// An element for each of these styles, one in another.
fn inside(styles: &[&str]) -> String {
    let opens: String = styles
        .iter()
        .map(|style| format!("<div style=\"{style}\">x"))
        .collect();

    format!("{opens}{}", "</div>".repeat(styles.len()))
}

#[test]
fn a_face_is_made_once_however_many_elements_are_set_in_it() {
    assert_eq!(faces_in("<p>x</p>"), 1, "the one everything begins with");
    assert_eq!(faces_in(&apart(&["font-size:20px"])), 2);
    assert_eq!(faces_in(&apart(&["font-size:20px"; 9])), 2);
    assert_eq!(faces_in(&apart(&["font-size:20px", "font-size:21px"])), 3);
    assert_eq!(
        faces_in(&apart(&[
            "font-size:20px;font-weight:bold",
            "font-weight:bold",
            "font-size:20px"
        ])),
        4
    );
    assert_eq!(
        faces_in(&apart(&["color:red", "line-height:2", "margin:0"])),
        1
    );
}

#[test]
fn what_is_told_from_the_element_around_is_another_face_in_each() {
    for relative in [
        "font-size:1.1em",
        "font-size:110%",
        "font-size:larger",
        "font-size:2ex",
        "font-size:calc(1px + 1em)",
        "font:bold 1.1em Arial",
        "font-weight:bolder",
        "font-weight:inherit",
        "font-size:initial",
    ] {
        let names = u64::from(relative.contains("Arial"));
        assert_eq!(faces_in(&inside(&[relative; 5])), 6 + names, "{relative}");
        assert_eq!(faces_in(&apart(&[relative; 5])), 2 + names, "{relative}");
    }

    for the_same_everywhere in [
        "font-size:20px",
        "font-size:20PX!important",
        "font-size:1.5rem",
        "font-size:x-large",
        "font:bold 12px/1.5 Arial",
        "font:italic 700 +12.5pt Arial",
        "font-weight:700",
        "font-style:italic",
    ] {
        let names = u64::from(the_same_everywhere.contains("Arial"));
        assert_eq!(
            faces_in(&inside(&[the_same_everywhere; 5])),
            2 + names,
            "{the_same_everywhere}"
        );
    }
}

#[test]
fn an_element_says_a_face_by_what_it_is() {
    for (name, faces) in [
        ("p", 1),
        ("span", 1),
        ("a", 1),
        ("u", 1),
        ("b", 2),
        ("strong", 2),
        ("i", 2),
        ("em", 2),
        ("small", 2),
        ("sub", 2),
        ("sup", 2),
        ("h1", 2),
        ("h6", 2),
        // The one name every system has for the letters of code is a name as well.
        ("code", 3),
        ("pre", 3),
    ] {
        let html = format!("<{name}>x</{name}>").repeat(3);
        assert_eq!(faces_in(&html), faces, "{name}");
    }

    assert_eq!(faces_in("<h1>x</h1><h2>x</h2><b>x</b>"), 4);
    assert_eq!(
        faces_in("<b>x<strong>x</strong></b>"),
        2,
        "as bold as before"
    );
    assert_eq!(
        faces_in("<small>x<small>x</small></small>"),
        3,
        "smaller again"
    );
    assert_eq!(
        faces_in("<b style=\"font-weight:400\">x</b><p style=\"font-weight:400\">x</p>"),
        2,
        "what an element says goes before what it is"
    );
    assert_eq!(faces_in("<table><tr><th>x</th><td>x</td></tr></table>"), 2);
}

#[test]
fn every_name_of_a_font_is_counted_once() {
    assert_eq!(faces_in(&apart(&["font-family:Arial"; 4])), 3);
    assert_eq!(
        faces_in(&apart(&["font-family:Arial, Helvetica,sans-serif"])),
        5
    );
    assert_eq!(
        faces_in(&apart(&[
            "font-family:Arial,Helvetica",
            "font-family:Helvetica , ARIAL"
        ])),
        5,
        "three faces and two names"
    );
}

/// A sheet and elements for it to fall on.
fn ruled(sheet: &str, html: &str) -> u64 {
    faces_in(&format!("<style>{sheet}</style>{html}"))
}

#[test]
fn a_rule_says_a_face_of_what_it_falls_on() {
    // Every letter begins in one face, and those the rule falls on are set in another.
    let page = "<blockquote><p><u>x</u></p></blockquote><u>x</u>";
    assert_eq!(faces_in(page), 1);

    for (selector, falls) in [
        ("u", true),
        ("p", true),
        ("blockquote u", true),
        ("blockquote p", true),
        ("blockquote>p", true),
        ("blockquote>p>u", true),
        ("blockquote p u", true),
        ("blockquote *", true),
        ("* u", true),
        ("h1,u", true),
        ("h1", false),
        ("p blockquote", false),
        ("blockquote>u", false),
        ("p blockquote u", false),
        ("u u", false),
        ("h1 u", false),
    ] {
        let faces = ruled(&format!("{selector}{{font-size:20px}}"), page);
        assert_eq!(faces, 1 + u64::from(falls), "{selector}");
    }

    assert_eq!(
        ruled("*{font-size:20px}", page),
        1,
        "all of it in one other"
    );
    assert_eq!(ruled("u{color:red}", page), 1);
    assert_eq!(
        ruled("*{font-size:1.1em}", page),
        4,
        "larger at every level"
    );
    assert_eq!(ruled("p{font-size:20px}u{font-size:21px}", page), 3);
    assert_eq!(ruled("p u{font-size:20px}u{font-size:21px}", page), 3);
}

#[test]
fn of_what_is_said_of_a_face_the_stronger_holds() {
    let same = |sheet: &str, style: &str, settled: &str| {
        // Set in the same face as an element that says no more than what was settled.
        let html =
            format!("<p style=\"{style}\">x</p><h1 style=\"{settled};font-weight:400\">x</h1>");
        assert_eq!(ruled(sheet, &html), 2, "{sheet} on {style}");
    };

    same("p{font-size:20px}", "font-weight:400", "font-size:20px");
    same(
        "p{font-size:20px}",
        "font-size:30px;font-weight:400",
        "font-size:30px",
    );
    same(
        "p{font-size:20px!important}",
        "font-size:30px;font-weight:400",
        "font-size:20px!important",
    );
    same(
        "p{font-size:20px!important}",
        "font-size:30px!important;font-weight:400",
        "font-size:30px!important",
    );
    same(
        "p{font-size:20px!important}p{font-size:21px}",
        "font-weight:400",
        "font-size:20px!important",
    );
    same(
        "p{font-size:20px}*{font-size:21px}",
        "font-weight:400",
        "font-size:20px",
    );
    same(
        "p{font-size:20px}p{font-size:21px}",
        "font-weight:400",
        "font-size:21px",
    );
}

#[test]
fn a_letter_a_family_may_not_hold_is_looked_for_in_every_face() {
    let sized = |many: usize, text: &str| -> String {
        (0..many)
            .map(|size| format!("<p style=\"font-size:{}px\">{text}</p>", 10 + size))
            .collect()
    };
    let more_in = |many: usize| steps_of(&sized(many, "字")) - steps_of(&sized(many, "x"));
    let one = A_SEARCH + A_NAME_SEARCHED + 500 + 70 - 4;

    assert_eq!(more_in(1), one);
    assert_eq!(more_in(30), 30 * one);
    // An element that says nothing of its own is set in the face around it.
    let within = |text: &str| steps_of(&sized(30, &format!("<a>{text}</a>")));
    assert_eq!(within("字") - within("x"), 30 * one);
    // In a face it was found in once it is not looked for again.
    let again = sized(1, "字").repeat(30);
    assert_eq!(
        steps_of(&again) - steps_of(&sized(1, "x").repeat(30)),
        one + 29 * (70 - 4)
    );

    // Each name a face goes by is gone through on the way.
    let named = |text: &str| steps_of(&format!("<p style=\"font-family:a,b,c\">{text}</p>"));
    assert_eq!(named("字") - named("x"), one + 2 * A_NAME_SEARCHED);
}

#[test]
fn a_message_in_more_faces_than_can_be_made_ready_is_past_what_is_drawn() {
    let sized = |many: usize, text: &str| -> String {
        (0..many)
            .map(|size| format!("<b style=\"font-size:{size}.5px\">{text}</b> "))
            .collect()
    };
    let passed = |many, text| bound_passed(&sized(many, text), ReadAs::Cleaned);

    for (text, most) in [
        ("word", 496),
        ("слово", 496),
        ("字", 82),
        ("ש", 82),
        ("★", 77),
    ] {
        assert_eq!(passed(most, text), None, "{most} of {text}");
        assert_eq!(
            passed(most + 1, text),
            Some(Bound::Look),
            "{} of {text}",
            most + 1
        );
    }
}

#[test]
fn an_ordinary_newsletter_is_drawn_whatever_it_is_written_in() {
    // Thirty blocks, each with a heading, a text, a price, and a button in sizes and weights of its
    // own, two families, and a footer.
    let block = |at: usize, words: &str| {
        format!(
            "<table><tr><td style=\"font:bold {}px/1.3 'Name One',Arial,sans-serif\">{words}</td></tr>\
             <tr><td style=\"font-family:Georgia,serif;font-size:{}px\">{}<b>{words}</b></td></tr>\
             <tr><td><a style=\"font-size:{}px;font-weight:600\">{words} →</a></td></tr></table>",
            18 + at % 6,
            13 + at % 4,
            format!("{words} ").repeat(30),
            14 + at % 3,
        )
    };

    for words in [
        "New arrivals this week",
        "Новинки этой недели",
        "本周新品上架",
        "今週の新着商品",
        "이번 주 신상품",
        "חדש השבוע באתר",
        "وصل حديثا هذا الأسبوع",
        "इस सप्ताह नए उत्पाद",
        "สินค้าใหม่ประจำสัปดาห์",
    ] {
        let letter: String = (0..30).map(|at| block(at, words)).collect();
        assert_eq!(bound_passed(&letter, ReadAs::Cleaned), None, "{words}");
        assert!(
            steps_of(&letter) < MOST_STEPS / 5 * 3,
            "{words}: {}",
            steps_of(&letter)
        );
    }
}
