//! The measures of a font and its emphasis mark.

use std::collections::HashSet;

use harfrust::{Direction, ShaperFont};
use icu_properties::CodePointMapData;
use icu_properties::props::VerticalOrientation;
use read_fonts::types::GlyphId;

use crate::font::Font;

use super::shape::{ShapingFont, shape_with_direction};

/// What the layout measures in a font, in font units.
pub(crate) struct Measures {
    vert_substituted_glyphs: HashSet<u32>,
    column_width: f32,
    column_center: f32,
    emphasis_mark: Option<EmphasisMark>,
}

/// The ascender and the descender in ems of a font without line metrics.
const DEFAULT_LINE: (f32, f32) = (0.88, -0.12);

impl Measures {
    pub(crate) fn new(face: &ShapingFont) -> Self {
        let shaper = ShaperFont::new(face);
        let metrics = shaper.metrics();
        let (ascender, descender) = metrics.typo_line.or(metrics.hhea_line).map_or_else(
            || {
                let em = f32::from(face.units_per_em());
                (DEFAULT_LINE.0 * em, DEFAULT_LINE.1 * em)
            },
            |line| (line.ascender.to_f32(), line.descender.to_f32()),
        );
        Self {
            vert_substituted_glyphs: collect_vert_substituted_glyphs(face),
            column_width: ascender - descender,
            column_center: (ascender + descender) / 2.0,
            emphasis_mark: EmphasisMark::find(face, &shaper),
        }
    }
}

impl Font {
    fn font_scale(&self, font_size: f32) -> f32 {
        font_size / f32::from(self.face().units_per_em())
    }

    pub(crate) fn column_width(&self, font_size: f32) -> f32 {
        self.measures().column_width * self.font_scale(font_size)
    }

    pub(super) fn column_center(&self, font_size: f32) -> f32 {
        self.measures().column_center * self.font_scale(font_size)
    }

    pub(crate) fn column_ascent(&self, font_size: f32) -> f32 {
        self.column_center(font_size) + self.column_width(font_size) / 2.0
    }

    pub(crate) fn annotation_font_size(font_size: f32) -> f32 {
        font_size / 2.0
    }

    pub(crate) fn annotation_extent(&self, font_size: f32) -> f32 {
        self.column_width(Self::annotation_font_size(font_size))
    }

    pub(crate) fn annotation_band(&self, font_size: f32) -> f32 {
        2.0 * self.annotation_extent(font_size)
    }

    /// Returns the glyph of the emphasis mark and the origin, relative to the center of the
    /// ink, at which to draw it in the annotation font size of `font_size`.
    pub(super) fn emphasis_mark(&self, font_size: f32) -> Option<(u32, (f32, f32))> {
        let mark = self.measures().emphasis_mark.as_ref()?;
        let scale = self.font_scale(Self::annotation_font_size(font_size));
        Some((
            mark.glyph_id,
            (-mark.center_x * scale, mark.center_y * scale),
        ))
    }

    /// Returns the start and the end of the ink of a glyph in a horizontal line,
    /// relative to its origin.
    pub(super) fn horizontal_ink(&self, glyph_id: u32, font_size: f32) -> Option<(f32, f32)> {
        let ink = ShaperFont::new(self.face()).glyph_extents(GlyphId::new(glyph_id))?;
        let scale = self.font_scale(font_size);
        Some((
            ink.x_bearing as f32 * scale,
            (ink.x_bearing + ink.width) as f32 * scale,
        ))
    }

    pub(super) fn is_sideways_cluster(&self, cluster: &str) -> bool {
        let Some(first) = cluster.chars().next() else {
            return false;
        };
        let orientation = CodePointMapData::<VerticalOrientation>::new().get(first);
        if orientation == VerticalOrientation::Rotated {
            return true;
        }
        if orientation != VerticalOrientation::TransformedRotated {
            return false;
        }
        let glyph = self.face().charmap().map_unicode(first as u32);
        let substituted = glyph.is_some_and(|glyph| {
            self.measures()
                .vert_substituted_glyphs
                .contains(&glyph.to_u32())
        });
        !substituted
    }
}

/// The glyph of an emphasis mark and the center of its ink in font units.
struct EmphasisMark {
    glyph_id: u32,
    center_x: f32,
    center_y: f32,
}

/// The character whose glyph is the emphasis mark.
///
/// It has the shape of U+FE45 SESAME DOT, whose ink is as large as that of
/// ruby, at two thirds of its size.
const EMPHASIS_MARK: char = '丶';

impl EmphasisMark {
    fn find(face: &ShapingFont, shaper: &ShaperFont) -> Option<Self> {
        let glyph = face
            .charmap()
            .map_unicode(u32::from(EMPHASIS_MARK))
            .filter(|glyph| glyph.to_u32() != 0)?;
        let ink = shaper.glyph_extents(glyph)?;
        Some(Self {
            glyph_id: glyph.to_u32(),
            center_x: ink.x_bearing as f32 + ink.width as f32 / 2.0,
            center_y: ink.y_bearing as f32 + ink.height as f32 / 2.0,
        })
    }
}

fn collect_vert_substituted_glyphs(face: &ShapingFont) -> HashSet<u32> {
    let orientation = CodePointMapData::<VerticalOrientation>::new();
    let charmap = face.charmap();
    let mut glyphs = HashSet::new();
    for range in orientation.iter_ranges_for_value(VerticalOrientation::TransformedRotated) {
        for codepoint in range {
            let Some(character) = char::from_u32(codepoint) else {
                continue;
            };
            let Some(nominal) = charmap.map_unicode(codepoint) else {
                continue;
            };
            let nominal_id = nominal.to_u32();
            let mut encoded = [0u8; 4];
            let text = character.encode_utf8(&mut encoded);
            let vertical = shape_with_direction(face, text, 1.0, Direction::TopToBottom);
            let unchanged = vertical.len() == 1 && vertical[0].glyph_id == nominal_id;
            if !unchanged {
                glyphs.insert(nominal_id);
            }
        }
    }
    glyphs
}

#[cfg(test)]
mod tests {
    use super::super::test_support::*;
    use super::*;

    #[test]
    fn vertical_tr_clusters_rotate_only_without_a_vert_glyph() {
        let orientation = CodePointMapData::<VerticalOrientation>::new();
        for character in ['‘', '’', '“', '”'] {
            assert_eq!(
                orientation.get(character),
                VerticalOrientation::TransformedRotated,
                "{character:?} must have Vertical_Orientation=Tr"
            );
        }
        let font = test_font();
        let sideways = layout_pages(
            &font,
            &paragraph_document(&["‘’“”"]),
            &vertical_options(200.0, 400.0),
        );
        let page = &sideways[0];
        assert!(
            page.body.upright.is_empty(),
            "‘ ’ “ ” have no vert glyph and must rotate"
        );
        assert_eq!(page.body.sideways.len(), 4);

        let upright_text = "〝〟ー～「」、。";
        let upright = layout_pages(
            &font,
            &paragraph_document(&[upright_text]),
            &vertical_options(400.0, 400.0),
        );
        let page = &upright[0];
        assert!(
            page.body.sideways.is_empty(),
            "vert-substituted Tr and Tu glyphs must stay upright"
        );
        assert_eq!(page.body.upright.len(), upright_text.chars().count());
        let horizontal = layout_pages(
            &font,
            &paragraph_document(&[upright_text]),
            &horizontal_options(800.0, 400.0),
        );
        let vertical = &page.body.upright;
        let horizontal = &horizontal[0].body.upright;
        for (index, character) in upright_text.chars().enumerate() {
            assert_ne!(
                vertical[index].glyph_id, horizontal[index].glyph_id,
                "{character:?} must be substituted by vert"
            );
        }
    }
}
