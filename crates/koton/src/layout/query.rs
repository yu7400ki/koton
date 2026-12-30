//! The positions and the places of the characters.

use std::ops::Range;

use super::{Layout, PlacedCharacter, PlacedLine};
use crate::geometry::{Point, Rect};
use crate::options::WritingMode;
use crate::position::{PositionRange, TextPosition};

/// The position and the character that are nearest to a point.
#[derive(Debug, Clone, Copy, PartialEq)]
#[non_exhaustive]
pub struct Hit {
    /// The boundary between two characters that is nearest to the point along the line.
    pub position: TextPosition,
    /// The character that is nearest to the point along the line, or an empty range on a line
    /// without characters. Characters that stand side by side in one em of a vertical line are one.
    pub character: PositionRange,
    /// The index of the line that is nearest to the point.
    pub line: usize,
    /// Whether the point is on a character of the line or on its annotations.
    pub is_inside: bool,
    /// The index of the note that the mark at the point refers to, or `None` away from a mark.
    pub note_of_mark: Option<usize>,
}

/// A rectangle of a caret or of characters on one line.
#[derive(Debug, Clone, Copy, PartialEq)]
#[non_exhaustive]
pub struct LineRect {
    /// The index of the page that has the line.
    pub page: usize,
    /// The index of the line.
    pub line: usize,
    /// The rectangle on the page. Across the line, it has the sides of
    /// [`Line::rect`](crate::Line::rect).
    pub rect: Rect,
}

/// The part of a line that a point is on, in the order in which a line with it is chosen.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum LinePart {
    Characters,
    Annotations,
    Outside,
}

impl Layout {
    /// Returns the last page that starts at `position` or before it, or the first page for a position
    /// before all pages. Returns `None` without pages.
    pub fn page_of(&self, position: TextPosition) -> Option<usize> {
        self.line_of(position).map(|line| self.0.lines[line].page)
    }

    /// Returns the last line that starts at `position` or before it, or the first line for a position
    /// before all lines. Returns `None` without lines.
    pub fn line_of(&self, position: TextPosition) -> Option<usize> {
        let position = self.document().resolve(position);
        let lines = &self.0.lines;
        let end = lines.partition_point(|line| line.start <= position);
        (!lines.is_empty()).then(|| end.saturating_sub(1))
    }

    /// Returns the position nearest to `point` on `page`, or `None` without such a page.
    pub fn hit_test(&self, page: usize, point: Point) -> Option<Hit> {
        let mode = self.frame().writing_mode();
        let (along, across) = point.along_and_across(mode);
        let lines = self.page(page)?.lines();
        let (line, (part, _)) = lines
            .map(|line| (line, self.part_and_distance(line, across)))
            .min_by(|(_, (part, distance)), (_, (other_part, other_distance))| {
                part.cmp(other_part)
                    .then(distance.total_cmp(other_distance))
            })?;

        let placed = &self.0.lines[line];
        let (start, end) = placed.rect.along(mode);
        let characters = self.characters(placed).iter();
        let boundaries = characters
            .map(|character| (character.offset(), character.start))
            .chain([(self.line_end(line).offset, end)]);
        let nearest = boundaries.min_by(|(_, coordinate), (_, other)| {
            let distance = (along - coordinate).abs();
            distance.total_cmp(&(along - other).abs())
        });
        let at = |offset| placed.start.with_offset(offset);
        let position = nearest.map_or(placed.start, |(offset, _)| at(offset));
        let character = self
            .character_at(line, along)
            .map_or(PositionRange::new(position, position), |character| {
                PositionRange::new(at(character.start), at(character.end))
            });
        let is_inside = part != LinePart::Outside && start < end && start <= along && along <= end;
        Some(Hit {
            position,
            character,
            line,
            is_inside,
            note_of_mark: is_inside.then(|| self.note_of_mark(line, along)).flatten(),
        })
    }

    /// Returns the note of the mark of `line` at the coordinate `along` it.
    fn note_of_mark(&self, line: usize, along: f32) -> Option<usize> {
        let marks = &self.0.note_marks;
        let first = marks.partition_point(|mark| mark.line < line);
        let mark = marks[first..]
            .iter()
            .take_while(|mark| mark.line == line)
            .find(|mark| mark.start < mark.end && mark.start <= along && along <= mark.end);
        mark.map(|mark| mark.mark.note)
    }

    /// Returns the bytes of the character of `line` that is nearest to the coordinate `along` it.
    /// Characters without a width and the marks of notes are left out.
    fn character_at(&self, line: usize, along: f32) -> Option<Range<usize>> {
        let placed = &self.0.lines[line];
        let (_, line_end) = placed.rect.along(self.frame().writing_mode());
        let characters = self.characters(placed);
        let starts = characters.iter().map(|character| character.start);
        let ends = starts.clone().skip(1).chain([line_end]);
        let mut found = None;
        let line_end_offset = self.line_end(line).offset;
        let next_offset = |index: usize| {
            characters
                .get(index + 1)
                .map_or(line_end_offset, PlacedCharacter::offset)
        };
        for (index, (start, end)) in starts.zip(ends).enumerate() {
            let is_mark = characters[index].offset() == next_offset(index);
            if start < end && !is_mark && (found.is_none() || start <= along) {
                found = Some(index);
            }
        }
        let index = found?;
        Some(characters[index].offset()..next_offset(index))
    }

    /// Returns the part of `line` at the coordinate `across` the lines, and the distance to the
    /// center of its characters, or to the line from outside. The annotation band of a line is as wide
    /// as its largest character.
    fn part_and_distance(&self, line: usize, across: f32) -> (LinePart, f32) {
        let mode = self.frame().writing_mode();
        let (start, end) = self.0.lines[line].rect.across(mode);
        // An image has no annotations.
        let band = match self
            .0
            .images
            .binary_search_by_key(&line, |image| image.line)
        {
            Ok(_) => 0.0,
            Err(_) => end - start,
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

    /// Returns a rectangle without an extent along the line at `position`, or `None` without lines.
    pub fn caret(&self, position: TextPosition) -> Option<LineRect> {
        let position = self.document().resolve(position);
        let line = self.line_of(position)?;
        let placed = &self.0.lines[line];
        let mode = self.frame().writing_mode();
        let (start, end) = placed.rect.along(mode);
        let coordinate = if position <= placed.start {
            start
        } else if position >= self.line_end(line) {
            end
        } else {
            let characters = self.characters(placed);
            let next =
                characters.partition_point(|character| character.offset() <= position.offset);
            characters[..next]
                .last()
                .map_or(start, |character| character.start)
        };
        Some(LineRect {
            page: placed.page,
            line,
            rect: Rect::from_sides(mode, (coordinate, coordinate), placed.rect.across(mode)),
        })
    }

    /// Returns the rectangles of the characters of `range`, in the order of the text. Characters that
    /// follow each other on a line share one.
    ///
    /// An invisible character can have no space of its own. [`Document::text`] returns every
    /// character of a range.
    ///
    /// [`Document::text`]: crate::Document::text
    pub fn rects(&self, range: PositionRange) -> Vec<LineRect> {
        let start = self.document().resolve(range.start());
        let end = self.document().resolve(range.end());
        let (Some(first), Some(last)) = (self.line_of(start), self.line_of(end)) else {
            return Vec::new();
        };
        (first..=last)
            .filter_map(|line| self.rect_in_line(line, start, end))
            .collect()
    }

    /// Returns the rectangle of the characters of `line` that have a part between `start` and
    /// `end`.
    fn rect_in_line(
        &self,
        line: usize,
        start: TextPosition,
        end: TextPosition,
    ) -> Option<LineRect> {
        let placed = &self.0.lines[line];
        let start = start.max(placed.start);
        let end = end.min(self.line_end(line));
        if start >= end {
            return None;
        }
        let mode = self.frame().writing_mode();
        let characters = self.characters(placed);
        let after = characters.partition_point(|character| character.offset() <= start.offset);
        let next = characters.partition_point(|character| character.offset() < end.offset);
        let from = characters.get(after.checked_sub(1)?)?.start;
        let to = characters
            .get(next)
            .map_or(placed.rect.along(mode).1, |character| character.start);
        (from < to).then(|| LineRect {
            page: placed.page,
            line,
            rect: Rect::from_sides(mode, (from, to), placed.rect.across(mode)),
        })
    }

    fn characters(&self, line: &PlacedLine) -> &[PlacedCharacter] {
        &self.0.characters[line.characters.clone()]
    }

    /// Returns the position after the last character of the line at `index` in its block.
    fn line_end(&self, index: usize) -> TextPosition {
        let start = self.0.lines[index].start;
        match self.0.lines.get(index + 1) {
            Some(next) if next.start.shares_block(start) => next.start,
            _ => start.with_offset(self.text_of_line(index).len()),
        }
    }
}

impl PlacedCharacter {
    fn offset(&self) -> usize {
        self.offset as usize
    }
}

#[cfg(test)]
mod tests;
