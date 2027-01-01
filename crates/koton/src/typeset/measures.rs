//! The measures of a font and its emphasis mark.

use std::collections::HashSet;

use harfrust::{Direction, ShaperFont};
use icu_properties::CodePointMapData;
use icu_properties::props::VerticalOrientation;
use read_fonts::TableProvider;
use read_fonts::model::glyph::outline::{DrawMemory, DrawOptions};
use read_fonts::types::{GlyphId, Tag};

use super::character_class::{is_comma_or_full_stop, is_small_kana};
use super::dash::{DashForm, DashMeasures};
use super::outline::Bounds;
use super::script::ShapingScript;
use super::shape::{Shaping, ShapingFont, shape_group, shape_run};
use crate::document::Emphasis;
use crate::font::{Font, Substitution};
use crate::options::WritingMode;

/// The ascender and the descender in ems of a font without line metrics.
const DEFAULT_LINE: (f32, f32) = (0.88, -0.12);

/// The part of an em by which a length can differ from one em and still stand for it.
const EM_TOLERANCE: f32 = 0.01;

/// What the layout measures in a font, in font units.
pub(crate) struct Measures {
    substitutions: Vec<Substitution>,
    vert_substituted_glyphs: HashSet<u32>,
    has_vertical_forms: bool,
    character_band: f32,
    character_center: f32,
    emphasis_marks: EmphasisMarks,
    pub(super) dash: DashMeasures,
    /// The widths of the widest groups of characters that stand in one em of a vertical line, with
    /// Japanese forms and with Latin ones.
    widest_groups: [f32; 2],
    /// The height of `H` as a part of the font size.
    capital_height: Option<f32>,
}

impl Measures {
    /// Returns `font` for shaping and its measures.
    pub(crate) fn of(font: harfrust::Font) -> (ShapingFont, Self) {
        let em = f32::from(font.units_per_em());
        let (line, has_line) = line_box(&font);
        let (ascender, descender) = line;
        let face = ShapingFont::new(font, ascender);
        let emphasis_marks = EmphasisMarks::find(&face);
        let has_standard_marks = [emphasis_marks.bullet, emphasis_marks.sesame]
            .into_iter()
            .all(|mark| matches!(mark, EmphasisMark::Glyph { .. }));
        let dash = DashMeasures::of(&face, (ascender + descender) / 2.0);
        let has_vertical_forms = has_vertical_forms(&face);
        let widest_groups = [ShapingScript::Japanese, ShapingScript::LATIN]
            .map(|script| widest_group(&face, script));
        let has_narrow_groups = widest_groups[0] <= em * (1.0 + EM_TOLERANCE);

        let substitutions = [
            (Substitution::EmphasisMark, !has_standard_marks),
            (Substitution::Dash, dash.form.replaces_dashes()),
            (Substitution::LongDash, dash.form == DashForm::JoinedPairs),
            (Substitution::VerticalForms, !has_vertical_forms),
            (Substitution::VerticalMetrics, !face.has_vertical_metrics()),
            (Substitution::LineMetrics, !has_line),
            (Substitution::UprightGroups, !has_narrow_groups),
            (Substitution::PunctuationWidth, !has_full_punctuation(&face)),
        ];
        let measures = Self {
            substitutions: substitutions
                .into_iter()
                .filter_map(|(substitution, applies)| applies.then_some(substitution))
                .collect(),
            vert_substituted_glyphs: collect_vert_substituted_glyphs(&face),
            has_vertical_forms,
            character_band: ascender - descender,
            character_center: (ascender + descender) / 2.0,
            emphasis_marks,
            dash,
            widest_groups,
            capital_height: face
                .ink_of('H')
                .map(|(_, ink)| ink.top / em)
                .filter(|&height| height > 0.0),
        };
        (face, measures)
    }

    pub(crate) fn substitutions(&self) -> &[Substitution] {
        &self.substitutions
    }
}

/// Returns the ascender and the descender, which are one em apart, and whether the font has
/// them.
fn line_box(font: &harfrust::Font) -> ((f32, f32), bool) {
    let em = f32::from(font.units_per_em());
    let metrics = font.metrics();
    let line = metrics.typo_line.or(metrics.hhea_line);
    let line = line.map(|line| (line.ascender.to_f32(), line.descender.to_f32()));
    match line {
        Some((ascender, descender)) if ascender > descender => {
            let height = ascender - descender;
            if (height - em).abs() <= em * EM_TOLERANCE {
                ((ascender, descender), true)
            } else {
                let scale = em / height;
                ((ascender * scale, descender * scale), false)
            }
        }
        _ => ((DEFAULT_LINE.0 * em, DEFAULT_LINE.1 * em), false),
    }
}

fn has_vertical_forms(face: &ShapingFont) -> bool {
    let features = face.tables().gsub().and_then(|table| table.feature_list());
    features.is_ok_and(|features| {
        let mut records = features.feature_records().iter();
        records.any(|record| record.feature_tag() == Tag::new(b"vert"))
    })
}

/// Returns the width in font units of the widest group of characters that stand in one em of a
/// vertical line in the forms of `script`, or 0 when the font has none.
fn widest_group(face: &ShapingFont, script: ShapingScript) -> f32 {
    let numbers = (0..100).map(|number| format!("{number:02}"));
    let marks = ["!!", "!?", "?!", "??"].map(str::to_owned);
    let em = f32::from(face.units_per_em());
    let charmap = face.charmap();
    let has_glyphs = |text: &String| {
        let mut characters = text.chars();
        characters.all(|character| charmap.map_unicode(character).is_some())
    };
    numbers
        .chain(marks)
        .filter(has_glyphs)
        .map(|text| shape_group(face, &text, em, script).0)
        .fold(0.0, f32::max)
}

/// Returns whether the punctuation of the font has the advance of one em.
fn has_full_punctuation(face: &ShapingFont) -> bool {
    let em = f32::from(face.units_per_em());
    let has_full_advance = |text: &&str| {
        [Direction::LeftToRight, Direction::TopToBottom]
            .into_iter()
            .flat_map(|direction| shape_run(face, text, em, Shaping::japanese(direction)))
            .all(|glyph| glyph.glyph_id == 0 || is_full_advance(glyph.advance, em))
    };
    ["、", "。", "「", "」", "・"].iter().all(has_full_advance)
}

/// Returns whether `advance` is that of a full-width character of `font_size`.
pub(super) fn is_full_advance(advance: f32, font_size: f32) -> bool {
    (advance - font_size).abs() < font_size * EM_TOLERANCE
}

/// The sides of the ink of a glyph from its origin, in font units and with `top` above the
/// baseline.
#[derive(Debug, Clone, Copy)]
pub(super) struct Ink {
    pub(super) left: f32,
    pub(super) right: f32,
    pub(super) bottom: f32,
    pub(super) top: f32,
}

impl ShapingFont {
    /// Returns the ink of a glyph, or `None` when it has none.
    pub(super) fn ink(&self, glyph_id: u32) -> Option<Ink> {
        let mut bounds = Bounds::default();
        let outline = self.outline_glyphs().get(GlyphId::new(glyph_id))?;
        outline
            .draw(&DrawOptions::new(), DrawMemory::default(), &mut bounds)
            .ok()?;
        let ([left, bottom], [right, top]) = bounds.sides()?;
        (left < right && bottom < top).then_some(Ink {
            left,
            right,
            bottom,
            top,
        })
    }

    /// Returns the glyph of `character` and its ink, or `None` when it has none.
    pub(super) fn ink_of(&self, character: char) -> Option<(u32, Ink)> {
        let glyph = self.charmap().map_unicode(character)?.to_u32();
        Some((glyph, self.ink(glyph)?))
    }
}

impl Font {
    pub(super) fn font_scale(&self, font_size: f32) -> f32 {
        font_size / f32::from(self.face().units_per_em())
    }

    pub(crate) fn character_band(&self, font_size: f32) -> f32 {
        self.measures().character_band * self.font_scale(font_size)
    }

    pub(super) fn character_center(&self, font_size: f32) -> f32 {
        self.measures().character_center * self.font_scale(font_size)
    }

    pub(crate) fn character_ascent(&self, font_size: f32) -> f32 {
        self.character_center(font_size) + self.character_band(font_size) / 2.0
    }

    pub(crate) fn annotation_font_size(font_size: f32) -> f32 {
        font_size / 2.0
    }

    pub(crate) fn annotation_extent(&self, font_size: f32) -> f32 {
        self.character_band(Self::annotation_font_size(font_size))
    }

    pub(crate) fn annotation_band(&self, font_size: f32) -> f32 {
        2.0 * self.annotation_extent(font_size)
    }

    pub(super) fn emphasis_mark(&self, emphasis: Emphasis, mode: WritingMode) -> EmphasisMark {
        let kind = match (emphasis, mode) {
            (Emphasis::Standard, WritingMode::VerticalRl) => Emphasis::Sesame,
            _ => emphasis,
        };
        match (emphasis, self.measures().emphasis_marks.of(kind)) {
            (Emphasis::Standard, EmphasisMark::Dot { .. }) => EmphasisMark::Dot {
                diameter: STANDARD_DOT_DIAMETER,
            },
            (_, mark) => mark,
        }
    }

    /// Returns the size as a multiple of the font size, which is `scale` for others, of a group of
    /// characters in the forms of `script` that is wider than one em.
    pub(super) fn group_scale(&self, scale: f32, script: ShapingScript) -> f32 {
        let em = f32::from(self.face().units_per_em());
        let [japanese, latin] = self.measures().widest_groups;
        let widest = if script == ShapingScript::Japanese {
            japanese
        } else {
            latin
        };
        if scale * widest <= em * (1.0 + EM_TOLERANCE) {
            scale
        } else {
            em / widest
        }
    }

    /// Returns the height of `H` as a part of the font size, or `None` when the font lacks it.
    pub(super) fn capital_height(&self) -> Option<f32> {
        self.measures().capital_height
    }

    /// Returns whether `character` has the advance of one em in a horizontal line.
    pub(super) fn is_full_width(&self, character: char) -> bool {
        let em = f32::from(self.face().units_per_em());
        let glyph = self.face().charmap().map_unicode(character);
        glyph.is_some_and(|glyph| {
            let advance = ShaperFont::new(self.face()).default_glyph_h_advance(glyph);
            is_full_advance(advance as f32, em)
        })
    }

    /// Returns whether the font has another glyph for `character` in vertical lines.
    pub(super) fn has_vertical_form(&self, character: char) -> bool {
        let glyph = self.face().charmap().map_unicode(character);
        glyph.is_some_and(|glyph| {
            let substituted = &self.measures().vert_substituted_glyphs;
            substituted.contains(&glyph.to_u32())
        })
    }

    /// Returns the start and the end of the ink of a glyph in a horizontal line,
    /// relative to its origin.
    pub(super) fn horizontal_ink(&self, glyph_id: u32, font_size: f32) -> Option<(f32, f32)> {
        let ink = self.face().ink(glyph_id)?;
        let scale = self.font_scale(font_size);
        Some((ink.left * scale, ink.right * scale))
    }

    /// Returns the distance to move the glyph of `character` by, whose origin is at `origin` from
    /// the center of the start of its cell in a vertical line, when the font has no vertical
    /// forms.
    pub(super) fn vertical_form_shift(
        &self,
        character: char,
        glyph_id: u32,
        (x, y): (f32, f32),
        font_size: f32,
    ) -> (f32, f32) {
        let nominal = self.face().charmap().map_unicode(character);
        // Shaping replaces a character by its vertical presentation form when the font has one.
        let is_substituted = nominal.is_none_or(|nominal| nominal.to_u32() != glyph_id);
        if self.measures().has_vertical_forms || is_substituted {
            return (0.0, 0.0);
        }
        if is_small_kana(character) {
            let distance = SMALL_KANA_SHIFT * font_size;
            return (distance, -distance);
        }
        if !is_comma_or_full_stop(character) {
            return (0.0, 0.0);
        }
        let Some(ink) = self.face().ink(glyph_id) else {
            return (0.0, 0.0);
        };
        // The margins at the left and the bottom become those at the right and the top.
        let scale = self.font_scale(font_size);
        let descender = self.character_center(font_size) - self.character_band(font_size) / 2.0;
        let right = font_size / 2.0 - ink.left * scale;
        let top = ink.bottom * scale - descender;
        (right - (x + ink.right * scale), top - (y - ink.top * scale))
    }
}

/// The part of an em by which small kana move up and to the right in a vertical line.
const SMALL_KANA_SHIFT: f32 = 0.1;

/// The diameter in ems of the usual mark of a writing mode in a font without a glyph for it.
const STANDARD_DOT_DIAMETER: f32 = 0.22;

/// The marks of a font for each kind of emphasis.
#[derive(Debug)]
struct EmphasisMarks {
    sesame: EmphasisMark,
    white_sesame: EmphasisMark,
    bullet: EmphasisMark,
    white_bullet: EmphasisMark,
    black_circle: EmphasisMark,
    white_circle: EmphasisMark,
    bullseye: EmphasisMark,
    fisheye: EmphasisMark,
    black_triangle: EmphasisMark,
    white_triangle: EmphasisMark,
}

impl EmphasisMarks {
    /// Finds the marks, whose inks have the same sizes in every font.
    fn find(face: &ShapingFont) -> Self {
        let mark = |character, extent| EmphasisMark::find(face, character, extent);
        Self {
            sesame: mark('﹅', 0.25),
            white_sesame: mark('﹆', 0.25),
            bullet: mark('•', 0.22),
            white_bullet: mark('◦', 0.22),
            black_circle: mark('●', 0.3),
            white_circle: mark('○', 0.3),
            bullseye: mark('◎', 0.3),
            fisheye: mark('◉', 0.3),
            black_triangle: mark('▲', 0.3),
            white_triangle: mark('△', 0.3),
        }
    }

    /// Returns the mark of `kind`. The standard one is that of horizontal lines.
    fn of(&self, kind: Emphasis) -> EmphasisMark {
        match kind {
            Emphasis::Standard | Emphasis::Bullet => self.bullet,
            Emphasis::Sesame => self.sesame,
            Emphasis::WhiteSesame => self.white_sesame,
            Emphasis::WhiteBullet => self.white_bullet,
            Emphasis::BlackCircle => self.black_circle,
            Emphasis::WhiteCircle => self.white_circle,
            Emphasis::Bullseye => self.bullseye,
            Emphasis::Fisheye => self.fisheye,
            Emphasis::BlackTriangle => self.black_triangle,
            Emphasis::WhiteTriangle => self.white_triangle,
        }
    }
}

/// What marks a character with emphasis.
#[derive(Debug, Clone, Copy)]
pub(super) enum EmphasisMark {
    Glyph {
        glyph_id: u32,
        /// The center of the ink in font units.
        center: (f32, f32),
        /// The size of the glyph as a part of the font size of the characters.
        scale: f32,
    },
    /// An ellipse in place of a glyph. The diameter is in ems of the characters.
    Dot { diameter: f32 },
}

impl EmphasisMark {
    /// Finds the mark that looks like `character`. `extent` is the length in ems of the longer side of its
    /// ink.
    fn find(face: &ShapingFont, character: char, extent: f32) -> Self {
        // A hollow mark stays hollow in a font without its glyph.
        let is_hollow = matches!(character, '﹆' | '◦' | '△' | '◎');
        let found = face
            .ink_of(character)
            .or_else(|| is_hollow.then(|| face.ink_of('○')).flatten());
        let Some((glyph_id, ink)) = found else {
            return Self::Dot { diameter: extent };
        };
        let (width, height) = (ink.right - ink.left, ink.top - ink.bottom);
        Self::Glyph {
            glyph_id,
            center: (ink.left + width / 2.0, ink.top - height / 2.0),
            scale: extent * f32::from(face.units_per_em()) / width.max(height),
        }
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
            let vertical = shape_run(face, text, 1.0, Shaping::japanese(Direction::TopToBottom));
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
