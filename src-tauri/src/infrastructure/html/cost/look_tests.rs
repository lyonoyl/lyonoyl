use super::super::nesting::{bound_passed, Bound, ReadAs};
use crate::infrastructure::html::{body_of, BodyKind, Viewing};

/// So many of these one in another, round a word.
fn nested(opens: &str, closes: &str, deep: usize) -> String {
    format!("{}x{}", opens.repeat(deep), closes.repeat(deep))
}

#[test]
fn a_share_of_a_share_is_laid_out_so_many_times_and_no_more() {
    // Each is laid out twice as often as the one round it, 2 and 4 and so on: 262,142 times for
    // seventeen, and past half a million for eighteen.
    for (opens, closes) in [
        ("<div style=\"padding:1%\">", "</div>"),
        ("<div style=\"color:red;padding-left:1%\">", "</div>"),
        ("<table style=\"height:100%\">", "</table>"),
        ("<table style=\"min-height:50%\">", "</table>"),
        ("<div style=\"height:9%;display:TABLE\">", "</div>"),
    ] {
        // A table inside a table lies in a cell of it.
        let opens = opens.replace("%\">", "%\"><tbody><tr><td>");
        let (opens, closes) = match closes {
            "</table>" => (opens, "</td></tr></tbody></table>"),
            _ => (opens.replace("<tbody><tr><td>", ""), closes),
        };
        let passed = |deep| bound_passed(&nested(&opens, closes, deep), ReadAs::Cleaned);

        let most = match closes {
            "</div>" => 17,
            // Each comes with three elements that count for as many as it does.
            _ => 15,
        };
        assert_eq!(passed(most), None, "{opens} {most} deep");
        assert_eq!(passed(most + 1), Some(Bound::Look), "{opens} deeper");
        assert_eq!(passed(400 / 4), Some(Bound::Look), "{opens} far deeper");
    }
}

#[test]
fn a_share_nothing_is_laid_out_twice_for_is_not_counted() {
    for (opens, closes) in [
        ("<div style=\"width:50%\">", "</div>"),
        ("<div style=\"margin:1%\">", "</div>"),
        ("<div style=\"height:100%\">", "</div>"),
        ("<div style=\"padding:10px\">", "</div>"),
        ("<div title=\"padding:1%\">", "</div>"),
    ] {
        assert_eq!(
            bound_passed(&nested(opens, closes, 400), ReadAs::Cleaned),
            None,
            "{opens}"
        );
    }
}

/// The bound a cleaned message of this is past.
fn cleaned(html: &str) -> Option<Bound> {
    bound_passed(html, ReadAs::Cleaned)
}

#[test]
fn what_stands_beside_floats_is_bounded_by_both() {
    // Each of so many paragraphs is taken past a hundred floats, and past those after it.
    for float in [
        "<div style=\"float:left\">x</div>",
        "<div style=\"color:red;float:right!important\">x</div>",
        "<img align=\"left\">",
        "<img align=\"Right\">",
        "<table align=\"left\"></table>",
    ] {
        let beside = |many| cleaned(&format!("{}{}", float.repeat(100), "<p>x</p>".repeat(many)));
        assert_eq!(beside(980), None, "{float}");
        assert_eq!(beside(985), Some(Bound::Look), "{float}");
    }

    for not_a_float in [
        "<div style=\"float:none\">x</div>",
        "<div align=\"left\">x</div>",
        "<img align=\"middle\">",
    ] {
        let many = format!("{}{}", not_a_float.repeat(100), "<p>x</p>".repeat(7_900));
        assert_eq!(cleaned(&many), None, "{not_a_float}");
    }
}

#[test]
fn only_what_comes_after_a_float_in_the_same_box_is_counted_beside_it() {
    let floats = "<div style=\"float:left\">x</div>".repeat(100);
    let words = "<p>x</p>".repeat(1_500);
    let in_boxes = format!("<div>{}</div>", "<p>x</p>".repeat(100)).repeat(15);

    assert_eq!(cleaned(&format!("{floats}{words}")), Some(Bound::Look));
    assert_eq!(cleaned(&format!("{words}{floats}")), None, "before them");
    assert_eq!(
        cleaned(&format!("{floats}{in_boxes}")),
        None,
        "in other boxes"
    );
    // Floats by themselves are taken past one another.
    assert_eq!(cleaned(&floats.repeat(24)), None);
    assert_eq!(cleaned(&floats.repeat(25)), Some(Bound::Look));
}

#[test]
fn of_two_sides_to_float_to_the_one_the_engine_goes_by_is_counted() {
    let passed = |style: &str| {
        let float = format!("<div style='{style}'>x</div>").repeat(100);
        cleaned(&format!("{float}{}", "<p>x</p>".repeat(2_000)))
    };

    for a_float in [
        "float:none;float:left",
        "float:left!important;float:none",
        "float:none!important;float:right ! important",
        // What stands in quotes is a name and says nothing.
        "float:left;font-family:\"a;float:none;b\"",
        "font-family:\"(\";float:left;color:red",
    ] {
        assert_eq!(passed(a_float), Some(Bound::Look), "{a_float}");
    }
    for not_a_float in ["float:left;float:none", "float:none!important;float:left"] {
        assert_eq!(passed(not_a_float), None, "{not_a_float}");
    }

    // A picture put at a side by its attribute is taken from there by its style.
    let picture = "<img align=\"left\" style=\"float:none\">".repeat(100);
    assert_eq!(
        cleaned(&format!("{picture}{}", "<p>x</p>".repeat(2_000))),
        None
    );
}

#[test]
fn what_costs_in_different_ways_is_added_up() {
    let shares = nested("<div style=\"padding:1%\">", "</div>", 16);
    let cells = format!(
        "<table><tr>{}</tr></table>",
        "<td rowspan=\"100\">x</td>".repeat(300)
    );
    let floats = format!(
        "{}{}",
        "<div style=\"float:left\">x</div>".repeat(50),
        "<p>x</p>".repeat(900)
    );

    // Thirteen, nineteen, and twenty-one millions of the fifty there may be.
    for two in [[&shares, &cells], [&shares, &floats], [&cells, &floats]] {
        assert_eq!(cleaned(&two.map(String::as_str).concat()), None);
    }
    assert_eq!(
        cleaned(&[shares, cells, floats].concat()),
        Some(Bound::Look)
    );
}

#[test]
fn a_look_is_counted_only_once_a_message_is_cleaned() {
    // Before that a message says much the cleaning leaves out, and none of it is a reason to draw
    // the message as anything but itself.
    let deep = nested("<div style=\"padding:1%\">", "</div>", 100);

    assert_eq!(bound_passed(&deep, ReadAs::Body), None);
    assert_eq!(bound_passed(&deep, ReadAs::Page), None);
    assert_eq!(bound_passed(&deep, ReadAs::Cleaned), Some(Bound::Look));
}

#[test]
fn a_message_that_costs_too_much_to_look_at_is_shown_as_its_text() {
    let floats = "<div style=\"float:left;width:1px\">x</div>".repeat(200);
    let cells = "<td rowspan=\"65534\">x</td>".repeat(300);

    for heavy in [
        nested("<div style=\"padding: 1% 1%\">", "</div>", 60),
        nested(
            "<table style=\"HEIGHT:100%\"><tr><td height=1>",
            "</td></tr></table>",
            40,
        ),
        format!("{floats}{}", "<p>word</p>".repeat(4_000)),
        format!("<table><tr>{cells}</tr></table>"),
        // Cells ever wider, each of them in a thousand rows.
        format!(
            "<table><tr>{}</tr></table>",
            (2..30)
                .map(|wide| format!("<td colspan={wide} rowspan=1000>x</td>"))
                .collect::<String>()
        ),
        format!(
            "<table><tr>{}</tr>{}</table>",
            "<td>x</td>".repeat(3_000),
            "<tbody></tbody>".repeat(3_000)
        ),
        format!(
            "<table><tr>{}</tr></table>",
            (1..2_000)
                .map(|wide| format!("<td style=\"border:{wide}px solid\">x</td>"))
                .collect::<String>()
        ),
    ] {
        let raw = format!("Content-Type: text/html\r\n\r\n<p>Hello</p>{heavy}");
        let shown = body_of(raw.as_bytes(), Viewing::plainly());

        assert_eq!(shown.kind, BodyKind::PlainText, "{}", &heavy[..60]);
        assert!(shown.html.contains("Hello") && shown.html.contains('x'));
    }
}

#[test]
fn a_newsletter_built_of_shares_floats_and_groups_is_drawn() {
    // Six wrappers given the whole height, each with a cell that has a share of the width for its
    // room, round forty goods set two and three to a row, and a report grouped by tens.
    let goods = "<table align=\"left\" width=\"280\"><tr><td style=\"padding:2% 5%\"><img \
                 src=\"https://example.com/a.png\"><p>Name</p><p>Price</p></td></tr></table>"
        .repeat(40);
    let report = format!(
        "<table>{}</table>",
        format!(
            "<tr><td rowspan=10>g</td><td>x</td></tr>{}",
            "<tr><td>x</td></tr>".repeat(9)
        )
        .repeat(60)
    );
    let letter = nested(
        "<table style=\"height:100%\" width=\"100%\"><tr><td height=\"100%\">",
        "</td></tr></table>",
        6,
    )
    .replace('x', &format!("{goods}{report}"));
    let raw = format!("Content-Type: text/html\r\n\r\n{letter}");

    let shown = body_of(raw.as_bytes(), Viewing::plainly());

    assert_eq!(shown.kind, BodyKind::Html);
    assert!(shown.html.contains("padding:2% 5%") && shown.html.contains("rowspan=\"10\""));
}
