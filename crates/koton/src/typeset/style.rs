//! What the characters of a paragraph are set with.

use crate::font::Font;
use crate::options::WritingMode;

/// The font sizes of a layout.
#[derive(Debug, Clone, Copy)]
pub(crate) struct FontSizes {
    pub(crate) body: f32,
    largest: f32,
}

impl FontSizes {
    /// Returns the sizes of a layout with a body of `body`. A character is not larger than `limit`,
    /// except when the body is.
    pub(crate) fn new(body: f32, limit: f32) -> Self {
        Self {
            body,
            largest: limit.max(body),
        }
    }

    /// Returns `scale` times `font_size`, or the largest size when that is too large.
    pub(crate) fn scaled(&self, font_size: f32, scale: f32) -> f32 {
        let scaled = (font_size * scale).min(self.largest);
        // The product of small numbers can be rounded to 0.
        if scaled > 0.0 { scaled } else { font_size }
    }
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct TextStyle<'a> {
    pub(crate) font: &'a Font,
    pub(crate) sizes: FontSizes,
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
