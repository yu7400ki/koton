//! The places of the notes at the end of a page.

use super::{LineSpace, NoteRoom, Places};
use crate::geometry::Rect;
use crate::options::WritingMode;

impl Places {
    /// Returns the places for the notes of a page that has a line before them with `space`, or `None` on
    /// a continuous surface. The places start at the same distance as those of a page.
    pub(in crate::layout) fn for_notes(&self, space: LineSpace) -> Option<Self> {
        let end = self.end_of_page()?;
        let room = end - space.thickness - space.after;
        let more =
            (room - self.metrics.line_extent() + self.tolerance()) / self.metrics.line_height;
        let mut places = Self::new(self.frame, self.metrics, self.line_length);
        places.per_page = None;
        places.per_whole_page = None;
        places.note_room = Some(NoteRoom {
            places: more.floor().max(0.0) as usize + 1,
            extent: if room > 0.0 { room } else { end },
        });
        Some(places)
    }

    pub(in crate::layout) fn font_size(&self) -> f32 {
        self.metrics.font_size
    }

    /// Returns whether the current page has a line or an image.
    pub(in crate::layout) fn has_content(&self) -> bool {
        self.has_content
    }

    /// Returns the number of pages with a line or an image.
    pub(in crate::layout) fn page_count(&self) -> usize {
        self.page_count
    }

    /// Returns whether the current page has room for the lines of `notes` and the line before them.
    pub(in crate::layout) fn has_room_for_notes(&self, notes: &Self, space: LineSpace) -> bool {
        let end = self.end_of_page();
        end.is_none_or(|end| self.end_with_notes(notes, space) <= end + self.tolerance())
    }

    /// Returns where the page ends at the earliest with the lines of `notes` and the line before them,
    /// across the lines.
    pub(in crate::layout) fn end_with_notes(&self, notes: &Self, space: LineSpace) -> f32 {
        let (start_of_notes, end_of_notes) = notes.sides_of_notes(space);
        let extent = space.thickness + end_of_notes - start_of_notes;
        self.end_with_space() + extent
    }

    /// Returns how far `notes` have to move from their places, and the rectangle of the line before them,
    /// which takes the first `part` of the length of a line.
    ///
    /// The notes end where the page does, except those of vertical text on the last page before a page
    /// break or the end of the document (`is_before_break`). They follow the body.
    pub(in crate::layout) fn position_of_notes(
        &self,
        notes: &Self,
        space: LineSpace,
        part: f32,
        is_before_break: bool,
    ) -> (f32, Rect) {
        let (start_of_notes, end_of_notes) = notes.sides_of_notes(space);
        let first = self.end_with_space();
        let to_end = self.end_of_page().unwrap_or(end_of_notes) - end_of_notes;
        let shift = match self.frame.writing_mode() {
            WritingMode::VerticalRl if is_before_break => {
                to_end.min(first + space.thickness - start_of_notes)
            }
            WritingMode::HorizontalTb | WritingMode::VerticalRl => to_end,
        };
        let start = (start_of_notes + shift - space.thickness).max(first);
        let along = (0.0, part * self.line_length);
        (shift, self.rect(along, start, space.thickness))
    }

    /// Returns where the characters of the last line of a page end, across the lines.
    pub(super) fn end_of_page(&self) -> Option<f32> {
        self.per_page.map(|count| self.region_end(count, false))
    }

    /// Returns the end of the line before these notes and that of their last line or image, across the
    /// lines.
    fn sides_of_notes(&self, space: LineSpace) -> (f32, f32) {
        let space = space.after.max(self.start.overhang);
        (self.start.distance - space, self.end_of_content())
    }

    /// Returns where the last line or image of the page ends, across the lines.
    pub(in crate::layout) fn end_of_content(&self) -> f32 {
        match &self.previous {
            Some(line) => line.end(&self.metrics),
            None => self.end_of_block,
        }
    }

    /// Returns where the last line or image of the page ends with the space of the body between two
    /// lines after it, across the lines. It is the start of a page that has nothing.
    fn end_with_space(&self) -> f32 {
        if !self.has_content {
            return 0.0;
        }
        let between_lines = (self.metrics.line_height - self.metrics.character_band).max(0.0);
        let Some(line) = &self.previous else {
            return self.end_of_block + between_lines;
        };
        let end = line.end(&self.metrics) + between_lines;
        end.max(line.center(&self.metrics) + line.reach.underline)
    }
}
