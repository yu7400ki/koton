use std::fmt;
use std::sync::Arc;

use harfrust::Tag;
use read_fonts::TableProvider;

use crate::typeset::{Measures, ShapingFont};

/// The bytes of a font file.
#[derive(Clone)]
pub struct FontData(Arc<dyn AsRef<[u8]> + Send + Sync>);

impl fmt::Debug for FontData {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("FontData")
            .field("len", &self.as_bytes().len())
            .finish()
    }
}

impl FontData {
    fn as_bytes(&self) -> &[u8] {
        (*self.0).as_ref()
    }
}

impl From<Vec<u8>> for FontData {
    fn from(data: Vec<u8>) -> Self {
        Self(Arc::new(data))
    }
}

impl From<&'static [u8]> for FontData {
    fn from(data: &'static [u8]) -> Self {
        Self(Arc::new(data))
    }
}

impl<const N: usize> From<&'static [u8; N]> for FontData {
    fn from(data: &'static [u8; N]) -> Self {
        Self::from(data.as_slice())
    }
}

impl From<Arc<dyn AsRef<[u8]> + Send + Sync>> for FontData {
    fn from(data: Arc<dyn AsRef<[u8]> + Send + Sync>) -> Self {
        Self(data)
    }
}

/// A font to lay text out with. A clone shares the data.
#[derive(Clone)]
pub struct Font(Arc<FontInner>);

struct FontInner {
    data: FontData,
    index: u32,
    /// The clamped values of the given axes, in the order of the axes.
    variations: Vec<Variation>,
    /// One value for each axis.
    normalized_coords: Vec<i16>,
    face: ShapingFont,
    measures: Measures,
}

impl fmt::Debug for Font {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Font")
            .field("data", &self.0.data)
            .field("index", &self.0.index)
            .field("variations", &self.0.variations)
            .finish()
    }
}

impl Font {
    /// Reads the font at `index` of a collection. The index of a file with one font is 0.
    pub fn from_data(data: impl Into<FontData>, index: u32) -> Result<Self, FontError> {
        let data = data.into();
        let face =
            harfrust::Font::new(data.0.clone(), index).ok_or(FontError::Unreadable { index })?;
        check_tables(&face)?;
        if face.units_per_em() == 0 || face.num_glyphs() == 0 {
            return Err(FontError::Unreadable { index });
        }
        Ok(Self::new(data, index, Vec::new(), face))
    }

    /// Returns the font at `variations` of its axes. The axes that are not given are at their default.
    /// A value outside the range of its axis stands for the nearest one in it.
    pub fn with_variations(&self, variations: &[Variation]) -> Result<Self, FontError> {
        let axes = self.axes();
        for &Variation { tag, value } in variations {
            if !axes.iter().any(|axis| axis.tag == tag) {
                return Err(FontError::UnknownAxis { tag });
            }
            if !value.is_finite() {
                return Err(FontError::InvalidAxisValue { tag });
            }
        }
        let settings = variations
            .iter()
            .map(|variation| (Tag::new(&variation.tag), variation.value));
        let face = &self.0.face;
        let variations = face
            .axes()
            .filter(settings.clone())
            .map(|variation| Variation {
                tag: variation.tag.to_be_bytes(),
                value: variation.value,
            })
            .collect();
        let face = face.instance_builder().variations(settings).build();
        Ok(Self::new(
            self.0.data.clone(),
            self.0.index,
            variations,
            face,
        ))
    }

    fn new(data: FontData, index: u32, variations: Vec<Variation>, face: harfrust::Font) -> Self {
        let mut normalized_coords: Vec<i16> = face
            .normalized_coords()
            .iter()
            .map(|coord| coord.to_bits())
            .collect();
        // A font at the default of all axes has no coordinates.
        normalized_coords.resize(face.axes().iter().count(), 0);
        let (face, measures) = Measures::of(face);
        Self(Arc::new(FontInner {
            data,
            index,
            variations,
            normalized_coords,
            face,
            measures,
        }))
    }

    pub(crate) fn face(&self) -> &ShapingFont {
        &self.0.face
    }

    pub(crate) fn measures(&self) -> &Measures {
        &self.0.measures
    }

    /// Returns the bytes that the font was read from.
    #[must_use]
    pub fn data(&self) -> &[u8] {
        self.0.data.as_bytes()
    }

    /// Returns the index of the font in its collection.
    #[must_use]
    pub fn index(&self) -> u32 {
        self.0.index
    }

    /// Returns the axes of a variable font. Another font has none.
    #[must_use]
    pub fn axes(&self) -> Vec<Axis> {
        let axes = self.0.face.axes();
        axes.iter()
            .map(|axis| Axis {
                tag: axis.tag().to_be_bytes(),
                min: axis.min_value(),
                default: axis.default_value(),
                max: axis.max_value(),
            })
            .collect()
    }

    /// Returns the values that were given to [`Font::with_variations`], within the ranges of their
    /// axes.
    #[must_use]
    pub fn variations(&self) -> &[Variation] {
        &self.0.variations
    }

    /// Returns the variations as F2Dot14 numbers in the order of [`Font::axes`].
    #[must_use]
    pub fn normalized_coords(&self) -> &[i16] {
        &self.0.normalized_coords
    }

    /// Returns whether the font has a glyph for `character`.
    #[must_use]
    pub fn has_glyph(&self, character: char) -> bool {
        self.0.face.has_glyph(character)
    }

    /// Returns what the layout does in place of the glyphs and values that the font lacks.
    #[must_use]
    pub fn substitutions(&self) -> &[Substitution] {
        self.0.measures.substitutions()
    }
}

/// Returns an error for the first table that the layout needs and `face` does not have.
fn check_tables(face: &harfrust::Font) -> Result<(), FontError> {
    let tables = face.tables();
    let has_outlines = tables.glyf().is_ok() || tables.cff().is_ok() || tables.cff2().is_ok();
    for (tag, exists) in [
        (b"cmap", tables.cmap().is_ok()),
        (b"head", tables.head().is_ok()),
        (b"hhea", tables.hhea().is_ok()),
        (b"maxp", tables.maxp().is_ok()),
        (b"hmtx", tables.hmtx().is_ok()),
        (b"glyf", has_outlines),
    ] {
        if !exists {
            return Err(FontError::MissingTable { tag: *tag });
        }
    }
    Ok(())
}

/// A value of an axis of a variable font.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Variation {
    /// The tag of the axis, such as `*b"wght"`.
    pub tag: [u8; 4],
    /// The value on the scale of the axis.
    pub value: f32,
}

/// An axis of a variable font and the range of its values.
#[derive(Debug, Clone, Copy, PartialEq)]
#[non_exhaustive]
pub struct Axis {
    /// The tag of the axis, such as `*b"wght"`.
    pub tag: [u8; 4],
    /// The least value.
    pub min: f32,
    /// The value of a font without a variation of the axis.
    pub default: f32,
    /// The greatest value.
    pub max: f32,
}

/// What the layout does in place of a glyph or a value that a font lacks.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Substitution {
    /// The emphasis marks of vertical lines, of horizontal lines, or of both are ellipses, because
    /// the font has no `﹅` or no `•`.
    EmphasisMark,
    /// A dash of two or more characters consists of `─` or is a rectangle, because two `―` leave a
    /// gap.
    Dash,
    /// A dash of three or more characters is a rectangle, because no `─` continues two `―`.
    LongDash,
    /// Vertical lines have turned brackets and `ー`, and moved commas, full stops, and small kana,
    /// because the font has no `vert` feature.
    VerticalForms,
    /// Each upright character of a vertical line has one em, because the font has no vertical
    /// metrics.
    VerticalMetrics,
    /// The ascender and the descender are scaled to be one em apart, or are 0.88 and 0.12 when the
    /// font has none.
    LineMetrics,
    /// A group of digits or marks that is wider than one em of a vertical line is reduced to fit.
    UprightGroups,
    /// Punctuation that is not one em wide gets no space beside it and does not hang.
    PunctuationWidth,
}

/// Why there is no [`Font`].
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub enum FontError {
    /// The data is not a font, or has no font at the index.
    Unreadable {
        /// The index that was given.
        index: u32,
    },
    /// The font lacks a table that the layout needs, or has one that cannot be read.
    MissingTable {
        /// The tag of the table, such as `*b"cmap"`.
        tag: [u8; 4],
    },
    /// The font has no such axis.
    UnknownAxis {
        /// The tag that was given.
        tag: [u8; 4],
    },
    /// The value of the axis is not finite.
    InvalidAxisValue {
        /// The tag of the axis.
        tag: [u8; 4],
    },
}

impl fmt::Display for FontError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unreadable { index } => write!(f, "the data has no font at index {index}"),
            Self::MissingTable { tag } => {
                write!(f, "the font has no readable `{}` table", tag.escape_ascii())
            }
            Self::UnknownAxis { tag } => {
                write!(f, "the font has no `{}` axis", tag.escape_ascii())
            }
            Self::InvalidAxisValue { tag } => {
                write!(
                    f,
                    "the value of the `{}` axis is not finite",
                    tag.escape_ascii()
                )
            }
        }
    }
}

impl std::error::Error for FontError {}

#[cfg(test)]
mod tests {
    use super::*;

    const COMPLETE: &[u8] = include_bytes!("../../../fixtures/fonts/minimal/complete.ttf");
    const VARIABLE: &[u8] = include_bytes!("../../../fixtures/fonts/minimal/variable.ttf");
    const COLLECTION: &[u8] = include_bytes!("../../../fixtures/fonts/minimal/collection.ttc");

    /// Returns `font` with another tag on the table `tag`.
    fn without_table(font: &[u8], tag: &[u8; 4]) -> Vec<u8> {
        let mut font = font.to_vec();
        let count = usize::from(u16::from_be_bytes([font[4], font[5]]));
        let record = (0..count)
            .map(|index| 12 + 16 * index)
            .find(|&record| &font[record..record + 4] == tag)
            .expect("the font has the table");
        font[record..record + 4].copy_from_slice(b"none");
        font
    }

    fn weight(value: f32) -> Variation {
        Variation {
            tag: *b"wght",
            value,
        }
    }

    #[test]
    fn data_that_is_not_a_font_is_unreadable() {
        for data in [Vec::new(), b"not a font".to_vec(), vec![0xff; 128]] {
            let error = Font::from_data(data, 0).expect_err("the data is not a font");
            assert_eq!(error, FontError::Unreadable { index: 0 });
        }
    }

    #[test]
    fn a_font_that_ends_in_a_required_table_is_an_error() {
        for length in [16, 64, 128, 256, 512, 1024] {
            Font::from_data(COMPLETE[..length].to_vec(), 0).expect_err("the tables are cut");
        }
    }

    #[test]
    fn a_collection_has_a_font_at_each_index() {
        let first = Font::from_data(COLLECTION, 0).expect("the first font");
        let second = Font::from_data(COLLECTION, 1).expect("the second font");
        assert_eq!((first.index(), second.index()), (0, 1));
        assert!(first.has_glyph('﹅'));
        assert!(!second.has_glyph('﹅'));
        for (data, index) in [(COLLECTION, 2), (COMPLETE, 1)] {
            let error = Font::from_data(data, index).expect_err("there is no such font");
            assert_eq!(error, FontError::Unreadable { index });
        }
    }

    #[test]
    fn a_font_without_a_required_table_is_an_error() {
        for tag in [b"cmap", b"head", b"hhea", b"maxp", b"hmtx", b"glyf"] {
            let error = Font::from_data(without_table(COMPLETE, tag), 0)
                .expect_err("the table is required");
            assert_eq!(error, FontError::MissingTable { tag: *tag });
        }
        Font::from_data(without_table(COMPLETE, b"vmtx"), 0).expect("the table is optional");
    }

    #[test]
    fn variations_select_an_instance() {
        let font = Font::from_data(VARIABLE, 0).expect("a font");
        assert_eq!(
            font.axes(),
            [Axis {
                tag: *b"wght",
                min: 400.0,
                default: 400.0,
                max: 900.0
            }]
        );
        assert!(font.variations().is_empty());
        assert_eq!(font.normalized_coords(), [0]);

        let middle = font.with_variations(&[weight(650.0)]).expect("an instance");
        assert_eq!(middle.variations(), [weight(650.0)]);
        assert_eq!(middle.normalized_coords(), [1 << 13]);

        let clamped = font.with_variations(&[weight(1e6)]).expect("an instance");
        assert_eq!(clamped.variations(), [weight(900.0)]);
        assert_eq!(clamped.normalized_coords(), [1 << 14]);

        let default = clamped.with_variations(&[]).expect("an instance");
        assert!(default.variations().is_empty());
        assert_eq!(default.normalized_coords(), [0]);
    }

    #[test]
    fn variations_of_other_axes_are_errors() {
        let font = Font::from_data(VARIABLE, 0).expect("a font");
        let other = Variation {
            tag: *b"wdth",
            value: 100.0,
        };
        let error = font.with_variations(&[other]).expect_err("no such axis");
        assert_eq!(error, FontError::UnknownAxis { tag: *b"wdth" });
        assert_eq!(error.to_string(), "the font has no `wdth` axis");
        for value in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
            let error = font.with_variations(&[weight(value)]).expect_err("invalid");
            assert_eq!(error, FontError::InvalidAxisValue { tag: *b"wght" });
        }
    }

    #[test]
    fn a_font_shares_its_data() {
        let data: Arc<dyn AsRef<[u8]> + Send + Sync> = Arc::new(COMPLETE);
        let font = Font::from_data(data, 0).expect("a font");
        let clone = font.clone();
        assert_eq!(font.data(), COMPLETE);
        assert!(std::ptr::eq(font.data(), clone.data()));
        assert!(font.axes().is_empty());
        assert!(font.normalized_coords().is_empty());
        assert!(!font.has_glyph('漢'));
    }
}
