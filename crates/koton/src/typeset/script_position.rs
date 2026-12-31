//! The characters that superscripts and subscripts belong to.

use std::borrow::Cow;
use std::ops::Range;

use super::character_class::{CharacterClass, classify, is_western};
use super::combined::{CombinedGroup, combined_at};
use super::style::TextStyle;
use crate::document::{Paragraph, ScriptPosition};
use crate::options::WritingMode;

/// The font size of a superscript or a subscript as a multiple of that of its run.
const SCALE: f32 = 0.6;

/// The character that a superscript or a subscript belongs to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Base {
    /// The one before the script.
    Previous,
    /// The one after the script.
    Next,
    /// The script stands alone.
    None,
}

/// The superscripts and the subscripts of one base.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct ScriptGroup {
    pub(super) bytes: Range<usize>,
    pub(super) base: Base,
    /// Whether the characters are a word with their base, which has one orientation. Otherwise, they
    /// are a word of their own.
    pub(super) is_in_word: bool,
}

impl ScriptGroup {
    /// Returns whether the character of this group at `start` has no space and no line end before it,
    /// because it follows another one of the group or the base.
    pub(super) fn joins(&self, start: usize) -> bool {
        self.bytes.start < start || self.base == Base::Previous
    }

    /// Returns whether what follows the characters is set like after a Japanese character, because they
    /// belong to one.
    pub(super) fn ends_like_japanese(&self) -> bool {
        self.base == Base::Previous && !self.is_in_word
    }

    /// Returns the class that the spaces beside the characters depend on.
    pub(super) fn class(&self) -> CharacterClass {
        if self.ends_like_japanese() {
            CharacterClass::Ideograph
        } else {
            CharacterClass::Western
        }
    }
}

/// Returns the group in `groups` that has the character at `start`.
pub(super) fn group_at(groups: &[ScriptGroup], start: usize) -> Option<&ScriptGroup> {
    let index = groups.partition_point(|group| group.bytes.end <= start);
    let group = groups.get(index)?;
    (group.bytes.start <= start).then_some(group)
}

/// Returns the superscripts and the subscripts of `paragraph`, which has the characters `combined` side by
/// side in one em, in the order of the text.
pub(super) fn script_groups(paragraph: &Paragraph, combined: &[CombinedGroup]) -> Vec<ScriptGroup> {
    let text = paragraph.as_str();
    // Returns the character that stands for `character` at `offset`.
    let in_text =
        |offset: usize, character: char| combined_at(combined, offset).map_or(character, |_| '漢');
    let heading_end = paragraph.run_in_heading_end();
    let parts = paragraph.parts_with(|decoration| decoration.script_position.is_some());
    let groups = parts.into_iter().map(|bytes| {
        // A heading and the text after it do not belong together.
        let before = text[..bytes.start]
            .chars()
            .next_back()
            .map(|character| in_text(bytes.start - character.len_utf8(), character))
            .filter(|_| Some(bytes.start) != heading_end);
        let after = text[bytes.end..]
            .chars()
            .next()
            .map(|character| in_text(bytes.end, character))
            .filter(|_| Some(bytes.end) != heading_end);
        let base = base_of(before, &text[bytes.clone()], after);
        let is_in_word = match base {
            Base::Previous => before.is_some_and(|base| is_western(None, base)),
            Base::Next => true,
            Base::None => false,
        };
        ScriptGroup {
            bytes,
            base,
            is_in_word,
        }
    });
    groups.collect()
}

/// Returns the base of `scripts` between the characters `before` and `after`.
///
/// A letter after them is the base when the character before them cannot be: at the start of a phrase,
/// and for a number or a sign after a Japanese character, as in `炭素は¹⁴C`.
fn base_of(before: Option<char>, scripts: &str, after: Option<char>) -> Base {
    let is_letter = |character: char| character.is_alphabetic() && is_western(None, character);
    let class = before.map(|before| classify(before, None, None, WritingMode::HorizontalTb));
    let starts_phrase = match class {
        None => true,
        Some(CharacterClass::Opening | CharacterClass::WesternOpening) => true,
        Some(class) => class.is_space(),
    };
    let is_after_japanese = matches!(
        class,
        Some(CharacterClass::Kana | CharacterClass::Ideograph)
    );
    let has_letters = scripts.chars().any(char::is_alphabetic);
    if after.is_some_and(is_letter) && (starts_phrase || (is_after_japanese && !has_letters)) {
        Base::Next
    } else if class.is_some_and(|class| !class.is_space()) {
        Base::Previous
    } else {
        Base::None
    }
}

impl TextStyle<'_> {
    /// Returns the style of the superscripts and the subscripts of a run with this style.
    pub(super) fn script(self) -> Self {
        self.with_size(self.sizes.scaled(self.font_size, SCALE))
    }

    /// Returns the offset that puts the box of a character with this style at the side `position` of the
    /// box of one with the style `base`.
    pub(super) fn offset_to_script(self, base: Self, position: ScriptPosition) -> (f32, f32) {
        let (x, y) = self.offset_to_annotation_side(base);
        match position {
            ScriptPosition::Superscript => (x, y),
            ScriptPosition::Subscript => {
                let band = |style: Self| style.font.character_band(style.font_size);
                let distance = band(base) - band(self);
                match self.mode {
                    WritingMode::HorizontalTb => (x, y + distance),
                    WritingMode::VerticalRl => (x - distance, y),
                }
            }
        }
    }
}

/// Returns `text` with Western letters in the place of the characters of `groups`. The letters have as
/// many bytes as the characters.
///
/// The characters beside a superscript or a subscript are set like those beside a letter.
pub(super) fn with_letters<'a>(text: &'a str, groups: &[ScriptGroup]) -> Cow<'a, str> {
    if groups.is_empty() {
        return Cow::Borrowed(text);
    }
    let mut replaced = String::with_capacity(text.len());
    let mut start = 0;
    for group in groups {
        replaced.push_str(&text[start..group.bytes.start]);
        let letters =
            text[group.bytes.clone()]
                .chars()
                .map(|character| match character.len_utf8() {
                    1 => 'a',
                    2 => 'á',
                    3 => 'ạ',
                    _ => '𝐚',
                });
        replaced.extend(letters);
        start = group.bytes.end;
    }
    replaced.push_str(&text[start..]);
    Cow::Owned(replaced)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Returns the groups of the paragraph of `before`, the superscript `script`, and `after`.
    fn groups_of(before: &str, script: &str, after: &str) -> Vec<ScriptGroup> {
        script_groups(
            &Paragraph::from(before).superscript(script).text(after),
            &[],
        )
    }

    #[test]
    fn a_script_belongs_to_the_character_before_it() {
        for (before, script, after, is_in_word) in [
            ("x", "2", "", true),
            ("x", "2", "y", true),
            ("10", "2", "山", true),
            ("(a)", "2", "", true),
            ("山", "2", "", false),
            ("山", "2", "山", false),
            // A letter after a script of letters is not its base.
            ("山", "a", "C", false),
            ("」", "14", "C", false),
            ("山", "14", "5", false),
            ("（", "2", "山", false),
        ] {
            let bytes = before.len()..before.len() + script.len();
            let expected = ScriptGroup {
                bytes,
                base: Base::Previous,
                is_in_word,
            };
            assert_eq!(groups_of(before, script, after), [expected]);
        }
    }

    #[test]
    fn a_script_belongs_to_the_letter_after_it() {
        for (before, script) in [
            ("", "14"),
            ("", "a"),
            ("x ", "14"),
            ("　", "a"),
            ("（", "14"),
            ("(", "a"),
            ("は", "14"),
            ("素", "14"),
            ("素", "+"),
        ] {
            let groups = groups_of(before, script, "C");
            assert_eq!(groups.len(), 1);
            assert_eq!((groups[0].base, groups[0].is_in_word), (Base::Next, true));
        }
    }

    #[test]
    fn a_script_can_be_without_a_base() {
        for (before, after) in [("", ""), ("", "山"), ("", "1"), ("a ", " b"), ("　", "山")] {
            let groups = groups_of(before, "2", after);
            assert_eq!(groups.len(), 1);
            assert_eq!((groups[0].base, groups[0].is_in_word), (Base::None, false));
        }
    }

    #[test]
    fn scripts_beside_each_other_have_one_base() {
        let paragraph = Paragraph::from("x")
            .subscript("1")
            .superscript("2")
            .text("y")
            .subscript("3");
        let groups = script_groups(&paragraph, &[]);
        let bytes: Vec<_> = groups.iter().map(|group| group.bytes.clone()).collect();
        assert_eq!(bytes, [1..3, 4..5]);
        assert_eq!(group_at(&groups, 0), None);
        assert_eq!(group_at(&groups, 2), Some(&groups[0]));
        assert_eq!(group_at(&groups, 3), None);
        assert_eq!(group_at(&groups, 4), Some(&groups[1]));
        assert_eq!(group_at(&groups, 5), None);
    }

    #[test]
    fn a_character_of_a_group_joins_the_one_before_it() {
        let joined = |before, script| {
            let group = &groups_of(before, script, "x")[0];
            let start = group.bytes.start;
            let starts = group.bytes.clone();
            let joined = starts.filter(|&start| group.joins(start));
            joined.map(|joined| joined - start).collect::<Vec<_>>()
        };
        assert_eq!(joined("a", "12"), [0, 1]);
        // The base is after the group.
        assert_eq!(joined("", "12"), [1]);
    }

    #[test]
    fn a_heading_and_the_text_after_it_do_not_have_a_base_in_common() {
        let heading = Paragraph::from("x").superscript("1");
        let paragraph = heading.with_run_in_heading(1).superscript("2").text("C");
        let groups = script_groups(&paragraph, &[]);
        let bases = groups.iter().map(|group| (group.bytes.clone(), group.base));
        let bases: Vec<_> = bases.collect();
        assert_eq!(bases, [(1..2, Base::Previous), (2..3, Base::Next)]);
        let heading = Paragraph::new().superscript("1").with_run_in_heading(1);
        assert_eq!(script_groups(&heading.text("C"), &[])[0].base, Base::None);
    }

    #[test]
    fn the_letters_take_the_bytes_of_the_scripts() {
        let paragraph = Paragraph::from("山").superscript("1é漢𠮷").text("川");
        let text = with_letters(paragraph.as_str(), &script_groups(&paragraph, &[])).into_owned();
        assert_eq!(text, "山aáạ𝐚川");
        assert!("aáạ𝐚".chars().all(|letter| is_western(None, letter)));
        assert_eq!(with_letters("山2", &[]), "山2");
    }
}
