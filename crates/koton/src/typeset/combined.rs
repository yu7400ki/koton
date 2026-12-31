//! The characters that a decoration puts side by side in one em of a vertical line.

use std::borrow::Cow;
use std::ops::Range;

use super::character_class::{CharacterClass, classify_upright, is_digit};
use super::cluster::RunPart;
use super::fonts::TextFonts;
use crate::document::{Paragraph, TextOrientation};

/// A character that has the rules of most groups.
const IDEOGRAPH: char = '漢';

/// Characters that stand side by side in one em whatever they are.
#[derive(Debug, Clone)]
pub(super) struct CombinedGroup {
    pub(super) bytes: Range<usize>,
    kind: Kind,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    Digits,
    /// Other characters that have forms of half the width.
    HalfWidth,
    /// Exclamation marks and question marks.
    Dividing,
    Other,
}

impl CombinedGroup {
    /// Returns a character of the class that the group has.
    pub(super) fn character(&self) -> char {
        match self.kind {
            Kind::Digits | Kind::HalfWidth => '0',
            Kind::Dividing => '！',
            Kind::Other => IDEOGRAPH,
        }
    }

    /// Returns the character that has the rules of the group for the text beside it.
    pub(super) fn neighbor(&self) -> char {
        match self.kind {
            Kind::Digits => '０',
            Kind::Dividing => '！',
            Kind::HalfWidth | Kind::Other => IDEOGRAPH,
        }
    }
}

/// Returns the form of half the width of `character` when it is a letter, a digit, or a sign of full width.
fn half_width(character: char) -> char {
    match character {
        '\u{FF01}'..='\u{FF5E}' => {
            char::from_u32(u32::from(character) - 0xFEE0).unwrap_or(character)
        }
        _ => character,
    }
}

/// Returns the groups of the runs `runs` of `paragraph`, which has no line end in its text, in a vertical
/// line. Each run has one between the images in it.
pub(super) fn combined_groups(paragraph: &Paragraph, runs: &[RunPart<'_>]) -> Vec<CombinedGroup> {
    let text = paragraph.as_str();
    let mut groups = Vec::new();
    let mut push = |bytes: Range<usize>| {
        let characters = || text[bytes.clone()].chars();
        if characters().all(char::is_whitespace) {
            return;
        }
        let is_dividing =
            |character| classify_upright(character, None, None) == CharacterClass::Dividing;
        let kind = if characters().all(is_digit) {
            Kind::Digits
        } else if characters().all(is_dividing) {
            Kind::Dividing
        } else if characters().all(|character| half_width(character).is_ascii()) {
            Kind::HalfWidth
        } else {
            Kind::Other
        };
        groups.push(CombinedGroup { bytes, kind });
    };
    for run in runs {
        if run.decoration.orientation != Some(TextOrientation::Combined) {
            continue;
        }
        let mut start = run.bytes.start;
        let images = paragraph.images();
        let first = images.partition_point(|image| image.bytes.start < start);
        let images = images[first..].iter().map(|image| &image.bytes);
        for image in images.take_while(|image| image.start < run.bytes.end) {
            push(start..image.start);
            start = image.end;
        }
        push(start..run.bytes.end);
    }
    groups
}

/// Returns the one of `groups` that has the character at `offset`.
pub(super) fn combined_at(groups: &[CombinedGroup], offset: usize) -> Option<&CombinedGroup> {
    let index = groups.partition_point(|group| group.bytes.end <= offset);
    groups
        .get(index)
        .filter(|group| group.bytes.start <= offset)
}

/// The text of a paragraph with one character in the place of each group.
pub(super) struct RuleText<'a> {
    pub(super) text: Cow<'a, str>,
    /// The ends of the groups in the original text and in this one.
    ends: Vec<(usize, usize)>,
}

impl<'a> RuleText<'a> {
    pub(super) fn new(original: Cow<'a, str>, groups: &[CombinedGroup]) -> Self {
        if groups.is_empty() {
            return Self {
                text: original,
                ends: Vec::new(),
            };
        }
        let mut text = String::with_capacity(original.len());
        let mut ends = Vec::with_capacity(groups.len());
        let mut start = 0;
        for group in groups {
            text.push_str(&original[start..group.bytes.start]);
            text.push(group.neighbor());
            start = group.bytes.end;
            ends.push((start, text.len()));
        }
        text.push_str(&original[start..]);
        Self {
            text: Cow::Owned(text),
            ends,
        }
    }

    /// Returns the offset of the character that is at `original` in the original text. It is not inside
    /// a group.
    pub(super) fn offset(&self, original: usize) -> usize {
        let next = self.ends.partition_point(|&(end, _)| end <= original);
        let last = next.checked_sub(1).map(|index| self.ends[index]);
        last.map_or(original, |(end, offset)| offset + (original - end))
    }
}

/// The characters of a group in the forms in which they are drawn.
pub(super) struct GroupText {
    pub(super) text: String,
    /// The offsets of the characters in this text and in that of the paragraph, and those of its end.
    offsets: Vec<(usize, usize)>,
}

impl GroupText {
    /// Returns `original`, characters of `class`, with the forms of half the width that `fonts` have a glyph
    /// for.
    pub(super) fn new(original: &str, fonts: TextFonts<'_>, class: CharacterClass) -> Self {
        let mut text = String::with_capacity(original.len());
        let mut offsets = Vec::with_capacity(original.len());
        for (offset, character) in original.char_indices() {
            offsets.push((text.len(), offset));
            let narrow = half_width(character);
            text.push(if fonts.prefer(narrow, character, class) {
                narrow
            } else {
                character
            });
        }
        offsets.push((text.len(), original.len()));
        Self { text, offsets }
    }

    /// Returns the offset in the text of the paragraph of the character at `offset`.
    pub(super) fn original_offset(&self, offset: usize) -> usize {
        let index = self.offsets.partition_point(|&(start, _)| start < offset);
        self.offsets[index].1
    }
}
