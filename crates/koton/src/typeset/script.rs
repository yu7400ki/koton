//! The scripts for which a font has forms of its characters.

use std::str::FromStr;

use harfrust::Script as ScriptTag;
use icu_properties::props::{GeneralCategory, GeneralCategoryGroup, Script};
use icu_properties::{CodePointMapData, PropertyNamesShort};

use super::character_class::CharacterClass;

/// The script of characters that are shaped together.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum ShapingScript {
    /// Kana, ideographs, and the marks of Japanese text.
    Japanese,
    Other(Script),
}

impl ShapingScript {
    pub(super) const LATIN: Self = Self::Other(Script::Latin);

    /// Returns the script of `character`, which has `class`.
    ///
    /// Western letters, digits, and marks are Latin beside any other character, so that they look the
    /// same everywhere in a text. Those that stand upright in a vertical line are Japanese.
    pub(super) fn of(character: char, class: CharacterClass) -> Self {
        match CodePointMapData::<Script>::new().get(character) {
            Script::Han | Script::Hiragana | Script::Katakana | Script::Bopomofo => Self::Japanese,
            Script::Latin | Script::Common | Script::Inherited | Script::Unknown => {
                Self::from_class(class)
            }
            // A mark without a letter of its own.
            _ if is_mark(character) => Self::from_class(class),
            script => Self::Other(script),
        }
    }

    /// Returns the script of a character of `class` that Japanese and Latin text share.
    fn from_class(class: CharacterClass) -> Self {
        if class.is_western() || class == CharacterClass::WesternSpace {
            Self::LATIN
        } else {
            Self::Japanese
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

#[cfg(test)]
mod tests {
    use super::super::character_class::{classify, classify_upright};
    use super::*;
    use crate::options::WritingMode;

    /// Returns a letter for the script of each character of `text`.
    fn scripts(text: &str) -> String {
        let characters: Vec<char> = text.chars().collect();
        let scripts = characters.iter().enumerate().map(|(index, &character)| {
            let before = index.checked_sub(1).map(|index| characters[index]);
            let after = characters.get(index + 1).copied();
            let class = classify(character, before, after, WritingMode::HorizontalTb);
            ShapingScript::of(character, class)
        });
        let letter = |script| match script {
            ShapingScript::Japanese => 'J',
            ShapingScript::Other(Script::Latin) => 'L',
            ShapingScript::Other(Script::Greek) => 'G',
            ShapingScript::Other(Script::Cyrillic) => 'C',
            ShapingScript::Other(Script::Hangul) => 'H',
            ShapingScript::Other(_) => '?',
        };
        scripts.map(letter).collect()
    }

    #[test]
    fn western_digits_and_marks_are_latin_beside_every_character() {
        for (text, expected) in [
            ("あア漢ー々ｱ", "JJJJJJ"),
            ("AIの", "LLJ"),
            ("(A4) の", "LLLLLJ"),
            ("の“A”の", "JLLLJ"),
            ("の“あ”の", "JJJJJ"),
            ("12か3,456円", "LLJLLLLLJ"),
            ("か 12 か", "JLLLLJ"),
            ("Aα5ж-한", "LGLCLH"),
            ("5°５°", "LLJJ"),
            ("ＡA", "JL"),
            ("A→①♪", "LJJJ"),
            ("don’t", "LLLLL"),
            ("か\u{301}か", "JJJ"),
        ] {
            assert_eq!(scripts(text), expected, "{text}");
        }
    }

    #[test]
    fn upright_letters_and_digits_are_japanese() {
        for character in "Aé5".chars() {
            let class = classify_upright(character, None, None);
            let script = ShapingScript::of(character, class);
            assert_eq!(script, ShapingScript::Japanese, "{character}");
        }
        let class = classify_upright('α', None, None);
        assert_eq!(
            ShapingScript::of('α', class),
            ShapingScript::Other(Script::Greek)
        );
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
