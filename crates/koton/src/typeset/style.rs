//! What the characters of a paragraph are set with.

use crate::font::Font;
use crate::options::WritingMode;

#[derive(Debug, Clone, Copy)]
pub(crate) struct TextStyle<'a> {
    pub(crate) font: &'a Font,
    pub(crate) font_size: f32,
    pub(crate) mode: WritingMode,
}

impl TextStyle<'_> {
    /// Returns the style of the ruby and the emphasis marks of this text.
    pub(super) fn annotation(self) -> Self {
        Self {
            font_size: Font::annotation_font_size(self.font_size),
            ..self
        }
    }
}
