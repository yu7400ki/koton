//! The scripts for which a font has forms of its characters.

use std::str::FromStr;

use harfrust::Script as ScriptTag;
use icu_properties::props::{GeneralCategory, GeneralCategoryGroup, Script};
use icu_properties::{CodePointMapData, PropertyNamesShort};

use super::character_class::{CharacterClass, is_japanese_width};

/// The script of characters that are shaped together.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum ShapingScript {
    /// Kana, ideographs, and the marks of Japanese text.
    Japanese,
    Other(Script),
}

impl ShapingScript {
    /// Returns the script of `character`, which has `class`, or `None` when it takes that of the
    /// letters beside it.
    fn of(character: char, class: CharacterClass) -> Option<Self> {
        if class == CharacterClass::Kana {
            return Some(Self::Japanese);
        }
        if character.is_ascii_alphabetic() {
            return Some(Self::Other(Script::Latin));
        }
        if character.is_ascii() {
            return class.has_japanese_form().then_some(Self::Japanese);
        }
        match CodePointMapData::<Script>::new().get(character) {
            _ if class.has_japanese_form() => Some(Self::Japanese),
            Script::Han | Script::Hiragana | Script::Katakana | Script::Bopomofo => {
                Some(Self::Japanese)
            }
            Script::Common | Script::Inherited | Script::Unknown => {
                is_japanese_width(character).then_some(Self::Japanese)
            }
            // A mark without a letter of its own.
            _ if is_mark(character) => None,
            script => Some(Self::Other(script)),
        }
    }

    /// Returns the tag with which to shape the characters.
    pub(super) fn tag(self) -> ScriptTag {
        match self {
            // Fonts have the same forms for the other scripts of Japanese.
            Self::Japanese => ScriptTag::HIRAGANA,
            Self::Other(Script::Latin) => ScriptTag::LATIN,
            Self::Other(script) => PropertyNamesShort::<Script>::new()
                .get(script)
                .and_then(|name| ScriptTag::from_str(name).ok())
                .unwrap_or(ScriptTag::UNKNOWN),
        }
    }
}

fn is_mark(character: char) -> bool {
    let category = CodePointMapData::<GeneralCategory>::new().get(character);
    GeneralCategoryGroup::Mark.contains(category)
}

/// Returns the scripts of `characters`, which have the classes beside them.
///
/// Digits, spaces, and marks between two Japanese characters take the script of the letter before
/// them, or of the first one after them. Without a letter there, they are Japanese.
pub(super) fn shaping_scripts(
    characters: impl Iterator<Item = (char, CharacterClass)>,
) -> Vec<ShapingScript> {
    let mut scripts = Vec::with_capacity(characters.size_hint().0);
    // The first character without a script of its own after a Japanese one.
    let mut start = 0;
    let mut letter = None;
    for (character, class) in characters {
        match ShapingScript::of(character, class) {
            Some(ShapingScript::Japanese) => {
                scripts.push(ShapingScript::Japanese);
                start = scripts.len();
                letter = None;
            }
            Some(script) => {
                if letter.is_none() {
                    scripts[start..].fill(script);
                }
                scripts.push(script);
                letter = Some(script);
            }
            None => scripts.push(letter.unwrap_or(ShapingScript::Japanese)),
        }
    }
    scripts
}

#[cfg(test)]
mod tests {
    use super::super::character_class::classify;
    use super::*;
    use crate::options::WritingMode;

    /// Returns a letter for the script of each character of `text`.
    fn scripts(text: &str) -> String {
        let characters: Vec<char> = text.chars().collect();
        let classes = characters.iter().enumerate().map(|(index, &character)| {
            let before = index.checked_sub(1).map(|index| characters[index]);
            let after = characters.get(index + 1).copied();
            let class = classify(character, before, after, WritingMode::HorizontalTb);
            (character, class)
        });
        let letter = |script| match script {
            ShapingScript::Japanese => 'J',
            ShapingScript::Other(Script::Latin) => 'L',
            ShapingScript::Other(Script::Greek) => 'G',
            ShapingScript::Other(Script::Cyrillic) => 'C',
            ShapingScript::Other(Script::Hangul) => 'H',
            ShapingScript::Other(_) => '?',
        };
        shaping_scripts(classes).into_iter().map(letter).collect()
    }

    #[test]
    fn marks_and_digits_have_the_script_of_the_letters_beside_them() {
        for (text, expected) in [
            ("あア漢ー々ｱ", "JJJJJJ"),
            ("AIの", "LLJ"),
            ("(A4) の", "LLLLLJ"),
            ("の“A”の", "JLLLJ"),
            ("12か34", "JJJJJ"),
            ("Aか12か", "LJJJJ"),
            ("か 12 か", "JJJJJJ"),
            ("か 12 A 34か", "JLLLLLLLLJ"),
            ("Aα5ж-한", "LGGCCH"),
            ("5α", "GG"),
            ("→A→", "LLL"),
            ("→あ→", "JJJ"),
            ("don’t", "LLLLL"),
            ("ne\u{301}e", "LLLL"),
            ("か\u{711}か", "JJJ"),
        ] {
            assert_eq!(scripts(text), expected, "{text}");
        }
    }

    #[test]
    fn japanese_marks_do_not_take_the_script_of_letters() {
        for mark in "「」、。・！〜…‥⋯│￥　".chars() {
            assert_eq!(scripts(&format!("A{mark}{mark}A")), "LJJL", "{mark}");
        }
    }

    #[test]
    fn scripts_have_their_tags() {
        for (script, tag) in [
            (ShapingScript::Japanese, ScriptTag::HIRAGANA),
            (ShapingScript::Other(Script::Latin), ScriptTag::LATIN),
            (ShapingScript::Other(Script::Cyrillic), ScriptTag::CYRILLIC),
            (ShapingScript::Other(Script::Hangul), ScriptTag::HANGUL),
        ] {
            assert_eq!(script.tag(), tag);
        }
    }
}
