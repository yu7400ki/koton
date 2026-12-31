//! Shaping.

use std::ops::{Deref, Range};
use std::sync::{Arc, Mutex, PoisonError};

use harfrust::{
    Buffer, ClusterLevel, Direction, Feature, Font, FontFuncs, ShapeOptions, ShapePlan,
    ShapePlanKey, ShaperFont, shape,
};
use icu_properties::CodePointMapData;
use icu_properties::props::{GeneralCategory, GeneralCategoryGroup};
use read_fonts::TableProvider;
use read_fonts::types::{GlyphId, Tag};

use super::character_class::{
    CharacterClass, classify, is_dash_character, is_invisible, is_japanese_width,
};
use super::glyph_cache::GlyphCache;
use super::measures::is_full_advance;
use super::script::ShapingScript;
use crate::options::WritingMode;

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

/// Vertical origins at the distance of the top side bearing from the ink of each glyph.
struct BearingOrigins {
    /// The font at the default of its axes, when it is at another place of them.
    default_instance: Option<Font>,
    /// The origin of a glyph without ink.
    ascender: i32,
}

impl BearingOrigins {
    /// Returns the origins for `font`, which has vertical metrics, when it has no origins of its
    /// own.
    fn of(font: &Font, ascender: i32) -> Option<Self> {
        let tables = font.tables();
        let has_origins = tables.vorg().is_ok() || tables.glyf().is_ok();
        (!has_origins).then(|| Self {
            default_instance: (!font.normalized_coords().is_empty())
                .then(|| font.instance_builder().build()),
            ascender,
        })
    }

    fn origin(&self, font: &ShaperFont, glyph: GlyphId) -> Option<i32> {
        let tables = font.tables();
        let bearing = i32::from(tables.vmtx().ok()?.side_bearing(glyph)?);
        let stated_change = || {
            let coords = font.normalized_coords();
            Some(tables.vvar().ok()?.tsb_delta(glyph, coords)?.to_i32())
        };
        let (extents, change) = match &self.default_instance {
            None => (font.default_glyph_extents(glyph)?, 0),
            Some(default_instance) => match stated_change() {
                Some(change) => (font.default_glyph_extents(glyph)?, change),
                // The origins of a font that does not tell how the bearings change stay in place.
                None => {
                    let default_font = ShaperFont::new(default_instance);
                    (default_font.default_glyph_extents(glyph)?, 0)
                }
            },
        };
        let has_ink = extents.width != 0 || extents.height != 0;
        has_ink.then_some(extents.y_bearing + bearing + change)
    }
}

impl FontFuncs for BearingOrigins {
    fn glyph_v_origin(&self, font: &ShaperFont, glyph: GlyphId) -> (i32, i32) {
        let y = self.origin(font, glyph).unwrap_or(self.ascender);
        (font.glyph_h_advance(glyph) / 2, y)
    }
}

/// The vertical metrics that take the place of those of a font.
enum VerticalMetrics {
    Cells(VerticalCells),
    BearingOrigins(BearingOrigins),
}

impl VerticalMetrics {
    fn font_funcs(&self) -> &dyn FontFuncs {
        match self {
            Self::Cells(cells) => cells,
            Self::BearingOrigins(origins) => origins,
        }
    }
}

/// The metrics of a font away from the default of its axes. They are slow to compute there, because each one
/// adds up the changes along the axes.
struct VariedMetrics {
    /// The vertical metrics in the place of those of the font.
    vertical: Option<VerticalMetrics>,
    h_advances: GlyphCache,
    v_advances: GlyphCache,
    /// The vertical coordinates of the vertical origins.
    v_origins: GlyphCache,
}

impl VariedMetrics {
    fn new(vertical: Option<VerticalMetrics>) -> Self {
        Self {
            vertical,
            h_advances: GlyphCache::new(),
            v_advances: GlyphCache::new(),
            v_origins: GlyphCache::new(),
        }
    }
}

impl FontFuncs for VariedMetrics {
    fn glyph_h_advance(&self, font: &ShaperFont, glyph: GlyphId) -> i32 {
        self.h_advances
            .get_or_compute(glyph, || font.default_glyph_h_advance(glyph))
    }

    fn glyph_v_advance(&self, font: &ShaperFont, glyph: GlyphId) -> i32 {
        self.v_advances
            .get_or_compute(glyph, || match &self.vertical {
                Some(vertical) => vertical.font_funcs().glyph_v_advance(font, glyph),
                None => font.default_glyph_v_advance(glyph),
            })
    }

    fn glyph_v_origin(&self, font: &ShaperFont, glyph: GlyphId) -> (i32, i32) {
        let y = self.v_origins.get_or_compute(glyph, || {
            let (_, y) = match &self.vertical {
                Some(vertical) => vertical.font_funcs().glyph_v_origin(font, glyph),
                None => font.default_glyph_v_origin(glyph),
            };
            y
        });
        (self.glyph_h_advance(font, glyph) / 2, y)
    }
}

/// The metrics that a font has for shaping.
enum Metrics {
    /// Those of the font, or other vertical ones.
    AtDefault(Option<VerticalMetrics>),
    Varied(VariedMetrics),
}

impl Metrics {
    fn vertical(&self) -> Option<&VerticalMetrics> {
        match self {
            Self::AtDefault(vertical) => vertical.as_ref(),
            Self::Varied(metrics) => metrics.vertical.as_ref(),
        }
    }

    fn font_funcs(&self) -> Option<&dyn FontFuncs> {
        match self {
            Self::AtDefault(vertical) => vertical.as_ref().map(VerticalMetrics::font_funcs),
            Self::Varied(metrics) => Some(metrics),
        }
    }
}

/// A font that reuses the plans of texts with the same properties.
pub(crate) struct ShapingFont {
    font: Font,
    metrics: Metrics,
    plans: Mutex<Vec<Arc<ShapePlan>>>,
}

impl ShapingFont {
    /// `ascender` is the distance from the baseline to the top of the em box in font units.
    pub(super) fn new(font: Font, ascender: f32) -> Self {
        let has_vertical_metrics = font
            .tables()
            .vmtx()
            .is_ok_and(|table| !table.v_metrics().is_empty());
        let ascender = ascender.round() as i32;
        let vertical_metrics = if has_vertical_metrics {
            BearingOrigins::of(&font, ascender).map(VerticalMetrics::BearingOrigins)
        } else {
            Some(VerticalMetrics::Cells(VerticalCells {
                em: i32::from(font.units_per_em()),
                ascender,
            }))
        };
        let metrics = if font.normalized_coords().is_empty() {
            Metrics::AtDefault(vertical_metrics)
        } else {
            Metrics::Varied(VariedMetrics::new(vertical_metrics))
        };
        Self {
            font,
            metrics,
            plans: Mutex::default(),
        }
    }

    pub(super) fn has_vertical_metrics(&self) -> bool {
        !matches!(self.metrics.vertical(), Some(VerticalMetrics::Cells(_)))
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

/// How to shape a text.
#[derive(Debug, Clone, Copy)]
pub(super) struct Shaping {
    pub(super) direction: Direction,
    pub(super) script: ShapingScript,
    /// Whether the font can join characters into one glyph where the text stays readable without it.
    pub(super) has_ligatures: bool,
}

impl Shaping {
    /// Returns the shaping of Japanese characters in `direction`.
    pub(super) fn japanese(direction: Direction) -> Self {
        Self {
            direction,
            script: ShapingScript::Japanese,
            has_ligatures: true,
        }
    }
}

/// Returns the features that keep the glyphs of `text` apart. Those that compose the characters of
/// other scripts stay on.
fn without_ligatures(text: &str) -> impl Iterator<Item = Feature> {
    let optional = [b"liga", b"clig", b"calt"].map(|tag| Feature::new(Tag::new(tag), 0, ..));
    let dashes = text
        .char_indices()
        .filter(|&(_, character)| is_dash_character(character));
    let dashes = dashes.map(|(start, dash)| {
        let end = start + dash.len_utf8();
        let range = start..end + length_of_attached(&text[end..]);
        Feature::new(Tag::new(b"ccmp"), 0, range)
    });
    optional.into_iter().chain(dashes)
}

/// Returns the length of the characters at the start of `text` that share the cluster of the character before
/// them when the buffer has a cluster for each grapheme.
fn length_of_attached(text: &str) -> usize {
    const JOINER: char = '\u{200D}';
    let marks = CodePointMapData::<GeneralCategory>::new();
    let mut follows_joiner = false;
    let end = text.char_indices().find(|&(_, character)| {
        let is_attached = GeneralCategoryGroup::Mark.contains(marks.get(character))
            || matches!(character, JOINER | '\u{1F3FB}'..='\u{1F3FF}' | '\u{FF9E}'..='\u{FF9F}' | '\u{E0020}'..='\u{E007F}');
        let is_joined = std::mem::replace(&mut follows_joiner, character == JOINER);
        !is_attached && !is_joined
    });
    end.map_or(text.len(), |(offset, _)| offset)
}

/// Returns the longest parts of `text` whose characters `is_wanted` returns true for.
fn parts_of(text: &str, is_wanted: impl Fn(char) -> bool) -> Vec<Range<usize>> {
    let mut ranges: Vec<Range<usize>> = Vec::new();
    for (start, character) in text.char_indices() {
        if !is_wanted(character) {
            continue;
        }
        let end = start + character.len_utf8();
        match ranges.last_mut() {
            Some(range) if range.end == start => range.end = end,
            _ => ranges.push(start..end),
        }
    }
    ranges
}

/// Returns the features that keep the glyphs of Japanese text on their full cells.
fn unkerned_japanese(text: &str) -> Vec<Feature> {
    parts_of(text, is_japanese_width)
        .into_iter()
        .map(|range| Feature::new(Tag::new(b"kern"), 0, range))
        .collect()
}

/// Shapes `text` with kerning between Western characters only.
pub(super) fn shape_run(
    font: &ShapingFont,
    text: &str,
    font_size: f32,
    shaping: Shaping,
) -> Vec<RunGlyph> {
    let mut features = unkerned_japanese(text);
    if !shaping.has_ligatures {
        features.extend(without_ligatures(text));
    }
    shape_with_features(font, text, font_size, shaping, &features)
}

/// Shapes `text`, whose characters share one em of a vertical line, in the forms of `script`, and
/// returns its width. Digits have their narrow glyphs.
pub(super) fn shape_group(
    font: &ShapingFont,
    text: &str,
    font_size: f32,
    script: ShapingScript,
) -> (f32, Vec<RunGlyph>) {
    let features = if text.chars().all(|character| character.is_ascii_digit()) {
        vec![Feature::new(Tag::new(b"hwid"), 1, ..)]
    } else {
        Vec::new()
    };
    let shaping = Shaping {
        script,
        ..Shaping::japanese(Direction::LeftToRight)
    };
    let glyphs = shape_with_features(font, text, font_size, shaping, &features);
    (glyphs.iter().map(|glyph| glyph.advance).sum(), glyphs)
}

/// Shapes `text`, whose characters share one em of a vertical line because a decoration puts them there, in
/// the forms of `script`, and returns its width. Digits have their narrow glyphs, and brackets have no
/// blank half.
pub(super) fn shape_combined(
    font: &ShapingFont,
    text: &str,
    font_size: f32,
    script: ShapingScript,
) -> (f32, Vec<RunGlyph>) {
    let digits = parts_of(text, |character| character.is_ascii_digit());
    let mut features = unkerned_japanese(text);
    // The shaper leaves out the character at the end of a range, also of an inclusive one.
    features.extend(digits.into_iter().map(|digits| {
        let Range { start, end } = digits;
        Feature::new(Tag::new(b"hwid"), 1, start..=end)
    }));
    let shaping = Shaping {
        script,
        ..Shaping::japanese(Direction::LeftToRight)
    };
    let mut glyphs = shape_with_features(font, text, font_size, shaping, &features);
    let mut width = 0.0;
    for glyph in &mut glyphs {
        let first = text[glyph.text.clone()].chars().next();
        let class = first.map(|first| classify(first, None, None, WritingMode::VerticalRl));
        let half = glyph.advance / 2.0;
        let (before, after) = match class {
            _ if !is_full_advance(glyph.advance, font_size) => (0.0, 0.0),
            Some(CharacterClass::Opening) => (half, 0.0),
            Some(CharacterClass::Closing) => (0.0, half),
            _ => (0.0, 0.0),
        };
        glyph.x += width - glyph.pen - before;
        glyph.pen = width;
        glyph.advance -= before + after;
        width += glyph.advance;
    }
    (width, glyphs)
}

/// Shapes `text` with `features`.
fn shape_with_features(
    font: &ShapingFont,
    text: &str,
    font_size: f32,
    shaping: Shaping,
    features: &[Feature],
) -> Vec<RunGlyph> {
    let Shaping {
        direction, script, ..
    } = shaping;
    let shaper = ShaperFont::new(font).with_font_funcs(font.metrics.font_funcs());
    let shape_at = |cluster_level| {
        let mut buffer = Buffer::new();
        buffer.set_cluster_level(cluster_level);
        buffer.push_str(text);
        buffer.set_direction(direction);
        buffer.set_script(Some(script.tag()));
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
    fn a_font_away_from_its_default_has_the_metrics_of_its_tables() {
        for data in [
            &include_bytes!("../../../../fixtures/fonts/minimal/variable.ttf")[..],
            include_bytes!("../../../../fixtures/fonts/minimal/no-origins-variable.otf"),
            include_bytes!("../../../../fixtures/fonts/minimal/no-origins-moving.otf"),
        ] {
            let font = crate::font::Font::from_data(data, 0).expect("the font loads");
            assert!(matches!(font.face().metrics, Metrics::AtDefault(_)));
            let default = ShaperFont::new(font.face());
            let mut changes = 0;
            for value in [650.0, 900.0] {
                let tag = *b"wght";
                let font = font
                    .with_variations(&[crate::font::Variation { tag, value }])
                    .expect("the axis is known");
                let cells = VerticalCells {
                    em: 1000,
                    ascender: 700,
                };
                let of_cells =
                    Metrics::Varied(VariedMetrics::new(Some(VerticalMetrics::Cells(cells))));
                for metrics in [&font.face().metrics, &of_cells] {
                    let Metrics::Varied(varied) = metrics else {
                        panic!("the font is not at its default");
                    };
                    let shaper = || ShaperFont::new(font.face());
                    let vertical = varied.vertical.as_ref().map(VerticalMetrics::font_funcs);
                    let expected = shaper().with_font_funcs(vertical);
                    let cached = shaper().with_font_funcs(metrics.font_funcs());
                    let count = font.face().tables().maxp().expect("a table").num_glyphs();
                    for glyph in (0..u32::from(count)).map(GlyphId::new) {
                        let all = |font: &ShaperFont| {
                            let advances =
                                (font.glyph_h_advance(glyph), font.glyph_v_advance(glyph));
                            (advances, font.glyph_v_origin(glyph))
                        };
                        assert_eq!(all(&cached), all(&expected));
                        assert_eq!(all(&cached), all(&expected));
                        changes += usize::from(all(&default) != all(&expected));
                    }
                }
            }
            assert!(changes > 0);
        }
    }

    #[test]
    fn a_mark_without_a_glyph_after_a_dash_is_missing() {
        let data = include_bytes!("../../../../fixtures/fonts/minimal/substituted-box.ttf");
        let font = crate::font::Font::from_data(data, 0).expect("the font loads");
        for marks in [
            "\u{301}",
            "\u{3099}",
            "\u{1F3FB}",
            "\u{FF9E}",
            "\u{200D}\u{1F469}",
        ] {
            for has_ligatures in [true, false] {
                let shaping = Shaping {
                    has_ligatures,
                    ..Shaping::japanese(Direction::LeftToRight)
                };
                let text = format!("—{marks}—");
                let glyphs = shape_run(font.face(), &text, 1.0, shaping);
                let missing: Vec<char> = glyphs
                    .iter()
                    .filter_map(|glyph| glyph.missing.map(|(_, character)| character))
                    .collect();
                // The font has two boxes for a character that can be a part of a ligature.
                let mark = marks.chars().next_back().expect("a mark");
                assert_eq!(
                    missing,
                    vec![mark; if has_ligatures { 2 } else { 1 }],
                    "{text:?}"
                );
            }
        }
    }

    #[test]
    fn shaping_returns_nonzero_glyph_ids_for_kana_and_kanji() {
        let font = test_font();

        for text in ["かなカナ", "吾輩は猫である。"] {
            let glyphs = shape_letters(font.face(), text, 32.0, Direction::LeftToRight);
            assert_eq!(glyphs.len(), text.chars().count());
            for glyph in &glyphs {
                assert_ne!(glyph.glyph_id, 0, "missing glyph for {text}");
            }
        }
    }

    #[test]
    fn shaping_converts_font_units_to_pixels() {
        let font = test_font();

        let small = shape_letters(font.face(), "あい", 32.0, Direction::LeftToRight);
        let large = shape_letters(font.face(), "あい", 64.0, Direction::LeftToRight);
        assert_eq!(small[0].x, 0.0);
        assert_eq!(large[0].x, 0.0);
        assert!((small[1].x - 32.0).abs() < 0.01, "x was {}", small[1].x);
        let ratio = large[1].x / small[1].x;
        assert!((ratio - 2.0).abs() < 0.01, "ratio was {ratio}");
    }

    #[test]
    fn a_character_without_ink_hangs_from_the_ascender_in_a_font_without_origins() {
        let data = include_bytes!("../../../../fixtures/fonts/minimal/no-origins.otf");
        let font = crate::font::Font::from_data(data, 0).expect("the font loads");
        for text in [" ", "\u{3000}"] {
            let glyphs = shape_letters(font.face(), text, 1.0, Direction::TopToBottom);
            assert!((glyphs[0].y - 0.88).abs() < 1e-6, "{glyphs:?}");
        }
    }

    #[test]
    fn japanese_characters_are_not_kerned() {
        for font in test_fonts() {
            for glyph in shape_letters(font.face(), "す、AVトム」。ー", 1.0, Direction::LeftToRight)
                .iter()
                .filter(|glyph| !(6..8).contains(&glyph.text.start))
            {
                assert!((glyph.advance - 1.0).abs() < 1e-3, "{glyph:?}");
            }
        }
    }

    #[test]
    fn western_characters_are_kerned() {
        for font in test_fonts() {
            for text in ["AV", "かAVか", "Aかか、V"] {
                let glyphs = shape_letters(font.face(), text, 1.0, Direction::LeftToRight);
                let advances: f32 = glyphs.iter().map(|glyph| glyph.advance).sum();
                let nominal = text.chars().map(|character| {
                    let glyph = font.face().charmap().map_unicode(character).unwrap();
                    let metrics = font.face().tables().hmtx().unwrap();
                    f32::from(metrics.advance(GlyphId::new(glyph.into())).unwrap()) / 1000.0
                });
                let kerning = advances - nominal.sum::<f32>();
                let is_kerned = text.contains("AV");
                assert_eq!(kerning < -0.01, is_kerned, "{text}: {kerning}");
                assert!(kerning < 1e-4, "{text}: {kerning}");
            }
        }
    }

    #[test]
    fn shaping_does_not_depend_on_earlier_texts() {
        let texts = ["す、AV", "AVす、", "かき", "トムWAVE", "AV", "fi", "ト"];
        let shapes = |font: &ShapingFont, text: &str| -> Vec<(u32, f32)> {
            [Direction::LeftToRight, Direction::TopToBottom]
                .into_iter()
                .flat_map(|direction| shape_letters(font, text, 1.0, direction))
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
        let glyphs = shape_letters(font.face(), "あい", 32.0, Direction::TopToBottom);
        assert_eq!(glyphs.len(), 2);
        assert!(glyphs[1].y > glyphs[0].y);
        let advance = glyphs[1].y - glyphs[0].y;
        assert!((advance - 32.0).abs() < 0.01, "advance was {advance}");
    }
}
