//! The orientation of the glyphs in a line.

use std::ops::Range;

use harfrust::Direction;
use icu_segmenter::GraphemeClusterSegmenter;

use super::character_class::{
    CharacterClass, Dash, classify, classify_upright, dashes, is_dash_character, is_unit_of_number,
};
use super::combined::GroupText;
use super::fonts::{DrawingFont, TextUnit, has_glyphs, is_sideways_cluster};
use super::script::ShapingScript;
use super::shape::{RunGlyph, Shaping, shape_combined, shape_group, shape_run};
use super::style::TextStyle;
use super::word::{Orientation, character_in_word, oriented_parts};
use crate::font::Font;
use crate::options::WritingMode;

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
    /// The index of the font in those of the layout.
    pub(super) font: usize,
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

/// Shapes `text`, whose clusters share `font`, `script`, and an orientation, from the start of a
/// line.
///
/// `sideways` applies to vertical lines.
pub(super) fn place_run(
    style: TextStyle<'_>,
    font: DrawingFont,
    text: &str,
    script: ShapingScript,
    sideways: bool,
) -> (f32, Vec<ShapedGlyph>) {
    let TextStyle {
        font_size,
        mode,
        has_ligatures,
        ..
    } = style;
    let direction = match mode {
        WritingMode::VerticalRl if !sideways => Direction::TopToBottom,
        _ => Direction::LeftToRight,
    };
    let size = font.scale * font_size;
    let centered = style.fonts.font(font.centered);
    let center = centered.character_center(font_size);
    let shaping_font = style.fonts.font(font.index);
    // The distance between the baselines of a horizontal line.
    let shift_of_baseline = center - style.font.character_center(font_size);
    let shaped = shape_run(
        shaping_font.face(),
        text,
        size,
        Shaping {
            direction,
            script,
            has_ligatures,
        },
    );
    let extent = shaped.iter().map(|glyph| glyph.advance).sum();
    // The glyphs that stand for the same characters move together.
    let mut shift = (0.0, 0.0);
    let mut glyphs: Vec<ShapedGlyph> = shaped
        .into_iter()
        .map(|glyph| ShapedGlyph {
            font: font.index,
            glyph_id: glyph.glyph_id,
            size,
            placement: match mode {
                WritingMode::HorizontalTb => GlyphPlacement::Upright {
                    x: glyph.x,
                    y: glyph.y + shift_of_baseline,
                },
                WritingMode::VerticalRl if sideways => GlyphPlacement::Sideways {
                    x: -glyph.y - center,
                    y: glyph.x,
                },
                WritingMode::VerticalRl => {
                    if let Some(character) = text[glyph.text.clone()].chars().next() {
                        let origin = (glyph.x, glyph.y - glyph.pen);
                        shift = shaping_font.vertical_form_shift(
                            character,
                            glyph.glyph_id,
                            origin,
                            size,
                        );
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
    if direction == Direction::TopToBottom && font.is_on_other_baseline() {
        let extent = place_in_cells(&mut glyphs, font_size, centered);
        return (extent, glyphs);
    }
    (extent, glyphs)
}

/// Moves the upright characters of `glyphs` along a vertical line into cells of one em, in which
/// their baseline is that of `font`. Returns the length of the line.
fn place_in_cells(glyphs: &mut [ShapedGlyph], font_size: f32, font: &Font) -> f32 {
    let baseline = font.character_ascent(font_size);
    let mut pen = 0.0_f32;
    for character in glyphs.chunk_by_mut(|glyph, next| glyph.text.start == next.text.start) {
        let base = character.iter().find(|glyph| !glyph.is_hidden);
        let shift = match base.map(|glyph| glyph.placement) {
            Some(GlyphPlacement::Upright { y, .. } | GlyphPlacement::Sideways { y, .. }) => {
                pen + baseline - y
            }
            None => pen - character[0].pen,
        };
        let advance = match base {
            Some(_) => font_size,
            None => character.iter().map(|glyph| glyph.advance).sum(),
        };
        for glyph in &mut *character {
            glyph.placement = glyph.placement.shifted(0.0, shift);
            glyph.pen = pen;
            glyph.advance = 0.0;
        }
        character[0].advance = advance;
        pen += advance;
    }
    pen
}

/// Shapes `text`, whose characters stand side by side in one em of a vertical line. `font` is that
/// of the first one, and draws the others when it has a glyph for each of them.
pub(super) fn place_group(
    style: TextStyle<'_>,
    font: DrawingFont,
    text: &str,
    class: CharacterClass,
) -> Vec<ShapedGlyph> {
    place_in_em(style, font, text, class, false)
}

/// Shapes `text`, which a decoration puts in one em of a vertical line, side by side.
pub(super) fn place_combined(
    style: TextStyle<'_>,
    text: &str,
    class: CharacterClass,
) -> Vec<ShapedGlyph> {
    let group = GroupText::new(text, style.fonts, class);
    let font = style.fonts.of_cluster_in_group(&group.text, class);
    let mut glyphs = place_in_em(style, font, &group.text, class, true);
    for glyph in &mut glyphs {
        let Range { start, end } = glyph.text;
        glyph.text = group.original_offset(start)..group.original_offset(end);
        if let Some((offset, _)) = &mut glyph.missing {
            *offset = group.original_offset(*offset);
        }
    }
    glyphs
}

/// Shapes `text` side by side in one em of a vertical line. A group that is combined by a decoration can
/// have all characters.
fn place_in_em(
    style: TextStyle<'_>,
    font: DrawingFont,
    text: &str,
    class: CharacterClass,
    is_combined: bool,
) -> Vec<ShapedGlyph> {
    let font_size = style.font_size;
    let mut parts = vec![(0, text, font)];
    if !has_glyphs(style.fonts.font(font.index), text) {
        let boundaries: Vec<usize> = GraphemeClusterSegmenter::new().segment_str(text).collect();
        let clusters = boundaries.windows(2).map(|bounds| {
            let cluster = &text[bounds[0]..bounds[1]];
            let font = style.fonts.of_cluster_in_group(cluster, class);
            (bounds[0], cluster, font)
        });
        let clusters: Vec<_> = clusters.collect();
        if clusters.iter().any(|&(_, _, other)| other != font) {
            parts = clusters;
        }
    }
    let shape = |scales: &[f32]| {
        let parts = parts.iter().zip(scales);
        let shaped = parts.map(|(&(_, text, font), scale)| {
            let script = font.upright_script(ShapingScript::Japanese);
            let face = style.fonts.font(font.index).face();
            let shape = if is_combined {
                shape_combined
            } else {
                shape_group
            };
            shape(face, text, scale * font_size, script)
        });
        let shaped: Vec<(f32, Vec<RunGlyph>)> = shaped.collect();
        let width: f32 = shaped.iter().map(|(width, _)| width).sum();
        (width, shaped)
    };
    let mut scales: Vec<f32> = parts.iter().map(|(_, _, font)| font.scale).collect();
    let (mut width, mut shaped) = shape(&scales);
    if width > font_size {
        if let ([(_, _, font)], false) = (&parts[..], is_combined) {
            let script = font.upright_script(ShapingScript::Japanese);
            let group_scale = style.fonts.font(font.index).group_scale(font.scale, script);
            scales = vec![group_scale];
        } else {
            for scale in &mut scales {
                *scale *= font_size / width;
            }
        }
        (width, shaped) = shape(&scales);
    }
    let mut glyphs = Vec::new();
    let mut pen = -width / 2.0;
    for ((&(start, _, font), scale), (width, shaped)) in parts.iter().zip(scales).zip(shaped) {
        let reduced_size = scale / font.scale * font_size;
        let centered = style.fonts.font(font.centered);
        let baseline =
            centered.character_center(reduced_size) + centered.character_band(font_size) / 2.0;
        glyphs.extend(shaped.into_iter().map(|glyph| ShapedGlyph {
            font: font.index,
            glyph_id: glyph.glyph_id,
            size: scale * font_size,
            placement: GlyphPlacement::Upright {
                x: glyph.x + pen,
                y: glyph.y + baseline,
            },
            text: start + glyph.text.start..start + glyph.text.end,
            is_hidden: glyph.is_hidden,
            missing: glyph.missing.map(|(at, character)| (start + at, character)),
            pen: 0.0,
            advance: font_size,
        }));
        pen += width;
    }
    glyphs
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
    font: DrawingFont,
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
        (left.orientation, left.script, left.font) == (right.orientation, right.script, right.font)
            && left.orientation != Orientation::Group
    };
    let mut starts = result.parts.iter().map(|part| part.start).skip(1);
    for run in result.parts.chunk_by(is_joined) {
        let TextPart {
            start,
            orientation,
            class,
            script,
            font,
        } = run[0];
        let end = starts.nth(run.len() - 1).unwrap_or(text.len());
        let text = &text[start..end];
        let (extent, glyphs) = match orientation {
            Orientation::Upright => place_run(style, font, text, script, false),
            Orientation::Sideways => place_run(style, font, text, script, true),
            Orientation::Group => (style.font_size, place_group(style, font, text, class)),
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
        return classified_parts(style, text, parts);
    }
    let characters: Vec<char> = clusters.clone().map(character_in_word).collect();
    let is_sideways: Vec<bool> = clusters
        .map(|cluster| is_sideways_cluster(cluster, || style.fonts))
        .collect();
    let settings = vec![None; characters.len()];
    let parts = oriented_parts(&characters, &is_sideways, &settings, |_| false)
        .into_iter()
        .map(|part| (boundaries[part.characters.start], part.orientation));
    classified_parts(style, text, parts)
}

/// Returns the parts of `text` that have the starts and the orientations `parts`.
fn classified_parts(
    style: TextStyle<'_>,
    text: &str,
    parts: impl Iterator<Item = (usize, Orientation)>,
) -> Vec<TextPart> {
    let first_of = |start: usize| text[start..].chars().next().unwrap_or_default();
    let body = style.fonts.body();
    let parts = parts.map(|(start, orientation)| {
        let class = part_class(text, start, orientation, style.mode);
        TextPart {
            start,
            orientation,
            class,
            script: ShapingScript::of(first_of(start), class),
            font: body,
        }
    });
    let mut parts: Vec<TextPart> = parts.collect();
    if text.contains(is_dash_character) {
        let firsts: Vec<char> = parts.iter().map(|part| first_of(part.start)).collect();
        for ((part, &first), dash) in parts.iter_mut().zip(&firsts).zip(dashes(&firsts)) {
            if dash == Some(Dash::Western) {
                part.class = CharacterClass::WesternMark;
                part.script = ShapingScript::of(first, part.class);
            }
        }
    }
    let ends = parts.iter().skip(1).map(|part| part.start);
    let units = parts
        .iter()
        .zip(ends.chain([text.len()]))
        .map(|(part, end)| {
            let before = text[..part.start].chars().next_back();
            TextUnit {
                start: part.start,
                end,
                class: part.class,
                is_unit_of_number: is_unit_of_number(before, first_of(part.start)),
            }
        });
    if let Some(fonts) = style.fonts.of_units(text, units) {
        for (part, font) in parts.iter_mut().zip(fonts) {
            part.font = font;
            part.script = font.script_of(part.class, part.script);
        }
    }
    parts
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
    fn upright_characters_have_one_em_each_from_their_first_visible_glyph() {
        let glyph = |start: usize, is_hidden, y, advance| ShapedGlyph {
            font: 0,
            glyph_id: 1,
            size: 10.0,
            placement: GlyphPlacement::Upright { x: 0.0, y },
            text: start..start + 1,
            is_hidden,
            missing: None,
            pen: 100.0,
            advance,
        };
        let mut glyphs = [
            // A hidden glyph is before the visible one, and a mark is above it.
            glyph(0, true, 3.0, 4.0),
            glyph(0, false, 7.0, 5.0),
            glyph(0, false, 6.0, 2.0),
            // The character has no visible glyph.
            glyph(1, true, 100.0, 4.0),
            glyph(1, true, 101.0, 2.0),
            glyph(2, false, 50.0, 5.0),
        ];
        let font = test_font();
        let baseline = font.character_ascent(10.0);
        let extent = place_in_cells(&mut glyphs, 10.0, &font);
        assert!((extent - 26.0).abs() < 0.001, "{extent}");
        let expected = [
            (baseline - 4.0, 0.0, 10.0),
            (baseline, 0.0, 0.0),
            (baseline - 1.0, 0.0, 0.0),
            (10.0, 10.0, 6.0),
            (11.0, 10.0, 0.0),
            (16.0 + baseline, 16.0, 10.0),
        ];
        for (glyph, (y, pen, advance)) in glyphs.iter().zip(expected) {
            let GlyphPlacement::Upright { y: actual, .. } = glyph.placement else {
                panic!("{glyph:?} is not upright");
            };
            assert!((actual - y).abs() < 0.001, "{glyph:?} is not at {y}");
            assert_eq!((glyph.pen, glyph.advance), (pen, advance), "{glyph:?}");
        }
    }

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
