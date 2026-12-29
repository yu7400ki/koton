//! The classes of characters and the characters that are set together.

use icu_properties::CodePointMapData;
use icu_properties::CodePointSetData;
use icu_properties::props::{
    Alphabetic, DefaultIgnorableCodePoint, EastAsianWidth, GeneralCategory, VerticalOrientation,
};

use crate::options::WritingMode;

/// How a cluster behaves next to other clusters on a line.
///
/// The classes follow the character classes of JLREQ, merged where their
/// spacing is the same.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum CharacterClass {
    Opening,
    Closing,
    Comma,
    FullStop,
    MiddleDot,
    Dividing,
    Hyphen,
    Inseparable,
    IdeographicSpace,
    Kana,
    Ideograph,
    /// Full-width digits and Latin letters.
    FullWidthWestern,
    /// Digits standing upright in a vertical line.
    UprightDigits,
    Symbol,
    /// Letters and digits of Western text.
    Western,
    /// Half-width marks other than brackets and stops, and units of numbers.
    WesternMark,
    /// Half-width marks that open a Western phrase, such as brackets.
    WesternOpening,
    /// Half-width marks that end a Western phrase, such as brackets and stops.
    WesternClosing,
    WesternSpace,
}

const OPENING: &str = "「『（［｛〔【〈《〝〘〖｟";
const CLOSING: &str = "」』）］｝〕】〉》〟〙〗｠";
const COMMAS: &str = "、，";
const FULL_STOPS: &str = "。．";
const MIDDLE_DOTS: &str = "・：；";
const DIVIDING: &str = "！？‼⁇⁈⁉";
const HYPHENS: &str = "〜～゠｢｣､｡･";
const WESTERN_OPENING: &str = "([{";
const WESTERN_CLOSING: &str = ")]},.:;!?";
const INSEPARABLE: &str = "…‥⋯";

/// The horizontal bars that are set as one Japanese dash.
const DASHES: &str = "—―─";

/// The kana whose small forms stand beside the center of the line.
const SMALL_KANA: &str =
    "ぁぃぅぇぉっゃゅょゎゕゖァィゥェォッャュョヮヵヶㇰㇱㇲㇳㇴㇵㇶㇷㇸㇹㇺㇻㇼㇽㇾㇿ";

/// Returns whether `character` controls the text around it, as a control or format character or a
/// separator of lines or paragraphs does.
pub(super) fn is_control(character: char) -> bool {
    use GeneralCategory::{Control, Format, LineSeparator, ParagraphSeparator};
    let category = CodePointMapData::<GeneralCategory>::new().get(character);
    matches!(
        category,
        Control | Format | LineSeparator | ParagraphSeparator
    )
}

/// Returns whether `character` has no form of its own. A space, which has a width, is not such a
/// character.
pub(super) fn is_invisible(character: char) -> bool {
    is_control(character)
        || CodePointSetData::new::<DefaultIgnorableCodePoint>().contains(character)
}

pub(super) fn is_small_kana(character: char) -> bool {
    SMALL_KANA.contains(character)
}

pub(super) fn is_comma_or_full_stop(character: char) -> bool {
    COMMAS.contains(character) || FULL_STOPS.contains(character)
}

/// Returns whether `character` is a quotation mark that Western text uses as well.
pub(super) fn is_shared_quotation_mark(character: char) -> bool {
    matches!(character, '“' | '”' | '‘' | '’')
}

/// Returns whether `character` can be a part of a Japanese dash.
pub(super) fn is_dash_character(character: char) -> bool {
    DASHES.contains(character)
}

/// Returns whether `character` is a box drawing or a block, whose glyph joins
/// those next to it.
fn is_box_drawing(character: char) -> bool {
    ('\u{2500}'..='\u{259F}').contains(&character)
}

/// Returns whether `character` has the width of a Japanese character, half-width katakana
/// included.
pub(super) fn is_japanese_width(character: char) -> bool {
    matches!(
        CodePointMapData::<EastAsianWidth>::new().get(character),
        EastAsianWidth::Wide | EastAsianWidth::Fullwidth | EastAsianWidth::Halfwidth
    )
}

/// Returns whether `character` is a part of a Western word.
pub(super) fn is_western(character: char) -> bool {
    character.is_ascii_graphic()
        || (!character.is_ascii()
            && CodePointSetData::new::<Alphabetic>().contains(character)
            && !is_japanese_width(character)
            && CodePointMapData::<VerticalOrientation>::new().get(character)
                == VerticalOrientation::Rotated)
}

fn is_kana(character: char) -> bool {
    matches!(
        character,
        '\u{3041}'..='\u{309A}'
            | '\u{309F}'
            | '\u{30A1}'..='\u{30FA}'
            | 'ー'
            | '\u{30FF}'
            | '\u{31F0}'..='\u{31FF}'
            | '\u{FF66}'..='\u{FF9F}'
    )
}

/// Returns whether `character` is the symbol of a unit that follows a number.
pub(super) fn is_unit(character: char) -> bool {
    matches!(character,
        '℃' | '℉' | '％' | '‰' | '‱' | '°' | '′' | '″' | 'ℓ'
            | '\u{3371}'..='\u{337A}' | '\u{3380}'..='\u{33DF}' | '\u{33FF}')
}

fn is_full_width_western(character: char) -> bool {
    matches!(character, '０'..='９' | 'Ａ'..='Ｚ' | 'ａ'..='ｚ')
}

/// Returns whether `character` is a part of an ellipsis.
pub(super) fn is_ellipsis(character: char) -> bool {
    INSEPARABLE.contains(character)
}

/// Returns the class of the cluster that starts with `character`, between the
/// characters `before` and `after` it.
pub(super) fn classify(
    character: char,
    before: Option<char>,
    after: Option<char>,
    mode: WritingMode,
) -> CharacterClass {
    use CharacterClass::*;
    match character {
        '“' | '‘' if after.is_some_and(is_japanese_width) => Opening,
        '”' | '’' if before.is_some_and(is_japanese_width) => Closing,
        '“' | '”' | '‘' | '’' => WesternMark,
        '\u{3000}' => IdeographicSpace,
        _ if is_unit(character) && before.is_some_and(|before| before.is_ascii_digit()) => {
            WesternMark
        }
        // The ink of the vertical glyph fills more than the middle of the em box.
        '；' if mode == WritingMode::VerticalRl => Hyphen,
        _ if OPENING.contains(character) => Opening,
        _ if CLOSING.contains(character) => Closing,
        _ if COMMAS.contains(character) => Comma,
        _ if FULL_STOPS.contains(character) => FullStop,
        _ if MIDDLE_DOTS.contains(character) => MiddleDot,
        _ if DIVIDING.contains(character) => Dividing,
        _ if HYPHENS.contains(character) => Hyphen,
        _ if is_ellipsis(character) || is_box_drawing(character) => Inseparable,
        _ if is_kana(character) => Kana,
        _ if is_full_width_western(character) => FullWidthWestern,
        _ if is_japanese_width(character) => Ideograph,
        _ if character.is_whitespace() => WesternSpace,
        _ if WESTERN_OPENING.contains(character) => WesternOpening,
        _ if WESTERN_CLOSING.contains(character) => WesternClosing,
        _ if character.is_ascii_punctuation() => WesternMark,
        _ if is_western(character) => Western,
        _ => Symbol,
    }
}

/// Returns whether each of `characters` is part of a Japanese dash.
///
/// A dash of one character between Western characters, and a line that joins
/// other box drawings, keep their own glyphs.
pub(super) fn japanese_dashes(characters: &[char]) -> Vec<bool> {
    let mut dashes = vec![false; characters.len()];
    let mut start = 0usize;
    while start < characters.len() {
        if !is_dash_character(characters[start]) {
            start += 1;
            continue;
        }
        let end = characters[start..]
            .iter()
            .position(|&character| !is_dash_character(character))
            .map_or(characters.len(), |length| start + length);
        let mut neighbors = [
            start.checked_sub(1).map(|index| characters[index]),
            characters.get(end).copied(),
        ]
        .into_iter()
        .flatten();
        let joins = neighbors.clone().any(is_box_drawing);
        let in_western = end - start == 1 && neighbors.any(is_western);
        dashes[start..end].fill(!joins && !in_western);
        start = end;
    }
    dashes
}

/// Returns the ranges of `characters` that stand upright in a vertical line
/// although they are half-width.
///
/// A range is one or two digits, two exclamation or question marks, or one
/// such mark. Digits that belong to a longer number or a Western word are
/// excluded.
pub(super) fn upright_half_width_ranges(characters: &[char]) -> Vec<(usize, usize)> {
    let is_mark = |character: char| matches!(character, '!' | '?');
    let mut ranges = Vec::new();
    let mut start = 0usize;
    while start < characters.len() {
        if !is_western(characters[start]) {
            start += 1;
            continue;
        }
        let end = characters[start..]
            .iter()
            .position(|&character| !is_western(character))
            .map_or(characters.len(), |length| start + length);
        let word = &characters[start..end];
        let digits = word.iter().take_while(|c| c.is_ascii_digit()).count();
        let marks = word[digits..].iter().filter(|&&c| is_mark(c)).count();
        let next_word = characters[end..].iter().copied().find(|&c| c != ' ');
        let last_word = characters[..start]
            .iter()
            .rev()
            .copied()
            .find(|&c| c != ' ');
        let alone = !next_word.is_some_and(is_western) && !last_word.is_some_and(is_western);
        if alone && digits <= 2 && digits + marks == word.len() {
            if digits > 0 {
                ranges.push((start, start + digits));
            }
            if marks == 2 {
                ranges.push((start + digits, end));
            } else {
                ranges.extend((start + digits..end).map(|index| (index, index + 1)));
            }
        }
        start = end;
    }
    ranges
}

#[cfg(test)]
mod tests {
    use super::super::spacing::{Spacing, gap_between};
    use super::*;

    fn upright(text: &str) -> Vec<String> {
        let characters: Vec<char> = text.chars().collect();
        upright_half_width_ranges(&characters)
            .into_iter()
            .map(|(start, end)| characters[start..end].iter().collect())
            .collect()
    }

    #[test]
    fn short_numbers_and_marks_stand_upright() {
        assert_eq!(upright("6時12分"), ["6", "12"]);
        assert_eq!(upright("えっ!?なに!!もう!"), ["!?", "!!", "!"]);
        assert_eq!(upright("あと12!!"), ["12", "!!"]);
        assert_eq!(upright("ええ!!!"), ["!", "!", "!"]);
    }

    #[test]
    fn long_numbers_and_words_do_not_stand_upright() {
        for text in [
            "2026年",
            "100回",
            "-5℃",
            "80%",
            "1,234円",
            "LV.5",
            "Chapter 12",
            "12 monkeys",
            "What!?",
            "Wi-Fi",
        ] {
            assert!(upright(text).is_empty(), "{text}");
        }
    }

    #[test]
    fn dashes_between_western_letters_are_not_japanese() {
        let dashes = |text: &str| japanese_dashes(&text.chars().collect::<Vec<_>>());
        assert_eq!(dashes("あ——い"), [false, true, true, false]);
        assert_eq!(dashes("―"), [true]);
        assert_eq!(dashes("a—b"), [false, false, false]);
        assert_eq!(dashes("┌──┐"), [false; 4]);
    }

    #[test]
    fn quotation_marks_take_the_class_of_their_text() {
        let class = |character, before, after| {
            classify(character, before, after, WritingMode::HorizontalTb)
        };
        assert_eq!(class('“', Some('、'), Some('明')), CharacterClass::Opening);
        assert_eq!(class('”', Some('日'), Some('を')), CharacterClass::Closing);
        assert_eq!(
            class('“', Some('は'), Some('H')),
            CharacterClass::WesternMark
        );
        assert_eq!(
            class('’', Some('n'), Some('t')),
            CharacterClass::WesternMark
        );
    }

    #[test]
    fn only_western_letters_and_digits_take_a_space_beside_japanese() {
        let gap = |before: char, after: char| {
            let spacing = |character| Spacing {
                class: classify(character, None, None, WritingMode::HorizontalTb),
                has_own_space: false,
            };
            gap_between(spacing(before), spacing(after)).natural
        };
        for character in "aZ09éα".chars() {
            assert_eq!(gap('あ', character), 0.25, "{character}");
            assert_eq!(gap(character, '漢'), 0.25, "{character}");
        }
        for character in "~\"/%'()[].,-+=_@#&*".chars() {
            assert_eq!(gap('あ', character), 0.0, "{character}");
            assert_eq!(gap(character, '漢'), 0.0, "{character}");
            assert_eq!(gap('a', character), 0.0, "{character}");
        }
    }
}
