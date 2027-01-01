//! The division of a paragraph into lines.

use std::collections::HashMap;
use std::ops::Range;

use icu_segmenter::options::{LineBreakOptions, LineBreakStrictness};
use icu_segmenter::{GraphemeClusterSegmenter, LineSegmenter, LineSegmenterBorrowed};

use super::annotation::{LineGlyph, LineShape};
use super::character_class::{
    CharacterClass, is_dash_character, is_ellipsis, is_japanese_width, is_western,
};
use super::cluster::{Cluster, ClusterKind, ClusteredParagraph, cluster_paragraph};
use super::combined::RuleText;
use super::line::{FittedLine, Justification, Measure, Method, TOLERANCE};
use super::line_format::{Alignment, LineFormat};
use super::script_position::{script_groups, with_letters};
use super::style::TextStyle;
use super::warichu::NotesApart;
use crate::document::{Image, NoteMark, Paragraph};
use crate::drawing::Role;
use crate::geometry::Rect;
use crate::options::{LineAdjustment, WritingMode};

/// A paragraph that is divided into lines.
#[derive(Debug, Default)]
pub(crate) struct ComposedParagraph {
    pub(crate) lines: Vec<TextLine>,
    /// The texts of the annotations, one after another.
    pub(crate) annotation_text: String,
    /// The characters without a glyph and their offsets, in the order of the text. Those of a
    /// ruby have the offset of its base.
    pub(crate) missing_characters: Vec<(usize, char)>,
    /// Whether a line ends where the rules do not allow it.
    pub(super) breaks_rules: bool,
}

impl ComposedParagraph {
    /// Adds the lines of `next`, whose marks of notes follow `mark_count` others. `offset_of` returns
    /// the offset in the text of this paragraph of one in that of `next`.
    pub(super) fn append(
        &mut self,
        mut next: Self,
        mark_count: usize,
        offset_of: impl Fn(usize) -> usize,
    ) {
        self.breaks_rules |= next.breaks_rules;
        let annotation_start = self.annotation_text.len();
        for line in &mut next.lines {
            line.start_byte = offset_of(line.start_byte);
            for character in &mut line.characters {
                character.start_byte = offset_of(character.start_byte);
            }
            for image in &mut line.images {
                image.start_byte = offset_of(image.start_byte);
            }
            for glyph in &mut line.glyphs {
                let Range { start, end } = glyph.text;
                glyph.text = match glyph.role {
                    Role::Body => offset_of(start)..offset_of(end),
                    Role::Ruby | Role::NoteMark => annotation_start + start..annotation_start + end,
                    Role::Emphasis | Role::Underline | Role::NoteSeparator | Role::TableRule => {
                        start..end
                    }
                };
            }
            for note_mark in &mut line.note_marks {
                note_mark.mark += mark_count;
            }
        }
        self.lines.append(&mut next.lines);
        self.annotation_text.push_str(&next.annotation_text);
        let missing = next.missing_characters.into_iter();
        self.missing_characters
            .extend(missing.map(|(offset, character)| (offset_of(offset), character)));
    }
}

/// A line of a paragraph.
#[derive(Debug, Clone)]
pub(crate) struct TextLine {
    /// The offset in the text of the paragraph.
    pub(crate) start_byte: usize,
    /// Whether the line is not the first one of the text between two line ends.
    pub(crate) is_continued: bool,
    /// Whether the line has a character other than a space.
    pub(crate) has_text: bool,
    /// The distance from the edge of the page to the start of the line, from which the glyphs, the
    /// shapes, and the characters are measured.
    pub(crate) start: f32,
    pub(crate) glyphs: Vec<LineGlyph>,
    pub(crate) shapes: Vec<LineShape>,
    /// The characters in the order of the text. Each of them ends where the next one starts,
    /// and the last one at the end of the line.
    pub(crate) characters: Vec<LineCharacter>,
    /// The marks of notes in the order of the text.
    pub(crate) note_marks: Vec<LineNoteMark>,
    /// The images in the order of the text.
    pub(crate) images: Vec<PlacedImageInText>,
    /// The rows of the notes in two small lines, in the order of the text.
    pub(crate) rows: Vec<LineRow>,
    /// The spaces before the parts at the end of the line.
    pub(crate) spaces: Vec<LineSpace>,
    /// The distance to the end of the last character, without the spaces that the line
    /// ends with.
    pub(crate) extent: f32,
    /// The lengths of the rubies before the start of the line and after `extent`.
    pub(super) ruby_before: f32,
    pub(super) ruby_after: f32,
    pub(crate) reach: LineReach,
}

impl TextLine {
    /// Returns a line without characters in a paragraph with `style`.
    pub(super) fn new(style: TextStyle<'_>) -> Self {
        let characters = style.font.character_band(style.font_size) / 2.0;
        Self {
            start_byte: 0,
            is_continued: false,
            has_text: false,
            start: 0.0,
            glyphs: Vec::new(),
            shapes: Vec::new(),
            characters: Vec::new(),
            note_marks: Vec::new(),
            images: Vec::new(),
            rows: Vec::new(),
            spaces: Vec::new(),
            extent: 0.0,
            ruby_before: 0.0,
            ruby_after: 0.0,
            reach: LineReach::of_characters(characters),
        }
    }

    /// Returns whether `part` is one line that starts `space` after the end of this one at least.
    pub(super) fn has_room_for(&self, part: &[Self], space: f32) -> bool {
        let [part] = part else {
            return false;
        };
        let end = self.start + self.extent + self.ruby_after;
        part.start - part.ruby_before >= end + space - TOLERANCE * space
    }

    /// Adds `part`, whose text follows that of this line, in its place.
    pub(super) fn join(&mut self, part: Self, mode: WritingMode) {
        let distance = part.start - self.start;
        let (dx, dy) = mode.advance(distance);
        self.has_text |= part.has_text;
        self.glyphs
            .extend(part.glyphs.into_iter().map(|glyph| LineGlyph {
                placement: glyph.placement.shifted(dx, dy),
                ..glyph
            }));
        self.shapes
            .extend(part.shapes.into_iter().map(|shape| LineShape {
                rect: shape.rect.shifted((dx, dy)),
                ..shape
            }));
        let images = part.images.into_iter();
        self.images.extend(images.map(|image| PlacedImageInText {
            rect: image.rect.shifted((dx, dy)),
            ..image
        }));
        let row_count = self.rows.len();
        self.note_marks
            .extend(part.note_marks.into_iter().map(|mark| LineNoteMark {
                start: mark.start + distance,
                end: mark.end + distance,
                row: mark.row.map(|row| row_count + row),
                ..mark
            }));
        let character_count = self.characters.len();
        self.rows.extend(part.rows.into_iter().map(|row| LineRow {
            characters: character_count + row.characters.start
                ..character_count + row.characters.end,
            end: row.end + distance,
            area_end: row.area_end + distance,
            ..row
        }));
        self.spaces.push(LineSpace {
            next: character_count,
            start: self.extent,
        });
        self.characters
            .extend(part.characters.into_iter().map(|character| LineCharacter {
                start: character.start + distance,
                ..character
            }));
        self.extent = part.extent + distance;
        self.ruby_after = part.ruby_after;
        self.reach = self.reach.union(part.reach);
    }
}

/// The distances from the center of a line to what stands across it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct LineReach {
    /// The distance to both sides of the largest character, which is as large as those of the
    /// paragraph at least.
    pub(crate) characters: f32,
    /// The distance to the start of the characters that are larger than those of the paragraph, with
    /// their annotations. It is 0 without such characters.
    pub(crate) large: f32,
    /// The distance to the end of the same characters, with the underline below them.
    pub(crate) large_end: f32,
    /// The distance to the start of the annotations, or 0 without annotations.
    pub(crate) annotations: f32,
    /// The distance to the end of the place of the underlines below the characters, or 0 without
    /// them.
    pub(crate) underline: f32,
}

impl LineReach {
    /// Returns the reach of characters of one size without anything beside them.
    pub(crate) fn of_characters(characters: f32) -> Self {
        Self {
            characters,
            large: 0.0,
            large_end: 0.0,
            annotations: 0.0,
            underline: 0.0,
        }
    }

    /// Returns the reach of a line with the characters of two lines of one paragraph.
    pub(crate) fn union(self, other: Self) -> Self {
        Self {
            characters: self.characters.max(other.characters),
            large: self.large.max(other.large),
            large_end: self.large_end.max(other.large_end),
            annotations: self.annotations.max(other.annotations),
            underline: self.underline.max(other.underline),
        }
    }

    /// Returns how far the annotations are before the characters.
    pub(crate) fn overhang(self) -> f32 {
        (self.annotations - self.characters).max(0.0)
    }

    /// Returns how far the underlines are after the characters.
    pub(crate) fn underhang(self) -> f32 {
        (self.underline - self.characters).max(0.0)
    }

    /// Adds characters that reach `characters` to both sides, and to `start` and `end` with what is
    /// beside them.
    pub(super) fn add_block(&mut self, characters: f32, start: f32, end: f32) {
        if start > characters {
            self.annotations = self.annotations.max(start);
        }
        if end > characters {
            self.underline = self.underline.max(end);
        }
        if characters > self.characters {
            self.characters = characters;
        }
        self.large = self.large.max(start);
        self.large_end = self.large_end.max(end);
    }

    /// Adds a character with `style` in a line with the style `line`. `underline` is the style of the
    /// largest character with the same underline.
    pub(super) fn add(
        &mut self,
        style: TextStyle<'_>,
        line: TextStyle<'_>,
        has_mark: bool,
        has_ruby: bool,
        underline: Option<TextStyle<'_>>,
    ) {
        // All characters with an underline are as far from other lines as the largest of them.
        let is_large = underline.unwrap_or(style).font_size > line.font_size;
        if !is_large && !has_mark && !has_ruby && underline.is_none() {
            return;
        }
        let characters = style.font.character_band(style.font_size) / 2.0;
        let annotation = style.font.annotation_extent(style.font_size);
        let annotations = f32::from(u8::from(has_mark) + u8::from(has_ruby)) * annotation;
        let (start, after) = match (underline, style.mode) {
            (Some(largest), WritingMode::VerticalRl) => {
                // The marks do not leave the annotation band, though the underline moves them.
                let band = largest.font.annotation_band(largest.font_size);
                let limit = largest.font.character_band(largest.font_size) / 2.0 + band;
                let start = largest.underline_reach() + annotations;
                (start.min(limit), characters)
            }
            (Some(largest), WritingMode::HorizontalTb) => {
                (characters + annotations, largest.underline_reach())
            }
            (None, _) => (characters + annotations, characters),
        };
        if start > characters {
            self.annotations = self.annotations.max(start);
        }
        if after > characters {
            self.underline = self.underline.max(after);
        }
        if is_large {
            self.characters = self.characters.max(characters);
            self.large = self.large.max(start);
            self.large_end = self.large_end.max(after);
        }
    }
}

/// The start of the box of a character, or of a mark before the character at the same offset.
#[derive(Debug, Clone, Copy)]
pub(crate) struct LineCharacter {
    /// The offset in the text of the paragraph.
    pub(crate) start_byte: usize,
    /// The distance from the start of the line.
    pub(crate) start: f32,
}

/// The space before a part at the end of a line. No character has it.
#[derive(Debug, Clone, Copy)]
pub(crate) struct LineSpace {
    /// The index of the first character after it in those of the line.
    pub(crate) next: usize,
    /// The distance from the start of the line.
    pub(crate) start: f32,
}

/// One of the two small lines of a note, or the part of it that is on a line.
#[derive(Debug, Clone)]
pub(crate) struct LineRow {
    /// The indexes in the characters of the line.
    pub(crate) characters: Range<usize>,
    /// The end of the last character from the start of the line, with the space after it.
    pub(crate) end: f32,
    /// The end of the longer row from the start of the line, with the space after it.
    pub(crate) area_end: f32,
    /// The distance across the line from its center to that of the row. It is positive on the side of
    /// the next line.
    pub(crate) center: f32,
    /// The distance from the center of the row to both sides of its characters.
    pub(crate) half: f32,
}

/// An image in the place of characters.
#[derive(Debug, Clone)]
pub(crate) struct PlacedImageInText {
    pub(crate) image: Image,
    /// The start of the characters in the text of the paragraph.
    pub(crate) start_byte: usize,
    /// The place from the start of the line.
    pub(crate) rect: Rect,
}

/// The mark of a note, or the part of it that is on a line.
#[derive(Debug, Clone, Copy)]
pub(crate) struct LineNoteMark {
    /// The index in the marks of the paragraph.
    pub(crate) mark: usize,
    /// The distance from the start of the line.
    pub(crate) start: f32,
    pub(crate) end: f32,
    /// The index of the row that has the mark in those of the line.
    pub(crate) row: Option<usize>,
}

const LINE_HEAD_PROHIBITED: &str = "、。，．・：；？！）］｝」』）〕】〉》”’｠｣｡､･ー〜～‐－ゝゞヽヾ々‼⁇⁈⁉゠〙〗〟ぁぃぅぇぉっゃゅょゎゕゖァィゥェォッャュョヮヵヶ";
const LINE_END_PROHIBITED: &str = "「『（〔【〈《［｛“‘〝｟〘〖｢";
const INSEPARABLE: &str = "―…‥⋯";

pub(super) fn is_line_head_prohibited(character: char) -> bool {
    LINE_HEAD_PROHIBITED.contains(character)
}

pub(super) fn is_line_end_prohibited(character: char) -> bool {
    LINE_END_PROHIBITED.contains(character)
}

fn is_inseparable(character: char) -> bool {
    INSEPARABLE.contains(character)
}

/// Returns whether a break at `byte_offset` puts a character at the end or the start of a line where it
/// may not stand.
fn misplaces_character(text: &str, byte_offset: usize) -> bool {
    let before = text[..byte_offset].chars().next_back();
    let after = text[byte_offset..].chars().next();
    before.is_some_and(is_line_end_prohibited) || after.is_some_and(is_line_head_prohibited)
}

/// Returns whether a rule for the start or the end of a line forbids a break at `byte_offset`.
fn is_forbidden_break(text: &str, byte_offset: usize) -> bool {
    let before = text[..byte_offset].chars().next_back();
    let after = text[byte_offset..].chars().next();
    let between_inseparable = matches!(
        (before, after),
        (Some(left), Some(right)) if left == right && is_inseparable(left)
    );
    misplaces_character(text, byte_offset) || between_inseparable
}

/// Returns the segmenter to pass to [`break_paragraph`].
pub(crate) fn line_segmenter() -> LineSegmenterBorrowed<'static> {
    let mut options = LineBreakOptions::default();
    options.strictness = Some(LineBreakStrictness::Strict);
    LineSegmenter::new_for_non_complex_scripts(options)
}

fn follows_japanese(text: &str, byte_offset: usize) -> bool {
    text[..byte_offset]
        .chars()
        .next_back()
        .is_some_and(is_japanese_width)
}

fn is_japanese_quote_break(text: &str, byte_offset: usize) -> bool {
    let before = text[..byte_offset].chars().next_back();
    let after = text[byte_offset..].chars().next();
    let opens = after == Some('\u{201C}') && before.is_some_and(is_japanese_width);
    let closes = before == Some('\u{201D}') && after.is_some_and(is_japanese_width);
    opens || closes
}

/// Returns the breaks that Japanese text allows in addition to UAX #14, which
/// does not break before an ellipsis or treat curly quotes as brackets.
fn japanese_breaks(text: &str) -> Vec<usize> {
    let mut offsets = Vec::new();
    for (offset, character) in text.char_indices() {
        let break_offset = match character {
            '\u{201C}' => offset,
            '\u{201D}' => offset + character.len_utf8(),
            _ if is_ellipsis(character) => offset,
            _ => continue,
        };
        if is_japanese_quote_break(text, break_offset)
            || (is_ellipsis(character) && follows_japanese(text, break_offset))
        {
            offsets.push(break_offset);
        }
    }
    // Most texts have none of these characters.
    if !offsets.is_empty() {
        let graphemes = GraphemeClusterSegmenter::new().segment_str(text);
        let grapheme_boundaries: Vec<usize> = graphemes.collect();
        offsets.retain(|offset| grapheme_boundaries.binary_search(offset).is_ok());
    }
    offsets
}

/// Returns whether the rules allow a break between an ideograph and `next`.
fn breaks_after_japanese(next: char, segmenter: LineSegmenterBorrowed<'static>) -> bool {
    let text = format!("山{next}");
    let offset = "山".len();
    segmenter
        .segment_str(&text)
        .any(|break_offset| break_offset == offset)
        || japanese_breaks(&text).contains(&offset)
}

/// The number of characters up to which a Western word is not divided.
const UNDIVIDED_WESTERN: usize = 12;

/// Marks after which a long Western word may be divided.
const WESTERN_DIVIDERS: &str = "_/.-:?&=@#";

/// The number of equal marks from which a run of them may be divided.
const DIVISIBLE_MARKS: usize = 4;

/// Returns whether a run of Western characters without spaces may be divided
/// before `index`.
fn divides_western(run: &[char], index: usize) -> bool {
    if run.len() <= UNDIVIDED_WESTERN || !WESTERN_DIVIDERS.contains(run[index - 1]) {
        return false;
    }
    let letters = |characters: &mut dyn Iterator<Item = &char>| {
        characters
            .take_while(|character| character.is_alphanumeric())
            .count()
    };
    let before = letters(&mut run[..index - 1].iter().rev());
    let after = letters(&mut run[index..].iter());
    let in_number = before > 0 && run[index - 2].is_ascii_digit() && run[index].is_ascii_digit();
    match run[index - 1] {
        '-' => before >= 3 && after >= 3,
        '.' | ':' if in_number => false,
        _ => before >= 1 && after >= 1 && index > 3 && run.len() - index >= 2,
    }
}

/// Returns whether a line may break at each byte offset inside a Western word
/// or a run of equal dashes or ellipses.
///
/// Long Western words break after marks such as slashes, and long runs of
/// dashes or ellipses break between pairs. Where the font size changes, which is
/// at the offsets of `size_changes`, such a run ends and the next one starts. A word ends at the
/// offsets of `word_ends`.
fn run_breaks(text: &str, size_changes: &[usize], word_ends: &[usize]) -> HashMap<usize, bool> {
    let characters: Vec<(usize, char, bool)> = text
        .char_indices()
        .map(|(offset, character)| {
            let before = text[..offset].chars().next_back();
            (offset, character, is_western(before, character))
        })
        .collect();
    let mut breaks = HashMap::new();
    let changes_size = |offset: usize| size_changes.binary_search(&offset).is_ok();
    let are_equal_marks = |left: &(usize, char, bool), right: &(usize, char, bool)| {
        left.1 == right.1 && (is_ellipsis(left.1) || is_dash_character(left.1))
    };
    let are_western = |left: &(usize, char, bool), right: &(usize, char, bool)| {
        left.2 && right.2 && word_ends.binary_search(&right.0).is_err()
    };
    let same_run = |left: &(usize, char, bool), right: &(usize, char, bool)| {
        are_western(left, right) || (are_equal_marks(left, right) && !changes_size(right.0))
    };
    for pair in characters.windows(2) {
        let (left, right) = (&pair[0], &pair[1]);
        if are_equal_marks(left, right) && !same_run(left, right) {
            breaks.insert(right.0, true);
        }
    }
    for run in characters.chunk_by(same_run) {
        if run.len() == 1 {
            continue;
        }
        let marks: Vec<char> = run.iter().map(|&(_, character, _)| character).collect();
        for (index, &(offset, _, western)) in run.iter().enumerate().skip(1) {
            let allowed = if western {
                divides_western(&marks, index)
            } else {
                marks.len() >= DIVISIBLE_MARKS && index % 2 == 0 && marks.len() - index >= 2
            };
            breaks.insert(offset, allowed);
        }
    }
    breaks
}

/// How strongly the rules oppose a break, in the order in which to use the breaks.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum BreakRank {
    /// The rules allow the break.
    Rule,
    /// The break divides a word or the base of a ruby, but keeps the characters that may
    /// not start or end a line in their places.
    Permissible,
    /// The break puts a character where the rules forbid it, or divides a dash or a character and its
    /// superscripts and subscripts.
    Forbidden,
    /// The break divides a character.
    Never,
}

impl BreakRank {
    /// The ranks of the breaks that a line can end at.
    const ALLOWED: [Self; 3] = [Self::Rule, Self::Permissible, Self::Forbidden];
}

/// Returns the rank of the break before each cluster and of the one after the last.
fn break_ranks(
    paragraph: &Paragraph,
    ClusteredParagraph {
        clusters,
        grapheme_boundaries,
        heading_end,
        combined,
        ..
    }: &ClusteredParagraph,
    segmenter: LineSegmenterBorrowed<'static>,
) -> Vec<BreakRank> {
    let groups = script_groups(paragraph, combined);
    let rule_text = RuleText::new(with_letters(paragraph.as_str(), &groups), combined);
    let text = &*rule_text.text;
    let mut rule_breaks: Vec<usize> = segmenter.segment_str(text).collect();
    rule_breaks.extend(japanese_breaks(text));
    let ends_of_japanese: Vec<usize> = groups
        .iter()
        .filter(|group| group.ends_like_japanese())
        .map(|group| rule_text.offset(group.bytes.end))
        .collect();
    rule_breaks.retain(|offset| ends_of_japanese.binary_search(offset).is_err());
    rule_breaks.extend(ends_of_japanese.iter().filter(|&&offset| {
        let next = text[offset..].chars().next();
        next.is_none_or(|next| breaks_after_japanese(next, segmenter))
    }));
    rule_breaks.sort_unstable();
    let size_changes: Vec<usize> = clusters
        .windows(2)
        .filter(|pair| pair[0].font_size != pair[1].font_size)
        .map(|pair| rule_text.offset(pair[1].start))
        .collect();
    let run_breaks = run_breaks(text, &size_changes, &ends_of_japanese);
    // The last cluster of the text before the current one.
    let mut last_of_text: Option<&Cluster> = None;
    let mut ranks: Vec<BreakRank> = clusters
        .iter()
        .enumerate()
        .map(|(index, cluster)| {
            let offset = rule_text.offset(cluster.start);
            let is_mark = cluster.note_mark().is_some();
            let previous = last_of_text;
            if !is_mark {
                last_of_text = Some(cluster);
            }
            if index == 0 {
                return BreakRank::Rule;
            }
            if is_mark {
                let before = text[..offset].chars().next_back();
                return if cluster.is_joined || before.is_some_and(is_line_end_prohibited) {
                    BreakRank::Forbidden
                } else {
                    BreakRank::Permissible
                };
            }
            // A line does not end after the marks at the start of the text.
            let Some(previous) = previous else {
                return if misplaces_character(text, offset) {
                    BreakRank::Forbidden
                } else {
                    BreakRank::Permissible
                };
            };
            let in_ruby_base = cluster.ruby.is_some() && cluster.ruby == previous.ruby;
            let in_full_width_word = previous.class == CharacterClass::FullWidthWestern
                && cluster.class == CharacterClass::FullWidthWestern;
            let is_upright_digit = |cluster: &Cluster| {
                cluster.class == CharacterClass::UprightWestern
                    && text[rule_text.offset(cluster.start)..]
                        .starts_with(|first: char| first.is_ascii_digit())
            };
            let in_upright_number = is_upright_digit(previous) && is_upright_digit(cluster);
            let in_dash = cluster.is_dash() && previous.kind == cluster.kind;
            let run_break = run_breaks.get(&offset).copied();
            let starts_text_of_heading =
                Some(cluster.start) == *heading_end && !misplaces_character(text, offset);
            if grapheme_boundaries.binary_search(&cluster.start).is_err() {
                BreakRank::Never
            } else if starts_text_of_heading
                || (run_break == Some(true) || in_upright_number)
                    && !in_ruby_base
                    && !cluster.is_joined
            {
                BreakRank::Rule
            } else if in_dash || cluster.is_joined || is_forbidden_break(text, offset) {
                BreakRank::Forbidden
            } else if rule_breaks.binary_search(&offset).is_ok()
                && run_break.is_none()
                && !in_ruby_base
                && !in_full_width_word
                && !cluster.is_unit_of_number
            {
                BreakRank::Rule
            } else {
                BreakRank::Permissible
            }
        })
        .collect();
    ranks.push(BreakRank::Rule);
    ranks
}

/// Returns the lines from `start` that end at a break of `rank` and fit the measure only by hanging
/// or shrinking, and the longest one that fits without them. The longer ones are first.
fn candidates(
    paragraph: &ClusteredParagraph,
    ranks: &[BreakRank],
    rank: BreakRank,
    start: usize,
    farthest: usize,
    measure: Measure,
    alignment: Alignment,
) -> Vec<FittedLine> {
    let mut candidates = Vec::new();
    for end in (start + 1..=farthest).rev() {
        if ranks[end] != rank {
            continue;
        }
        candidates.extend(paragraph.fitted_lines(start, end, measure, alignment));
        let last = candidates.last();
        if last.is_some_and(|line| line.method() == Method::Natural) {
            break;
        }
    }
    candidates
}

/// Returns the one of `candidates` that suits `justification` best.
fn choose_line(
    mut candidates: Vec<FittedLine>,
    justification: Option<Justification>,
) -> Option<FittedLine> {
    let Some(Justification { adjustment, .. }) = justification else {
        return candidates.pop();
    };
    match adjustment {
        LineAdjustment::LeastChange => candidates
            .into_iter()
            .min_by(|left, right| left.greatest_change().total_cmp(&right.greatest_change())),
        LineAdjustment::ShrinkFirst => {
            let natural = candidates.pop_if(|line| line.method() == Method::Natural);
            if natural.as_ref().is_some_and(FittedLine::is_full) {
                return natural;
            }
            let shortest = candidates.into_iter().min_by_key(FittedLine::end);
            shortest.or(natural)
        }
    }
}

/// Returns the line from `start` that suits `alignment` best. It ends at a break of the best rank that
/// one can end at, which is not worse than `worst`.
pub(super) fn find_line(
    paragraph: &ClusteredParagraph,
    ranks: &[BreakRank],
    start: usize,
    measure: Measure,
    alignment: Alignment,
    worst: BreakRank,
) -> Option<FittedLine> {
    let farthest = paragraph.farthest_end(start, measure);
    let allowed = BreakRank::ALLOWED.into_iter();
    allowed.take_while(|&rank| rank <= worst).find_map(|rank| {
        let lines = candidates(paragraph, ranks, rank, start, farthest, measure, alignment);
        choose_line(lines, alignment.justification())
    })
}

/// Returns the line from `start` that suits `alignment` best and ends at a break of `rank`, which can be
/// in a note.
fn line_with_warichu(
    paragraph: &mut ClusteredParagraph,
    ranks: &[BreakRank],
    rank: BreakRank,
    start: usize,
    measure: Measure,
    alignment: Alignment,
) -> Option<FittedLine> {
    let farthest = paragraph.farthest_end(start, measure);
    let lines = candidates(paragraph, ranks, rank, start, farthest, measure, alignment);
    let end = lines.first().map_or(start, FittedLine::end);
    let note = paragraph.warichu_between(end, farthest);
    let line = note.and_then(|note| {
        let line_with_note = |paragraph: &mut ClusteredParagraph| {
            line_with_warichu(paragraph, ranks, rank, start, measure, alignment)
        };
        paragraph
            .line_with_shorter_warichu(note, line_with_note)
            .or_else(|| {
                let can_end_before = !lines.is_empty();
                paragraph.line_with_part_of_warichu(
                    note,
                    start,
                    rank,
                    measure,
                    alignment,
                    can_end_before,
                )
            })
    });
    line.or_else(|| choose_line(lines, alignment.justification()))
}

/// Adds the marks of `paragraph` without a character to `lines`, each after the character before it.
fn add_invisible_marks(lines: &mut [TextLine], paragraph: &Paragraph) {
    for (index, mark) in paragraph.note_marks().iter().enumerate() {
        if mark.is_visible() {
            continue;
        }
        let next = lines.partition_point(|line| line.start_byte < mark.offset);
        let Some(line) = lines.get_mut(next.saturating_sub(1)) else {
            return;
        };
        let characters = &line.characters;
        let next = characters.partition_point(|character| character.start_byte < mark.offset);
        let place = characters
            .get(next)
            .map_or(line.extent, |character| character.start);
        let before = line.note_marks.partition_point(|other| other.mark < index);
        line.note_marks.insert(
            before,
            LineNoteMark {
                mark: index,
                start: place,
                end: place,
                row: line
                    .rows
                    .iter()
                    .position(|row| row.characters.contains(&next)),
            },
        );
    }
}

/// Shapes `paragraph`, whose shortest line has the length `least_length`.
fn cluster_for_lines(
    style: TextStyle<'_>,
    paragraph: &Paragraph,
    least_length: f32,
) -> ClusteredParagraph {
    let mut clustered = cluster_paragraph(style, paragraph);
    if clustered.longest_ligature > least_length {
        clustered = cluster_paragraph(style.without_ligatures(), paragraph);
    }
    if !clustered.images.is_empty() {
        clustered.shrink_images(least_length);
    }
    clustered
}

/// Shapes `paragraph` for lines whose lengths are from `shortest` to `longest`. `brackets` are the
/// offsets of those that enclose its notes. Returns it with the ranks of its breaks.
fn cluster_with_ranks(
    style: TextStyle<'_>,
    paragraph: &Paragraph,
    (shortest, longest): (f32, f32),
    segmenter: LineSegmenterBorrowed<'static>,
    brackets: &[usize],
) -> (ClusteredParagraph, Vec<BreakRank>) {
    let cluster = |style: TextStyle<'_>, paragraph: &Paragraph| {
        let clustered = cluster_for_lines(style, paragraph, shortest);
        let ranks = break_ranks(paragraph, &clustered, segmenter);
        (clustered, ranks)
    };
    let apart = NotesApart::new(paragraph, brackets);
    let (mut clustered, mut ranks) = cluster(style, &apart.paragraph);
    apart.add_to(&mut clustered, &mut ranks, style, longest, cluster);
    (clustered, ranks)
}

/// Returns the length of `paragraph`, which has no line end in its text, on one line, and that of its
/// longest part that no line divides by the rules. A note in two small lines counts for nothing in
/// the second one. `brackets` are the offsets of those that enclose the notes.
pub(super) fn measure_text(
    style: TextStyle<'_>,
    paragraph: &Paragraph,
    segmenter: LineSegmenterBorrowed<'static>,
    brackets: &[usize],
) -> (f32, f32) {
    let lengths = (f32::INFINITY, f32::INFINITY);
    let (clustered, ranks) = cluster_with_ranks(style, paragraph, lengths, segmenter, brackets);
    let measure = Measure {
        length: f32::INFINITY,
        font_size: style.font_size,
    };
    let clusters = &clustered.clusters;
    // A line that is as long as its text has no room for a ruby beyond its base.
    let length_of = |range: Range<usize>| clustered.natural_length(range.start, range.end, measure);
    let mut undivided = 0.0_f32;
    let mut start = 0;
    for end in 1..=clusters.len() {
        if ranks[end] == BreakRank::Rule {
            let part = &clusters[start..end];
            let is_note = |cluster: &&Cluster| matches!(cluster.kind, ClusterKind::Warichu(_));
            let notes = part.iter().filter(is_note);
            let of_notes: f32 = notes.map(|cluster| cluster.extent).sum();
            undivided = undivided.max(length_of(start..end) - of_notes);
            start = end;
        }
    }
    let whole = if clusters.is_empty() {
        0.0
    } else {
        length_of(0..clusters.len())
    };
    (whole, undivided)
}

/// Composes `paragraph`, which has no line end in its text, into lines at the places of `format`.
/// `brackets` are the offsets of those that enclose its notes.
pub(super) fn break_paragraph(
    style: TextStyle<'_>,
    paragraph: &Paragraph,
    format: LineFormat,
    segmenter: LineSegmenterBorrowed<'static>,
    brackets: &[usize],
) -> ComposedParagraph {
    let text = paragraph.as_str();
    if text.is_empty() && !paragraph.note_marks().iter().any(NoteMark::is_visible) {
        let mut line = TextLine {
            start: format.area(0).line_start(0.0, format.alignment),
            ..TextLine::new(style)
        };
        add_invisible_marks(std::slice::from_mut(&mut line), paragraph);
        return ComposedParagraph {
            lines: vec![line],
            annotation_text: String::new(),
            missing_characters: Vec::new(),
            breaks_rules: false,
        };
    }
    let longest = format.greatest_length();
    let lengths = (format.least_length(), longest);
    let (mut clustered, ranks) = cluster_with_ranks(style, paragraph, lengths, segmenter, brackets);

    let mut lines = Vec::new();
    let mut breaks_rules = false;
    let mut start = 0usize;
    while start < clustered.clusters.len() {
        let area = format.area(lines.len());
        let measure = area.measure;
        let alignment = format.alignment;
        let found = BreakRank::ALLOWED.into_iter().find_map(|rank| {
            line_with_warichu(&mut clustered, &ranks, rank, start, measure, alignment)
                .map(|line| (line, rank))
        });
        breaks_rules |= !matches!(found, Some((_, BreakRank::Rule)));
        let line = found
            .map(|(line, _)| line)
            .or_else(|| clustered.line_with_least_warichu(start, measure, alignment))
            .unwrap_or_else(|| {
                let end = (start + 1..ranks.len())
                    .find(|&end| ranks[end] != BreakRank::Never)
                    .unwrap_or(clustered.clusters.len());
                clustered.unadjusted_line(start, end, measure, alignment)
            });
        let end = line.end();
        let is_at_start = format.is_last_at_start && !clustered.has_more_after(end);
        let (line, alignment) = if is_at_start {
            let alignment = Alignment::Start;
            let line = clustered.unadjusted_line(start, end, measure, alignment);
            (line, alignment)
        } else {
            let line = clustered.with_aligned_ruby(line, alignment, measure);
            (line, alignment)
        };
        let is_continued = !lines.is_empty();
        lines.push(TextLine {
            is_continued,
            ..line.place(style, &clustered, text, area, alignment)
        });
        start = clustered.start_after(end, longest);
    }
    add_invisible_marks(&mut lines, paragraph);
    ComposedParagraph {
        lines,
        annotation_text: clustered.annotation_text,
        missing_characters: clustered.missing_characters,
        breaks_rules,
    }
}

#[cfg(test)]
mod tests {
    use super::super::character_class::classify;
    use super::super::line_format::Alignment;
    use super::super::orientation::GlyphPlacement;
    use super::super::spacing::Gap;
    use super::super::test_support::*;
    use super::*;
    use crate::document::{Decoration, ParagraphFormat, TextOrientation};
    use crate::options::WritingMode;

    fn lines_of(
        paragraph: &Paragraph,
        measure: Measure,
        justification: Option<Justification>,
    ) -> Vec<TextLine> {
        let font = test_font();
        let style = text_style(&font, TEST_FONT_SIZE, WritingMode::HorizontalTb);
        break_paragraph(
            style,
            paragraph,
            line_format(measure, justification),
            line_segmenter(),
            &[],
        )
        .lines
    }

    /// Returns the greatest change of `gaps` that adds up to `growth`, or `None` when they cannot
    /// take it.
    ///
    /// The change of each gap is a function of one number, whose whole part is the number of the
    /// stages that are used up. The function searches for that number.
    fn greatest_change(gaps: &[Gap], growth: f64) -> Option<f64> {
        let stages = |gap: &Gap| {
            let values = if growth > 0.0 {
                gap.stretch.to_vec()
            } else {
                gap.shrink.to_vec()
            };
            values.into_iter().map(f64::from).collect::<Vec<f64>>()
        };
        let gaps: Vec<Vec<f64>> = gaps.iter().map(stages).collect();
        let change = |gap: &[f64], reach: f64| -> f64 {
            let parts = gap.iter().zip(0..);
            parts
                .map(|(value, stage)| value * (reach - f64::from(stage)).clamp(0.0, 1.0))
                .sum()
        };
        let total = |reach: f64| -> f64 { gaps.iter().map(|gap| change(gap, reach)).sum() };
        let (mut low, mut high) = (0.0, 4.0);
        if total(high) < growth.abs() - 0.01 * f64::from(TEST_FONT_SIZE) {
            return None;
        }
        for _ in 0..60 {
            let middle = (low + high) / 2.0;
            if total(middle) < growth.abs() {
                low = middle;
            } else {
                high = middle;
            }
        }
        Some(gaps.iter().map(|gap| change(gap, high)).fold(0.0, f64::max))
    }

    /// Returns the least change with which a line from `start` to `end` fits `length`, or `None`
    /// when it does not. The clusters have no ruby.
    fn least_change_at(
        paragraph: &ClusteredParagraph,
        start: usize,
        end: usize,
        length: f64,
    ) -> Option<(f64, bool)> {
        let em = f64::from(TEST_FONT_SIZE);
        let clusters = &paragraph.clusters[start..end];
        let is_blank = |cluster: &&Cluster| cluster.class.is_space();
        let blank_end = clusters.iter().rev().take_while(is_blank).count();
        let visible = &clusters[..clusters.len() - blank_end];
        let visible = if visible.is_empty() {
            clusters
        } else {
            visible
        };
        let indent = clusters.iter().take_while(is_blank).count();
        let mut gaps = paragraph.gaps[start..start + visible.len()].to_vec();
        gaps[0] = Gap::default();
        for gap in gaps.iter_mut().take(indent + 1) {
            *gap = gap.rigid();
        }
        let sum = |extents: &[Cluster]| -> f64 {
            extents
                .iter()
                .map(|cluster| f64::from(cluster.extent))
                .sum()
        };
        let spaces: f64 = gaps.iter().map(|gap| f64::from(gap.width)).sum();
        let natural = sum(visible) + spaces;
        let tolerance = 0.01 * em;
        // A line that lacks a length has it as its value when its spaces cannot grow enough.
        let value = |growth: f64| {
            if growth.abs() <= tolerance {
                return Some(0.0);
            }
            greatest_change(&gaps, growth).or((growth > 0.0).then_some(growth))
        };
        let last = visible.last().expect("a line has a cluster");
        if natural <= length + tolerance {
            if end == paragraph.clusters.len() {
                return Some((0.0, true));
            }
            let rest = length - natural;
            let end_space = f64::from(last.spacing().line_end_space()) * em;
            let end_space = if end_space <= rest + tolerance {
                end_space
            } else {
                0.0
            };
            return value(rest - end_space).map(|value| (value, true));
        }
        let hangs = visible.len() > 1
            && matches!(last.class, CharacterClass::Comma | CharacterClass::FullStop);
        let hung = hangs.then(|| value(length - (natural - f64::from(last.extent))));
        let values = [value(length - natural), hung.flatten()];
        let least = values.into_iter().flatten().reduce(f64::min)?;
        Some((least, false))
    }

    /// Checks each line of `paragraph` against all lines that could start at the same place.
    fn check_least_changes(paragraph: &Paragraph, characters: u32) {
        let font = test_font();
        let text = paragraph.as_str();
        let style = text_style(&font, TEST_FONT_SIZE, WritingMode::HorizontalTb);
        let clustered = cluster_paragraph(style, paragraph);
        let ranks = break_ranks(paragraph, &clustered, line_segmenter());
        let measure = Measure::of_characters(characters, TEST_FONT_SIZE);
        let length = f64::from(measure.length);
        let lines = lines_of(paragraph, measure, Some(Justification::default()));
        let clusters = &clustered.clusters;
        let index_of = |byte: usize| clusters.partition_point(|cluster| cluster.start < byte);
        for (index, line) in lines.iter().enumerate() {
            let start = index_of(line.start_byte);
            let end = lines.get(index + 1);
            let end = end.map_or(clusters.len(), |next| index_of(next.start_byte));
            let candidates_of = |rank: BreakRank| {
                let ends = (start + 1..=clusters.len()).filter(|&end| ranks[end] == rank);
                let lines = ends.filter_map(|end| {
                    let (value, is_natural) = least_change_at(&clustered, start, end, length)?;
                    Some((end, value, is_natural))
                });
                let mut lines: Vec<(usize, f64, bool)> = lines.collect();
                let natural = lines.iter().filter(|line| line.2).map(|line| line.0);
                let longest = natural.max();
                lines.retain(|line| !line.2 || Some(line.0) == longest);
                lines
            };
            let ranks = [
                BreakRank::Rule,
                BreakRank::Permissible,
                BreakRank::Forbidden,
            ];
            let candidates = ranks.map(candidates_of).into_iter();
            let Some(candidates) = candidates.into_iter().find(|lines| !lines.is_empty()) else {
                continue;
            };
            let chosen = candidates.iter().find(|line| line.0 == end);
            let context = format!("{text:?} at {characters}, line {index}: {candidates:?}");
            let (_, value, _) = chosen.unwrap_or_else(|| panic!("{context}: {end}"));
            let least = candidates
                .iter()
                .map(|line| line.1)
                .fold(f64::MAX, f64::min);
            assert!(*value < least + 1e-3, "{context}: {end}");
        }
    }

    #[test]
    fn no_other_line_changes_its_spaces_less() {
        let mut state = 7_u64;
        let mut below = |limit: usize| {
            state = state
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1);
            (state >> 33) as usize % limit
        };
        let pieces = [
            "あ", "い", "か", "山", "川", "っ", "、", "、", "。", "「", "」", "（", "）", "・",
            "！", "……", "――", "\u{3000}", " ", "ab", "Wi-Fi", "12", "a",
        ];
        for _ in 0..500 {
            let count = 10 + below(60);
            let text: String = (0..count).map(|_| pieces[below(pieces.len())]).collect();
            check_least_changes(&Paragraph::from(&*text), 2 + below(24) as u32);
        }
    }

    #[test]
    fn the_longest_of_equal_lines_is_chosen() {
        let font = test_font();
        let style = text_style(&font, TEST_FONT_SIZE, WritingMode::HorizontalTb);
        let paragraph = cluster_paragraph(style, &Paragraph::from("あいう"));
        let measure = Measure::of_characters(3, TEST_FONT_SIZE);
        let lines =
            [3, 2, 1].map(|end| paragraph.unadjusted_line(0, end, measure, Alignment::Start));
        let line = choose_line(lines.into(), Some(Justification::default()));
        assert_eq!(line.map(|line| line.end()), Some(3));
    }

    #[test]
    fn ligatures_do_not_make_a_line_longer() {
        for font in test_fonts() {
            for mode in [WritingMode::HorizontalTb, WritingMode::VerticalRl] {
                let style = text_style(&font, TEST_FONT_SIZE, mode);
                for text in ["ffi", "山の━―――", "――━", "か゚か゚", "office"] {
                    let paragraph = Paragraph::from(text);
                    let lines = |ems| {
                        let format = justified(Measure::of_characters(ems, TEST_FONT_SIZE));
                        break_paragraph(style, &paragraph, format, line_segmenter(), &[]).lines
                    };
                    for ems in 1..4 {
                        let limit = (ems as f32 + 0.01) * TEST_FONT_SIZE;
                        let longest = lines(ems)
                            .iter()
                            .map(|line| line.extent)
                            .fold(0.0, f32::max);
                        assert!(longest <= limit, "{text} {mode:?} {ems}: {longest}");
                    }
                    // Longer lines have the ligatures of the font.
                    let glyphs = lines(10)
                        .iter()
                        .map(|line| line.glyphs.len())
                        .sum::<usize>();
                    let characters = text.chars().count();
                    assert!(glyphs < characters, "{text} {mode:?}: {glyphs}");
                }
            }
        }
    }

    #[test]
    fn the_shortest_line_decides_on_the_ligatures() {
        let font = test_font();
        let style = text_style(&font, TEST_FONT_SIZE, WritingMode::HorizontalTb);
        let paragraph = Paragraph::from("山の━―――");
        for (first_indent, rest_indent) in [(0.0, 5.0), (5.0, 0.0)] {
            let format = ParagraphFormat::new()
                .with_first_indent(first_indent)
                .with_rest_indent(rest_indent);
            let measure = Measure::of_characters(6, TEST_FONT_SIZE);
            let alignment = Alignment::Justify(Justification::default());
            let format = LineFormat::new(&format, measure, measure.font_size, alignment, None);
            let lines = break_paragraph(style, &paragraph, format, line_segmenter(), &[]).lines;
            let glyphs: usize = lines.iter().map(|line| line.glyphs.len()).sum();
            assert_eq!(glyphs, 6, "{first_indent} {rest_indent}");
        }
    }

    #[test]
    fn a_dash_keeps_its_line_without_ligatures() {
        for font in test_fonts() {
            let style = text_style(&font, TEST_FONT_SIZE, WritingMode::HorizontalTb);
            let last_line = |text: &str| -> Vec<u32> {
                let format = justified(Measure::of_characters(2, TEST_FONT_SIZE));
                let paragraph = Paragraph::from(text);
                let mut lines =
                    break_paragraph(style, &paragraph, format, line_segmenter(), &[]).lines;
                let line = lines.pop().expect("a line");
                line.glyphs.iter().map(|glyph| glyph.glyph_id).collect()
            };
            assert_eq!(last_line("━―――山山――"), last_line("山山――"));
        }
    }

    #[test]
    fn lines_fit_within_page_width() {
        let font = test_font();
        let text = "あいうえおかきくけこ";
        let page_width = TEST_FONT_SIZE * 3.2;
        let paragraph = Paragraph::from(text);
        let lines = break_paragraph(
            text_style(&font, TEST_FONT_SIZE, WritingMode::HorizontalTb),
            &paragraph,
            justified(Measure::new(page_width, TEST_FONT_SIZE)),
            line_segmenter(),
            &[],
        )
        .lines;
        assert!(
            lines.len() >= 4,
            "expected wrapped lines, got {}",
            lines.len()
        );
        for (index, _) in lines.iter().enumerate() {
            let text_of_line = line_text(text, &lines, index);
            assert!(
                text_of_line.chars().count() <= 3,
                "line exceeds three characters: {text_of_line:?}"
            );
        }
    }

    /// Returns the lines of `text` as the base of a ruby in lines of three characters.
    ///
    /// The rules of UAX #14 do not apply to the breaks in such a text.
    fn lines_of_ruby_base(text: &str) -> Vec<String> {
        let font = test_font();
        let lines = break_paragraph(
            text_style(&font, TEST_FONT_SIZE, WritingMode::HorizontalTb),
            &Paragraph::new().ruby(text, "か"),
            justified(Measure::new(TEST_FONT_SIZE * 3.0, TEST_FONT_SIZE)),
            line_segmenter(),
            &[],
        )
        .lines;
        (0..lines.len())
            .map(|index| line_text(text, &lines, index).to_owned())
            .collect()
    }

    #[test]
    fn line_head_prohibited_characters_never_start_lines() {
        let starts_line = |character: char| {
            let lines = lines_of_ruby_base(&format!("あいう{character}えお"));
            lines.iter().any(|line| line.starts_with(character))
        };
        assert!(starts_line('か'), "other characters start lines");
        // The classes of JLREQ 3.1.7.
        for characters in [
            "」』）］｝〕】〉》〟〙〗｠”’｣",
            "‐－〜～゠",
            "！？‼⁇⁈⁉",
            "・：；･",
            "。．｡",
            "、，､",
            "ヽヾゝゞ々",
            "ー",
            "ぁぃぅぇぉっゃゅょゎゕゖァィゥェォッャュョヮヵヶ",
        ] {
            for character in characters.chars() {
                assert!(!starts_line(character), "a line starts with {character:?}");
            }
        }

        let font = test_font();
        let text = "あいう～えおかきく。さしすせそ」たちつてと！なにぬねのーはひふへほ？まみむめも…やゆよ、らりるれろ』わをん―";
        let paragraph = Paragraph::from(text);
        let lines = break_paragraph(
            text_style(&font, TEST_FONT_SIZE, WritingMode::HorizontalTb),
            &paragraph,
            justified(Measure::new(TEST_FONT_SIZE * 3.2, TEST_FONT_SIZE)),
            line_segmenter(),
            &[],
        )
        .lines;
        assert!(
            lines.len() > 3,
            "expected several lines, got {}",
            lines.len()
        );
        let mut covered = 0usize;
        for (index, line) in lines.iter().enumerate() {
            assert_eq!(line.start_byte, covered);
            let text_of_line = line_text(text, &lines, index);
            if let Some(first) = text_of_line.chars().next() {
                assert!(
                    !is_line_head_prohibited(first),
                    "line starts with prohibited {first:?}: {text_of_line:?}"
                );
            }
            covered = line.start_byte + text_of_line.len();
        }
        assert_eq!(covered, text.len());
    }

    #[test]
    fn brackets_and_punctuation_are_prohibited_at_the_matching_line_edge() {
        use CharacterClass::*;
        let characters = ('\u{21}'..='\u{7E}')
            .chain('\u{2010}'..='\u{2049}')
            .chain('\u{3000}'..='\u{30FF}')
            .chain('\u{FF00}'..='\u{FF9F}');
        for character in characters {
            let class = classify(character, None, None, WritingMode::HorizontalTb);
            match class {
                Closing | Comma | FullStop | MiddleDot | Dividing => {
                    assert!(is_line_head_prohibited(character), "{character}");
                }
                Opening => assert!(is_line_end_prohibited(character), "{character}"),
                _ => {}
            }
        }
    }

    #[test]
    fn line_end_prohibited_characters_never_end_lines() {
        let ends_line = |character: char| {
            let lines = lines_of_ruby_base(&format!("あい{character}うえお"));
            lines.iter().any(|line| line.ends_with(character))
        };
        assert!(ends_line('か'), "other characters end lines");
        // The class of JLREQ 3.1.8.
        for character in "「『（［｛〔【〈《〝〘〖｟“‘｢".chars() {
            assert!(!ends_line(character), "a line ends with {character:?}");
        }

        let font = test_font();
        let text = "あいう「えおかきく『さしすせそ（たちつてと〔なにぬねの【はひふへほ〈まみむめも《やゆよらりるれろ」";
        let paragraph = Paragraph::from(text);
        let lines = break_paragraph(
            text_style(&font, TEST_FONT_SIZE, WritingMode::HorizontalTb),
            &paragraph,
            justified(Measure::new(TEST_FONT_SIZE * 3.2, TEST_FONT_SIZE)),
            line_segmenter(),
            &[],
        )
        .lines;
        assert!(
            lines.len() > 3,
            "expected several lines, got {}",
            lines.len()
        );
        for index in 0..lines.len() - 1 {
            let text_of_line = line_text(text, &lines, index);
            let last = text_of_line.chars().next_back();
            assert!(
                !last.is_some_and(is_line_end_prohibited),
                "line ends with prohibited {last:?}: {text_of_line:?}"
            );
        }
    }

    #[test]
    fn kinsoku_prohibits_breaks_around_punctuation() {
        assert!(is_line_head_prohibited('。'));
        assert!(is_line_head_prohibited('～'));
        assert!(is_line_head_prohibited('ー'));
        assert!(!is_line_head_prohibited('―'));
        assert!(!is_line_head_prohibited('…'));
        assert!(is_line_end_prohibited('「'));
        assert!(is_forbidden_break("あ。い", 3));
        assert!(is_forbidden_break("あ「い", 6));
        assert!(!is_forbidden_break("あい。", 3));
        for character in "―…‥⋯".chars() {
            let text = format!("あ{character}{character}い");
            let between = "あ".len() + character.len_utf8();
            assert!(
                is_forbidden_break(&text, between),
                "break between consecutive {character:?} must be forbidden"
            );
        }
    }

    #[test]
    fn empty_paragraph_produces_one_empty_line() {
        let font = test_font();
        let empty = Paragraph::from("");
        let lines = break_paragraph(
            text_style(&font, TEST_FONT_SIZE, WritingMode::HorizontalTb),
            &empty,
            justified(Measure::new(100.0, TEST_FONT_SIZE)),
            line_segmenter(),
            &[],
        )
        .lines;
        assert_eq!(lines.len(), 1);
        assert_eq!(lines[0].start_byte, 0);
        assert!(lines[0].glyphs.is_empty());

        let result = layout_paragraphs(
            &font,
            &["あ", "", "い"],
            TEST_FONT_SIZE * 3.2,
            TEST_LINE_HEIGHT,
        );
        assert_eq!(result.len(), 3);
        let empty_page = &result[1];
        assert_eq!((empty_page.start.block, empty_page.start.offset), (1, 0));
        assert!(empty_page.body.upright.is_empty());
    }

    #[test]
    fn inseparable_runs_wrap_within_page_width_and_cover_text() {
        let font = test_font();
        let page_width = TEST_FONT_SIZE * 2.5;
        for text in [
            "あ――――――――",
            "あ…………………",
            "わーーーーーーーー",
            "う。」』）！？",
        ] {
            let paragraph = Paragraph::from(text);
            let lines = break_paragraph(
                text_style(&font, TEST_FONT_SIZE, WritingMode::HorizontalTb),
                &paragraph,
                justified(Measure::new(page_width, TEST_FONT_SIZE)),
                line_segmenter(),
                &[],
            )
            .lines;
            let mut covered = 0usize;
            for (index, line) in lines.iter().enumerate() {
                assert_eq!(
                    line.start_byte, covered,
                    "lines must cover {text:?} in order"
                );
                let text_of_line = line_text(text, &lines, index);
                let line_width = line
                    .glyphs
                    .iter()
                    .filter_map(|glyph| match glyph.placement {
                        GlyphPlacement::Upright { x, .. } => {
                            Some(x + glyph_ink(&font, glyph.glyph_id, TEST_FONT_SIZE)[2])
                        }
                        GlyphPlacement::Sideways { .. } => None,
                    })
                    .fold(0.0, f32::max);
                assert!(
                    line_width <= page_width + 0.01,
                    "line {text_of_line:?} of {text:?} has width {line_width}, page width is {page_width}"
                );
                covered = line.start_byte + text_of_line.len();
            }
            assert_eq!(covered, text.len(), "lines must cover all of {text:?}");
        }
    }

    #[test]
    fn ruby_base_characters_stay_on_one_line() {
        let font = test_font();
        let paragraph = Paragraph::new().text("あい").ruby("漢字", "か").text("う");
        let result = layout_runs(
            &font,
            paragraph,
            horizontal_options(TEST_FONT_SIZE * 3.0, TEST_LINE_HEIGHT),
        );
        assert_eq!(
            page_starts(&result),
            vec![(0, 0), (0, "あい".len())],
            "ruby base characters must stay on one line"
        );
        assert!(result[0].ruby.upright.is_empty());
        assert_eq!(result[1].ruby.upright.len(), 1);
    }

    #[test]
    fn a_character_divided_by_runs_stays_on_one_line() {
        let font = test_font();
        for mode in [WritingMode::HorizontalTb, WritingMode::VerticalRl] {
            let paragraph = Paragraph::new().text("あか").emphasis("\u{FF9E}い");
            let lines = break_paragraph(
                text_style(&font, TEST_FONT_SIZE, mode),
                &paragraph,
                justified(Measure::new(TEST_FONT_SIZE, TEST_FONT_SIZE)),
                line_segmenter(),
                &[],
            )
            .lines;
            let starts: Vec<usize> = lines.iter().map(|line| line.start_byte).collect();
            assert_eq!(starts, [0, "あ".len(), "あか\u{FF9E}".len()]);
        }
    }

    #[test]
    fn ruby_run_boundaries_follow_kinsoku_rules() {
        let font = test_font();
        let paragraph = Paragraph::new().ruby("あい", "か").text("。い");
        let result = layout_runs(
            &font,
            paragraph,
            horizontal_options(TEST_FONT_SIZE * 3.0, TEST_LINE_HEIGHT),
        );
        assert_eq!(
            page_starts(&result),
            vec![(0, 0), (0, "あい。".len())],
            "a line must not end before a head-prohibited character at a run boundary"
        );
        assert_eq!(result[0].ruby.upright.len(), 1);
        assert!(result[1].ruby.upright.is_empty());
    }

    #[test]
    fn long_ruby_base_wraps_at_grapheme_boundaries() {
        let font = test_font();
        let result = layout_runs(
            &font,
            Paragraph::new().ruby("あ「いうえ", "かき"),
            horizontal_options(TEST_FONT_SIZE * 2.0, TEST_LINE_HEIGHT),
        );
        assert_eq!(
            page_starts(&result),
            vec![(0, 0), (0, "あ".len()), (0, "あ「い".len())]
        );
        let body_counts = result
            .iter()
            .map(|page| page.body.upright.len())
            .collect::<Vec<_>>();
        assert_eq!(body_counts, vec![1, 2, 2]);
        assert_eq!(result[0].ruby.upright.len(), "かき".chars().count());
        assert!(result[1].ruby.upright.is_empty());
        assert!(result[2].ruby.upright.is_empty());
    }

    #[test]
    fn curly_quotes_allow_breaks_in_japanese_context() {
        let text = "あ、“い”う";
        let opening = text.find('“').expect("opening quote");
        let closing_break = text.find('”').expect("closing quote") + '”'.len_utf8();
        assert_eq!(japanese_breaks(text), vec![opening, closing_break]);
        assert!(japanese_breaks("said “hello” to").is_empty());

        let font = test_font();
        let result = layout_runs(
            &font,
            Paragraph::from(text),
            horizontal_options(TEST_FONT_SIZE * 3.0, TEST_LINE_HEIGHT),
        );
        assert_eq!(
            page_starts(&result),
            vec![(0, 0), (0, opening), (0, closing_break)],
            "a line must break around quotes in Japanese context"
        );
    }

    #[test]
    fn quote_breaks_stay_on_grapheme_boundaries() {
        let text = "あ、“い”\u{3099}う";
        let opening = text.find('“').expect("opening quote");
        assert_eq!(japanese_breaks(text), vec![opening]);
    }

    fn allowed_run_breaks(text: &str) -> Vec<&str> {
        let mut offsets: Vec<usize> = run_breaks(text, &[], &[])
            .into_iter()
            .filter_map(|(offset, allowed)| allowed.then_some(offset))
            .collect();
        offsets.sort_unstable();
        offsets.iter().map(|&offset| &text[..offset]).collect()
    }

    #[test]
    fn long_western_words_are_divided_after_marks() {
        assert_eq!(allowed_run_breaks("Lighthouse_01"), ["Lighthouse_"]);
        assert_eq!(
            allowed_run_breaks("settings/network/advanced.json"),
            [
                "settings/",
                "settings/network/",
                "settings/network/advanced."
            ]
        );
        for mark in "_/.-:?&=@#".chars() {
            let word = format!("abcdefg{mark}hijklmn");
            assert_eq!(allowed_run_breaks(&word), [format!("abcdefg{mark}")]);
        }
        for word in [
            "abcdefg+hijklmn",
            "20260102:030405",
            "Wi-Fi",
            "well-known",
            "1,234/9,999",
            "internationalization",
            "3.14159265358979",
            "My_Wi-Fi",
        ] {
            assert!(allowed_run_breaks(word).is_empty(), "{word}");
        }
    }

    #[test]
    fn long_western_words_keep_enough_characters_on_both_lines() {
        for (divided, undivided) in [
            // The word is longer than 12 characters.
            ("abcdefg/|hijkl", "abcdefg/hijk"),
            // A hyphen has three letters on both sides.
            ("abc-|defghijklm", "ab-cdefghijklm"),
            ("abcdefghij-|klm", "abcdefghijk-lm"),
            // Another mark leaves four characters before the break and two after it.
            ("abc/|defghijklm", "ab/cdefghijklm"),
            ("abcdefghijk/|lm", "abcdefghijkl/m"),
        ] {
            let (first, second) = divided.split_once('|').expect("the word is divided");
            assert_eq!(allowed_run_breaks(&format!("{first}{second}")), [first]);
            assert!(allowed_run_breaks(undivided).is_empty(), "{undivided}");
        }
    }

    #[test]
    fn half_width_small_kana_do_not_start_lines() {
        for character in '\u{FF67}'..='\u{FF70}' {
            let divided = divided(&[&format!("アイ{character}ウ")], WritingMode::HorizontalTb);
            assert_eq!(divided, format!("ア|イ{character}|ウ"));
        }
    }

    fn divided(runs: &[&str], mode: WritingMode) -> String {
        let paragraph = runs
            .iter()
            .fold(Paragraph::new(), |paragraph, run| paragraph.text(run));
        divided_clusters(&paragraph, mode)
    }

    /// Returns the clusters of `paragraph` with a `|` between those that a line may end between.
    fn divided_clusters(paragraph: &Paragraph, mode: WritingMode) -> String {
        let text = paragraph.as_str();
        let font = test_font();
        let clustered = cluster_paragraph(text_style(&font, TEST_FONT_SIZE, mode), paragraph);
        let ranks = break_ranks(paragraph, &clustered, line_segmenter());
        let clusters = clustered.clusters.iter().zip(&ranks).enumerate();
        clusters
            .map(|(index, (cluster, &rank))| {
                let characters = &text[cluster.start..cluster.end];
                if index > 0 && rank == BreakRank::Rule {
                    format!("|{characters}")
                } else {
                    characters.to_owned()
                }
            })
            .collect()
    }

    /// The note at JLREQ 3.1.10 c.
    #[test]
    fn upright_numbers_are_divided_between_their_digits() {
        use WritingMode::{HorizontalTb, VerticalRl};
        for (runs, expected) in [
            (["1969年", ""], "1|9|6|9|年"),
            (["19", "69年"], "1|9|6|9|年"),
            (["312!", ""], "3|1|2!"),
            (["1234!?", ""], "1|2|3|4!?"),
            (["12月", ""], "12|月"),
            (["1", "2月"], "12|月"),
            (["12345", "円"], "12345|円"),
            (["OECD", "が"], "OECD|が"),
        ] {
            assert_eq!(divided(&runs, VerticalRl), expected);
        }
        assert_eq!(divided(&["1969年"], HorizontalTb), "1969|年");
        let with_ruby = Paragraph::new().ruby("1969", "あ");
        assert_eq!(divided_clusters(&with_ruby, VerticalRl), "1969");
    }

    #[test]
    fn signs_of_currencies_are_divided_like_the_dollar_sign() {
        for text in [
            "約$100の",
            "約100$の",
            "約$か",
            "は“$5”の",
            "($3.50)",
            "A$$の",
            "$—5",
            "https://example.com/?$=100",
        ] {
            for mode in [WritingMode::HorizontalTb, WritingMode::VerticalRl] {
                let expected = divided(&[text], mode);
                for sign in ["\u{20AC}", "\u{A3}", "\u{A5}", "\u{20A9}"] {
                    let text = text.replace('$', sign);
                    assert_eq!(divided(&[&text], mode), expected.replace('$', sign));
                }
            }
        }
    }

    #[test]
    fn characters_that_a_setting_turns_are_divided_like_others() {
        let upright = Decoration::new().with_orientation(TextOrientation::Upright);
        let sideways = Decoration::new().with_orientation(TextOrientation::Sideways);
        let paragraph = Paragraph::new()
            .decorated("12345", upright.clone())
            .text("の")
            .decorated("COVID-19", upright)
            .text("の")
            .decorated("312", sideways);
        assert_eq!(
            divided_clusters(&paragraph, WritingMode::VerticalRl),
            "1|2|3|4|5|の|COVID-1|9|の|312"
        );
    }

    /// JLREQ 3.1.10.
    #[test]
    fn a_number_is_not_divided_from_its_unit() {
        use WritingMode::{HorizontalTb, VerticalRl};
        for (text, horizontal, vertical) in [
            ("約5㎏の", "約|5㎏|の", "約|5㎏|の"),
            ("約312㎏の", "約|312㎏|の", "約|3|1|2㎏|の"),
            ("約５㎏の", "約|５㎏|の", "約|５㎏|の"),
            ("約１０％の", "約|１０％|の", "約|１|０％|の"),
            ("約五㎏の", "約|五|㎏|の", "約|五|㎏|の"),
        ] {
            assert_eq!(divided(&[text, ""], HorizontalTb), horizontal);
            assert_eq!(divided(&[text, ""], VerticalRl), vertical);
        }
        assert_eq!(divided(&["5", "㎏の"], VerticalRl), "5㎏|の");
    }

    #[test]
    fn long_runs_of_marks_are_divided_between_pairs() {
        assert!(allowed_run_breaks("………").is_empty());
        assert_eq!(allowed_run_breaks("…………"), ["……"]);
        assert_eq!(allowed_run_breaks("―――――"), ["――"]);
        assert_eq!(allowed_run_breaks("………………"), ["……", "…………"]);
    }

    fn assert_candidates_on_grapheme_boundaries(text: &str) {
        let grapheme_boundaries: Vec<usize> =
            GraphemeClusterSegmenter::new().segment_str(text).collect();
        for offset in line_segmenter().segment_str(text) {
            assert!(
                grapheme_boundaries.binary_search(&offset).is_ok(),
                "line break offset {offset} of {text:?} is not a grapheme boundary"
            );
        }
        for offset in japanese_breaks(text) {
            assert!(
                grapheme_boundaries.binary_search(&offset).is_ok(),
                "quote break offset {offset} of {text:?} is not a grapheme boundary"
            );
        }
    }

    fn sample_paragraph_texts() -> Vec<String> {
        let json: serde_json::Value =
            serde_json::from_str(include_str!("../../../../fixtures/sample-document.json"))
                .expect("the sample is JSON");
        json["blocks"]
            .as_array()
            .expect("blocks must be an array")
            .iter()
            .map(|block| {
                assert_eq!(block["type"], "paragraph");
                block["runs"]
                    .as_array()
                    .expect("paragraph runs must be an array")
                    .iter()
                    .map(|run| run["text"].as_str().expect("run text must be a string"))
                    .collect()
            })
            .collect()
    }

    #[test]
    fn sample_document_breaks_fall_on_grapheme_boundaries() {
        for text in sample_paragraph_texts() {
            assert_candidates_on_grapheme_boundaries(&text);
        }
    }

    #[test]
    fn unicode_cluster_breaks_fall_on_grapheme_boundaries() {
        for text in [
            "か\u{3099}き\u{3099}く\u{3099}け\u{3099}こ\u{3099}あ、“い”\u{3099}う",
            "葛\u{E0100}の葉、\u{908A}\u{E0101}が揺れる。",
            "👨\u{200D}👩\u{200D}👧\u{200D}👦家族と\u{2764}\u{FE0F}\u{200D}\u{1F525}が歩く、“明日”へ。",
        ] {
            assert_candidates_on_grapheme_boundaries(text);
        }
    }
}
