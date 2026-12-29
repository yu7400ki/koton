//! The orientation of the glyphs in a line.

use std::ops::Range;

use harfrust::Direction;
use icu_segmenter::GraphemeClusterSegmenter;

use super::character_class::{CharacterClass, classify, classify_upright, is_dash_character};
use super::script::{ShapingScript, shaping_scripts};
use super::shape::{Shaping, shape_group, shape_run};
use super::style::TextStyle;
use super::word::{Orientation, oriented_parts};
use crate::options::WritingMode;

/// The part of a length by which rounding can change it.
const ROUNDING: f32 = 1e-4;

/// The orientation of a glyph and its origin.
#[derive(Debug, Clone, Copy)]
pub(crate) enum GlyphPlacement {
    Upright {
        x: f32,
        y: f32,
    },
    /// Turned clockwise by 90 degrees.
    Sideways {
        x: f32,
        y: f32,
    },
}

impl GlyphPlacement {
    pub(super) fn shifted(self, dx: f32, dy: f32) -> Self {
        match self {
            Self::Upright { x, y } => Self::Upright {
                x: x + dx,
                y: y + dy,
            },
            Self::Sideways { x, y } => Self::Sideways {
                x: x + dx,
                y: y + dy,
            },
        }
    }
}

/// A glyph of a text that is shaped from the start of a line.
#[derive(Debug, Clone)]
pub(super) struct ShapedGlyph {
    pub(super) glyph_id: u32,
    pub(super) size: f32,
    pub(super) placement: GlyphPlacement,
    /// The bytes that the glyph stands for, as in [`RunGlyph::text`].
    ///
    /// [`RunGlyph::text`]: super::shape::RunGlyph::text
    pub(super) text: Range<usize>,
    /// Whether the glyph takes its space without being drawn.
    pub(super) is_hidden: bool,
    /// The character without a glyph, as in [`RunGlyph::missing`].
    ///
    /// [`RunGlyph::missing`]: super::shape::RunGlyph::missing
    pub(super) missing: Option<(usize, char)>,
    /// The distance along the line at which the space of the glyph starts.
    pub(super) pen: f32,
    pub(super) advance: f32,
}

/// Shapes `text`, whose clusters share `script` and an orientation, from the start of a line.
///
/// `sideways` applies to vertical lines.
pub(super) fn place_run(
    style: TextStyle<'_>,
    text: &str,
    script: ShapingScript,
    sideways: bool,
) -> (f32, Vec<ShapedGlyph>) {
    let TextStyle {
        font,
        font_size,
        mode,
        has_ligatures,
    } = style;
    let direction = match mode {
        WritingMode::VerticalRl if !sideways => Direction::TopToBottom,
        _ => Direction::LeftToRight,
    };
    let center = font.column_center(font_size);
    let shaped = shape_run(
        font.face(),
        text,
        font_size,
        Shaping {
            direction,
            script,
            has_ligatures,
        },
    );
    let extent = shaped.iter().map(|glyph| glyph.advance).sum();
    // The glyphs that stand for the same characters move together.
    let mut shift = (0.0, 0.0);
    let glyphs = shaped
        .into_iter()
        .map(|glyph| ShapedGlyph {
            glyph_id: glyph.glyph_id,
            size: font_size,
            placement: match mode {
                WritingMode::HorizontalTb => GlyphPlacement::Upright {
                    x: glyph.x,
                    y: glyph.y,
                },
                WritingMode::VerticalRl if sideways => GlyphPlacement::Sideways {
                    x: -glyph.y - center,
                    y: glyph.x,
                },
                WritingMode::VerticalRl => {
                    if let Some(character) = text[glyph.text.clone()].chars().next() {
                        let origin = (glyph.x, glyph.y - glyph.pen);
                        shift =
                            font.vertical_form_shift(character, glyph.glyph_id, origin, font_size);
                    }
                    GlyphPlacement::Upright {
                        x: glyph.x + shift.0,
                        y: glyph.y + shift.1,
                    }
                }
            },
            text: glyph.text,
            is_hidden: glyph.is_hidden,
            missing: glyph.missing,
            pen: glyph.pen,
            advance: glyph.advance,
        })
        .collect();
    (extent, glyphs)
}

/// Shapes `text`, whose characters stand side by side in one em of a vertical line.
pub(super) fn place_group(style: TextStyle<'_>, text: &str) -> Vec<ShapedGlyph> {
    let TextStyle {
        font, font_size, ..
    } = style;
    let mut size = font_size;
    let (mut width, mut shaped) = shape_group(font.face(), text, size);
    if width > font_size * (1.0 + ROUNDING) {
        size = font.group_font_size(font_size);
        (width, shaped) = shape_group(font.face(), text, size);
    }
    let baseline = font.column_center(size) + font.column_width(font_size) / 2.0;
    let glyphs = shaped.into_iter().map(|glyph| ShapedGlyph {
        glyph_id: glyph.glyph_id,
        size,
        placement: GlyphPlacement::Upright {
            x: glyph.x - width / 2.0,
            y: glyph.y + baseline,
        },
        text: glyph.text,
        is_hidden: glyph.is_hidden,
        missing: glyph.missing,
        pen: 0.0,
        advance: font_size,
    });
    glyphs.collect()
}

/// A text that is shaped from the start of a line.
#[derive(Debug)]
pub(super) struct ShapedText {
    pub(super) extent: f32,
    pub(super) glyphs: Vec<ShapedGlyph>,
    /// The parts that stand in one way each, in the order of the text.
    pub(super) parts: Vec<TextPart>,
}

/// A character of a text, or several of them that share one em.
#[derive(Debug, Clone, Copy)]
pub(super) struct TextPart {
    pub(super) start: usize,
    pub(super) orientation: Orientation,
    pub(super) class: CharacterClass,
    script: ShapingScript,
}

/// Shapes `text` as one line, whose words stand in a vertical line like those of the body.
pub(super) fn shape_text(style: TextStyle<'_>, text: &str) -> ShapedText {
    let boundaries: Vec<usize> = GraphemeClusterSegmenter::new().segment_str(text).collect();
    let mut result = ShapedText {
        extent: 0.0,
        glyphs: Vec::new(),
        parts: text_parts(style, text, &boundaries),
    };
    let is_joined = |left: &TextPart, right: &TextPart| {
        (left.orientation, left.script) == (right.orientation, right.script)
            && left.orientation != Orientation::Group
    };
    let mut starts = result.parts.iter().map(|part| part.start).skip(1);
    for run in result.parts.chunk_by(is_joined) {
        let TextPart {
            start,
            orientation,
            script,
            ..
        } = run[0];
        let end = starts.nth(run.len() - 1).unwrap_or(text.len());
        let text = &text[start..end];
        let (extent, glyphs) = match orientation {
            Orientation::Upright => place_run(style, text, script, false),
            Orientation::Sideways => place_run(style, text, script, true),
            Orientation::Group => (style.font_size, place_group(style, text)),
        };
        let offset = result.extent;
        let (dx, dy) = style.mode.advance(offset);
        let glyphs = glyphs.into_iter().map(|glyph| ShapedGlyph {
            placement: glyph.placement.shifted(dx, dy),
            text: start + glyph.text.start..start + glyph.text.end,
            missing: glyph.missing.map(|(at, character)| (start + at, character)),
            pen: offset + glyph.pen,
            ..glyph
        });
        result.glyphs.extend(glyphs);
        result.extent += extent;
    }
    result
}

/// Returns the parts of `text`, whose grapheme clusters have the bounds `boundaries`. Those of a
/// horizontal line are upright.
fn text_parts(style: TextStyle<'_>, text: &str, boundaries: &[usize]) -> Vec<TextPart> {
    let clusters = boundaries
        .windows(2)
        .map(|bounds| &text[bounds[0]..bounds[1]]);
    if style.mode == WritingMode::HorizontalTb {
        let starts = boundaries[..clusters.len()].iter();
        let parts = starts.map(|&start| (start, Orientation::Upright));
        return classified_parts(text, parts, style.mode);
    }
    let characters: Vec<char> = clusters.clone().filter_map(|c| c.chars().next()).collect();
    let is_sideways: Vec<bool> = clusters
        .map(|cluster| style.font.is_sideways_cluster(cluster))
        .collect();
    let settings = vec![None; characters.len()];
    let parts = oriented_parts(&characters, &is_sideways, &settings, |_| false)
        .into_iter()
        .map(|part| (boundaries[part.characters.start], part.orientation));
    classified_parts(text, parts, style.mode)
}

/// Returns the parts of `text` that have the starts and the orientations `parts`.
fn classified_parts(
    text: &str,
    parts: impl Iterator<Item = (usize, Orientation)>,
    mode: WritingMode,
) -> Vec<TextPart> {
    let characters: Vec<_> = parts
        .map(|(start, orientation)| {
            let character = text[start..].chars().next().unwrap_or_default();
            let class = part_class(text, start, orientation, mode);
            (start, orientation, character, class)
        })
        .collect();
    let scripts = shaping_scripts(
        characters
            .iter()
            .map(|&(_, _, character, class)| (character, class)),
    );
    characters
        .into_iter()
        .zip(scripts)
        .map(|((start, orientation, _, class), script)| TextPart {
            start,
            orientation,
            class,
            script,
        })
        .collect()
}

/// Returns the class of the part of `text` that starts at `start`.
fn part_class(
    text: &str,
    start: usize,
    orientation: Orientation,
    mode: WritingMode,
) -> CharacterClass {
    let mut following = text[start..].chars();
    let character = following.next().unwrap_or_default();
    if is_dash_character(character) {
        return CharacterClass::Inseparable;
    }
    let before = text[..start].chars().next_back();
    let is_upright = orientation != Orientation::Sideways;
    if mode == WritingMode::VerticalRl && is_upright {
        classify_upright(character, before, following.next())
    } else {
        classify(character, before, following.next(), mode)
    }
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
        assert!(vertical[0].body.sideways.is_empty());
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
            mode: WritingMode::VerticalRl,
        };
        for text in ["Hello", "20260"] {
            let result = layout_pages(&font, &paragraph_document(&[text]), &options);
            let page = &result[0];
            let sideways = &page.body.sideways;
            let horizontal = shape_letters(font.face(), text, font_size, Direction::LeftToRight);
            assert_eq!(sideways.len(), horizontal.len());
            assert!(page.body.upright.is_empty());
            for pair in 0..horizontal.len() - 1 {
                let vertical_gap = sideways[pair + 1].y - sideways[pair].y;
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
        let horizontal = shape_letters(font.face(), "find", font_size, Direction::LeftToRight);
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
            mode: WritingMode::VerticalRl,
        };
        let result = layout_pages(&font, &paragraph_document(&["find"]), &options);
        let page = &result[0];
        let sideways = &page.body.sideways;
        assert_eq!(
            sideways.len(),
            3,
            "expected the fi ligature, n, and d as sideways glyphs"
        );
        assert_eq!(
            sideways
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
            mode: WritingMode::VerticalRl,
        };
        let result = layout_pages(&font, &paragraph_document(&["20260年"]), &options);
        let page = &result[0];
        let sideways = &page.body.sideways;
        let upright = &page.body.upright;
        assert_eq!(sideways.len(), 5);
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
        for (index, glyph) in sideways.iter().enumerate() {
            let sideways_center = glyph.x + em_box_center_offset;
            assert!(
                (sideways_center - upright_center).abs() < 0.01,
                "sideways glyph {index} em center {sideways_center} != upright column center {upright_center}"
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
        assert!(page.body.sideways.is_empty());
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
        let expected = shape_letters(font.face(), text, TEST_FONT_SIZE, Direction::TopToBottom);
        let result = layout_pages(
            &font,
            &paragraph_document(&[text]),
            &vertical_options(200.0, 400.0),
        );
        let page = &result[0];
        assert!(
            page.body.sideways.is_empty(),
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
