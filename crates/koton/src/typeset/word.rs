//! The words of half-width characters in a vertical line.

use std::ops::Range;

use icu_properties::CodePointMapData;
use icu_properties::props::CanonicalCombiningClass;

use super::character_class::{is_japanese_width, is_unit_of_number, is_western};

/// How characters stand in a vertical line.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Orientation {
    Upright,
    Sideways,
    /// Upright side by side in one em.
    Group,
}

/// Characters that stand in one way. Only a group has more than one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct OrientedPart {
    pub(super) characters: Range<usize>,
    pub(super) orientation: Orientation,
}

impl OrientedPart {
    fn new(characters: Range<usize>, orientation: Orientation) -> Self {
        Self {
            characters,
            orientation,
        }
    }

    fn is_group(&self) -> bool {
        self.orientation == Orientation::Group
    }
}

/// Returns the character that stands for `cluster` in its word. A letter whose accent is another
/// character is like one with both, so that `e` and U+0301 stand in the same way as `é`.
pub(super) fn character_in_word(cluster: &str) -> char {
    let mut characters = cluster.chars();
    let first = characters.next().unwrap_or_default();
    let is_accent = |mark| {
        let class = CodePointMapData::<CanonicalCombiningClass>::new().get(mark);
        class != CanonicalCombiningClass::NotReordered && !is_japanese_width(mark)
    };
    if first.is_ascii_alphabetic() && characters.any(is_accent) {
        'é'
    } else {
        first
    }
}

/// The longest number that stands upright.
const UPRIGHT_DIGITS: usize = 4;

/// The longest word of capital letters that stands upright.
const UPRIGHT_CAPITALS: usize = 7;

/// Divides `characters` into the parts that stand in one way each in a vertical line.
///
/// `is_sideways` tells of each character whether it lies on its side by itself, and `settings` in
/// which way it has to stand. Characters that `is_divided` returns true for do not form a group.
pub(super) fn oriented_parts(
    characters: &[char],
    is_sideways: &[bool],
    settings: &[Option<Orientation>],
    is_divided: impl Fn(&Range<usize>) -> bool,
) -> Vec<OrientedPart> {
    let mut parts: Vec<OrientedPart> = Vec::with_capacity(characters.len());
    let mut next = 0;
    while next < characters.len() {
        let rest = next..characters.len();
        let length = rest
            .take_while(|&index| is_in_word(characters, index))
            .count();
        if length > 0 {
            let word = next..next + length;
            next = word.end;
            for part in word_parts(characters, word, &is_divided) {
                match settings[part.characters.start] {
                    Some(setting) => parts.extend(singles(part.characters, setting)),
                    None => parts.push(part),
                }
            }
            continue;
        }
        let before = next.checked_sub(1).map(|index| characters[index]);
        let is_quantity = is_unit_of_number(before, characters[next]);
        let is_sideways = match parts.last() {
            Some(number) if is_quantity => number.orientation == Orientation::Sideways,
            _ => is_sideways[next],
        };
        let orientation = if is_sideways {
            Orientation::Sideways
        } else {
            Orientation::Upright
        };
        let orientation = settings[next].unwrap_or(orientation);
        parts.push(OrientedPart::new(next..next + 1, orientation));
        next += 1;
    }
    parts
}

/// Returns a part for each of `characters`.
fn singles(
    characters: Range<usize>,
    orientation: Orientation,
) -> impl Iterator<Item = OrientedPart> {
    characters.map(move |index| OrientedPart::new(index..index + 1, orientation))
}

/// Returns whether the character at `index` belongs to a word of half-width characters.
///
/// A quotation mark that both languages use does when it has no Japanese character inside.
fn is_in_word(characters: &[char], index: usize) -> bool {
    let before = index.checked_sub(1).map(|index| characters[index]);
    let after = characters.get(index + 1).copied();
    match characters[index] {
        '“' | '‘' => !after.is_some_and(is_japanese_width),
        '”' | '’' => !before.is_some_and(is_japanese_width),
        character => is_western(before, character),
    }
}

/// Divides the word at `word` of `characters` into its parts.
///
/// A short word stands upright unless only spaces separate it from another one. The characters of
/// other words lie on their sides.
fn word_parts(
    characters: &[char],
    word: Range<usize>,
    is_divided: impl Fn(&Range<usize>) -> bool,
) -> Vec<OrientedPart> {
    let is_visible = |&index: &usize| characters[index] != ' ';
    let previous = (0..word.start).rev().find(is_visible);
    let next = (word.end..characters.len()).find(is_visible);
    let mut neighbors = previous.into_iter().chain(next);
    let is_alone = !neighbors.any(|index| is_in_word(characters, index));
    let upright = upright_parts(&characters[word.clone()], word.start);
    upright
        .filter(|parts| {
            let mut groups = parts.iter().filter(|part| part.is_group());
            is_alone && !groups.any(|group| is_divided(&group.characters))
        })
        .unwrap_or_else(|| singles(word, Orientation::Sideways).collect())
}

/// Returns the parts of `word`, which starts at `start`, when it is short enough to stand upright.
fn upright_parts(word: &[char], start: usize) -> Option<Vec<OrientedPart>> {
    let end = start + word.len();
    // Two digits or two marks share one em.
    let parts = |characters: Range<usize>| -> Vec<OrientedPart> {
        if characters.len() == 2 {
            vec![OrientedPart::new(characters, Orientation::Group)]
        } else {
            singles(characters, Orientation::Upright).collect()
        }
    };
    let is_letter = word.len() == 1 && word[0].is_ascii_alphabetic();
    let is_acronym = word.len() <= UPRIGHT_CAPITALS && word.iter().all(char::is_ascii_uppercase);
    if is_letter || is_acronym {
        return Some(singles(start..end, Orientation::Upright).collect());
    }
    let digits = word.iter().take_while(|c| c.is_ascii_digit()).count();
    let marks = &word[digits..];
    let has_only_marks = marks.iter().all(|mark| matches!(mark, '!' | '?'));
    let is_short = digits == 0 || (digits <= UPRIGHT_DIGITS && marks.len() <= 2);
    (has_only_marks && is_short).then(|| {
        let mut number = parts(start..start + digits);
        number.extend(parts(start + digits..end));
        number
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Returns `text` with the parts that lie on their sides in brackets and the groups in
    /// parentheses. A run of the text ends before each `|`.
    fn oriented(text: &str) -> String {
        let runs: Vec<_> = text.split('|').map(|run| (run, None)).collect();
        oriented_runs(&runs)
    }

    /// Returns the texts of `runs`, whose characters have to stand in the way beside them, like
    /// [`oriented`].
    fn oriented_runs(runs: &[(&str, Option<Orientation>)]) -> String {
        let mut characters = Vec::new();
        let mut settings = Vec::new();
        let mut run_ends = Vec::new();
        for (text, setting) in runs {
            for character in text.chars() {
                characters.push(character);
                let is_set = character.is_ascii_graphic() || character == '°';
                settings.push(setting.filter(|_| is_set));
            }
            run_ends.push(characters.len());
        }
        let is_sideways: Vec<bool> = characters
            .iter()
            .map(|&character| {
                is_western(None, character)
                    || matches!(character, ' ' | '°' | '“' | '”' | '‘' | '’')
            })
            .collect();
        let is_divided = |characters: &Range<usize>| {
            let mut run_ends = run_ends.iter();
            run_ends.any(|&end| characters.start < end && end < characters.end)
        };
        let parts = oriented_parts(&characters, &is_sideways, &settings, is_divided);
        let mut result = String::new();
        for chunk in parts.chunk_by(|left, right| {
            left.orientation == Orientation::Sideways && right.orientation == Orientation::Sideways
        }) {
            let range = chunk[0].characters.start..chunk[chunk.len() - 1].characters.end;
            let text: String = characters[range].iter().collect();
            result.push_str(&match chunk[0].orientation {
                Orientation::Upright => text,
                Orientation::Sideways => format!("[{text}]"),
                Orientation::Group => format!("({text})"),
            });
        }
        result
    }

    /// JLREQ 3.2.3 and 3.2.5.
    #[test]
    fn short_words_stand_upright() {
        for (text, expected) in [
            ("第3章", "第3章"),
            ("12月", "(12)月"),
            ("100回", "100回"),
            ("1969年", "1969年"),
            ("A社", "A社"),
            ("xの値", "xの値"),
            ("OECDは", "OECDは"),
            ("OK", "OK"),
            ("ABCDEFG", "ABCDEFG"),
            ("えっ!?なに!!もう!", "えっ(!?)なに(!!)もう!"),
            ("ええ!!!", "ええ!!!"),
            ("ええ????", "ええ????"),
            ("10!!", "(10)(!!)"),
            ("312!", "312!"),
            ("1234!?", "1234(!?)"),
        ] {
            assert_eq!(oriented(text), expected);
        }
    }

    #[test]
    fn other_words_lie_on_their_sides() {
        for text in [
            "12345",
            "10!!!",
            "2,000",
            "3.14",
            "10:30",
            "-5",
            "80%",
            "iPhone",
            "ABCDEFGH",
            "A4",
            "COVID-19",
            "Don’t",
            "It’s",
            "“A”",
            "‘90",
            "200km",
            "What!?",
            "é",
            "Éa",
            "αβ",
            "LV.5",
            "!a",
            "1a!",
            "(1)",
            "$100",
            "€100",
            "5€",
            "€",
            "\u{20A9}5",
            "\u{2212}5",
            "\u{2212}",
            "10\u{2013}20",
            "A\u{2013}B",
            "m²",
            "10³",
            "²",
            "CO₂",
            "x²+1",
            "f′",
            "f‴(x)",
            "N·m",
        ] {
            assert_eq!(oriented(&format!("の{text}の")), format!("の[{text}]の"));
        }
    }

    #[test]
    fn words_in_a_row_lie_on_their_sides() {
        for text in [
            "Chapter 12",
            "12 monkeys",
            "NEW YORK",
            "A  B",
            "1 2 3",
            "€ 5",
            "3 \u{2212} 2",
        ] {
            assert_eq!(oriented(text), format!("[{text}]"));
        }
        assert_eq!(oriented("A　B、C"), "A　B、C");
        assert_eq!(oriented("“山A”川”A"), "[“]山[A”]川[”]A");
        assert_eq!(oriented("山 A 川"), "山[ ]A[ ]川");
    }

    #[test]
    fn a_number_with_marks_stands_upright_up_to_a_length() {
        for digits in 1..=5 {
            for marks in 0..=3 {
                let number = &"12345"[..digits];
                let mark = &"!?!"[..marks];
                let expected = if digits > 4 || marks > 2 {
                    format!("[{number}{mark}]")
                } else {
                    let share = |part: &str| match part.len() {
                        2 => format!("({part})"),
                        _ => part.to_owned(),
                    };
                    share(number) + &share(mark)
                };
                assert_eq!(oriented(&format!("{number}{mark}")), expected);
            }
        }
    }

    #[test]
    fn a_unit_stands_like_its_number() {
        for (text, expected) in [
            ("5㎏", "5㎏"),
            ("25℃", "(25)℃"),
            ("312㎏", "312㎏"),
            ("12345㎏", "[12345㎏]"),
            ("-5℃", "[-5℃]"),
            ("\u{2212}5℃", "[\u{2212}5℃]"),
            ("3.5％の", "[3.5％]の"),
            ("90°", "(90)°"),
            ("12345°", "[12345°]"),
            ("北緯°", "北緯[°]"),
            ("35°40′の", "(35)°(40)′の"),
            ("5′30″の", "5′(30)″の"),
            ("12345′の", "[12345′]の"),
            // The fraction stands upright by its Unicode property.
            ("½の", "½の"),
            ("５㎏", "５㎏"),
            ("１０°の", "１０°の"),
            ("５′３０″の", "５′３０″の"),
            ("１０\u{2034}", "１０\u{2034}"),
            ("Ａ′", "Ａ[′]"),
        ] {
            assert_eq!(oriented(text), expected);
        }
    }

    #[test]
    fn the_runs_of_a_text_divide_no_word() {
        for (text, expected) in [
            ("19|69年", "1969年"),
            ("1|00", "100"),
            ("OE|CD", "OECD"),
            ("COVID-|19", "[COVID-19]"),
            ("123|45", "[12345]"),
            ("A| B", "[A B]"),
            ("312|!", "312!"),
            ("312|㎏", "312㎏"),
            // One em cannot hold characters of two runs.
            ("1|2月", "[12]月"),
            ("!|?", "[!?]"),
            ("1|2!?", "[12!?]"),
            ("12|!?", "(12)(!?)"),
        ] {
            assert_eq!(oriented(text), expected);
        }
    }

    #[test]
    fn a_setting_turns_the_characters_of_its_run_only() {
        let (upright, sideways) = (Some(Orientation::Upright), Some(Orientation::Sideways));
        for (runs, expected) in [
            (vec![("COVID-", None), ("19", upright)], "[COVID-]19"),
            (vec![("COVID-19", upright)], "COVID-19"),
            (vec![("STOP", sideways), ("の", None)], "[STOP]の"),
            (vec![("12", upright), ("月", None)], "12月"),
            (vec![("12", sideways), ("月", None)], "[12]月"),
            (vec![("12", sideways), ("!?", None)], "[12](!?)"),
            (vec![("NEW", upright), (" YORK", None)], "NEW[ YORK]"),
            (vec![("山と川", sideways)], "山と川"),
            (vec![("12345", upright), ("㎏", None)], "12345㎏"),
            (vec![("5", sideways), ("㎏", None)], "[5㎏]"),
            (vec![("5", None), ("㎏", sideways)], "5㎏"),
            (vec![("北緯", None), ("°", upright)], "北緯°"),
            (vec![("90", None), ("°", sideways)], "(90)[°]"),
        ] {
            assert_eq!(oriented_runs(&runs), expected);
        }
    }
}
