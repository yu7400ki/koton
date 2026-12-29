//! The glyphs of Japanese dashes.

use super::orientation::{ShapedGlyph, place_run};
use super::style::TextStyle;

/// The glyphs that draw a Japanese dash of any length as one line.
pub(super) struct DashGlyphs {
    single: Vec<ShapedGlyph>,
    double: Vec<ShapedGlyph>,
    /// A bar without margins that lengthens a dash of two ems, relative to the
    /// start of the third em.
    extension: Vec<ShapedGlyph>,
}

/// The character whose glyphs draw every Japanese dash.
///
/// The Noto CJK fonts give it the width of one em and join two of them into one
/// glyph, unlike U+2014. It takes as many bytes as the other characters of a dash.
const DASH: &str = "\u{2015}";

/// The bar whose ink fills its em box from side to side.
const BAR: &str = "\u{2500}";

/// The part of an em by which the bars of a dash overlap. Bars that only touch
/// leave a pale pixel between them.
const BAR_OVERLAP: f32 = 0.03;

impl DashGlyphs {
    pub(super) fn shape(style: TextStyle<'_>) -> Self {
        let font_size = style.font_size;
        let shape = |text: &str| place_run(style, text, true).1;
        let double = shape(&DASH.repeat(2));
        let mut extension = shape(BAR);
        let ink = |glyphs: &[ShapedGlyph]| {
            glyphs
                .last()
                .and_then(|glyph| style.font.horizontal_ink(glyph.glyph_id, font_size))
                .unwrap_or((0.0, 0.0))
        };
        let double_pen = double.last().map_or(0.0, |glyph| glyph.pen);
        let shift = double_pen + ink(&double).1 - 2.0 * font_size - ink(&extension).0;
        let (dx, dy) = style.mode.advance(shift);
        for glyph in &mut extension {
            glyph.placement = glyph.placement.shifted(dx, dy);
        }
        Self {
            single: shape(DASH),
            double,
            extension,
        }
    }

    /// Returns the glyphs to draw at the start of the em at `index` in a dash
    /// that is `length` ems long, and the distance to move them by.
    pub(super) fn at(&self, index: usize, length: usize, font_size: f32) -> (&[ShapedGlyph], f32) {
        match index {
            0 if length == 1 => (&self.single, 0.0),
            0 => (&self.double, 0.0),
            1 => (&[], 0.0),
            _ => (
                &self.extension,
                -BAR_OVERLAP * font_size * (index - 1) as f32,
            ),
        }
    }
}
