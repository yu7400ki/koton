//! The marks of notes, which are smaller than the characters before them.

use super::style::TextStyle;
use crate::document::NoteMark;
use crate::options::WritingMode;

/// The font size of a mark in a horizontal line as a multiple of that of the character before it.
const HORIZONTAL_SCALE: f32 = 0.6;

/// The font size of a mark in a vertical line as a multiple of that of the character before it.
const VERTICAL_SCALE: f32 = 0.75;

/// The space between two marks in ems of the marks.
const SPACE_BETWEEN: f32 = 0.25;

impl NoteMark {
    /// Returns the characters on the line. The line ends in the text of a mark are left out.
    pub(super) fn characters(&self) -> String {
        self.text.split(['\r', '\n']).collect()
    }

    /// Returns whether the mark has a place of its own on a line.
    pub(super) fn is_visible(&self) -> bool {
        self.text
            .contains(|character| !matches!(character, '\r' | '\n'))
    }
}

impl TextStyle<'_> {
    /// Returns the style of a mark beside a character with this style.
    pub(super) fn note_mark(self) -> Self {
        let scale = match self.mode {
            WritingMode::HorizontalTb => HORIZONTAL_SCALE,
            WritingMode::VerticalRl => VERTICAL_SCALE,
        };
        self.with_size(scale * self.font_size)
    }

    /// Returns the space between two marks beside a character with this style.
    pub(super) fn space_between_marks(self) -> f32 {
        SPACE_BETWEEN * self.note_mark().font_size
    }

    /// Returns the offset that puts the box of a character with this style at the side of the box of one
    /// with the style `base` where the annotations are.
    pub(super) fn offset_to_annotation_side(self, base: Self) -> (f32, f32) {
        let font = self.font;
        match self.mode {
            WritingMode::HorizontalTb => {
                let ascent = |style: Self| font.character_ascent(style.font_size);
                (0.0, ascent(self) - ascent(base))
            }
            WritingMode::VerticalRl => {
                let band = |style: Self| font.character_band(style.font_size);
                ((band(base) - band(self)) / 2.0, 0.0)
            }
        }
    }
}
