//! The words of half-width characters in a vertical line.

use std::ops::Range;

use super::character_class::{is_unit, is_western};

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

/// Divides `characters` into the parts that stand in one way each in a vertical line.
///
/// `is_sideways` tells of each character whether it lies on its side by itself. Characters that
/// `is_divided` returns true for do not form a group.
pub(super) fn oriented_parts(
    characters: &[char],
    is_sideways: &[bool],
    is_divided: impl Fn(&Range<usize>) -> bool,
) -> Vec<OrientedPart> {
    let mut parts: Vec<OrientedPart> = Vec::with_capacity(characters.len());
    let mut upright = upright_ranges(characters).into_iter().peekable();
    let mut next = 0;
    while next < characters.len() {
        let range = upright.next_if(|range| range.start == next);
        let follows_sideways_number = parts.last().is_some_and(|part| {
            part.orientation == Orientation::Sideways && characters[next - 1].is_ascii_digit()
        });
        let single = next..next + 1;
        let (range, orientation) = match range {
            Some(range) if range.len() == 1 => (range, Orientation::Upright),
            Some(range) if !is_divided(&range) => (range, Orientation::Group),
            _ if is_sideways[next] => (single, Orientation::Sideways),
            _ if follows_sideways_number && is_unit(characters[next]) => {
                (single, Orientation::Sideways)
            }
            _ => (single, Orientation::Upright),
        };
        next = range.end;
        parts.push(OrientedPart {
            characters: range,
            orientation,
        });
    }
    parts
}

/// Returns the ranges of `characters` that stand upright in a vertical line
/// although they are half-width.
///
/// A range is one or two digits, two exclamation or question marks, or one
/// such mark. Digits that belong to a longer number or a Western word are
/// excluded.
fn upright_ranges(characters: &[char]) -> Vec<Range<usize>> {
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
                ranges.push(start..start + digits);
            }
            if marks == 2 {
                ranges.push(start + digits..end);
            } else {
                ranges.extend((start + digits..end).map(|index| index..index + 1));
            }
        }
        start = end;
    }
    ranges
}

#[cfg(test)]
mod tests {
    use super::*;

    fn upright(text: &str) -> Vec<String> {
        let characters: Vec<char> = text.chars().collect();
        upright_ranges(&characters)
            .into_iter()
            .map(|range| characters[range].iter().collect())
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
}
