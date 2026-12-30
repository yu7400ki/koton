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
    /// Full-width letters and digits in a horizontal line.
    FullWidthWestern,
    /// Half-width letters and digits that stand upright in a vertical line.
    UprightWestern,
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
    /// The mark of a note.
    NoteMark,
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

/// Returns whether `character` has no form of its own. A space, which has a width, is not such a
/// character.
pub(super) fn is_invisible(character: char) -> bool {
    use GeneralCategory::{Control, Format, LineSeparator, ParagraphSeparator};
    let category = CodePointMapData::<GeneralCategory>::new().get(character);
    matches!(
        category,
        Control | Format | LineSeparator | ParagraphSeparator
    ) || CodePointSetData::new::<DefaultIgnorableCodePoint>().contains(character)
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

/// Returns whether `character` is a sign outside ASCII that Western words and numbers have, such as
/// those of currencies, the minus sign, and the dash of a range.
fn is_western_sign(character: char) -> bool {
    let category = CodePointMapData::<GeneralCategory>::new().get(character);
    let is_currency = category == GeneralCategory::CurrencySymbol && is_rotated(character);
    is_currency || matches!(character, '\u{2212}' | '\u{2013}')
}

/// Returns whether `character` has the width of a Japanese character, half-width katakana
/// included.
pub(super) fn is_japanese_width(character: char) -> bool {
    matches!(
        CodePointMapData::<EastAsianWidth>::new().get(character),
        EastAsianWidth::Wide | EastAsianWidth::Fullwidth | EastAsianWidth::Halfwidth
    ) && !is_western_sign(character)
}

fn is_prime(character: char) -> bool {
    matches!(character, '\u{2032}'..='\u{2034}')
}

/// Returns whether `character` is a sign that belongs to the letters beside it, such as a
/// superscript digit, a prime, and the middle dot of a product.
fn is_sign_of_letters(character: char) -> bool {
    let category = CodePointMapData::<GeneralCategory>::new().get(character);
    let is_script_digit = category == GeneralCategory::OtherNumber && is_rotated(character);
    is_script_digit || is_prime(character) || character == '\u{B7}'
}

/// Returns whether `character` is a part of a Western word when it follows the character `before`.
///
/// A prime after a digit is the symbol of a unit.
pub(super) fn is_western(before: Option<char>, character: char) -> bool {
    let is_letter = || {
        !character.is_ascii()
            && CodePointSetData::new::<Alphabetic>().contains(character)
            && !is_japanese_width(character)
    };
    let is_sign = || is_sign_of_letters(character) && !is_unit_of_number(before, character);
    character.is_ascii_graphic()
        || is_rotated(character) && (is_western_sign(character) || is_sign() || is_letter())
}

/// Returns whether `character` lies on its side in a vertical line by its Unicode property.
pub(super) fn is_rotated(character: char) -> bool {
    CodePointMapData::<VerticalOrientation>::new().get(character) == VerticalOrientation::Rotated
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

/// Returns whether `character` is the symbol of a unit when it follows a number.
fn is_unit(character: char) -> bool {
    is_prime(character)
        || matches!(character,
            '℃' | '℉' | '％' | '‰' | '‱' | '°' | 'ℓ'
                | '\u{3371}'..='\u{337A}' | '\u{3380}'..='\u{33DF}' | '\u{33FF}')
}

/// Returns whether `character` is a digit of half or full width.
pub(super) fn is_digit(character: char) -> bool {
    matches!(character, '0'..='9' | '０'..='９')
}

/// Returns whether `character` is the symbol of a unit after a digit of half or full width.
pub(super) fn is_unit_of_number(before: Option<char>, character: char) -> bool {
    is_unit(character) && before.is_some_and(is_digit)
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
        // Upright, they stand like ideographs.
        _ if is_full_width_western(character) && mode == WritingMode::HorizontalTb => {
            FullWidthWestern
        }
        _ if is_japanese_width(character) => Ideograph,
        _ if character.is_whitespace() => WesternSpace,
        _ if WESTERN_OPENING.contains(character) => WesternOpening,
        _ if WESTERN_CLOSING.contains(character) => WesternClosing,
        _ if character.is_ascii_punctuation() || is_western_sign(character) => WesternMark,
        _ if is_western(before, character) => Western,
        _ => Symbol,
    }
}

/// Returns the class of the cluster that starts with `character` and stands upright in a vertical
/// line, between the characters `before` and `after` it.
pub(super) fn classify_upright(
    character: char,
    before: Option<char>,
    after: Option<char>,
) -> CharacterClass {
    match classify(character, before, after, WritingMode::VerticalRl) {
        _ if matches!(character, '!' | '?') => CharacterClass::Dividing,
        CharacterClass::Western => CharacterClass::UprightWestern,
        class => class,
    }
}

/// The text that a dash belongs to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Dash {
    Japanese,
    /// A dash of one character beside a Western one.
    Western,
}

/// Returns the dash that each of `characters` is a part of.
///
/// A Western dash and a line that joins other box drawings, which is not a dash, keep their own
/// glyphs.
pub(super) fn dashes(characters: &[char]) -> Vec<Option<Dash>> {
    let mut dashes = vec![None; characters.len()];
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
        let character_at = |index: usize| characters.get(index).copied();
        let mut neighbors = [start.checked_sub(1), Some(end)]
            .into_iter()
            .flatten()
            .filter_map(|index| {
                let before = index.checked_sub(1).and_then(character_at);
                Some((before, character_at(index)?))
            });
        let mut texts = neighbors.clone();
        let joins = texts.any(|(_, character)| is_box_drawing(character));
        let in_western =
            end - start == 1 && neighbors.any(|(before, character)| is_western(before, character));
        let dash = if in_western {
            Dash::Western
        } else {
            Dash::Japanese
        };
        dashes[start..end].fill((!joins).then_some(dash));
        start = end;
    }
    dashes
}

#[cfg(test)]
mod tests {
    use super::super::spacing::{Spacing, gap_between};
    use super::*;

    #[test]
    fn characters_have_the_classes_of_their_shapes_and_scripts() {
        use CharacterClass::*;
        let class = |character, mode| classify(character, None, None, mode);
        for (expected, characters) in [
            (Opening, "「『（［｛〔【〈《〝〘〖｟"),
            (Closing, "」』）］｝〕】〉》〟〙〗｠"),
            (Comma, "、，"),
            (FullStop, "。．"),
            (MiddleDot, "・："),
            (Dividing, "！？‼⁇⁈⁉"),
            (Hyphen, "〜～゠｢｣､｡･"),
            (Inseparable, "…‥⋯\u{2500}\u{2501}\u{2588}\u{259F}"),
            (IdeographicSpace, "\u{3000}"),
            (Kana, "あっんアヶーｱﾞ\u{31F0}"),
            (Ideograph, "漢々〆㍿〒￥\u{FF04}\u{FFE1}／\u{20BB7}"),
            (Western, "aZ09éΩж²³₂′″‴·"),
            (WesternOpening, "([{"),
            (WesternClosing, ")]},.:;!?"),
            (WesternMark, "\"'#$%&*+-/<=>@\\^_`|~“”‘’"),
            (
                WesternMark,
                "\u{A2}\u{A3}\u{A5}\u{20A9}\u{20AC}\u{20BF}\u{E3F}\u{2212}\u{2013}",
            ),
            (WesternSpace, " \u{A0}\u{2003}\u{2009}"),
            (Symbol, "①→★♪½"),
        ] {
            for character in characters.chars() {
                for mode in [WritingMode::HorizontalTb, WritingMode::VerticalRl] {
                    assert_eq!(class(character, mode), expected, "{character:?} {mode:?}");
                }
            }
        }
        assert_eq!(class('；', WritingMode::HorizontalTb), MiddleDot);
        assert_eq!(class('；', WritingMode::VerticalRl), Hyphen);
        for character in "０９ＡＺａｚ".chars() {
            assert_eq!(
                class(character, WritingMode::HorizontalTb),
                FullWidthWestern
            );
            assert_eq!(class(character, WritingMode::VerticalRl), Ideograph);
        }
    }

    #[test]
    fn symbols_of_units_belong_to_half_width_numbers() {
        let units = "℃℉％‰‱°′″‴ℓ\u{3371}\u{337A}\u{3380}\u{33DF}\u{33FF}";
        for unit in units.chars() {
            for mode in [WritingMode::HorizontalTb, WritingMode::VerticalRl] {
                let after = |before| classify(unit, Some(before), None, mode);
                assert_eq!(after('5'), CharacterClass::WesternMark, "{unit}");
                assert_ne!(after('あ'), CharacterClass::WesternMark, "{unit}");
                assert_ne!(after('５'), CharacterClass::WesternMark, "{unit}");
            }
            assert!(is_unit_of_number(Some('５'), unit), "{unit}");
            assert!(!is_unit_of_number(Some('a'), unit), "{unit}");
        }
        for prime in "′″‴".chars() {
            let class = classify(prime, Some('５'), None, WritingMode::HorizontalTb);
            assert_eq!(class, CharacterClass::Symbol);
        }
        assert!(!is_unit_of_number(Some('5'), '年'));
        assert!(!is_unit_of_number(Some('5'), '\u{337B}'));
    }

    #[test]
    fn dashes_between_western_letters_are_not_japanese() {
        let (japanese, western) = (Some(Dash::Japanese), Some(Dash::Western));
        for (text, expected) in [
            ("あ——い", &[None, japanese, japanese, None][..]),
            ("―", &[japanese]),
            ("a—b", &[None, western, None]),
            ("a—あ", &[None, western, None]),
            ("あ—b", &[None, western, None]),
            ("a——b", &[None, japanese, japanese, None]),
            ("f′—あ", &[None, None, western, None]),
            ("5′—あ", &[None, None, japanese, None]),
            ("┌──┐", &[None; 4]),
            ("a─┐", &[None; 3]),
        ] {
            assert_eq!(
                dashes(&text.chars().collect::<Vec<_>>()),
                expected,
                "{text}"
            );
        }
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
                is_unit_of_number: false,
                encloses_rows: false,
                font_size: 1.0,
            };
            gap_between(spacing(before), spacing(after)).natural
        };
        for character in "aZ09éα²₂′″‴·".chars() {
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
