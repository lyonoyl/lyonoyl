use super::super::nesting::{bound_passed, steps_of, Bound, ReadAs};
use super::*;

/// What standing in a line adds to what this comes to, over the same letters in boxes of their own.
fn in_lines(html: &str) -> u64 {
    steps_of(html) - steps_of(&html.replace("<b", "<i-b").replace("</b", "</i-b"))
}

/// So many `<b>`, one in another, round this.
fn deep(many: usize, inside: &str) -> String {
    format!(
        "{}{inside}{}",
        "<b style=\"color:red\">".repeat(many),
        "</b>".repeat(many)
    )
}

/// What a line in so many boxes comes to.
fn a_line_in(boxes: u64) -> u64 {
    boxes * (A_BOX + boxes)
}

#[test]
fn a_line_is_made_in_every_box_around_it_that_stands_in_lines() {
    // One element in a `div` stands in two boxes, itself one of them.
    let one = deep(1, "xxx");
    let beside_faces = steps_of(&one.replace("<b", "<i-b").replace("</b", "</i-b"));
    let bold = steps_of(&one) - beside_faces - 3 * (a_line_in(2) - a_line_in(1));
    // Being bold makes one face more, and the rest is the lines.
    assert_eq!(in_lines(&one), bold + 3 * (a_line_in(2) - a_line_in(1)));

    let two = deep(2, "xxx");
    assert_eq!(
        in_lines(&two) - bold,
        // The inner one is a line of the outer, and the letters are lines of the inner.
        (a_line_in(2) - a_line_in(1)) + 3 * (a_line_in(3) - a_line_in(1))
    );
}

#[test]
fn a_box_of_its_own_ends_the_line_it_is_in() {
    let of = |style: &str| {
        let outer = format!("<div style=\"{style}\">xxx</div>");
        steps_of(&format!("<div>{outer}</div>"))
    };

    let in_a_line = of("display:inline");
    let apart = of("display:block");
    assert_eq!(in_a_line - apart, 3 * (a_line_in(2) - a_line_in(1)));
    for own_box in [
        "display:inline-block",
        "display:flex",
        "display:none",
        "color:red",
    ] {
        assert_eq!(of(own_box), apart, "{own_box}");
    }
    // A float is out of the line whatever it says it is displayed as.
    assert!(of("display:inline;float:left") < in_a_line);
}

#[test]
fn ordinary_words_deep_enough_are_past_what_is_drawn() {
    let words = "word ".repeat(4_000);

    assert_eq!(bound_passed(&deep(34, &words), ReadAs::Cleaned), None);
    assert_eq!(
        bound_passed(&deep(35, &words), ReadAs::Cleaned),
        Some(Bound::Look)
    );
    // As deep, with little inside, it is a message like any other.
    assert_eq!(bound_passed(&deep(400, "word"), ReadAs::Cleaned), None);
}

#[test]
fn a_picture_under_lines_costs_by_all_the_lines_before_each() {
    let words = "word ".repeat(1_000);
    let under = |opens: &str| steps_of(&format!("{opens}{words}</span>"));
    let plain = under("<span style=\"color:red\">");
    let pictured = 5_000 * 5_000 / 5 * UNDER_A_LETTER;

    for drawn in [
        "background:linear-gradient(red,blue)",
        "background-image:URL(/x)",
        "color:red;background:red url(/x) no-repeat",
    ] {
        assert_eq!(
            under(&format!("<span style=\"{drawn}\">")) - plain,
            pictured,
            "{drawn}"
        );
    }
    for not_drawn in ["background:red", "background-color:#fff"] {
        assert_eq!(under(&format!("<span style=\"{not_drawn}\">")), plain);
    }

    // Under a block it is one picture, whatever it holds.
    let block = |style: &str| steps_of(&format!("<div style=\"{style}\">{words}</div>"));
    assert_eq!(
        block("background:linear-gradient(red,blue)"),
        block("color:red")
    );

    // All that lies in it counts, however deep.
    let inside =
        format!("<span style=\"background:linear-gradient(red,blue)\"><i>{words}</i></span>");
    let bare = inside.replace("background:linear-gradient(red,blue)", "color:red");
    assert!(steps_of(&inside) - steps_of(&bare) >= pictured);
}

#[test]
fn a_rule_that_draws_under_lines_is_counted_on_what_it_falls_on() {
    let words = "word ".repeat(1_000);
    let of = |sheet: &str| {
        steps_of(&format!(
            "<style>{sheet}</style><div><span>{words}</span></div>"
        ))
    };
    let pictured = 5_000 * 5_000 / 5 * UNDER_A_LETTER;
    let gradient = "{background:linear-gradient(red,blue)}";

    for falls in [
        "span",
        "*",
        "div span",
        "div>span:first-child",
        ":first-child",
        "p,span",
    ] {
        let counted = of(&format!("{falls}{gradient}")) - of("");
        assert!((pictured..2 * pictured).contains(&counted), "{falls}");
    }
    let on_some_screens = format!("@media screen{{span{gradient}}}");
    assert!(of(&on_some_screens) - of("") >= pictured);

    for passes_by in ["p", "span p", "div"] {
        assert_eq!(of(&format!("{passes_by}{gradient}")), of(""), "{passes_by}");
    }
}

#[test]
fn a_long_answer_with_everything_marked_is_drawn() {
    // Three thousand words, a tenth of them in a `span` in a `span`, in a quotation ten deep.
    let line = format!(
        "<p><span style=\"color:#333\">{}<b><span>marked</span></b></span></p>",
        "word ".repeat(30)
    );
    let quoted = format!(
        "{}{}{}",
        "<blockquote>".repeat(10),
        line.repeat(100),
        "</blockquote>".repeat(10)
    );

    assert_eq!(bound_passed(&quoted, ReadAs::Cleaned), None);
    assert!(steps_of(&quoted) < super::super::look::MOST_STEPS / 20);
}
