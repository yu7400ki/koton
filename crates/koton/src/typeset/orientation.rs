use harfrust::Direction;
use icu_segmenter::GraphemeClusterSegmenter;

use super::shape::shape_with_direction;
use crate::font::Font;
use crate::options::WritingMode;

#[derive(Debug, Clone, Copy)]
pub(crate) enum GlyphPlacement {
    Upright { x: f32, y: f32 },
    Rotated { x: f32, y: f32 },
}

impl GlyphPlacement {
    pub(super) fn shifted(self, dx: f32, dy: f32) -> Self {
        match self {
            Self::Upright { x, y } => Self::Upright {
                x: x + dx,
                y: y + dy,
            },
            Self::Rotated { x, y } => Self::Rotated {
                x: x + dx,
                y: y + dy,
            },
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub(super) struct ShapedGlyph {
    pub(super) glyph_id: u32,
    pub(super) placement: GlyphPlacement,
    pub(super) cluster: usize,
    pub(super) pen: f32,
    pub(super) advance: f32,
}

/// Shapes `text`, whose clusters share an orientation, from the start of a line.
///
/// `rotated` applies to vertical lines.
pub(super) fn place_run(
    font: &Font,
    text: &str,
    font_size: f32,
    direction: WritingMode,
    rotated: bool,
) -> (f32, Vec<ShapedGlyph>) {
    let shaping_direction = match direction {
        WritingMode::VerticalRl if !rotated => Direction::TopToBottom,
        _ => Direction::LeftToRight,
    };
    let center = font.column_center(font_size);
    let shaped = shape_with_direction(font.face(), text, font_size, shaping_direction);
    let extent = shaped.iter().map(|glyph| glyph.advance).sum();
    let glyphs = shaped
        .into_iter()
        .map(|glyph| ShapedGlyph {
            glyph_id: glyph.glyph_id,
            placement: if direction == WritingMode::VerticalRl && rotated {
                GlyphPlacement::Rotated {
                    x: -glyph.y - center,
                    y: glyph.x,
                }
            } else {
                GlyphPlacement::Upright {
                    x: glyph.x,
                    y: glyph.y,
                }
            },
            cluster: glyph.cluster,
            pen: glyph.pen,
            advance: glyph.advance,
        })
        .collect();
    (extent, glyphs)
}

/// Shapes `text` as one line and turns the clusters that a vertical line rotates.
pub(super) fn shape_text(
    font: &Font,
    text: &str,
    font_size: f32,
    direction: WritingMode,
) -> (f32, Vec<ShapedGlyph>) {
    if direction == WritingMode::HorizontalTb {
        return place_run(font, text, font_size, direction, false);
    }
    let mut runs: Vec<(usize, bool)> = Vec::new();
    let mut cluster_start = 0usize;
    for cluster_end in GraphemeClusterSegmenter::new().segment_str(text).skip(1) {
        let rotated = font.is_rotated_cluster(&text[cluster_start..cluster_end]);
        match runs.last_mut() {
            Some((end, last_rotated)) if *last_rotated == rotated => *end = cluster_end,
            _ => runs.push((cluster_end, rotated)),
        }
        cluster_start = cluster_end;
    }
    let mut start = 0usize;
    let mut offset = 0.0_f32;
    let mut glyphs = Vec::new();
    for (end, rotated) in runs {
        let (extent, run_glyphs) =
            place_run(font, &text[start..end], font_size, direction, rotated);
        glyphs.extend(run_glyphs.into_iter().map(|glyph| ShapedGlyph {
            placement: glyph.placement.shifted(0.0, offset),
            cluster: start + glyph.cluster,
            pen: offset + glyph.pen,
            ..glyph
        }));
        offset += extent;
        start = end;
    }
    (offset, glyphs)
}

#[cfg(test)]
mod tests {
    use super::super::test_support::*;
    use super::*;
    use harfrust::ShaperFont;
    use read_fonts::types::GlyphId;

    #[test]
    fn vertical_layout_uses_vertical_punctuation_glyphs() {
        let font = test_font();
        let text = "、。「」";
        let document = paragraph_document(&[text]);
        let horizontal = layout_pages(&font, &document, &horizontal_options(400.0, 400.0));
        let vertical = layout_pages(&font, &document, &vertical_options(400.0, 400.0));
        let horizontal_glyphs = &horizontal[0].body.upright;
        let vertical_glyphs = &vertical[0].body.upright;
        assert_eq!(horizontal_glyphs.len(), text.chars().count());
        assert_eq!(vertical_glyphs.len(), text.chars().count());
        assert!(vertical[0].body.rotated.is_empty());
        for (index, character) in text.chars().enumerate() {
            assert_ne!(
                vertical_glyphs[index].glyph_id, horizontal_glyphs[index].glyph_id,
                "vertical shaping must substitute {character:?}"
            );
        }
    }

    #[test]
    fn vertical_rotated_glyphs_preserve_horizontal_advances() {
        let font = test_font();
        let font_size = 32.0;
        let options = PageOptions {
            page_width: 400.0,
            page_height: 500.0,
            font_size,
            line_height: 48.0,
            direction: WritingMode::VerticalRl,
        };
        for text in ["Hello", "2026"] {
            let result = layout_pages(&font, &paragraph_document(&[text]), &options);
            let page = &result[0];
            let rotated = &page.body.rotated;
            let horizontal =
                shape_with_direction(font.face(), text, font_size, Direction::LeftToRight);
            assert_eq!(rotated.len(), horizontal.len());
            assert!(page.body.upright.is_empty());
            for pair in 0..horizontal.len() - 1 {
                let vertical_gap = rotated[pair + 1].y - rotated[pair].y;
                let horizontal_gap = horizontal[pair + 1].x - horizontal[pair].x;
                assert!(
                    (vertical_gap - horizontal_gap).abs() < 0.01,
                    "{text}: gap between glyphs {pair} and {} was {vertical_gap}, horizontal gap was {horizontal_gap}",
                    pair + 1
                );
                assert!(
                    (horizontal_gap - horizontal[pair].advance).abs() < 0.01,
                    "{text}: horizontal glyph {pair} origin gap {horizontal_gap} != advance {}",
                    horizontal[pair].advance
                );
            }
        }
    }

    #[test]
    fn vertical_find_shapes_fi_ligature_as_rotated_glyph() {
        let font = test_font();
        let font_size = 32.0;
        let horizontal =
            shape_with_direction(font.face(), "find", font_size, Direction::LeftToRight);
        assert_eq!(
            horizontal.len(),
            3,
            "expected the fi ligature, n, and d in horizontal shaping"
        );
        let options = PageOptions {
            page_width: 200.0,
            page_height: 400.0,
            font_size,
            line_height: 48.0,
            direction: WritingMode::VerticalRl,
        };
        let result = layout_pages(&font, &paragraph_document(&["find"]), &options);
        let page = &result[0];
        let rotated = &page.body.rotated;
        assert_eq!(
            rotated.len(),
            3,
            "expected the fi ligature, n, and d as rotated glyphs"
        );
        assert_eq!(
            rotated
                .iter()
                .map(|glyph| glyph.glyph_id)
                .collect::<Vec<_>>(),
            horizontal
                .iter()
                .map(|glyph| glyph.glyph_id)
                .collect::<Vec<_>>()
        );
        assert!(
            page.body.upright.is_empty(),
            "no glyph of find may be upright"
        );
    }

    #[test]
    fn vertical_rotated_and_upright_columns_share_em_box_center() {
        let font = test_font();
        let font_size = 32.0;
        let options = PageOptions {
            page_width: 120.0,
            page_height: 400.0,
            font_size,
            line_height: 48.0,
            direction: WritingMode::VerticalRl,
        };
        let result = layout_pages(&font, &paragraph_document(&["2026年"]), &options);
        let page = &result[0];
        let rotated = &page.body.rotated;
        let upright = &page.body.upright;
        assert_eq!(rotated.len(), 4);
        assert_eq!(upright.len(), 1);

        let shaper = ShaperFont::new(font.face());
        let scale = font_size / f32::from(font.face().units_per_em());
        let metrics = shaper.metrics();
        let line = metrics
            .typo_line
            .or(metrics.hhea_line)
            .expect("line metrics");
        let ascender = line.ascender.to_f32() * scale;
        let descender = line.descender.to_f32() * scale;
        let em_box_center_offset = (ascender + descender) / 2.0;
        let advance =
            shaper.default_glyph_h_advance(GlyphId::new(upright[0].glyph_id)) as f32 * scale;
        let upright_center = upright[0].x + advance / 2.0;
        for (index, glyph) in rotated.iter().enumerate() {
            let rotated_center = glyph.x + em_box_center_offset;
            assert!(
                (rotated_center - upright_center).abs() < 0.01,
                "rotated glyph {index} em center {rotated_center} != upright column center {upright_center}"
            );
        }
    }

    #[test]
    fn vertical_ivs_cluster_shapes_as_one_upright_run() {
        let font = test_font();
        let charmap = font.face().charmap();
        let variant = charmap
            .map_unicode_variant('葛', '\u{E0100}')
            .expect("a variant");
        assert_ne!(Some(variant), charmap.map_unicode('葛'));
        let result = layout_pages(
            &font,
            &paragraph_document(&["葛\u{E0100}"]),
            &vertical_options(200.0, 400.0),
        );
        let page = &result[0];
        assert!(page.body.rotated.is_empty());
        assert_eq!(
            page.body
                .upright
                .iter()
                .map(|glyph| glyph.glyph_id)
                .collect::<Vec<_>>(),
            vec![variant.to_u32()]
        );
    }

    #[test]
    fn vertical_emoji_cluster_is_not_split_from_vs16() {
        let font = test_font();
        let text = "♥\u{FE0F}";
        let expected =
            shape_with_direction(font.face(), text, TEST_FONT_SIZE, Direction::TopToBottom);
        let result = layout_pages(
            &font,
            &paragraph_document(&[text]),
            &vertical_options(200.0, 400.0),
        );
        let page = &result[0];
        assert!(
            page.body.rotated.is_empty(),
            "a cluster takes its first character's upright orientation"
        );
        assert_eq!(
            page.body
                .upright
                .iter()
                .map(|glyph| glyph.glyph_id)
                .collect::<Vec<_>>(),
            expected
                .iter()
                .map(|glyph| glyph.glyph_id)
                .collect::<Vec<_>>()
        );
    }
}
