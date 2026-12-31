//! The positions and the places of the characters.

use std::ops::Range;

use super::areas::LinePart;
use super::{Layout, LayoutInner, MarkOnLine, PlacedCharacter, PlacedLine};
use crate::geometry::{Point, Rect};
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
    /// The index of the note that the mark at the point refers to, or `None` away from a mark. A document can
    /// lack the note.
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
    /// [`Line::rect`](crate::Line::rect), or those of one of the two lines of a note within the line.
    pub rect: Rect,
}

/// A part of a line whose characters follow each other: a row of a note in two small lines, or the
/// characters between two of such notes and the parts at the end of the line.
struct Segment {
    /// The indexes in the characters of the layout.
    characters: Range<usize>,
    /// The coordinates along the line of the first character and the end of the last one.
    along: (f32, f32),
    /// The end of the part of the line that has the segment and the row beside it.
    area_end: f32,
    /// The coordinates of the sides across the line.
    across: (f32, f32),
}

impl Segment {
    /// Returns the distances from the coordinates `along` and `across` the line to the segment.
    fn distances(&self, along: f32, across: f32) -> (f32, f32) {
        let before = self.along.0 - along;
        let to_area = before.max(along - self.area_end).max(0.0);
        let center = (self.across.0 + self.across.1) / 2.0;
        (to_area, (across - center).abs())
    }
}

impl Layout {
    /// Returns the page of the line that [`Layout::line_of`] returns.
    #[must_use]
    pub fn page_of(&self, position: TextPosition) -> Option<usize> {
        self.line_of(position).map(|line| self.0.lines[line].page)
    }

    /// Returns the last line of the body or of the note of `position` that starts at `position` or
    /// before it, or the first one for a position before all of them. A position in a note that is not
    /// in the layout gives the line with the first mark of the note, or the last line without such a
    /// mark. In a layout of a note or a block alone, a position outside it gives the first line.
    /// Returns `None` without lines.
    #[must_use]
    pub fn line_of(&self, position: TextPosition) -> Option<usize> {
        let position = self.document().resolve(position);
        let LayoutInner {
            lines,
            reading_order,
            ..
        } = &*self.0;
        if self.is_outside(position) {
            return reading_order.line(0);
        }
        let of_note = reading_order.ranks_of(lines, position.note);
        if of_note.is_empty() {
            let mark = self.first_mark_of(position.note);
            return mark.map(|mark| mark.line).or_else(|| match position.note {
                Some(_) => reading_order.last_line(),
                None => reading_order.line(0),
            });
        }
        let end = reading_order.count_before(of_note.clone(), |line| lines[line].start <= position);
        reading_order.line(end.saturating_sub(1).max(of_note.start))
    }

    /// Returns whether `position` is not in the note or the block that is laid out alone.
    fn is_outside(&self, position: TextPosition) -> bool {
        let is_in = |alone: PositionRange| (alone.start()..=alone.end()).contains(&position);
        !self.0.alone.is_none_or(is_in)
    }

    /// Returns the first mark of `note`, which has no line in the layout.
    fn first_mark_of(&self, note: Option<usize>) -> Option<&MarkOnLine> {
        let mut marks = self.0.note_marks.iter();
        marks.find(|mark| Some(mark.mark.note) == note)
    }

    /// Returns the position nearest to `point` on `page`, or `None` without such a page.
    ///
    /// The position is in the column at the point, and in a table in the cell at the point. When that cell
    /// has no text, it is in the nearest one of its row that has text. Beside a heading with other lines
    /// beside it, the position is in these lines.
    #[must_use]
    pub fn hit_test(&self, page: usize, point: Point) -> Option<Hit> {
        let mode = self.frame().writing_mode();
        let (along, across) = point.along_and_across(mode);
        let line = self.line_at(self.page(page)?.lines(), along, across)?;
        let (part, _) = self.part_and_distance(line, across);

        let placed = &self.0.lines[line];
        let segments = self.segments(line);
        let segment = segments.iter().min_by(|segment, other| {
            let distances = segment.distances(along, across);
            let others = other.distances(along, across);
            let by_area = distances.0.total_cmp(&others.0);
            by_area.then(distances.1.total_cmp(&others.1))
        })?;
        let (start, end) = segment.along;
        let characters = self.0.characters[segment.characters.clone()].iter();
        let boundaries = characters
            .map(|character| (character.offset(), character.start))
            .chain([(self.offset_at(line, segment.characters.end), end)]);
        let nearest = boundaries.min_by(|(_, coordinate), (_, other)| {
            let distance = (along - coordinate).abs();
            distance.total_cmp(&(along - other).abs())
        });
        let at = |offset| placed.start.with_offset(offset);
        let position = nearest.map_or(placed.start, |(offset, _)| at(offset));
        let character = self
            .character_at(line, segment, along)
            .map_or(PositionRange::new(position, position), |character| {
                PositionRange::new(at(character.start), at(character.end))
            });
        let is_inside = part != LinePart::Outside && start < end && start <= along && along <= end;
        Some(Hit {
            position,
            character,
            line,
            is_inside,
            note_of_mark: is_inside
                .then(|| self.note_of_mark(line, segment, along))
                .flatten(),
        })
    }

    /// Returns the parts of the line at `index` in the order of the text, or one part without characters.
    fn segments(&self, index: usize) -> Vec<Segment> {
        let line = &self.0.lines[index];
        let mode = self.frame().writing_mode();
        let (line_start, line_end) = line.rect.along(mode);
        let across = line.rect.across(mode);
        let rows = &self.0.rows;
        let first_row = rows.partition_point(|row| row.line < index);
        let rows = rows[first_row..].iter().take_while(|row| row.line == index);
        let start_of = |character: usize| {
            let is_in_line = line.characters.contains(&character);
            is_in_line.then(|| self.0.characters[character].start)
        };
        let spaces = &self.0.spaces;
        let first_space = spaces.partition_point(|space| space.line < index);
        let spaces = spaces[first_space..].iter();
        let spaces = spaces.take_while(|space| space.line == index);
        let mut segments = Vec::new();
        let mut next = line.characters.start;
        // Returns the segments of `characters`, which are up to `end`.
        let around = |characters: Range<usize>, end: f32| {
            let is_after_some = |next: usize| characters.start < next && next <= characters.end;
            let before_spaces = spaces.clone().filter(|space| is_after_some(space.next));
            let mut parts: Vec<(usize, f32)> = before_spaces
                .map(|space| (space.next, space.start))
                .collect();
            if parts.last().is_none_or(|&(next, _)| next < characters.end) {
                parts.push((characters.end, end));
            }
            let mut start = characters.start;
            parts.into_iter().map(move |(next, end)| {
                let characters = start..next;
                start = next;
                Segment {
                    along: (start_of(characters.start).unwrap_or(line_start), end),
                    area_end: end,
                    across,
                    characters,
                }
            })
        };
        for row in rows {
            let start = start_of(row.characters.start).unwrap_or(row.end);
            if next < row.characters.start {
                segments.extend(around(next..row.characters.start, start));
            }
            next = row.characters.end;
            segments.push(Segment {
                characters: row.characters.clone(),
                along: (start, row.end),
                area_end: row.area_end,
                across: row.across,
            });
        }
        if next < line.characters.end || segments.is_empty() {
            segments.extend(around(next..line.characters.end, line_end));
        }
        segments
    }

    /// Returns the offset of the character of `line` at `index` in those of the layout, or the end of the
    /// line after the last one.
    fn offset_at(&self, line: usize, index: usize) -> usize {
        if self.0.lines[line].characters.contains(&index) {
            self.0.characters[index].offset()
        } else {
            self.line_end(line).offset
        }
    }

    /// Returns the note of the mark in `segment` of `line` at the coordinate `along` it.
    fn note_of_mark(&self, line: usize, segment: &Segment, along: f32) -> Option<usize> {
        let marks = &self.0.note_marks;
        let first = marks.partition_point(|mark| mark.line < line);
        let mark = marks[first..]
            .iter()
            .take_while(|mark| mark.line == line)
            .filter(|mark| mark.across == segment.across)
            .find(|mark| mark.start < mark.end && mark.start <= along && along <= mark.end);
        mark.map(|mark| mark.mark.note)
    }

    /// Returns the bytes of the character in `segment` of `line` that is nearest to the coordinate `along`
    /// it. Characters without a width and the marks of notes are left out.
    fn character_at(&self, line: usize, segment: &Segment, along: f32) -> Option<Range<usize>> {
        let characters = &self.0.characters[segment.characters.clone()];
        let starts = characters.iter().map(|character| character.start);
        let ends = starts.clone().skip(1).chain([segment.along.1]);
        let mut found = None;
        let end_offset = self.offset_at(line, segment.characters.end);
        let next_offset = |index: usize| {
            characters
                .get(index + 1)
                .map_or(end_offset, PlacedCharacter::offset)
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

    /// Returns a rectangle without an extent along the line at `position`, or `None` without lines. In a
    /// layout of a note or a block alone, it is at the start of the first line for a position outside it.
    ///
    /// Between two lines of a paragraph, the end of the one is the same position as the start of the other,
    /// and the caret is at the start. The end of the characters of a line is a side of [`Line::rect`], and
    /// [`Self::rects`] has the ends of a range on each line.
    ///
    /// [`Line::rect`]: crate::Line::rect
    #[must_use]
    pub fn caret(&self, position: TextPosition) -> Option<LineRect> {
        let position = self.document().resolve(position);
        let line = self.line_of(position)?;
        let placed = &self.0.lines[line];
        let mode = self.frame().writing_mode();
        let (start, end) = placed.rect.along(mode);
        let segments = self.segments(line);
        let (first, last) = (segments.first()?, segments.last()?);
        let (coordinate, across) = if self.is_outside(position) {
            (start, first.across)
        } else if position.note != placed.start.note {
            match self.first_mark_of(position.note) {
                Some(mark) => (mark.start, mark.across),
                None if position.note.is_none() => (start, first.across),
                None => (end, placed.rect.across(mode)),
            }
        } else if position <= placed.start {
            (start, first.across)
        } else if position >= self.line_end(line) {
            (last.along.1, last.across)
        } else {
            let characters = self.characters(placed);
            let next =
                characters.partition_point(|character| character.offset() <= position.offset);
            let index = placed.characters.start + next.saturating_sub(1);
            let mut segments = segments.iter();
            let segment = segments.find(|segment| index < segment.characters.end);
            let character = self.0.characters.get(index);
            character
                .zip(segment)
                .map_or((start, first.across), |(character, segment)| {
                    (character.start, segment.across)
                })
        };
        Some(LineRect {
            page: placed.page,
            line,
            rect: Rect::from_sides(mode, (coordinate, coordinate), across),
        })
    }

    /// Returns the rectangles of the characters of `range`, in the order of the text. Characters that
    /// follow each other on a line share one, with the marks of notes between them.
    ///
    /// An invisible character can have no space of its own. [`Document::text`] returns every
    /// character of a range.
    ///
    /// [`Document::text`]: crate::Document::text
    #[must_use]
    pub fn rects(&self, range: PositionRange) -> Vec<LineRect> {
        let mut start = self.document().resolve(range.start());
        let mut end = self.document().resolve(range.end());
        if let Some(alone) = self.0.alone {
            start = start.max(alone.start());
            end = end.min(alone.end());
            if start >= end {
                return Vec::new();
            }
        }
        let (Some(first), Some(last)) = (self.line_of(start), self.line_of(end)) else {
            return Vec::new();
        };
        let order = &self.0.reading_order;
        (order.rank(first)..=order.rank(last))
            .filter_map(|rank| order.line(rank))
            .flat_map(|line| self.rects_in_line(line, start, end))
            .collect()
    }

    /// Returns the rectangles of the characters of `line` that have a part between `start` and
    /// `end`.
    fn rects_in_line(&self, line: usize, start: TextPosition, end: TextPosition) -> Vec<LineRect> {
        let placed = &self.0.lines[line];
        let start = start.max(placed.start);
        let end = end.min(self.line_end(line));
        if start >= end {
            return Vec::new();
        }
        let mode = self.frame().writing_mode();
        let characters = self.characters(placed);
        let after = characters.partition_point(|character| character.offset() <= start.offset);
        let next = characters.partition_point(|character| character.offset() < end.offset);
        let first = placed.characters.start;
        let wanted = (first + after).saturating_sub(1).max(first)..first + next;
        let start_of = |character: usize| self.0.characters[character].start;
        let segments = self.segments(line).into_iter();
        let rects = segments.filter_map(|segment| {
            let from = wanted.start.max(segment.characters.start);
            let to = wanted.end.min(segment.characters.end);
            if from >= to {
                return None;
            }
            let end = if to < segment.characters.end {
                start_of(to)
            } else {
                segment.along.1
            };
            let along = (start_of(from), end);
            (along.0 < along.1).then(|| LineRect {
                page: placed.page,
                line,
                rect: Rect::from_sides(mode, along, segment.across),
            })
        });
        rects.collect()
    }

    fn characters(&self, line: &PlacedLine) -> &[PlacedCharacter] {
        &self.0.characters[line.characters.clone()]
    }

    /// Returns the position after the last character of the line at `index` in its block.
    fn line_end(&self, index: usize) -> TextPosition {
        let PlacedLine {
            start, repeated_to, ..
        } = self.0.lines[index];
        if let Some(end) = repeated_to {
            return start.with_offset(end);
        }
        let order = &self.0.reading_order;
        let next = order.line(order.rank(index) + 1);
        match next.map(|next| self.0.lines[next].start) {
            Some(next) if next.shares_block(start) => next,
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
