//! What the characters of a paragraph are set with.

use crate::font::Font;
use crate::options::WritingMode;

#[derive(Debug, Clone, Copy)]
pub(crate) struct TextStyle<'a> {
    pub(crate) font: &'a Font,
    pub(crate) font_size: f32,
    pub(crate) mode: WritingMode,
    /// Whether the font can join characters into one glyph where the text stays readable without it.
    pub(crate) has_ligatures: bool,
}

impl TextStyle<'_> {
    /// Returns the style with characters of `font_size`.
    pub(super) fn with_size(self, font_size: f32) -> Self {
        Self { font_size, ..self }
    }

    /// Returns the style of the ruby and the emphasis marks of this text.
    pub(super) fn annotation(self) -> Self {
        self.with_size(Font::annotation_font_size(self.font_size))
    }

    /// Returns the style without the ligatures that the text stays readable without.
    pub(super) fn without_ligatures(self) -> Self {
        Self {
            has_ligatures: false,
            ..self
        }
    }
}
