//! The places of the rows of a table one after another.

use super::{RowToPlace, TableFrame};
use crate::document::TableRules;
use crate::geometry::Rect;
use crate::layout::places::LinePlace;
use crate::typeset::LineReach;

/// The space between the characters of a cell and the side of its row in ems, beside a rule and
/// elsewhere.
const SPACE_BESIDE_RULE: f32 = 0.5;
const SPACE_BESIDE_ROW: f32 = 0.25;

/// The space between two lines of a cell in ems.
const SPACE_BETWEEN_LINES: f32 = 0.25;

/// Where the lines and the rules of a row stand.
#[derive(Clone)]
pub(in crate::layout) struct RowPlaces {
    /// The places of the lines of all cells.
    pub(in crate::layout) lines: Vec<LinePlace>,
    pub(in crate::layout) rules: Vec<Rect>,
    /// The part of the page with the row and the rules beside it.
    pub(in crate::layout) area: Rect,
}

/// The rows of a table that stand on one page.
#[derive(Debug, Clone)]
pub(in crate::layout) struct TableStack {
    /// Where the last row ends, across the lines.
    end: f32,
    /// The index of the last row.
    last: Option<usize>,
    /// The last row unless all of its lines are there.
    open: Option<OpenRow>,
}

#[derive(Debug, Clone)]
struct OpenRow {
    /// The center of the first lines.
    first: f32,
    /// The last line of each cell.
    last_lines: Vec<Option<LineInCell>>,
}

#[derive(Debug, Clone, Copy)]
struct LineInCell {
    center: f32,
    reach: LineReach,
}

/// A rule, which has the sides `along` the lines and `across` them.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(in crate::layout) struct Rule {
    pub(in crate::layout) along: (f32, f32),
    pub(in crate::layout) across: (f32, f32),
}

/// A row on a page.
pub(in crate::layout) struct StackedRow {
    /// The centers of the lines of each cell across the lines.
    pub(in crate::layout) centers: Vec<Vec<f32>>,
    pub(in crate::layout) rules: Vec<Rule>,
    /// Where the row starts and ends across the lines, with the rules beside it.
    pub(in crate::layout) sides: (f32, f32),
}

impl LineInCell {
    /// Returns the end of the characters with `space` after them, or of the underline if it is farther.
    fn end(&self, space: f32) -> f32 {
        self.center + (self.reach.characters + space).max(self.reach.underline)
    }
}

impl TableStack {
    /// Returns a table without a row that starts at `start`.
    pub(in crate::layout) fn new(start: f32) -> Self {
        Self {
            end: start,
            last: None,
            open: None,
        }
    }

    /// Returns where the rows end.
    pub(in crate::layout) fn end(&self) -> f32 {
        self.end
    }

    /// Adds `row` after the others.
    pub(in crate::layout) fn add(
        &mut self,
        frame: &TableFrame,
        row: &RowToPlace<'_>,
    ) -> StackedRow {
        let start = self.end;
        let em = frame.font_size;
        let width = (
            frame.sides.first().copied().unwrap_or(0.0),
            frame.sides.last().copied().unwrap_or(0.0),
        );
        let space_beside = |has_rule: bool| {
            em * if has_rule {
                SPACE_BESIDE_RULE
            } else {
                SPACE_BESIDE_ROW
            }
        };
        let mut rules = Vec::new();
        let open = self.open.take().filter(|_| !row.is_start);
        let mut open = open.unwrap_or_else(|| {
            let has_rule = frame.has_rule_after_previous(self.last);
            let mut start = start;
            if has_rule {
                let end = start + frame.thickness();
                rules.push(Rule {
                    along: width,
                    across: (start, end),
                });
                start = end;
            }
            let space = space_beside(has_rule).max(row.head.overhang());
            OpenRow {
                first: start + space + row.head.characters,
                last_lines: vec![None; row.cells.len()],
            }
        });

        let mut centers = Vec::with_capacity(row.cells.len());
        for (cell, last) in row.cells.iter().zip(&mut open.last_lines) {
            let line_height = cell
                .format
                .line_height_ratio
                .map(|_| cell.metrics.line_height);
            let of_cell = cell.lines().iter().map(|line| {
                let reach = line.reach;
                let center = match last {
                    Some(last) => last.center + between_centers(last.reach, reach, line_height, em),
                    None => open.first,
                };
                *last = Some(LineInCell { center, reach });
                center
            });
            centers.push(of_cell.collect());
        }

        let space_after = space_beside(frame.has_rule_after(row.index));
        let space_after = if row.is_end { space_after } else { 0.0 };
        let last_lines = open.last_lines.iter().flatten();
        let ends = last_lines.map(|line| line.end(space_after));
        self.end = ends.fold(start, f32::max);
        let is_end_of_table = row.is_end && row.index + 1 == frame.row_count;
        if is_end_of_table && frame.has_rule_after(row.index) {
            let end = self.end + frame.thickness();
            rules.push(Rule {
                along: width,
                across: (self.end, end),
            });
            self.end = end;
        }
        if frame.rules == TableRules::Grid {
            rules.extend(rules_between_columns(frame, (start, self.end)));
        }
        self.last = Some(row.index);
        self.open = (!row.is_end).then_some(open);
        StackedRow {
            centers,
            rules,
            sides: (start, self.end),
        }
    }

    /// Returns where the lines of the cells of `row` end after the rows of this table.
    pub(super) fn ends_of_lines(
        mut self,
        frame: &TableFrame,
        row: &RowToPlace<'_>,
    ) -> Vec<Vec<f32>> {
        let centers = self.add(frame, row).centers;
        let cells = row.cells.iter().zip(centers);
        let ends = cells.map(|(cell, centers)| {
            let lines = cell.lines().iter().zip(centers);
            let ends = lines.map(|(line, center)| {
                let reach = line.reach;
                LineInCell { center, reach }.end(0.0)
            });
            ends.collect()
        });
        ends.collect()
    }
}

/// Returns the distance between the centers of two lines of a cell in a table with the font size `em`.
/// `line_height` is that of a cell with its own one.
fn between_centers(before: LineReach, after: LineReach, line_height: Option<f32>, em: f32) -> f32 {
    let annotations = before.underhang() + after.overhang();
    let space = line_height.map_or(SPACE_BETWEEN_LINES * em, |_| 0.0);
    let between = before.characters + after.characters + space.max(annotations);
    line_height.map_or(between, |line_height| line_height.max(between))
}

/// Returns the rules at the sides of the columns of a table, which have the sides `across` the lines. The
/// outer ones are within the table.
fn rules_between_columns(
    frame: &TableFrame,
    across: (f32, f32),
) -> impl Iterator<Item = Rule> + '_ {
    let thickness = frame.thickness();
    let last = frame.sides.len().saturating_sub(1);
    frame.sides.iter().enumerate().map(move |(index, &side)| {
        let start = match index {
            0 => side,
            _ if index == last => side - thickness,
            _ => side - thickness / 2.0,
        };
        Rule {
            along: (start, start + thickness),
            across,
        }
    })
}
