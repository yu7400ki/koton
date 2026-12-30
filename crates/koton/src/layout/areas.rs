//! The lines at a point of a page.

use std::cmp::Ordering;
use std::ops::Range;

use super::blocks::SidesAlong;
use super::{AreaLines, ColumnLines, Layout};
use crate::document::Block;
use crate::options::WritingMode;

/// The part of a line that a point is on, in the order in which a line with it is chosen.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum LinePart {
    Characters,
    Annotations,
    Outside,
}

/// The part of something that a point is on across the lines, and its distance.
type Nearness = (LinePart, f32);

fn compare(a: &Nearness, b: &Nearness) -> Ordering {
    a.0.cmp(&b.0).then(a.1.total_cmp(&b.1))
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
    /// The line is in the column at the point. In an area with lines beside each other, it is on the side of
    /// the point.
    pub(super) fn line_at(&self, lines: Range<usize>, along: f32, across: f32) -> Option<usize> {
        let lines = self.lines_of_column(lines, along, across);
        let nearest = self.units_of(lines).filter_map(|(lines, area)| {
            let line = match area {
                Some(_) => self.line_of_area(lines, along, across)?,
                None => lines.start,
            };
            let of_line = self.part_and_distance(line, across);
            let of_area = area.map(|area| area.part_and_distance(across));
            let nearness = [Some(of_line), of_area].into_iter().flatten();
            Some((line, nearness.min_by(compare)?))
        });
        let nearest = nearest.min_by(|(_, a), (_, b)| compare(a, b));
        nearest.map(|(line, _)| line)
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
            lines
                .map(|line| self.part_and_distance(line, across))
                .min_by(compare)
        };
        let parts = parts.filter_map(|part| Some((part, nearness(part)?)));
        let part = parts.min_by(|(_, a), (_, b)| compare(a, b));
        let column = part.and_then(|(part, _)| {
            let distance = |column: &ColumnLines| column.sides.distance(along);
            let columns = part.iter();
            columns.min_by(|column, other| distance(column).total_cmp(&distance(other)))
        });
        column.map_or(lines, |column| column.lines.clone())
    }

    /// Divides `lines` into those of each area and single ones.
    fn units_of(
        &self,
        lines: Range<usize>,
    ) -> impl Iterator<Item = (Range<usize>, Option<&AreaLines>)> {
        let areas = &self.0.areas;
        let first = areas.partition_point(|area| area.lines.end <= lines.start);
        let mut areas = areas[first..].iter().peekable();
        let mut next = lines.start;
        std::iter::from_fn(move || {
            if next >= lines.end {
                return None;
            }
            let area = areas.next_if(|area| area.lines.start <= next);
            let unit = next..area.map_or(next + 1, |area| area.lines.end);
            next = unit.end;
            Some((unit, area))
        })
    }

    /// Returns the nearest one of `lines`, which are those of an area, on the side of the point along the
    /// lines. Another cell of a row takes the place of one without characters and marks, as far as there
    /// is one.
    fn line_of_area(&self, lines: Range<usize>, along: f32, across: f32) -> Option<usize> {
        lines.min_by(|&line, &other| {
            let is_empty = |line| self.is_in_empty_cell(line);
            let distance = |line: usize| self.0.lines[line].sides.distance(along);
            let nearness = |line| self.part_and_distance(line, across);
            let by_cell = is_empty(line).cmp(&is_empty(other));
            by_cell
                .then_with(|| distance(line).total_cmp(&distance(other)))
                .then_with(|| compare(&nearness(line), &nearness(other)))
        })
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
    pub(super) fn part_and_distance(&self, line: usize, across: f32) -> Nearness {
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

impl AreaLines {
    /// Returns the part of a line that the area counts as at the coordinate `across` the lines, and the
    /// distance to the area.
    fn part_and_distance(&self, across: f32) -> Nearness {
        let (start, end) = self.across;
        let distance = (start - across).max(across - end).max(0.0);
        let part = if distance > 0.0 {
            LinePart::Outside
        } else {
            LinePart::Characters
        };
        (part, distance)
    }
}
