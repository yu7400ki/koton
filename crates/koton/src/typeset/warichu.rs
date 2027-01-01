//! The notes in two small lines within a line.
//!
//! The rows of a note are lines of a text of its own. In the line around them, the note is one
//! character that gets another length for each line that a part of it is on.

use std::borrow::Cow;
use std::ops::Range;

use super::character_class::{CharacterClass, is_digit};
use super::cluster::{ClusterKind, ClusteredParagraph};
use super::line::{FittedLine, Measure};
use super::line_break::{
    BreakRank, LineCharacter, LineRow, TextLine, find_line, is_line_end_prohibited,
    is_line_head_prohibited,
};
use super::line_format::{Alignment, LineArea};
use super::spacing::Gap;
use super::stand_in::STAND_IN;
use super::style::TextStyle;
use crate::document::{Decoration, ImageInText, NoteMark, Paragraph, Run, TextOrientation};
use crate::drawing::Role;
use crate::options::WritingMode;

/// The font size of a note as a multiple of that of its run.
const SCALE: f32 = 0.6;

/// The font size of the brackets around a note as a multiple of that of its characters.
const BRACKET_SCALE: f32 = 2.0;

/// The space beside a note without a bracket, in ems of the paragraph.
const SPACE: f32 = 0.25;

/// Returns the offsets of the brackets that enclose the notes of `paragraph`.
pub(super) fn warichu_brackets(paragraph: &Paragraph) -> Vec<usize> {
    let notes = paragraph.parts_with(|decoration| decoration.is_warichu);
    let pairs = notes.into_iter().filter_map(|bytes| {
        let last = closing_bracket(&paragraph.as_str()[bytes.clone()])?;
        Some([bytes.start, bytes.start + last])
    });
    pairs.flatten().collect()
}

/// Returns the offset of the last character of `note` when it closes the bracket that the note starts
/// with.
fn closing_bracket(note: &str) -> Option<usize> {
    let opening = note.chars().next()?;
    let closing = match opening {
        '（' => '）',
        '〔' => '〕',
        '［' => '］',
        '(' => ')',
        '[' => ']',
        _ => return None,
    };
    let mut depth = 0usize;
    let (end, _) = note.char_indices().find(|&(_, character)| {
        if character == opening {
            depth += 1;
        } else if character == closing {
            depth -= 1;
        }
        depth == 0
    })?;
    (end + closing.len_utf8() == note.len()).then_some(end)
}

/// The text of a note between its brackets.
struct NoteText {
    /// The bytes in the text with the note.
    bytes: Range<usize>,
    /// The start of its stand-in in the text around the notes.
    place: usize,
    paragraph: Paragraph,
    /// The index of its first mark in those of the paragraph with the note.
    first_mark: usize,
    has_opening: bool,
    has_closing: bool,
}

/// A paragraph with [`STAND_IN`] in the place of each note, and the texts of the notes.
pub(super) struct NotesApart<'a> {
    pub(super) paragraph: Cow<'a, Paragraph>,
    notes: Vec<NoteText>,
    /// The index in the marks of the original paragraph of each mark outside the notes.
    marks: Vec<usize>,
}

impl<'a> NotesApart<'a> {
    /// Takes the notes out of `original`, whose brackets around notes are at `brackets`.
    pub(super) fn new(original: &'a Paragraph, brackets: &[usize]) -> Self {
        let of_notes = original.parts_with(|decoration| decoration.is_warichu);
        if of_notes.is_empty() {
            return Self {
                paragraph: Cow::Borrowed(original),
                notes: Vec::new(),
                marks: Vec::new(),
            };
        }
        let text = original.as_str();
        let is_bracket = |offset: &usize| brackets.binary_search(offset).is_ok();
        let bracket_at = |offset: usize| {
            let bracket = text[offset..]
                .chars()
                .next()
                .filter(|_| is_bracket(&offset));
            bracket.map_or(0, char::len_utf8)
        };
        let mut paragraph = Paragraph::new();
        let mut notes: Vec<NoteText> = Vec::new();
        let mut next_note = of_notes.into_iter().peekable();
        let heading_end = original.run_in_heading_end();
        for run in original.runs() {
            if Some(run.bytes.start) == heading_end {
                paragraph = paragraph.with_run_in_heading(1);
            }
            if run.bytes.is_empty() || !run.decoration.is_warichu {
                paragraph = paragraph.with_run(&text[run.bytes.clone()], run.decoration.clone());
                continue;
            }
            let orientation = run.decoration.orientation;
            let bracket = Decoration {
                scale: run.decoration.scale * SCALE * BRACKET_SCALE,
                script_position: None,
                ruby: None,
                images: Vec::new(),
                orientation: orientation.filter(|&value| value != TextOrientation::Combined),
                ..run.decoration.clone()
            };
            let mut start = run.bytes.start;
            if let Some(note) = next_note.next_if(|note| note.start == start) {
                let opening = bracket_at(start);
                let content = start + opening..note.end;
                // The last character of the note is a bracket only when it closes the first one.
                let last = text[content.clone()].char_indices().next_back();
                let last = last
                    .map(|(last, _)| content.start + last)
                    .filter(is_bracket);
                let content = content.start..last.unwrap_or(content.end);
                if opening > 0 {
                    paragraph = paragraph.with_run(&text[start..content.start], bracket.clone());
                }
                start = content.start;
                if !content.is_empty() {
                    notes.push(NoteText {
                        bytes: content,
                        place: paragraph.as_str().len(),
                        paragraph: Paragraph::new(),
                        first_mark: 0,
                        has_opening: opening > 0,
                        has_closing: last.is_some(),
                    });
                    paragraph = paragraph.with_run(STAND_IN, Decoration::new().with_warichu());
                }
            }
            if let Some(note) = notes.last_mut() {
                let content = start..run.bytes.end.min(note.bytes.end);
                if content.start < content.end {
                    note.add(run, content.clone(), text);
                    start = content.end;
                }
            }
            if start < run.bytes.end {
                paragraph = paragraph.with_run(&text[start..run.bytes.end], bracket);
            }
        }
        let mut apart = Self {
            paragraph: Cow::Owned(paragraph),
            notes,
            marks: Vec::new(),
        };
        apart.add_images(original.images());
        apart.add_marks(original.note_marks());
        apart
    }

    /// Returns the index of the note whose text has the character at `offset`.
    fn note_at(&self, offset: usize) -> Option<usize> {
        let note = self.notes.partition_point(|note| note.bytes.end <= offset);
        let is_in_note = self.notes.get(note)?.bytes.start <= offset;
        is_in_note.then_some(note)
    }

    fn add_images(&mut self, images: &[ImageInText]) {
        for image in images {
            let length = image.bytes.len();
            let moved = |start: usize| ImageInText {
                bytes: start..start + length,
                image: image.image.clone(),
            };
            match self.note_at(image.bytes.start) {
                Some(note) => {
                    let note = &mut self.notes[note];
                    let image = moved(image.bytes.start - note.bytes.start);
                    note.paragraph = std::mem::take(&mut note.paragraph).with_image_in_text(image);
                }
                None => {
                    let image = moved(self.offset_around(image.bytes.start));
                    self.change_paragraph(|paragraph| paragraph.with_image_in_text(image));
                }
            }
        }
    }

    /// Adds `marks`. One at an end of a note is outside it.
    fn add_marks(&mut self, marks: &[NoteMark]) {
        for (index, mark) in marks.iter().enumerate() {
            let moved = |offset: usize| NoteMark {
                offset,
                ..mark.clone()
            };
            let note = self
                .note_at(mark.offset)
                .filter(|&note| self.notes[note].bytes.start < mark.offset);
            if let Some(note) = note {
                let note = &mut self.notes[note];
                if note.paragraph.note_marks().is_empty() {
                    note.first_mark = index;
                }
                let mark = moved(mark.offset - note.bytes.start);
                note.paragraph = std::mem::take(&mut note.paragraph).with_note_mark(mark);
            } else {
                let mark = moved(self.offset_around(mark.offset));
                self.change_paragraph(|paragraph| paragraph.with_note_mark(mark));
                self.marks.push(index);
            }
        }
    }

    fn change_paragraph(&mut self, change: impl FnOnce(Paragraph) -> Paragraph) {
        let paragraph = std::mem::take(self.paragraph.to_mut());
        self.paragraph = Cow::Owned(change(paragraph));
    }

    /// Returns the offset in the text around the notes of `offset`, which is not inside a note.
    fn offset_around(&self, offset: usize) -> usize {
        let count = self.notes.partition_point(|note| note.bytes.end <= offset);
        let last = self.notes[..count].last();
        last.map_or(offset, |note| {
            note.place + STAND_IN.len() + (offset - note.bytes.end)
        })
    }

    /// Returns the offset in the original text of `offset`, which is in the text around the notes.
    fn original_offset(&self, offset: usize) -> usize {
        let end_of = |note: &NoteText| note.place + STAND_IN.len();
        let count = self.notes.partition_point(|note| end_of(note) <= offset);
        let last = self.notes[..count].last();
        last.map_or(offset, |note| note.bytes.end + (offset - end_of(note)))
    }

    /// Adds the notes to `clustered`, which has the clusters of the text around them and `ranks` for the
    /// breaks. `cluster` returns the clusters of the text of a note and the ranks of its breaks. The
    /// offsets are then those in the original text.
    pub(super) fn add_to(
        self,
        clustered: &mut ClusteredParagraph,
        ranks: &mut [BreakRank],
        style: TextStyle<'_>,
        longest: f32,
        cluster: impl Fn(TextStyle<'_>, &Paragraph) -> (ClusteredParagraph, Vec<BreakRank>),
    ) {
        if self.notes.is_empty() {
            return;
        }
        clustered.move_offsets(
            |offset| self.original_offset(offset),
            |mark| self.marks[mark],
        );
        let mut place = 0;
        for (index, note) in self.notes.into_iter().enumerate() {
            let is_note =
                |cluster: &_| matches!(cluster, ClusterKind::Warichu(note) if *note == index);
            let kinds = clustered.clusters[place..].iter();
            place += kinds.take_while(|cluster| !is_note(&cluster.kind)).count();
            if place == clustered.clusters.len() {
                return;
            }
            note.separate(clustered, ranks, place, SPACE * style.font_size);
            let cluster_note = &mut clustered.clusters[place];
            cluster_note.start = note.bytes.start;
            cluster_note.end = note.bytes.end;
            let (mut content, content_ranks) = cluster(style.warichu(), &note.paragraph);
            let is_in_number = content.starts_in_numbers(note.paragraph.as_str());
            content.move_offsets(
                |offset| note.bytes.start + offset,
                |mark| note.first_mark + mark,
            );
            clustered
                .missing_characters
                .append(&mut content.missing_characters);
            let annotation_start = clustered.annotation_text.len();
            clustered.annotation_text.push_str(&content.annotation_text);
            clustered.warichu.push(Warichu {
                content,
                ranks: content_ranks,
                is_in_number,
                place,
                annotation_start,
                is_closed: note.has_closing,
                start: 0,
                rows: Vec::new(),
                shorter: None,
                rest: None,
            });
            clustered.arrange_warichu(index, longest);
        }
        clustered
            .missing_characters
            .sort_by_key(|&(offset, _)| offset);
    }
}

impl NoteText {
    /// Appends the bytes `content` of `text`, which are a part of `run`.
    fn add(&mut self, run: &Run, content: Range<usize>, text: &str) {
        let in_run = content.start - run.bytes.start..content.end - run.bytes.start;
        let ruby = run.decoration.ruby.as_ref();
        let decoration = Decoration {
            is_warichu: false,
            ruby: ruby.and_then(|ruby| ruby.within(in_run, 0)),
            ..run.decoration.clone()
        };
        self.paragraph = std::mem::take(&mut self.paragraph).with_run(&text[content], decoration);
    }

    /// Sets the spaces and the breaks beside the note, whose cluster is at `place` in `clustered`.
    fn separate(
        &self,
        clustered: &mut ClusteredParagraph,
        ranks: &mut [BreakRank],
        place: usize,
        space: f32,
    ) {
        let text = self.paragraph.as_str();
        let ClusteredParagraph { clusters, gaps, .. } = clustered;
        let widen = |gap: &mut Gap| *gap = Gap::fixed(gap.natural.max(space));
        if self.has_opening {
            gaps[place] = Gap::default();
        } else if place > 0 {
            widen(&mut gaps[place]);
            if text.starts_with(is_line_head_prohibited) {
                ranks[place] = ranks[place].max(BreakRank::Forbidden);
            }
        }
        let marks = clusters[place + 1..].iter();
        let marks = marks
            .take_while(|cluster| cluster.note_mark().is_some())
            .count();
        let next = place + 1 + marks;
        if next == clusters.len() {
            return;
        }
        if self.has_closing {
            gaps[next] = Gap::default();
        } else {
            widen(&mut gaps[next]);
            if text.ends_with(is_line_end_prohibited) {
                for rank in &mut ranks[place + 1..=next] {
                    *rank = (*rank).max(BreakRank::Forbidden);
                }
            }
        }
    }
}

/// A note in two rows, or the rest of one that starts on a line before.
pub(super) struct Warichu {
    content: ClusteredParagraph,
    /// The ranks of the breaks of `content`.
    ranks: Vec<BreakRank>,
    /// For each cluster of `content`, whether it starts between two digits.
    is_in_number: Vec<bool>,
    /// The index of the cluster in the line around the note.
    place: usize,
    /// The start of the annotations of `content` in those of the whole paragraph.
    annotation_start: usize,
    /// Whether a bracket follows.
    is_closed: bool,
    /// The first cluster of `content` that has no line yet.
    start: usize,
    /// The first row, and the second one unless it is empty.
    rows: Vec<FittedLine>,
    /// Rows that are shorter than `rows` because they divide a number.
    shorter: Option<Vec<FittedLine>>,
    /// The first cluster that the next line gets, or `None` when the rows end the note.
    rest: Option<usize>,
}

impl Warichu {
    fn measure(&self, length: f32) -> Measure {
        Measure {
            length,
            font_size: self.content.font_size,
        }
    }

    /// Returns the greatest length of the rows with the spaces after them.
    fn extent(&self) -> f32 {
        let lengths = self
            .rows
            .iter()
            .map(|row| row.length() + self.space_after(row));
        lengths.fold(0.0, f32::max)
    }

    /// Returns the space after a comma, a full stop, or a middle dot at the end of `row` before a bracket.
    fn space_after(&self, row: &FittedLine) -> f32 {
        let last = &self.content.clusters[row.visible_end() - 1];
        let has_space = matches!(
            last.class,
            CharacterClass::Comma | CharacterClass::FullStop | CharacterClass::MiddleDot
        );
        if self.is_closed && has_space {
            last.spacing().line_end_space() * last.font_size
        } else {
            0.0
        }
    }

    /// Returns the end of the first of two rows from the start to `end`: the first break of `rank` or a
    /// better one after which the second row is not the longer one.
    fn first_row_end(&self, end: usize, rank: BreakRank, measure: Measure) -> Option<usize> {
        let length = |start, end| self.content.row(start, end, measure).length();
        let breaks = self.start + 1..end;
        let breaks: Vec<usize> = breaks.filter(|&index| self.ranks[index] <= rank).collect();
        let is_too_short =
            |&index: &usize| length(self.start, index) + measure.tolerance() < length(index, end);
        breaks.get(breaks.partition_point(is_too_short)).copied()
    }

    /// Returns the end of the first of two rows from the start to `end`, whose first one can end at
    /// `middle`, when `middle` is in a number and another break of `rank` or a better one is after it.
    fn end_after_number(&self, middle: usize, end: usize, rank: BreakRank) -> Option<usize> {
        if middle >= end || !self.is_in_number[middle] {
            return None;
        }
        (middle + 1..end).find(|&index| self.ranks[index] <= rank && !self.is_in_number[index])
    }

    /// Returns whether none of the rubies from the start to `end` is longer than `measure`.
    fn holds_rubies(&self, end: usize, measure: Measure) -> bool {
        let rubies = self.content.rubies.iter();
        let mut in_rows = rubies.filter(|ruby| (self.start..end).contains(&ruby.first));
        in_rows.all(|ruby| measure.holds(ruby.extent))
    }

    /// Returns the rows that a line with the room `measure` for them ends with, and the first cluster of
    /// the next line. `None` stands for a row without a character.
    fn divide(
        &self,
        rank: BreakRank,
        measure: Measure,
        alignment: Alignment,
    ) -> Option<([FittedLine; 2], usize)> {
        let count = self.content.clusters.len();
        let row = |start| find_line(&self.content, &self.ranks, start, measure, alignment, rank);
        let first = row(self.start)?;
        if first.end() < count {
            let second = row(first.end())?;
            let rest = second.end();
            if rest < count {
                return Some(([first, second], rest));
            }
        }
        // What follows the note has no room, and the next line needs a part of the note.
        let row = |start, end| {
            self.content
                .fitted_lines(start, end, measure, alignment)
                .next()
        };
        let rests = (self.start + 1..count).rev();
        rests
            .filter(|&index| self.ranks[index] <= rank)
            .find_map(|rest| {
                let rows = |middle| Some([row(self.start, middle)?, row(middle, rest)?]);
                let middle = self.first_row_end(rest, rank, measure)?;
                let after_number = self.end_after_number(middle, rest, rank);
                let rows = after_number.and_then(rows).or_else(|| rows(middle))?;
                Some((rows, rest))
            })
    }
}

impl ClusteredParagraph {
    /// Returns for each cluster whether it starts between two digits of `text`, which is that of the
    /// paragraph.
    fn starts_in_numbers(&self, text: &str) -> Vec<bool> {
        let starts = self.clusters.iter().map(|cluster| cluster.start);
        starts
            .map(|start| {
                let (before, after) = text.split_at(start);
                before.chars().next_back().is_some_and(is_digit) && after.starts_with(is_digit)
            })
            .collect()
    }

    /// Sets the rows of the note at `index` when a line of the length `longest` can have them, and its
    /// length.
    fn arrange_warichu(&mut self, index: usize, longest: f32) {
        let warichu = &mut self.warichu[index];
        let measure = warichu.measure(longest);
        let count = warichu.content.clusters.len();
        let start = warichu.start;
        warichu.shorter = None;
        // No first row ends after this cluster.
        let farthest = warichu.content.farthest_end(start, measure);
        let extent = if warichu.content.farthest_end(farthest, measure) < count {
            f32::INFINITY
        } else {
            let rank = BreakRank::Rule;
            let middle = warichu.first_row_end(count, rank, measure);
            let middle = middle.unwrap_or(count);
            let rows_with = |middle: usize| {
                let rows = [start..middle, middle..count].into_iter();
                let rows = rows.filter(|row| !row.is_empty());
                rows.map(|row| warichu.content.row(row.start, row.end, measure))
                    .collect()
            };
            let rows = rows_with(middle);
            if let Some(after_number) = warichu.end_after_number(middle, count, rank) {
                let longer = rows_with(after_number);
                warichu.shorter = Some(rows);
                warichu.rows = longer;
            } else {
                warichu.rows = rows;
            }
            warichu.extent()
        };
        self.clusters[warichu.place].extent = extent;
    }

    /// Returns the index of the first note from the cluster `end` to the cluster `farthest`.
    pub(super) fn warichu_between(&self, end: usize, farthest: usize) -> Option<usize> {
        let index = self.warichu.partition_point(|note| note.place < end);
        (self.warichu.get(index)?.place <= farthest).then_some(index)
    }

    /// Returns the line that `line_with` returns when the note at `index` has rows that divide a number,
    /// or `None` when the note has no such rows or that line is without it.
    pub(super) fn line_with_shorter_warichu(
        &mut self,
        index: usize,
        line_with: impl FnOnce(&mut Self) -> Option<FittedLine>,
    ) -> Option<FittedLine> {
        let warichu = &mut self.warichu[index];
        let shorter = warichu.shorter.take()?;
        let longer = std::mem::replace(&mut warichu.rows, shorter);
        let place = warichu.place;
        let extent = std::mem::replace(&mut self.clusters[place].extent, warichu.extent());
        let line = line_with(self).filter(|line| line.end() > place);
        if line.is_none() {
            let warichu = &mut self.warichu[index];
            warichu.shorter = Some(std::mem::replace(&mut warichu.rows, longer));
            self.clusters[place].extent = extent;
        }
        line
    }

    /// Returns the line from `start` that ends with a part of the note at `index`, or `None` when the
    /// line should end elsewhere. `can_end_before` is whether the line can end before the note, which it
    /// does when a ruby is longer than the rows.
    pub(super) fn line_with_part_of_warichu(
        &mut self,
        index: usize,
        start: usize,
        rank: BreakRank,
        measure: Measure,
        alignment: Alignment,
        can_end_before: bool,
    ) -> Option<FittedLine> {
        let place = self.warichu[index].place;
        let whole = std::mem::replace(&mut self.clusters[place].extent, 0.0);
        let room = measure.length - self.natural_length(start, place + 1, measure);
        let warichu = &mut self.warichu[index];
        let row_measure = warichu.measure(room);
        let divided = warichu
            .divide(rank, row_measure, alignment.without_hanging())
            .filter(|&(_, rest)| !can_end_before || warichu.holds_rubies(rest, row_measure));
        let Some((rows, rest)) = divided else {
            self.clusters[place].extent = whole;
            return None;
        };
        warichu.rows = rows.into();
        warichu.rest = Some(rest);
        self.clusters[place].extent = match alignment {
            Alignment::Justify(_) => room,
            Alignment::Start | Alignment::Center | Alignment::End => warichu.extent(),
        };
        Some(self.unadjusted_line(start, place + 1, measure, alignment))
    }

    /// Returns the line with nothing but the least part of the note at `start`, or `None` when no note is
    /// there.
    pub(super) fn line_with_least_warichu(
        &mut self,
        start: usize,
        measure: Measure,
        alignment: Alignment,
    ) -> Option<FittedLine> {
        let ClusterKind::Warichu(index) = self.clusters[start].kind else {
            return None;
        };
        let warichu = &mut self.warichu[index];
        let count = warichu.content.clusters.len();
        let next = |start: usize| {
            let mut ends = start + 1..count;
            ends.find(|&end| warichu.ranks[end] != BreakRank::Never)
                .unwrap_or(count)
        };
        let middle = next(warichu.start);
        let end = if middle < count { next(middle) } else { count };
        let rows = [warichu.start..middle, middle..end].into_iter();
        warichu.rows = rows
            .filter(|row| !row.is_empty())
            .map(|row| warichu.content.row(row.start, row.end, measure))
            .collect();
        warichu.rest = Some(end).filter(|&end| end < count);
        self.clusters[start].extent = warichu.extent();
        Some(self.unadjusted_line(start, start + 1, measure, alignment))
    }

    /// Returns whether a line follows one that ends before `end`.
    pub(super) fn has_more_after(&self, end: usize) -> bool {
        let has_rest = match self.clusters[end - 1].kind {
            ClusterKind::Warichu(index) => self.warichu[index].rest.is_some(),
            _ => false,
        };
        has_rest || end < self.clusters.len()
    }

    /// Returns the first cluster of the line after one that ends before `end`. It is the last cluster
    /// again when that is a note with a rest, which then stands for the rest.
    pub(super) fn start_after(&mut self, end: usize, longest: f32) -> usize {
        let last = end - 1;
        let ClusterKind::Warichu(index) = self.clusters[last].kind else {
            return end;
        };
        let warichu = &mut self.warichu[index];
        let Some(rest) = warichu.rest.take() else {
            return end;
        };
        warichu.start = rest;
        self.clusters[last].start = warichu.content.clusters[rest].start;
        self.arrange_warichu(index, longest);
        last
    }
}

impl TextStyle<'_> {
    /// Returns the style of the notes within the lines of a paragraph with this style.
    fn warichu(self) -> Self {
        self.with_size(self.sizes.scaled(self.font_size, SCALE))
    }
}

impl TextLine {
    /// Adds the rows of `warichu` to a line with `style`. They start at `position` and have `extent`
    /// along the line. `next` is where the next character of the line starts, if there is one.
    pub(super) fn add_warichu(
        &mut self,
        warichu: &Warichu,
        style: TextStyle<'_>,
        text: &str,
        (position, extent): (f32, f32),
        next: Option<f32>,
        characters: &mut Vec<LineCharacter>,
    ) {
        let row_style = style.warichu();
        let measure = warichu.measure(extent);
        // The space between two characters belongs to the first one.
        let spaces = warichu.rows.iter().map(|row| {
            let space = warichu.space_after(row);
            let is_longest = row.length() + space + measure.tolerance() >= extent;
            (space, is_longest)
        });
        let spaces: Vec<(f32, bool)> = spaces.collect();
        let area = LineArea::of_measure(measure);
        let rows = warichu.rows.iter().map(|row| {
            let row = row.clone();
            row.place(row_style, &warichu.content, text, area, Alignment::Start)
        });
        let rows: Vec<TextLine> = rows.collect();
        let halves = |index: usize| {
            let reach = rows.get(index).map(|row| row.reach);
            reach.unwrap_or(TextLine::new(row_style).reach)
        };
        let (first, second) = (halves(0), halves(1));
        // The annotations between the rows have a space of their own.
        let between = first.underhang() + second.overhang();
        let half = first.characters + between / 2.0 + second.characters;
        self.reach
            .add_block(half, half + first.overhang(), half + second.underhang());
        let centers = [first.characters - half, half - second.characters];
        let (x, y) = row_style.offset_to_center(style);
        for ((row, center), (space, is_longest)) in rows.into_iter().zip(centers).zip(spaces) {
            let (along_x, along_y) = style.mode.advance(position + row.start);
            let (across_x, across_y) = match style.mode {
                WritingMode::HorizontalTb => (0.0, center),
                WritingMode::VerticalRl => (-center, 0.0),
            };
            let (dx, dy) = (x + along_x + across_x, y + along_y + across_y);
            let first_character = characters.len();
            characters.extend(row.characters.iter().map(|character| LineCharacter {
                start: position + character.start,
                ..*character
            }));
            let index = self.rows.len();
            let end = position + row.extent;
            self.rows.push(LineRow {
                characters: first_character..characters.len(),
                end: match next {
                    Some(next) if is_longest => next,
                    Some(_) => end + space,
                    None => end,
                },
                area_end: next.unwrap_or(position + extent),
                center,
                half: row.reach.characters,
            });
            self.has_text |= row.has_text;
            self.glyphs.extend(row.glyphs.into_iter().map(|mut glyph| {
                glyph.placement = glyph.placement.shifted(dx, dy);
                if matches!(glyph.role, Role::Ruby | Role::NoteMark) {
                    let Range { start, end } = glyph.text;
                    glyph.text = warichu.annotation_start + start..warichu.annotation_start + end;
                }
                glyph
            }));
            self.shapes.extend(row.shapes.into_iter().map(|mut shape| {
                shape.rect = shape.rect.shifted((dx, dy));
                shape
            }));
            self.images.extend(row.images.into_iter().map(|mut image| {
                image.rect = image.rect.shifted((dx, dy));
                image
            }));
            self.note_marks
                .extend(row.note_marks.into_iter().map(|mut mark| {
                    mark.start += position;
                    mark.end += position;
                    mark.row = Some(index);
                    mark
                }));
        }
    }
}
