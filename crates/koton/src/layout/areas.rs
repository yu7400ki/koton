//! The lines at a point of a page.

use std::cmp::Ordering;
use std::ops::Range;

use super::blocks::SidesAlong;
use super::{ColumnLines, Layout, RowLines};
use crate::document::Block;
use crate::options::WritingMode;

/// The part of a line that a point is on, in the order in which a line with it is chosen.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum LinePart {
    Characters,
    Annotations,
    Outside,
}

/// How near a line or a row of a table is to a point, in the order of the importance.
#[derive(Debug, Clone, Copy)]
struct Nearness {
    part: LinePart,
    /// The distance along the lines.
    beside: f32,
    /// The distance across them.
    distance: f32,
}

impl Nearness {
    fn cmp(&self, other: &Self) -> Ordering {
        let by_part = self.part.cmp(&other.part);
        by_part
            .then(self.beside.total_cmp(&other.beside))
            .then(self.distance.total_cmp(&other.distance))
    }
}

impl SidesAlong {
    /// Returns the distance from the coordinate `along` the lines.
    fn distance(&self, along: f32) -> f32 {
        (self.start - along).max(along - self.end).max(0.0)
    }
}

impl Layout {
    /// Returns the nearest one of `lines`, which are those of a page, to the point at the coordinates
    /// `along` and `across` the lines.
    ///
    /// The line is in the column and in the cell of a table at the point.
    pub(super) fn line_at(&self, lines: Range<usize>, along: f32, across: f32) -> Option<usize> {
        let lines = self.lines_of_column(lines, along, across);
        let units = self.units_of(lines).map(|(lines, row)| {
            let nearness = row.map_or_else(
                || {
                    let (part, distance) = self.part_and_distance(lines.start, across);
                    let beside = self.0.lines[lines.start].sides.distance(along);
                    Nearness {
                        part,
                        beside,
                        distance,
                    }
                },
                |row| row.nearness(across),
            );
            (lines, row, nearness)
        });
        let (lines, row, _) = units.min_by(|(.., a), (.., b)| a.cmp(b))?;
        if row.is_none() {
            return Some(lines.start);
        }
        self.line_of_row(lines, along, across)
    }

    /// Returns those of `lines`, which are the lines of a page, that are in the column at the point.
    fn lines_of_column(&self, lines: Range<usize>, along: f32, across: f32) -> Range<usize> {
        let columns = &self.0.columns;
        let first = columns.partition_point(|column| column.lines.start < lines.start);
        let count = columns[first..].partition_point(|column| column.lines.start < lines.end);
        // Blocks across the columns are alone, and the columns after them start with the first one again.
        let parts = columns[first..first + count]
            .chunk_by(|column, next| column.column.is_some() && column.column < next.column);
        let nearness = |part: &[ColumnLines]| {
            let lines = part.iter().flat_map(|column| column.lines.clone());
            let nearest = lines.map(|line| self.part_and_distance(line, across));
            let nearest = nearest.map(|(part, distance)| Nearness {
                part,
                beside: 0.0,
                distance,
            });
            nearest.min_by(Nearness::cmp)
        };
        let parts = parts.filter_map(|part| Some((part, nearness(part)?)));
        let part = parts.min_by(|(_, a), (_, b)| a.cmp(b));
        let column = part.and_then(|(part, _)| {
            let distance = |column: &ColumnLines| column.sides.distance(along);
            let columns = part.iter();
            columns.min_by(|column, other| distance(column).total_cmp(&distance(other)))
        });
        column.map_or(lines, |column| column.lines.clone())
    }

    /// Divides `lines` into those of each row of a table and single ones.
    fn units_of(
        &self,
        lines: Range<usize>,
    ) -> impl Iterator<Item = (Range<usize>, Option<&RowLines>)> {
        let rows = &self.0.table_rows;
        let first = rows.partition_point(|row| row.lines.end <= lines.start);
        let mut rows = rows[first..].iter().peekable();
        let mut next = lines.start;
        std::iter::from_fn(move || {
            if next >= lines.end {
                return None;
            }
            let row = rows.next_if(|row| row.lines.start <= next);
            let unit = next..row.map_or(next + 1, |row| row.lines.end);
            next = unit.end;
            Some((unit, row))
        })
    }

    /// Returns the nearest one of `lines`, which are those of a row of a table, in the cell at the point.
    /// Another cell of the row takes the place of one without characters and marks, as far as there is
    /// one.
    fn line_of_row(&self, lines: Range<usize>, along: f32, across: f32) -> Option<usize> {
        let nearness = |line: usize| {
            let (part, distance) = self.part_and_distance(line, across);
            (
                self.is_in_empty_cell(line),
                self.0.lines[line].sides.distance(along),
                Nearness {
                    part,
                    beside: 0.0,
                    distance,
                },
            )
        };
        let lines = lines.map(|line| (line, nearness(line)));
        let nearest = lines.min_by(
            |(_, (is_empty, beside, a)), (_, (other_is_empty, other, b))| {
                let by_cell = is_empty.cmp(other_is_empty);
                by_cell.then(beside.total_cmp(other)).then(a.cmp(b))
            },
        );
        nearest.map(|(line, _)| line)
    }

    fn is_in_empty_cell(&self, line: usize) -> bool {
        let start = self.0.lines[line].start;
        let Some(Block::Table(table)) = self.document().block_at(start) else {
            return false;
        };
        table.cell_at(start.offset).is_some_and(|cell| {
            cell.paragraph.as_str().is_empty() && cell.paragraph.note_marks().is_empty()
        })
    }

    /// Returns the part of `line` at the coordinate `across` the lines, and the distance to the
    /// center of its characters, or to the line from outside. The annotation band of a line is as wide
    /// as its largest character.
    pub(super) fn part_and_distance(&self, line: usize, across: f32) -> (LinePart, f32) {
        let mode = self.frame().writing_mode();
        let (start, end) = self.0.lines[line].rect.across(mode);
        // An image has no annotations.
        let block = self.document().block_at(self.0.lines[line].start);
        let band = match block {
            Some(Block::Image(_)) => 0.0,
            Some(Block::Paragraph(_) | Block::Table(_) | Block::PageBreak) | None => end - start,
        };
        let (line_start, line_end) = match mode {
            WritingMode::HorizontalTb => (start - band, end),
            WritingMode::VerticalRl => (start, end + band),
        };
        let center_distance = (across - (start + end) / 2.0).abs();
        if start <= across && across <= end {
            (LinePart::Characters, center_distance)
        } else if line_start <= across && across <= line_end {
            (LinePart::Annotations, center_distance)
        } else {
            let distance = (line_start - across).max(across - line_end);
            (LinePart::Outside, distance)
        }
    }
}

impl RowLines {
    /// Returns how near the row is to the coordinate `across` the lines.
    fn nearness(&self, across: f32) -> Nearness {
        let (start, end) = self.across;
        let distance = (start - across).max(across - end).max(0.0);
        Nearness {
            part: if distance > 0.0 {
                LinePart::Outside
            } else {
                LinePart::Characters
            },
            beside: 0.0,
            distance,
        }
    }
}
