//! The glyphs of Japanese dashes and the rectangles in place of them.

use harfrust::Direction;

use super::measures::Ink;
use super::orientation::{ShapedGlyph, place_run};
use super::script::ShapingScript;
use super::shape::{Shaping, ShapingFont, shape_run};
use super::style::TextStyle;
use crate::options::WritingMode;

/// The character whose glyphs draw every Japanese dash.
///
/// The Noto CJK fonts give it the width of one em and join two of them into one
/// glyph, unlike U+2014. It takes as many bytes as the other characters of a dash.
const DASH: char = '\u{2015}';

const EM_DASH: char = '\u{2014}';

/// The bar whose ink fills its em box from side to side.
const BAR: char = '\u{2500}';

/// The part of an em by which the bars of a dash overlap. Bars that only touch
/// leave a pale pixel between them.
const BAR_OVERLAP: f32 = 0.03;

/// The part of an em that ink can be away from a side of the em box and still reach it.
const SIDE_TOLERANCE: f32 = 0.02;

/// The part of an em by which the lines of two glyphs can differ and still look like one.
const LINE_TOLERANCE: f32 = 0.01;

/// The thickness in ems of a dash in a font without a glyph for one.
const DEFAULT_THICKNESS: f32 = 0.04;

/// How a font draws a dash of two ems or more as one line.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum DashForm {
    /// A glyph of two ems, which bars lengthen.
    Joined,
    /// A glyph of two ems, and a rectangle for a longer dash.
    JoinedPairs,
    /// The glyph of [`DASH`] for each em.
    Dashes,
    /// The glyph of [`BAR`] for each em.
    Bars,
    Rectangle,
}

impl DashForm {
    /// Returns whether something else stands in for the glyphs of dashes.
    pub(super) fn replaces_dashes(self) -> bool {
        matches!(self, Self::Bars | Self::Rectangle)
    }
}

/// The dashes of a font.
pub(super) struct DashMeasures {
    pub(super) form: DashForm,
    /// The character whose glyph draws a dash of one em.
    single: Option<char>,
    /// The bottom and the top of the line of a dash in font units.
    line: (f32, f32),
}

impl DashMeasures {
    /// `center` is the center of a horizontal line above the baseline.
    pub(super) fn of(face: &ShapingFont, center: f32) -> Self {
        let em = f32::from(face.units_per_em());
        let ink = |character| face.ink_of(character).map(|(_, ink)| ink);
        let fills_em =
            |ink: &Ink| ink.left <= em * SIDE_TOLERANCE && ink.right >= em * (1.0 - SIDE_TOLERANCE);
        let (dash, bar) = (ink(DASH), ink(BAR).filter(fills_em));
        let continues_dash = |bar: &Ink| {
            dash.is_some_and(|dash| {
                let thickness = (bar.top - bar.bottom) - (dash.top - dash.bottom);
                let place = (bar.top + bar.bottom) / 2.0 - (dash.top + dash.bottom) / 2.0;
                thickness.abs().max(place.abs()) <= em * LINE_TOLERANCE
            })
        };
        let form = if joins_dashes(face) {
            if bar.as_ref().is_some_and(continues_dash) {
                DashForm::Joined
            } else {
                DashForm::JoinedPairs
            }
        } else if dash.as_ref().is_some_and(fills_em) {
            DashForm::Dashes
        } else if bar.is_some() {
            DashForm::Bars
        } else {
            DashForm::Rectangle
        };
        let half = DEFAULT_THICKNESS * em / 2.0;
        Self {
            form,
            single: [DASH, EM_DASH, BAR]
                .into_iter()
                .find(|&character| ink(character).is_some()),
            line: dash
                .or_else(|| ink(EM_DASH))
                .map_or((center - half, center + half), |ink| (ink.bottom, ink.top)),
        }
    }
}

/// Returns whether one glyph draws two of [`DASH`].
fn joins_dashes(face: &ShapingFont) -> bool {
    let text = String::from_iter([DASH; 2]);
    let glyphs = shape_run(face, &text, 1.0, Shaping::japanese(Direction::LeftToRight));
    matches!(&glyphs[..], [glyph] if glyph.glyph_id != 0 && face.ink(glyph.glyph_id).is_some())
}

/// What draws a Japanese dash of any length as one line.
pub(super) struct DashGlyphs {
    /// The index of the font in those of the layout.
    pub(super) font: usize,
    pub(super) font_size: f32,
    /// The sides of the line of the dash across the text line, from the origin of the text line.
    pub(super) sides: (f32, f32),
    form: DashForm,
    single: Option<Vec<ShapedGlyph>>,
    /// The glyphs for two ems of [`DashForm::Joined`], and for one em of the other forms.
    first: Vec<ShapedGlyph>,
    /// A bar without margins that lengthens a dash of two ems, relative to the
    /// start of the third em.
    extension: Vec<ShapedGlyph>,
}

/// What to draw for one em of a dash.
pub(super) enum DashPart<'a> {
    /// Glyphs, after moving them by a distance along the line.
    Glyphs(&'a [ShapedGlyph], f32),
    /// A rectangle for the whole dash.
    Rectangle,
    Nothing,
}

impl DashGlyphs {
    /// Shapes the dashes of text with `style`, which are in the font of its body.
    pub(super) fn shape(style: TextStyle<'_>) -> Self {
        // A ligature can draw a dash of any length, which is a part of the line for each em.
        let style = TextStyle {
            has_ligatures: true,
            ..style
        };
        let font_size = style.font_size;
        let body = style.fonts.body();
        let font = style.fonts.font(body.index);
        let shape = |text: &[char]| {
            place_run(
                style,
                body,
                &String::from_iter(text),
                ShapingScript::Japanese,
                true,
            )
        };
        let DashMeasures { form, single, .. } = font.measures().dash;
        let single = single.map(|character| {
            let (extent, mut glyphs) = shape(&[character]);
            if character != DASH {
                shift(&mut glyphs, style.mode, (font_size - extent) / 2.0);
            }
            glyphs
        });
        let first = match form {
            DashForm::Joined | DashForm::JoinedPairs => shape(&[DASH; 2]).1,
            DashForm::Dashes => shape(&[DASH]).1,
            DashForm::Bars => shape(&[BAR]).1,
            DashForm::Rectangle => Vec::new(),
        };
        let mut extension = Vec::new();
        if form == DashForm::Joined {
            extension = shape(&[BAR]).1;
            let ink = |glyphs: &[ShapedGlyph]| {
                glyphs
                    .last()
                    .and_then(|glyph| font.horizontal_ink(glyph.glyph_id, font_size))
                    .unwrap_or((0.0, 0.0))
            };
            let first_pen = first.last().map_or(0.0, |glyph| glyph.pen);
            let distance = first_pen + ink(&first).1 - 2.0 * font_size - ink(&extension).0;
            shift(&mut extension, style.mode, distance);
        }
        Self {
            font: body.index,
            font_size,
            sides: style.dash_sides(),
            form,
            single,
            first,
            extension,
        }
    }

    /// Returns what to draw at the start of the em at `index` in a dash that is `length` ems
    /// long.
    pub(super) fn at(&self, index: usize, length: usize) -> DashPart<'_> {
        let overlap = |count: usize| -BAR_OVERLAP * self.font_size * count as f32;
        let rectangle = if index == 0 {
            DashPart::Rectangle
        } else {
            DashPart::Nothing
        };
        if length == 1 {
            return match &self.single {
                Some(single) => DashPart::Glyphs(single, 0.0),
                None => rectangle,
            };
        }
        match self.form {
            DashForm::Rectangle => rectangle,
            DashForm::JoinedPairs if length > 2 => rectangle,
            DashForm::Joined | DashForm::JoinedPairs => match index {
                0 => DashPart::Glyphs(&self.first, 0.0),
                1 => DashPart::Nothing,
                _ => DashPart::Glyphs(&self.extension, overlap(index - 1)),
            },
            DashForm::Dashes | DashForm::Bars => DashPart::Glyphs(&self.first, overlap(index)),
        }
    }
}

fn shift(glyphs: &mut [ShapedGlyph], mode: WritingMode, distance: f32) {
    let (dx, dy) = mode.advance(distance);
    for glyph in glyphs {
        glyph.placement = glyph.placement.shifted(dx, dy);
    }
}

impl TextStyle<'_> {
    /// Returns the sides of the line of a dash across the text line, from the origin of the text
    /// line.
    fn dash_sides(self) -> (f32, f32) {
        let font_size = self.font_size;
        let font = self.fonts.font(self.fonts.body().index);
        let scale = font.font_scale(font_size);
        let (bottom, top) = font.measures().dash.line;
        let center = font.character_center(font_size);
        match self.mode {
            WritingMode::HorizontalTb => {
                let shift = center - self.font.character_center(font_size);
                (shift - top * scale, shift - bottom * scale)
            }
            WritingMode::VerticalRl => (bottom * scale - center, top * scale - center),
        }
    }
}
