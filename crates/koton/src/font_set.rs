use std::sync::Arc;

use crate::font::Font;
use crate::layout::{COUNT_LIMIT, LayoutError};
use crate::options::validate_length;

/// The fonts of a document. A [`Font`] can take its place where there is only one.
#[derive(Debug, Clone)]
pub struct FontSet {
    body: Font,
    latin: Option<Font>,
    latin_scale: Option<f32>,
    fallbacks: Vec<Font>,
    /// The names in the order in which they were added last.
    named: Vec<(Arc<str>, FontSet)>,
}

impl FontSet {
    /// The name that stands for the fonts without a name, which a part of a paragraph with a named font can
    /// have. It is the empty string, so that an empty name in a saved document stands for the same fonts.
    pub const UNNAMED: &str = "";

    /// Makes a set with `body` for all characters.
    #[must_use]
    pub fn new(body: Font) -> Self {
        Self {
            body,
            latin: None,
            latin_scale: None,
            fallbacks: Vec::new(),
            named: Vec::new(),
        }
    }

    /// Sets the font of Western letters, digits, signs, and spaces.
    ///
    /// Its capitals are as high as those of the body, for which its size is from 0.8 to 1.25 times
    /// the font size.
    #[must_use]
    pub fn with_latin(mut self, font: Font) -> Self {
        self.latin = Some(font);
        self
    }

    /// Sets the size of the Latin font as a multiple of the font size, in place of the one that makes
    /// its capitals as high as those of the body.
    #[must_use]
    pub fn with_latin_scale(mut self, scale: f32) -> Self {
        self.latin_scale = Some(scale);
        self
    }

    /// Adds a font for the characters that the fonts before it have no glyph for.
    #[must_use]
    pub fn with_fallback(mut self, font: Font) -> Self {
        self.fallbacks.push(font);
        self
    }

    /// Sets the body, the Latin font, and the fallbacks of `fonts` as those of the text with the font
    /// `name`. The characters that they have no glyph for are in the fonts of this set. A layout with fonts
    /// for [`FontSet::UNNAMED`] is an error.
    #[must_use]
    pub fn with_named(mut self, name: &str, fonts: impl Into<FontSet>) -> Self {
        let fonts = Self {
            named: Vec::new(),
            ..fonts.into()
        };
        self.named.retain(|(other, _)| **other != *name);
        self.named.push((name.into(), fonts));
        self
    }

    /// Returns the font of the body.
    #[must_use]
    pub fn body(&self) -> &Font {
        &self.body
    }

    /// Returns the font of Western letters, digits, signs, and spaces, when it is not the body.
    #[must_use]
    pub fn latin(&self) -> Option<&Font> {
        self.latin.as_ref()
    }

    /// Returns the size of the Latin font that was set, or `None` when it follows from the capitals.
    #[must_use]
    pub fn latin_scale(&self) -> Option<f32> {
        self.latin_scale
    }

    /// Returns the fallbacks in their order.
    #[must_use]
    pub fn fallbacks(&self) -> &[Font] {
        &self.fallbacks
    }

    /// Returns the fonts that [`FontSet::with_named`] set for `name`.
    #[must_use]
    pub fn named(&self, name: &str) -> Option<&FontSet> {
        self.all_named()
            .find_map(|(other, fonts)| (other == name).then_some(fonts))
    }

    /// Returns an error when fonts have the name [`FontSet::UNNAMED`], when the scale of a Latin font is not
    /// a finite positive number, or when it makes the characters larger than `font_size` and so large that a
    /// line of them can have no finite length.
    pub(crate) fn validate(&self, font_size: f32) -> Result<(), LayoutError> {
        // The most glyphs of a layout, each with the greatest advance that a font can have.
        let ems = COUNT_LIMIT as f32 * f32::from(u16::MAX);
        let is_too_large = |scale: f32| scale > 1.0 && !(scale * font_size * ems).is_finite();
        if self.named(Self::UNNAMED).is_some() {
            return Err(LayoutError::EmptyFontName);
        }
        let named = self.named.iter().map(|(_, fonts)| fonts);
        std::iter::once(self)
            .chain(named)
            .filter_map(|fonts| fonts.latin_scale)
            .try_for_each(|scale| {
                let name = "latin_scale";
                validate_length(name, scale)?;
                if is_too_large(scale) {
                    return Err(LayoutError::InvalidOption { name, value: scale });
                }
                Ok(())
            })
    }

    /// Returns the names and their fonts in the order of [`Layout::fonts`](crate::Layout::fonts).
    pub(crate) fn all_named(&self) -> impl Iterator<Item = (&str, &FontSet)> {
        self.named.iter().map(|(name, fonts)| (&**name, fonts))
    }
}

impl From<Font> for FontSet {
    fn from(font: Font) -> Self {
        Self::new(font)
    }
}

impl From<&Font> for FontSet {
    fn from(font: &Font) -> Self {
        Self::new(font.clone())
    }
}

impl From<&FontSet> for FontSet {
    fn from(fonts: &FontSet) -> Self {
        fonts.clone()
    }
}
