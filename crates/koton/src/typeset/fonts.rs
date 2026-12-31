//! The choice of a font for each character of a text.

use std::collections::BTreeMap;
use std::ops::Range;
use std::sync::Arc;

use icu_properties::CodePointMapData;
use icu_properties::props::VerticalOrientation;

use super::character_class::{CharacterClass, is_dash_character, is_invisible};
use super::script::ShapingScript;
use crate::font::Font;
use crate::font_set::FontSet;

/// The least and the greatest size of the font of a Western character whose capitals become as high
/// as those of the body.
const LEAST_SCALE: f32 = 0.8;
const GREATEST_SCALE: f32 = 1.25;

/// The fonts of a set as their indexes in those of the layout.
#[derive(Debug, Clone)]
struct SetIndexes {
    body: usize,
    latin: Option<usize>,
    latin_scale: Option<f32>,
    fallbacks: Range<usize>,
}

/// The set of a font that stands alone.
const ALONE: SetIndexes = SetIndexes {
    body: 0,
    latin: None,
    latin_scale: None,
    fallbacks: 0..0,
};

/// The sets beside a font that stands alone.
static NONE_NAMED: BTreeMap<Arc<str>, SetIndexes> = BTreeMap::new();

impl SetIndexes {
    /// Adds the fonts of `set` to `fonts`.
    fn add(set: &FontSet, fonts: &mut Vec<Font>) -> Self {
        let body = fonts.len();
        fonts.push(set.body().clone());
        let latin = set.latin().map(|latin| {
            fonts.push(latin.clone());
            fonts.len() - 1
        });
        let first_fallback = fonts.len();
        fonts.extend_from_slice(set.fallbacks());
        Self {
            body,
            latin,
            latin_scale: set.latin_scale(),
            fallbacks: first_fallback..fonts.len(),
        }
    }

    /// Returns the fonts in the order in which one with a glyph is wanted for a character that the
    /// Latin font is for when `is_western`.
    fn in_order(&self, is_western: bool) -> impl Iterator<Item = usize> {
        let (first, last) = if is_western {
            (self.latin, None)
        } else {
            (None, self.latin)
        };
        let others = std::iter::once(self.body).chain(self.fallbacks.clone());
        first.into_iter().chain(others).chain(last)
    }
}

/// The fonts of a layout, and the sets that they form.
#[derive(Debug)]
pub(crate) struct LayoutFonts {
    fonts: Vec<Font>,
    unnamed: SetIndexes,
    named: BTreeMap<Arc<str>, SetIndexes>,
}

impl LayoutFonts {
    pub(crate) fn new(set: &FontSet) -> Self {
        let mut fonts = Vec::new();
        let unnamed = SetIndexes::add(set, &mut fonts);
        let named = set
            .all_named()
            .map(|(name, set)| (name.into(), SetIndexes::add(set, &mut fonts)))
            .collect();
        Self {
            fonts,
            unnamed,
            named,
        }
    }

    /// Returns whether `name` stands for a set.
    pub(crate) fn have_name(&self, name: &str) -> bool {
        name == FontSet::UNNAMED || self.named.contains_key(name)
    }

    /// Returns the fonts of text without a name of its own.
    pub(crate) fn unnamed(&self) -> TextFonts<'_> {
        TextFonts {
            fonts: &self.fonts,
            unnamed: &self.unnamed,
            named: &self.named,
            set: &self.unnamed,
        }
    }

    /// Returns the fonts in the order of [`Layout::fonts`](crate::Layout::fonts).
    pub(crate) fn into_fonts(self) -> Vec<Font> {
        self.fonts
    }
}

/// The fonts that a text can have: those of its set, and those without a name after them.
#[derive(Debug, Clone, Copy)]
pub(crate) struct TextFonts<'a> {
    fonts: &'a [Font],
    unnamed: &'a SetIndexes,
    named: &'a BTreeMap<Arc<str>, SetIndexes>,
    set: &'a SetIndexes,
}

impl<'a> From<&'a Font> for TextFonts<'a> {
    fn from(font: &'a Font) -> Self {
        Self {
            fonts: std::slice::from_ref(font),
            unnamed: &ALONE,
            named: &NONE_NAMED,
            set: &ALONE,
        }
    }
}

/// A font that draws characters, and where they stand.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct DrawingFont {
    /// The index of the font in those of the layout.
    pub(super) index: usize,
    /// The index of the font whose characters are in the center of the line when these characters
    /// have their baseline.
    pub(super) centered: usize,
    /// The size of the glyphs as a multiple of the font size of the text.
    pub(super) scale: f32,
    is_latin: bool,
}

impl DrawingFont {
    /// Returns the font at `index` for characters in the center of the line.
    fn centered(index: usize) -> Self {
        Self {
            index,
            centered: index,
            scale: 1.0,
            is_latin: false,
        }
    }

    /// Returns whether the characters are apart from the center of the line on the baseline of
    /// another font.
    pub(super) fn is_on_other_baseline(self) -> bool {
        self.index != self.centered
    }

    /// Returns the script of a character that stands upright in a vertical line and would have
    /// `script` in the font of the body. A Latin font has no Japanese forms.
    pub(super) fn upright_script(self, script: ShapingScript) -> ShapingScript {
        if self.is_latin && script == ShapingScript::Japanese {
            ShapingScript::LATIN
        } else {
            script
        }
    }

    /// Returns the script of a character of `class` that would have `script` in the font of the body.
    pub(super) fn script_of(self, class: CharacterClass, script: ShapingScript) -> ShapingScript {
        match class {
            CharacterClass::UprightWestern => self.upright_script(script),
            _ => script,
        }
    }
}

/// A character of a text, or several of them that share one em.
#[derive(Debug, Clone, Copy)]
pub(super) struct TextUnit {
    pub(super) start: usize,
    pub(super) end: usize,
    pub(super) class: CharacterClass,
    /// Whether the character is the symbol of a unit and follows its number.
    pub(super) is_unit_of_number: bool,
}

impl TextUnit {
    /// Returns whether one font draws the character with the others of its class beside it when
    /// one can.
    fn is_in_word(&self) -> bool {
        is_western(self.class)
            && self.class != CharacterClass::WesternSpace
            && !self.is_unit_of_number
    }
}

/// Returns whether the Latin font is for characters of `class`.
fn is_western(class: CharacterClass) -> bool {
    use CharacterClass::{UprightWestern, WesternSpace};
    class.is_western() || matches!(class, UprightWestern | WesternSpace)
}

impl<'a> TextFonts<'a> {
    /// Returns the fonts of the text with the font `name` beside this one, or those of this one
    /// without a name.
    pub(crate) fn with_name(self, name: Option<&str>) -> Self {
        let set = match name {
            Some(FontSet::UNNAMED) => Some(self.unnamed),
            Some(name) => self.named.get(name),
            None => None,
        };
        Self {
            set: set.unwrap_or(self.set),
            ..self
        }
    }

    /// Returns the font at `index` in those of the layout.
    pub(super) fn font(self, index: usize) -> &'a Font {
        &self.fonts[index]
    }

    /// Returns the font of the body of the set for its own characters.
    pub(super) fn body(self) -> DrawingFont {
        DrawingFont::centered(self.set.body)
    }

    /// Returns the fonts in the order in which one with a glyph is wanted.
    fn in_order(self, is_western: bool) -> impl Iterator<Item = usize> {
        let others = (!std::ptr::eq(self.set, self.unnamed)).then_some(self.unnamed);
        let sets = std::iter::once(self.set).chain(others);
        sets.flat_map(move |set| set.in_order(is_western))
    }

    /// Returns the first font that has a glyph for each character of `text` which needs one.
    fn first_with(self, text: &str, is_western: bool) -> Option<usize> {
        self.in_order(is_western)
            .find(|&index| has_glyphs(&self.fonts[index], text))
    }

    /// Returns the font of a grapheme cluster: the first one with a glyph for each of its characters,
    /// or for the first of them, or that of the body.
    fn font_of_cluster(self, cluster: &str, is_western: bool) -> usize {
        let first = cluster.chars().next().map_or(0, char::len_utf8);
        self.first_with(cluster, is_western)
            .or_else(|| self.first_with(&cluster[..first], is_western))
            .unwrap_or(self.set.body)
    }

    /// Returns whether one of the fonts has a glyph for `character`.
    pub(super) fn have_glyph(self, character: char) -> bool {
        self.in_order(false)
            .any(|index| self.fonts[index].has_glyph(character))
    }

    /// Returns whether the first font for characters of `class` that has a glyph for `narrow` or `wide`
    /// has one for `narrow`.
    pub(super) fn prefer(self, narrow: char, wide: char, class: CharacterClass) -> bool {
        let mut fonts = self
            .in_order(is_western(class))
            .map(|index| &self.fonts[index]);
        fonts
            .find(|font| font.has_glyph(narrow) || font.has_glyph(wide))
            .is_some_and(|font| font.has_glyph(narrow))
    }

    /// Returns the font at `index` for a character `first` of `class`.
    fn drawing(self, index: usize, class: CharacterClass, first: char) -> DrawingFont {
        let body = self.set.body;
        if index == body {
            return self.body();
        }
        let font = &self.fonts[index];
        let latin_scale = [self.set, self.unnamed]
            .into_iter()
            .find(|set| set.latin == Some(index))
            .map(|set| set.latin_scale);
        let is_western = is_western(class);
        let is_symbol = class == CharacterClass::WesternMark && !is_dash_character(first);
        let scale = if !is_western || (is_symbol && font.is_full_width(first)) {
            1.0
        } else {
            latin_scale
                .flatten()
                .unwrap_or_else(|| scale_of_capitals(font, &self.fonts[body]))
        };
        let is_on_baseline = is_western || class == CharacterClass::Symbol;
        DrawingFont {
            index,
            centered: if is_on_baseline { body } else { index },
            scale,
            is_latin: latin_scale.is_some(),
        }
    }

    /// Returns the font of each of `units`, which are the characters of `text` one after another, or
    /// `None` when all of them have the only font.
    ///
    /// One font draws the Western characters between two spaces when it has a glyph for each of them.
    pub(super) fn of_units(
        self,
        text: &str,
        units: impl Iterator<Item = TextUnit>,
    ) -> Option<Vec<DrawingFont>> {
        if self.fonts.len() == 1 {
            return None;
        }
        let units: Vec<TextUnit> = units.collect();
        let mut fonts = Vec::with_capacity(units.len());
        for word in units.chunk_by(|unit, next| unit.is_in_word() && next.is_in_word()) {
            let (Some(first), Some(last)) = (word.first(), word.last()) else {
                continue;
            };
            let of_word = if first.is_in_word() {
                self.first_with(&text[first.start..last.end], true)
            } else {
                None
            };
            fonts.extend(word.iter().map(|unit| {
                let text = &text[unit.start..unit.end];
                let index =
                    of_word.unwrap_or_else(|| self.font_of_cluster(text, is_western(unit.class)));
                let first = text.chars().next().unwrap_or_default();
                self.drawing(index, unit.class, first)
            }));
        }
        Some(fonts)
    }

    /// Returns the font of the character `cluster`, which stands beside another one of `class` in
    /// one em.
    pub(super) fn of_cluster_in_group(self, cluster: &str, class: CharacterClass) -> DrawingFont {
        let index = self.font_of_cluster(cluster, is_western(class));
        let first = cluster.chars().next().unwrap_or_default();
        self.drawing(index, class, first)
    }
}

/// Returns whether `cluster` is turned in a vertical line. `fonts` returns those of its text.
pub(super) fn is_sideways_cluster<'a>(
    cluster: &str,
    fonts: impl FnOnce() -> TextFonts<'a>,
) -> bool {
    let Some(first) = cluster.chars().next() else {
        return false;
    };
    match CodePointMapData::<VerticalOrientation>::new().get(first) {
        VerticalOrientation::Rotated => true,
        // No character that the Latin font is for has this orientation.
        VerticalOrientation::TransformedRotated => {
            let fonts = fonts();
            let index = fonts.font_of_cluster(cluster, false);
            !fonts.font(index).has_vertical_form(first)
        }
        _ => false,
    }
}

/// Returns whether `font` has a glyph for each character of `text` that is not invisible.
pub(super) fn has_glyphs(font: &Font, text: &str) -> bool {
    text.chars()
        .all(|character| font.has_glyph(character) || is_invisible(character))
}

/// Returns the size of `font` at which its capitals are as high as those of `body`.
fn scale_of_capitals(font: &Font, body: &Font) -> f32 {
    match (font.capital_height(), body.capital_height()) {
        (Some(height), Some(wanted)) => (wanted / height).clamp(LEAST_SCALE, GREATEST_SCALE),
        _ => 1.0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn font(name: &str) -> Font {
        let directory = concat!(env!("CARGO_MANIFEST_DIR"), "/../../fixtures/fonts/minimal");
        let data = std::fs::read(format!("{directory}/{name}")).expect("the font exists");
        Font::from_data(data, 0).expect("the font loads")
    }

    const LATIN: usize = 1;
    const FALLBACK: usize = 2;

    fn layout_fonts() -> LayoutFonts {
        let set = FontSet::new(font("capitals.ttf"))
            .with_latin(font("complete.ttf"))
            .with_latin_scale(2.0)
            .with_fallback(font("symbols.ttf"));
        LayoutFonts::new(&set)
    }

    #[test]
    fn only_a_mark_as_wide_as_a_japanese_character_keeps_its_size() {
        let fonts = layout_fonts();
        let scale = |class, character| fonts.unnamed().drawing(LATIN, class, character).scale;
        assert_eq!(scale(CharacterClass::WesternMark, '…'), 1.0);
        assert_eq!(scale(CharacterClass::WesternMark, '!'), 2.0);
        assert_eq!(scale(CharacterClass::Western, '…'), 2.0);
        assert_eq!(scale(CharacterClass::Inseparable, '!'), 1.0);
    }

    #[test]
    fn upright_letters_have_the_latin_script_in_the_latin_font() {
        let fonts = layout_fonts();
        let script = |index, class| {
            let font = fonts.unnamed().drawing(index, class, 'A');
            font.script_of(class, ShapingScript::Japanese)
        };
        let upright = CharacterClass::UprightWestern;
        assert_eq!(script(LATIN, upright), ShapingScript::LATIN);
        assert_eq!(script(FALLBACK, upright), ShapingScript::Japanese);
        assert_eq!(script(0, upright), ShapingScript::Japanese);
        let digit = CharacterClass::FullWidthWestern;
        assert_eq!(script(LATIN, digit), ShapingScript::Japanese);
    }

    #[test]
    fn a_character_is_missing_when_no_font_has_it() {
        let fonts = layout_fonts();
        let has_glyph = |character| fonts.unnamed().have_glyph(character);
        assert!(has_glyph('é') && has_glyph('海') && !has_glyph('ж'));
    }
}
