use super::super::nesting::{bound_passed, steps_of, Bound, ReadAs};
use super::*;

/// What the tables of this come to, without what its elements cost by themselves.
fn tables_of(html: &str) -> u64 {
    steps_of(html) - steps_of(&html.replace("<t", "<i-t").replace("</t", "</i-t"))
}

/// A table of these rows.
fn table(rows: &str) -> String {
    format!("<table><tbody>{rows}</tbody></table>")
}

/// So many ordinary cells.
fn cells(many: usize) -> String {
    "<td>x</td>".repeat(many)
}

/// The bound a cleaned message of this is past.
fn passed(html: &str) -> Option<Bound> {
    bound_passed(html, ReadAs::Cleaned)
}

#[test]
fn a_table_comes_to_a_place_for_every_row_in_every_column() {
    let two = format!("<tr>{}</tr>", cells(2));

    assert_eq!(tables_of(&table(&two)), A_PLACE * 2);
    assert_eq!(tables_of(&table(&two.repeat(3))), A_PLACE * 6);
    // A row has a place in the columns another row made, before it or after, and so has one with no
    // cell of its own.
    let wide = format!("<tr>{}</tr>", cells(5));
    assert_eq!(tables_of(&table(&format!("{two}{wide}"))), A_PLACE * 10);
    assert_eq!(tables_of(&table(&format!("{wide}{two}"))), A_PLACE * 10);
    assert_eq!(
        tables_of(&table(&format!("<tr></tr><tr></tr>{wide}<tr></tr>"))),
        A_PLACE * 20
    );
}

#[test]
fn rows_of_every_group_have_a_place_and_a_group_without_rows_costs_by_the_cells() {
    let two = format!("<tr>{}</tr>", cells(2));
    let groups = format!("<table><thead>{two}</thead><tbody>{two}{two}</tbody><tfoot></tfoot><tbody></tbody></table>");

    assert_eq!(tables_of(&groups), A_PLACE * 6 + A_GROUP_PASSED * 2 * 6);
}

#[test]
fn a_cell_over_several_columns_is_one_column_until_another_cell_ends_inside_it() {
    let wide = "<tr><td colspan=\"3\">x</td></tr>";
    let one = tables_of(&table(wide));
    assert_eq!(one, A_PLACE + UNDER_A_CELL + 1 + A_COLUMN_BEFORE);
    assert_eq!(tables_of(&table(&wide.replace('3', "1000"))), one);

    // The second row divides it twice, the first of the two with nothing after it to move but the
    // rest of the same column, in both rows there are.
    assert_eq!(
        tables_of(&table(&format!("{wide}<tr>{}</tr>", cells(3)))),
        A_PLACE * 6 + UNDER_A_CELL + 1 + A_PLACE_MOVED * 2 * 2
    );
    // Laid after them it is over three.
    assert_eq!(
        tables_of(&table(&format!("<tr>{}</tr>{wide}", cells(3)))),
        A_PLACE * 6 + UNDER_A_CELL * 3 + 1
    );
}

#[test]
fn cells_over_several_columns_are_put_in_order_among_all_of_them_in_every_row() {
    let wide = "<td colspan=\"2\" rowspan=\"10\">x</td>";
    let by_order = |many: usize| {
        let all = tables_of(&table(&format!("<tr>{}</tr>", wide.repeat(many))));
        let narrow = wide.replace("colspan=\"2\" ", "");
        all - tables_of(&table(&format!("<tr>{}</tr>", narrow.repeat(many))))
    };

    assert_eq!(by_order(1), 10 * 10 + A_COLUMN_BEFORE);
    assert_eq!(by_order(7), 70 * 70 + A_COLUMN_BEFORE * 7 * 7);
}

#[test]
fn beside_a_column_left_undivided_every_cell_is_looked_for_from_the_first() {
    let row = format!("<tr>{}<td colspan=\"2\">x</td></tr>", cells(4));
    let more = format!("<tr>{}</tr>", cells(4));
    let divided = format!("<tr>{}</tr>", cells(6));

    // Five columns and nine cells.
    let left = tables_of(&table(&format!("{row}{more}")));
    assert_eq!(
        left,
        A_PLACE * 10 + UNDER_A_CELL + 1 + A_COLUMN_BEFORE * 5 * 9
    );
    // A row that divides it, wherever it stands, ends that.
    let ends = tables_of(&table(&format!("{divided}{row}{more}")));
    assert_eq!(ends, A_PLACE * 18 + UNDER_A_CELL * 2 + 1);
}

#[test]
fn a_cell_over_several_rows_makes_them_and_is_met_again_in_each() {
    // Three rows out of one, and two of them with a row below that the first cell reaches into.
    assert_eq!(
        tables_of(&table("<tr><td rowspan=\"3\">x</td><td>x</td></tr>")),
        A_PLACE * 6 + UNDER_A_CELL * 3 + A_COLUMN_PASSED * (2 + 2)
    );
    // Behind a cell that ends in its own row the column below is free at once.
    assert_eq!(
        tables_of(&table("<tr><td>x</td><td rowspan=\"3\">x</td></tr>")),
        A_PLACE * 6 + UNDER_A_CELL * 3 + A_COLUMN_PASSED * (1 + 1)
    );
    // Two of them, each going past both.
    assert_eq!(
        tables_of(&table(&format!(
            "<tr>{}</tr>",
            "<td rowspan=\"3\">x</td>".repeat(2)
        ))),
        A_PLACE * 6 + UNDER_A_CELL * 6 + A_COLUMN_PASSED * 2 * (2 * 3)
    );
}

#[test]
fn a_cell_reaching_down_moves_the_cells_below_aside_as_far_as_its_group_goes() {
    let down = "<tr><td rowspan=\"9\">x</td></tr>";
    let row = format!("<tr>{}</tr>", cells(2));
    let columns = |html: &str| {
        let of = |html: &str| tables_of(html);
        // One row more is one place more in each column.
        (of(&html.replace("</table>", "<tbody><tr></tr></tbody></table>")) - of(html)) / A_PLACE
    };

    // In one group with it they stand beside it, and in the next in its place.
    assert_eq!(
        columns(&format!(
            "<table><tbody>{down}</tbody><tbody>{row}</tbody></table>"
        )),
        2
    );
    let beside =
        format!("<table><tbody>{down}{row}</tbody><tbody><tr><td>x</td></tr></tbody></table>");
    assert_eq!(columns(&beside), 3);
}

#[test]
fn a_table_inside_a_cell_is_a_table_of_its_own() {
    let row = format!("<tr>{}</tr>", cells(4));
    let inner = table(&row.repeat(3));
    let outer = |cell: &str| table(&format!("{row}<tr><td>{cell}</td><td>x</td></tr>{row}"));

    assert_eq!(
        tables_of(&outer(&inner)),
        tables_of(&outer("x")) + tables_of(&inner)
    );
}

/// So many elements displayed as this, one after another.
fn shown(display: &str, inside: &str) -> String {
    format!("<div style=\"display:{display}\">{inside}</div>")
}

/// What the tables of this come to where its parts are parts only by what they say.
fn put_together(html: &str) -> u64 {
    steps_of(html) - steps_of(&html.replace("display", "x-display"))
}

#[test]
fn a_table_put_together_out_of_other_elements_has_room_for_the_words_between_them() {
    let cell = shown("table-cell", "x");
    let row = shown("table-row", &cell.repeat(3));

    // Beside each cell the engine makes one around the words, and so it does a row and a group.
    assert_eq!(put_together(&row), A_PLACE * 6);
    let rows = shown("table-row-group", &row.repeat(2));
    assert_eq!(put_together(&rows), A_PLACE * 6 * 4);
    assert_eq!(put_together(&shown("table", &rows)), A_PLACE * 6 * 5);
    assert_eq!(
        put_together(&shown(
            "INLINE-TABLE !important",
            &shown("table-footer-group", "")
        )),
        A_PLACE + A_GROUP_PASSED
    );

    // Outside a table there is one around those that stand together, and the words are outside it.
    assert_eq!(put_together(&cell.repeat(3)), A_PLACE * 3);
    assert_eq!(put_together(&shown("block", &cell.repeat(3))), A_PLACE * 3);
}

#[test]
fn what_does_not_belong_in_a_part_of_a_table_lies_in_a_cell_there() {
    let cell = &*shown("table-cell", "x");
    let within = |inside: &str| shown("table-row", inside);
    let four_cells = put_together(&within(&cell.repeat(2)));
    assert_eq!(four_cells, A_PLACE * 4);

    // A row, a group, a table, and a block each lie in a cell of the row, whose others go on beside
    // it, and what they are to a table they are to one of their own in there.
    for (inside, own) in [
        (within(""), 0),
        (within(cell), A_PLACE * 2),
        (shown("table-row-group", ""), 0),
        (shown("table", cell), A_PLACE * 2),
        (shown("block", ""), 0),
        ("<p>x</p>".to_owned(), 0),
    ] {
        let put = put_together(&within(&format!("{cell}{inside}{cell}")));
        assert_eq!(put, A_PLACE * 5 + own, "{inside}");
    }
}

#[test]
fn no_words_stand_between_the_parts_of_a_table_that_are_by_their_names() {
    let html = table(&format!("<tr>{}</tr>", cells(3)).repeat(2));

    assert_eq!(tables_of(&html), A_PLACE * 6);
    // Nor do they where one of them says it is another part.
    let turned = html.replace("<td>", "<td style=\"display:table-cell\">");
    assert_eq!(steps_of(&turned), steps_of(&html));
}

#[test]
fn a_part_of_a_table_shown_as_something_else_is_counted_all_the_same() {
    let plain = table(&format!("<tr>{}</tr>", cells(4)).repeat(4));
    let blocks = plain
        .replace("<tr>", "<tr style=\"display:block\">")
        .replace("<td>", "<td style=\"display:inline-block\">");

    assert_eq!(tables_of(&blocks), tables_of(&plain));
}

#[test]
fn borders_are_looked_for_once_for_every_width_and_line_at_every_cell() {
    let own = |styles: &[&str]| {
        let cells: String = styles
            .iter()
            .map(|style| format!("<td style=\"{style}\">x</td>"))
            .collect();
        let html = table(&format!("<tr>{cells}</tr>"));
        let all = tables_of(&html) - A_PLACE * styles.len() as u64;
        all / (A_BORDER_LOOKED_FOR * LINES * styles.len() as u64)
    };

    assert_eq!(
        own(&["color:red", "border-color:#111", "border-collapse:collapse"]),
        0
    );
    assert_eq!(
        own(&["border:1px solid red", "border:1PX dashed #0e0e0e"]),
        1
    );
    assert_eq!(
        own(&[
            "border:1px solid",
            "border-left:2pt solid",
            "border-width:1px 3px"
        ]),
        3
    );
    assert_eq!(own(&["border:thin solid rgb(1, 2, 3)", "border:0 none"]), 2);
    // What a width of these comes to is not told by the words, so each counts by itself.
    assert_eq!(own(&["border:1em solid", "border:1em solid"]), 2);
    assert_eq!(own(&["border-width:inherit", "border-top:inherit"]), 2);
    assert_eq!(own(&["border:calc(1px + (2em)) solid hsl(1, 2%, 3%)"]), 1);
    // One said without a width has the one that is called medium.
    assert_eq!(own(&["border:solid", "border-style:double"]), 1);
    assert_eq!(own(&["border:medium dotted", "border-top:groove red"]), 1);
}

#[test]
fn the_borders_of_a_table_are_those_of_its_own_parts() {
    let border = |wide: u32| format!(" style=\"border:{wide}px solid\"");
    let html = format!(
        "<table{}><tbody{}><tr{}><td{}>x</td></tr></tbody></table>",
        border(1),
        border(1),
        border(1),
        border(1)
    );
    // Lines as wide are different ones in a cell, a row, a group, and the table.
    assert_eq!(tables_of(&html), A_PLACE + A_BORDER_LOOKED_FOR * LINES * 4);

    // What lies in a cell is drawn by itself.
    let within = html.replace(">x<", &format!("><p{}>x</p><", border(5)));
    assert_eq!(tables_of(&within), tables_of(&html));
}

#[test]
fn a_table_past_what_it_may_come_to_is_told_from_the_one_before_it() {
    let row = |cells: &str| format!("<tr>{cells}</tr>");
    let empty = |many: usize| "<tr></tr>".repeat(many);

    // The most of each that is drawn, and one more.
    type Built<'a> = &'a dyn Fn(usize) -> String;
    let most_of: [(&str, Built, usize); 7] = [
        (
            "cells beside a column left undivided",
            &|many| table(&row(&format!("{}<td colspan=\"2\">x</td>", cells(many)))),
            4_047,
        ),
        (
            "in a thousand rows",
            &|many| table(&row(&"<td rowspan=\"1000\">x</td>".repeat(many))),
            150,
        ),
        (
            "in twenty rows",
            &|many| table(&row(&"<td rowspan=\"20\">x</td>".repeat(many))),
            1_135,
        ),
        (
            "over two columns in a hundred rows",
            &|many| {
                table(&row(
                    &"<td colspan=\"2\" rowspan=\"100\">x</td>".repeat(many)
                ))
            },
            69,
        ),
        (
            "columns by empty rows",
            &|many| table(&format!("{}{}", row(&cells(many)), empty(3_900))),
            3_128,
        ),
        (
            "cells by empty groups",
            &|many| {
                format!(
                    "<table><tbody>{}</tbody>{}</table>",
                    row(&cells(many)),
                    "<tbody></tbody>".repeat(2_000)
                )
            },
            387,
        ),
        (
            "columns divided",
            &|many| {
                table(&format!(
                    "{}{}{}",
                    row(&"<td colspan=\"2\">x</td>".repeat(many)),
                    empty(2_000),
                    row(&cells(2 * many))
                ))
            },
            152,
        ),
    ];
    for (of, built, most) in most_of {
        assert_eq!(passed(&built(most)), None, "{most} {of}");
        assert_eq!(
            passed(&built(most + 1)),
            Some(Bound::Look),
            "{} {of}",
            most + 1
        );
    }
}

#[test]
fn tables_mail_is_written_in_come_nowhere_near_it() {
    let line = "<td style=\"border:1px solid #ccc\">x</td>";
    let report = table(&format!(
        "<tr><td colspan=\"100\">x</td></tr>{}",
        format!("<tr>{}</tr>", line.repeat(7)).repeat(900)
    ));
    let by_tens = table(
        &format!(
            "<tr><td rowspan=\"10\">x</td><td>x</td></tr>{}",
            "<tr><td>x</td></tr>".repeat(9)
        )
        .repeat(300),
    );
    let a_group_each = format!(
        "<table>{}</table>",
        format!("<tbody><tr>{}</tr></tbody>", line.repeat(3)).repeat(1_300)
    );

    for ordinary in [report, by_tens, a_group_each] {
        assert_eq!(passed(&ordinary), None);
        assert!(
            tables_of(&ordinary) < MOST_STEPS / 10,
            "{}",
            tables_of(&ordinary)
        );
    }
}

#[test]
fn a_table_of_more_rows_than_anybody_can_count_is_given_up_at_the_bound() {
    // Each group is a cell that makes a thousand rows: two and a half million of them, in as many
    // columns as the first row has.
    let groups = format!(
        "<table><tbody><tr>{}</tr></tbody>{}</table>",
        cells(1_000),
        "<tbody><tr><td rowspan=\"1000\">x</td></tr></tbody>".repeat(2_300)
    );

    assert_eq!(passed(&groups), Some(Bound::Look));
    assert!(tables_of(&groups) < 2 * MOST_STEPS);
}
