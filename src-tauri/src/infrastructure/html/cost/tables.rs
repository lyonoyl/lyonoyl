//! What the tables of a message come to, in the steps `look` counts.
//!
//! The engine keeps a table as a grid, with a place for every row in every column whether or not a
//! cell was written there, and most of what it does with a table goes by that grid: one cell reaching
//! over a thousand rows makes all thousand of them. So each table is laid into a grid here the way
//! the engine lays it, and what the engine does at each place is counted as it goes.

use std::collections::{HashMap, HashSet};
use std::mem::{discriminant, Discriminant};

use html5ever::{local_name, LocalName};

use super::look::{Placed, MOST_STEPS};
use crate::infrastructure::html::styles::styling::bare;

/// How many steps one place of the grid comes to.
const A_PLACE: u64 = 4;

/// How many a place comes to besides, under a cell that reaches over several columns or rows: the
/// cell is asked for its width in each of its columns, and for its baseline in each of its rows.
const UNDER_A_CELL: u64 = 25;

/// How many going past one column comes to, on the way to the first one free in the row below, which
/// is looked for from each place a cell reaches down out of.
const A_COLUMN_PASSED: u64 = 2;

/// How many moving one place aside comes to, in each row there is, where a column is divided because
/// a cell ends in the middle of it.
const A_PLACE_MOVED: u64 = 2;

/// How many going past one column comes to on the way to a cell's own. The engine knows where that is
/// as long as every column is one of those the cells are written over; where one is left that stands
/// for several, it counts from the first, a few times for each cell with a border.
const A_COLUMN_BEFORE: u64 = 3;

/// How many going past one group without a row comes to, which is done for each cell to find the one
/// above it and below, a few times where it has a border.
const A_GROUP_PASSED: u64 = 64;

/// How many looking at one cell comes to when the borders of a table are drawn. That is done anew for
/// each kind of border in the table, and one width of one part of it comes in as many kinds as there
/// are lines to draw it with.
const A_BORDER_LOOKED_FOR: u64 = 16;

/// How many kinds of line a border is drawn with.
const LINES: u64 = 8;

/// What an element is to the table it lies in.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(super) enum Part {
    /// No part of one.
    #[default]
    Other,
    /// The table.
    Table,
    /// A group of its rows.
    Group,
    /// A row.
    Row,
    /// A cell, with how many columns and rows it reaches over.
    Cell { columns: u32, rows: u32 },
}

impl Part {
    /// What an element of this name is unless it says otherwise, with what its `colspan` and
    /// `rowspan` hold.
    pub(super) fn named(name: &LocalName, columns: &str, rows: &str) -> Self {
        let over = |written: &str| written.parse().unwrap_or(1).max(1);

        match *name {
            local_name!("table") => Self::Table,
            local_name!("tbody") | local_name!("thead") | local_name!("tfoot") => Self::Group,
            local_name!("tr") => Self::Row,
            local_name!("td") | local_name!("th") => Self::Cell {
                columns: over(columns),
                rows: over(rows),
            },
            _ => Self::Other,
        }
    }

    /// What it is displayed as it says it is.
    ///
    /// A part of a table that says it is something else is still counted as the part: that is never
    /// less than it costs.
    pub(super) fn displayed(self, display: &str) -> Self {
        match display {
            "table" | "inline-table" => Self::Table,
            "table-row-group" | "table-header-group" | "table-footer-group" => Self::Group,
            "table-row" => Self::Row,
            // Only a cell by its name can say what it reaches over.
            "table-cell" if !matches!(self, Self::Cell { .. }) => A_CELL_MADE,
            _ => self,
        }
    }

    /// Whether the engine leaves it where it lies in this one, with no cell made around it.
    fn fits(self, within: Self) -> bool {
        match self {
            Self::Other | Self::Table => false,
            Self::Group => within == Self::Table,
            Self::Row => matches!(within, Self::Table | Self::Group),
            Self::Cell { .. } => within.holds_parts_alone(),
        }
    }

    /// Whether whatever lies in it and is no part of a table has a cell made around it.
    fn holds_parts_alone(self) -> bool {
        matches!(self, Self::Table | Self::Group | Self::Row)
    }
}

/// The cell the engine makes around what lies in a table without one.
const A_CELL_MADE: Part = Part::Cell {
    columns: 1,
    rows: 1,
};

/// The widths an element gives its borders.
#[derive(Debug, Default)]
pub(super) struct Widths {
    /// Those that are the same wherever they are said.
    said: Vec<String>,
    /// How many are not: a share of the letters' size, a sum, or what the element around it has.
    of_their_own: u64,
}

impl Widths {
    /// What these declarations say.
    pub(super) fn of(style: &[(&str, &str)]) -> Self {
        let mut widths = Self::default();
        let borders = style.iter().filter(|(property, _)| {
            matches!(
                *property,
                "border"
                    | "border-top"
                    | "border-right"
                    | "border-bottom"
                    | "border-left"
                    | "border-style"
                    | "border-width"
            )
        });

        for value in borders.filter_map(|(_, value)| bare(value)) {
            let before = (widths.said.len(), widths.of_their_own);

            for word in without_colors(&value) {
                let unit = word.trim_start_matches(|character: char| {
                    character.is_ascii_digit() || matches!(character, '.' | '+' | '-')
                });
                match unit {
                    "" | "px" | "pt" | "thin" | "medium" | "thick" => widths.said.push(word),
                    _ if unit == word && !word.contains('(') && !PASSED_ON.contains(&unit) => {}
                    _ => widths.of_their_own += 1,
                }
            }

            // A border said without a width has one all the same.
            if before == (widths.said.len(), widths.of_their_own) {
                widths.said.push("medium".to_owned());
            }
        }

        widths
    }
}

/// The words that say what is around an element, or what it would have had, in place of a value.
const PASSED_ON: [&str; 5] = ["inherit", "initial", "revert", "revert-layer", "unset"];

/// The words of a border without the colors that hold numbers of their own.
fn without_colors(border: &str) -> Vec<String> {
    let mut rest = border;
    let mut words = Vec::new();

    while let Some(open) = rest.find('(') {
        let start = rest[..open]
            .rfind(|character: char| character.is_ascii_whitespace())
            .map_or(0, |space| space + 1);
        let end = matching(rest, open);
        words.extend(rest[..start].split_ascii_whitespace().map(str::to_owned));

        if !["rgb", "rgba", "hsl", "hsla"].contains(&&rest[start..open]) {
            words.push(rest[start..end].to_owned());
        }
        rest = &rest[end..];
    }

    words.extend(rest.split_ascii_whitespace().map(str::to_owned));
    words
}

/// Where the bracket opened at `open` has closed.
fn matching(text: &str, open: usize) -> usize {
    let mut depth = 0usize;

    for (at, byte) in text.bytes().enumerate().skip(open) {
        match byte {
            b'(' => depth += 1,
            b')' => depth -= 1,
            _ => {}
        }
        if depth == 0 {
            return at + 1;
        }
    }

    text.len()
}

/// What the tables of these elements come to.
pub(super) fn steps(elements: &[Placed]) -> u64 {
    let part_of = |at: Option<usize>| at.map_or(Part::Other, |at| elements[at].look.part);
    let mut grids: HashMap<Option<usize>, Grid> = HashMap::new();
    let mut counted = 0u64;

    for (at, element) in elements.iter().enumerate() {
        let look = element.look;
        let around = element.lies_in;
        let within = part_of(around);

        // In a part of a table the engine makes a cell around what does not belong there, and around
        // the words, which can stand only beside a part that is none by its name.
        let beside = (within.holds_parts_alone() && (look.words_beside || !look.part.fits(within)))
            .then_some(A_CELL_MADE);

        for part in beside.into_iter().chain([look.part]) {
            let table = match part {
                Part::Other => continue,
                Part::Table => Some(at),
                _ => table_of(part, around, elements),
            };
            let grid = grids.entry(table).or_default();
            let before = grid.steps;

            match part {
                Part::Group => grid.begin_group(Some(at)),
                Part::Row => grid.begin_row(around, Some(at)),
                Part::Cell { columns, rows } => {
                    // One in no row is in one the engine makes around it and those beside it.
                    let group = match within {
                        Part::Row => around.and_then(|row| elements[row].lies_in),
                        _ => around,
                    };
                    if grid.row != Some(around) {
                        grid.begin_row(group, around);
                    }
                    grid.place(columns, rows);
                }
                Part::Table | Part::Other => {}
            }
            if part == look.part {
                grid.borders(part, &look.borders);
            }

            counted = counted.saturating_add(grid.steps - before);
        }
        if counted > MOST_STEPS {
            return counted;
        }
    }

    grids
        .into_values()
        .map(Grid::come_to)
        .fold(0, u64::saturating_add)
}

/// The table a part belongs to that lies in `around`, by what stands for it: the table itself, or
/// what the engine makes one in around a part that lies in none.
fn table_of(mut part: Part, mut around: Option<usize>, elements: &[Placed]) -> Option<usize> {
    while let Some(at) = around {
        let within = elements[at].look.part;
        if within == Part::Table || !part.fits(within) {
            break;
        }
        (part, around) = (within, elements[at].lies_in);
    }

    around
}

/// One table, as far as it has been laid out.
#[derive(Default)]
struct Grid<'a> {
    /// The columns, each by how many of those the cells are written over it stands for. One is
    /// divided when a cell ends inside it.
    columns: Vec<u32>,
    /// For each column, how many rows of this group are taken in it by what was placed.
    taken: Vec<u32>,
    /// The group the rows are being laid in, and the row the cells are.
    group: Option<Option<usize>>,
    row: Option<Option<usize>>,
    /// The column the next cell is looked for from.
    at: usize,
    /// How many rows this group has so far, and how many its cells reach down to.
    rows: u32,
    reached: u32,
    /// How many rows there are in the groups before it.
    rows_before: u64,
    /// How many places have been counted, how many were to be moved aside in each row, and how many
    /// rows are under cells that reach over several columns.
    places: u64,
    moved: u64,
    under_wide: u64,
    cells: u64,
    groups_without_rows: u64,
    /// The widths of its borders, each with the part that says it: a line of a row is another than one
    /// as wide of a cell.
    widths: HashSet<(Discriminant<Part>, &'a str)>,
    widths_of_their_own: u64,
    /// What it has come to so far.
    steps: u64,
}

impl<'a> Grid<'a> {
    fn borders(&mut self, of: Part, borders: &'a Widths) {
        self.widths.extend(
            borders
                .said
                .iter()
                .map(|width| (discriminant(&of), width.as_str())),
        );
        self.widths_of_their_own += borders.of_their_own;
    }

    fn begin_group(&mut self, group: Option<usize>) {
        self.end_group();
        self.group = Some(group);
    }

    fn end_group(&mut self) {
        if self.group.take().is_none() {
            return;
        }
        self.end_row();

        // A cell that reaches below the last row makes the rows it reaches over.
        while self.rows < self.reached && self.steps <= MOST_STEPS {
            self.rows += 1;
            self.look_below();
        }

        self.groups_without_rows += u64::from(self.rows == 0);
        self.rows_before += u64::from(self.rows);
        (self.rows, self.reached) = (0, 0);
        self.taken.fill(0);
    }

    fn begin_row(&mut self, group: Option<usize>, row: Option<usize>) {
        if self.group != Some(group) {
            self.begin_group(group);
        }
        self.end_row();
        self.row = Some(row);
        self.at = 0;
        self.rows += 1;
    }

    fn end_row(&mut self) {
        if self.row.take().is_some() {
            self.look_below();
        }
    }

    /// What the places of the last row come to, once its cells are placed.
    fn look_below(&mut self) {
        let below = |taken: &u32| *taken > self.rows;
        let reach_down = self.taken.iter().filter(|taken| below(taken)).count() as u64;
        let passed = self.taken.iter().take_while(|taken| below(taken)).count() as u64;

        self.places += self.columns.len() as u64;
        self.steps +=
            A_PLACE * self.columns.len() as u64 + A_COLUMN_PASSED * reach_down * (passed + 1);
    }

    /// Puts a cell into the row, in the first column free from where the one before it ended.
    fn place(&mut self, columns: u32, rows: u32) {
        let above = self.rows - 1;
        let mut left = columns;
        let mut under = 0;

        while self.taken.get(self.at).is_some_and(|taken| *taken > above) {
            self.at += 1;
        }
        while left > 0 {
            let at = self.at;
            if at == self.columns.len() {
                self.columns.push(left);
                self.taken.push(0);
            } else if left < self.columns[at] {
                self.moved += (self.columns.len() - at) as u64;
                self.columns[at] -= left;
                self.columns.insert(at, left);
                self.taken.insert(at, self.taken[at]);
            }

            left -= self.columns[at];
            self.taken[at] = self.taken[at].max(above + rows);
            self.at += 1;
            under += 1;
        }

        self.cells += 1;
        self.reached = self.reached.max(above + rows);
        if columns > 1 {
            self.under_wide += u64::from(rows);
        }
        if columns > 1 || rows > 1 {
            self.steps += UNDER_A_CELL * u64::from(rows) * under;
        }
    }

    /// What the whole table comes to.
    fn come_to(mut self) -> u64 {
        self.end_group();

        // The rows laid before a column was made have a place in it all the same.
        let places = self.rows_before * self.columns.len() as u64;
        let kinds = LINES * (self.widths.len() as u64 + self.widths_of_their_own);
        let counted_through = match self.columns.iter().any(|stands_for| *stands_for > 1) {
            true => self.columns.len() as u64,
            false => 0,
        };

        self.steps
            .saturating_add(A_PLACE * (places - self.places))
            .saturating_add(A_PLACE_MOVED.saturating_mul(self.moved * self.rows_before))
            // Those over several columns are kept in order of how many, and each is put in its place
            // among them by going through the others, once for every row it is in.
            .saturating_add(self.under_wide.saturating_mul(self.under_wide))
            .saturating_add(A_COLUMN_BEFORE * counted_through * self.cells)
            .saturating_add(A_GROUP_PASSED * self.groups_without_rows * self.cells)
            .saturating_add(A_BORDER_LOOKED_FOR * kinds * self.cells)
    }
}

#[cfg(test)]
#[path = "tables_tests.rs"]
mod tests;
