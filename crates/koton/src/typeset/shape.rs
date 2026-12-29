//! Shaping.

use std::ops::{Deref, Range};
use std::sync::{Arc, Mutex, PoisonError};

use harfrust::{
    Buffer, ClusterLevel, Direction, Feature, Font, FontFuncs, ShapeOptions, ShapePlan,
    ShapePlanKey, ShaperFont, shape,
};
use read_fonts::TableProvider;
use read_fonts::types::{GlyphId, Tag};

use super::character_class::{is_invisible, is_japanese_width};

/// The number of plans that a font keeps.
const PLAN_LIMIT: usize = 16;

/// Vertical metrics that give every glyph one em and put its em box there.
struct VerticalCells {
    em: i32,
    ascender: i32,
}

impl FontFuncs for VerticalCells {
    fn glyph_v_advance(&self, _: &ShaperFont, _: GlyphId) -> i32 {
        -self.em
    }

    fn glyph_v_origin(&self, font: &ShaperFont, glyph: GlyphId) -> (i32, i32) {
        (font.glyph_h_advance(glyph) / 2, self.ascender)
    }
}

/// A font that reuses the plans of texts with the same properties.
pub(crate) struct ShapingFont {
    font: Font,
    /// The metrics of a font that has no vertical ones.
    vertical_cells: Option<VerticalCells>,
    plans: Mutex<Vec<Arc<ShapePlan>>>,
}

impl ShapingFont {
    /// `ascender` is the distance from the baseline to the top of the em box in font units.
    pub(super) fn new(font: Font, ascender: f32) -> Self {
        let has_vertical_metrics = font
            .tables()
            .vmtx()
            .is_ok_and(|table| !table.v_metrics().is_empty());
        let vertical_cells = (!has_vertical_metrics).then(|| VerticalCells {
            em: i32::from(font.units_per_em()),
            ascender: ascender.round() as i32,
        });
        Self {
            font,
            vertical_cells,
            plans: Mutex::default(),
        }
    }

    pub(super) fn has_vertical_metrics(&self) -> bool {
        self.vertical_cells.is_none()
    }

    /// Returns whether the font has a glyph for `character`.
    pub(crate) fn has_glyph(&self, character: char) -> bool {
        self.charmap().map_unicode(character).is_some()
    }

    /// Returns a plan for `buffer`, whose segment properties are set.
    fn plan(&self, buffer: &Buffer, features: &[Feature]) -> Arc<ShapePlan> {
        let (script, direction) = (buffer.script(), buffer.direction());
        let language = buffer.language();
        let key = ShapePlanKey::new(&self.font, script, direction)
            .language(language)
            .features(features);
        let mut plans = self.plans.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(plan) = plans.iter().find(|plan| key.matches(plan)) {
            return Arc::clone(plan);
        }
        let plan = Arc::new(ShapePlan::new(
            &self.font, direction, script, language, features,
        ));
        if plans.len() == PLAN_LIMIT {
            plans.remove(0);
        }
        plans.push(Arc::clone(&plan));
        plan
    }
}

impl Deref for ShapingFont {
    type Target = Font;

    fn deref(&self) -> &Font {
        &self.font
    }
}

/// A glyph of a text that is shaped in one direction, with `y` downward.
#[derive(Debug, Clone)]
pub(super) struct RunGlyph {
    pub(super) glyph_id: u32,
    pub(super) x: f32,
    pub(super) y: f32,
    pub(super) advance: f32,
    /// The bytes that the glyph stands for. Only the first drawn one of the glyphs that stand for
    /// the same characters has them, and the others have an empty range at their start.
    pub(super) text: Range<usize>,
    /// Whether the glyph takes its space without being drawn.
    pub(super) is_hidden: bool,
    /// The visible character that the font has no glyph for, and its offset, when the glyph is the
    /// box for it.
    pub(super) missing: Option<(usize, char)>,
    /// The distance in the direction of the text at which the space of the glyph starts.
    pub(super) pen: f32,
}

/// Returns the features that keep the glyphs of Japanese text on their full cells.
fn unkerned_japanese(text: &str) -> Vec<Feature> {
    let mut ranges: Vec<Range<usize>> = Vec::new();
    for (start, character) in text.char_indices() {
        if !is_japanese_width(character) {
            continue;
        }
        let end = start + character.len_utf8();
        match ranges.last_mut() {
            Some(range) if range.end == start => range.end = end,
            _ => ranges.push(start..end),
        }
    }
    ranges
        .into_iter()
        .map(|range| Feature::new(Tag::new(b"kern"), 0, range))
        .collect()
}

/// Shapes `text` with kerning between Western characters only.
pub(super) fn shape_with_direction(
    font: &ShapingFont,
    text: &str,
    font_size: f32,
    direction: Direction,
) -> Vec<RunGlyph> {
    shape_with_features(font, text, font_size, direction, &unkerned_japanese(text))
}

/// Shapes `text`, whose characters share one em of a vertical line, and returns its width. Digits
/// have their narrow glyphs.
pub(super) fn shape_group(font: &ShapingFont, text: &str, font_size: f32) -> (f32, Vec<RunGlyph>) {
    let features = if text.chars().all(|character| character.is_ascii_digit()) {
        vec![Feature::new(Tag::new(b"hwid"), 1, ..)]
    } else {
        Vec::new()
    };
    let glyphs = shape_with_features(font, text, font_size, Direction::LeftToRight, &features);
    (glyphs.iter().map(|glyph| glyph.advance).sum(), glyphs)
}

/// Shapes `text` with `features`.
fn shape_with_features(
    font: &ShapingFont,
    text: &str,
    font_size: f32,
    direction: Direction,
    features: &[Feature],
) -> Vec<RunGlyph> {
    let vertical_cells = font.vertical_cells.as_ref();
    let shaper =
        ShaperFont::new(font).with_font_funcs(vertical_cells.map(|cells| cells as &dyn FontFuncs));
    let shape_at = |cluster_level| {
        let mut buffer = Buffer::new();
        buffer.set_cluster_level(cluster_level);
        buffer.push_str(text);
        buffer.set_direction(direction);
        buffer.guess_segment_properties();
        let plan = font.plan(&buffer, features);
        let options = ShapeOptions::new().plan(Some(&plan)).features(features);
        let result = shape(&shaper, &mut buffer, options);
        // A new buffer and a plan for its properties leave no way to fail.
        debug_assert!(result.is_ok(), "{result:?}");
        buffer
    };
    let buffer = shape_at(ClusterLevel::MonotoneGraphemes);
    let has_missing = buffer.glyph_infos().iter().any(|info| info.glyph_id == 0);
    // The glyphs of a grapheme share a cluster, which does not tell which of its characters one
    // stands for. The other level has the same glyphs with a cluster for each character.
    let characters = has_missing.then(|| shape_at(ClusterLevel::Characters));
    let glyph_ids = |buffer: &Buffer| -> Vec<u32> {
        let infos = buffer.glyph_infos().iter();
        infos.map(|info| info.glyph_id).collect()
    };
    debug_assert!(
        characters
            .as_ref()
            .is_none_or(|characters| glyph_ids(characters) == glyph_ids(&buffer))
    );
    // Returns the character that the glyph at `index` is the box for, and its offset.
    let boxed_character = |index: usize| {
        let info = characters.as_ref()?.glyph_infos().get(index)?;
        let offset = info.cluster as usize;
        let character = text.get(offset..)?.chars().next()?;
        (info.glyph_id == 0).then_some((offset, character))
    };

    let units_per_em = f32::from(font.units_per_em());
    let unit_scale = font_size / units_per_em;
    let horizontal = matches!(direction, Direction::LeftToRight | Direction::RightToLeft);
    let mut pen = 0.0_f32;
    let mut glyphs = Vec::with_capacity(buffer.len());
    let shaped = buffer.glyph_infos().iter().zip(buffer.glyph_positions());
    for (index, (info, position)) in shaped.enumerate() {
        let (x, y, advance) = if horizontal {
            let advance = position.x_advance as f32 * unit_scale;
            (
                pen + position.x_offset as f32 * unit_scale,
                -position.y_offset as f32 * unit_scale,
                advance,
            )
        } else {
            let advance = -position.y_advance as f32 * unit_scale;
            (
                position.x_offset as f32 * unit_scale,
                pen - position.y_offset as f32 * unit_scale,
                advance,
            )
        };
        let boxed = boxed_character(index);
        let is_hidden = boxed.is_some_and(|(_, character)| is_invisible(character));
        glyphs.push(RunGlyph {
            glyph_id: info.glyph_id,
            x,
            y,
            advance,
            text: info.cluster as usize..info.cluster as usize,
            is_hidden,
            missing: boxed.filter(|&(_, character)| !is_hidden && !font.has_glyph(character)),
            pen,
        });
        pen += advance;
    }
    let mut end = text.len();
    let same_text = |a: &RunGlyph, b: &RunGlyph| a.text == b.text;
    for glyphs in glyphs.chunk_by_mut(same_text).rev() {
        let first_drawn = glyphs.iter().position(|glyph| !glyph.is_hidden);
        let first = &mut glyphs[first_drawn.unwrap_or(0)];
        first.text.end = end;
        end = first.text.start;
    }
    glyphs
}

#[cfg(test)]
mod tests {
    use super::super::test_support::*;
    use super::*;

    #[test]
    fn shaping_returns_nonzero_glyph_ids_for_kana_and_kanji() {
        let font = test_font();

        for text in ["かなカナ", "吾輩は猫である。"] {
            let glyphs = shape_with_direction(font.face(), text, 32.0, Direction::LeftToRight);
            assert_eq!(glyphs.len(), text.chars().count());
            for glyph in &glyphs {
                assert_ne!(glyph.glyph_id, 0, "missing glyph for {text}");
            }
        }
    }

    #[test]
    fn shaping_converts_font_units_to_pixels() {
        let font = test_font();

        let small = shape_with_direction(font.face(), "あい", 32.0, Direction::LeftToRight);
        let large = shape_with_direction(font.face(), "あい", 64.0, Direction::LeftToRight);
        assert_eq!(small[0].x, 0.0);
        assert_eq!(large[0].x, 0.0);
        assert!((small[1].x - 32.0).abs() < 0.01, "x was {}", small[1].x);
        let ratio = large[1].x / small[1].x;
        assert!((ratio - 2.0).abs() < 0.01, "ratio was {ratio}");
    }

    #[test]
    fn japanese_characters_are_not_kerned() {
        for font in test_fonts() {
            for glyph in
                shape_with_direction(font.face(), "す、AVトム」。ー", 1.0, Direction::LeftToRight)
                    .iter()
                    .filter(|glyph| !(6..8).contains(&glyph.text.start))
            {
                assert!((glyph.advance - 1.0).abs() < 1e-3, "{glyph:?}");
            }
        }
    }

    #[test]
    fn shaping_does_not_depend_on_earlier_texts() {
        let texts = ["す、AV", "AVす、", "かき", "トムWAVE", "AV", "fi", "ト"];
        let shapes = |font: &ShapingFont, text: &str| -> Vec<(u32, f32)> {
            [Direction::LeftToRight, Direction::TopToBottom]
                .into_iter()
                .flat_map(|direction| shape_with_direction(font, text, 1.0, direction))
                .map(|glyph| (glyph.glyph_id, glyph.advance))
                .collect()
        };
        let used = test_font();
        for text in texts.iter().chain(texts.iter().rev()) {
            assert_eq!(
                shapes(used.face(), text),
                shapes(test_font().face(), text),
                "{text}"
            );
        }
    }

    #[test]
    fn vertical_shaping_advances_downward_in_screen_coordinates() {
        let font = test_font();
        let glyphs = shape_with_direction(font.face(), "あい", 32.0, Direction::TopToBottom);
        assert_eq!(glyphs.len(), 2);
        assert!(glyphs[1].y > glyphs[0].y);
        let advance = glyphs[1].y - glyphs[0].y;
        assert!((advance - 32.0).abs() < 0.01, "advance was {advance}");
    }
}
