//! The order of the body and the notes in a layout.

use std::ops::Range;

use super::composer::figures;
use crate::document::{Block, Document, NoteMark};
use crate::options::NotePlacement;
use crate::position::{PositionRange, TextPosition};

/// The number of empty lines between the body and the notes after it.
const LINES_BEFORE_NOTES: u32 = 1;

/// A part of a layout, in the order in which the parts are placed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Part {
    /// The blocks of the body with these indexes.
    Body(Range<usize>),
    /// The blocks of the body with these indexes, and the notes that stand at the ends of its pages in the
    /// order of their marks.
    BodyWithPageNotes(Range<usize>, Vec<NotesOfMark>),
    /// The blocks of the body with these indexes, the last of which leaves the space after it to a part
    /// that follows.
    BodyBeforeNotes(Range<usize>),
    /// All blocks of the note with this index.
    Note(usize),
    /// The block of the body or of `note` with this index.
    Block { note: Option<usize>, block: usize },
    /// Empty lines of the body.
    EmptyLines(u32),
    /// The end of the body. What follows does not change the places before it.
    EndOfBody,
}

/// The notes of a mark that are not those of a mark before it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct NotesOfMark {
    /// The block of the body with the mark, and the offset in it of the paragraph or the cell.
    pub(super) paragraph: (usize, usize),
    /// The index of the mark in the paragraph.
    pub(super) mark: usize,
    /// The note of the mark, and those that its text refers to.
    pub(super) notes: Vec<usize>,
}

impl Part {
    /// Returns whether notes stand at the ends of the pages of the part.
    pub(super) fn has_page_notes(&self) -> bool {
        matches!(self, Self::BodyWithPageNotes(_, notes) if !notes.is_empty())
    }

    /// Returns the note that the blocks of the part are in.
    pub(super) fn note(&self) -> Option<usize> {
        match self {
            Self::Note(note) => Some(*note),
            Self::Block { note, .. } => *note,
            Self::Body(_)
            | Self::BodyWithPageNotes(..)
            | Self::BodyBeforeNotes(_)
            | Self::EmptyLines(_)
            | Self::EndOfBody => None,
        }
    }

    /// Returns the text of a part that is laid out alone, or `None` for the parts of the body.
    pub(super) fn range_alone(&self, document: &Document) -> Option<PositionRange> {
        let (note, block) = match self {
            Self::Note(note) => (Some(*note), None),
            Self::Block { note, block } => (*note, Some(*block)),
            Self::Body(_)
            | Self::BodyWithPageNotes(..)
            | Self::BodyBeforeNotes(_)
            | Self::EmptyLines(_)
            | Self::EndOfBody => return None,
        };
        let start = TextPosition {
            note,
            block: block.unwrap_or(0),
            offset: 0,
        };
        let end = match block {
            Some(_) => document.resolve(start.with_offset(usize::MAX)),
            None => document.end_of(note),
        };
        Some(PositionRange::new(start, end))
    }
}

/// Returns the parts of a layout of `document` with its notes at `placement`.
pub(super) fn parts(document: &Document, placement: NotePlacement) -> Vec<Part> {
    let blocks = document.blocks();
    if document.notes().is_empty() || placement == NotePlacement::Hidden {
        return vec![Part::Body(0..blocks.len()), Part::EndOfBody];
    }
    let mut parts = Vec::new();
    let mut order = NoteOrder::new(document);
    let mut start = 0;
    if placement == NotePlacement::AfterParagraph {
        let places = places_after_paragraphs(blocks);
        for marks in places.chunk_by(|(place, _), (next, _)| place == next) {
            let notes = order.take(marks.iter().map(|&(_, mark)| mark));
            if notes.is_empty() {
                continue;
            }
            let last = marks[0].0;
            parts.push(Part::BodyBeforeNotes(start..last + 1));
            parts.extend(notes.into_iter().map(Part::Note));
            if let Block::Paragraph(paragraph) = &blocks[last] {
                parts.push(Part::EmptyLines(paragraph.format().lines_after));
            }
            start = last + 1;
        }
    }
    parts.push(if placement == NotePlacement::PageEnd {
        Part::BodyWithPageNotes(0..blocks.len(), order.take_each(blocks))
    } else {
        Part::Body(start..blocks.len())
    });
    parts.push(Part::EndOfBody);
    let mut notes = order.take(blocks.iter().flat_map(marks_of));
    notes.extend(order.take_rest());
    if !notes.is_empty() {
        parts.push(Part::EmptyLines(LINES_BEFORE_NOTES));
        parts.extend(notes.into_iter().map(Part::Note));
    }
    parts
}

fn marks_of(block: &Block) -> impl DoubleEndedIterator<Item = &NoteMark> {
    let paragraphs = block.paragraphs();
    paragraphs.flat_map(|(_, paragraph)| paragraph.note_marks())
}

/// Returns the marks in `blocks`, each with the index of the block that its note follows, in the order
/// of these blocks and then in that of the marks.
///
/// The notes of a caption follow the image or the table. Those of a heading follow the first text after it, or the
/// heading when no text is before the end of its page.
fn places_after_paragraphs(blocks: &[Block]) -> Vec<(usize, &NoteMark)> {
    let mut last_blocks: Vec<usize> = (0..blocks.len()).collect();
    let indexed: Vec<_> = blocks.iter().enumerate().collect();
    for figure in figures(&indexed) {
        let last = figure.range.end - 1;
        last_blocks[figure.range].fill(last);
    }
    let mut places = Vec::new();
    let mut next_text = None;
    for (index, block) in blocks.iter().enumerate().rev() {
        let place = match block {
            Block::Paragraph(paragraph) if paragraph.is_heading() => next_text.unwrap_or(index),
            Block::Paragraph(paragraph) => {
                if !paragraph.is_blank() {
                    next_text = Some(last_blocks[index]);
                }
                last_blocks[index]
            }
            Block::Table(_) => {
                next_text = Some(last_blocks[index]);
                last_blocks[index]
            }
            Block::Image(_) => index,
            Block::PageBreak => {
                next_text = None;
                index
            }
        };
        places.extend(marks_of(block).rev().map(|mark| (place, mark)));
    }
    places.reverse();
    places.sort_by_key(|&(place, _)| place);
    places
}

/// The notes in the order in which a reader comes to their marks.
struct NoteOrder<'a> {
    document: &'a Document,
    is_taken: Vec<bool>,
}

impl<'a> NoteOrder<'a> {
    fn new(document: &'a Document) -> Self {
        Self {
            document,
            is_taken: vec![false; document.notes().len()],
        }
    }

    /// Takes the notes of `marks` that are not taken yet. The notes that a note refers to follow it.
    fn take(&mut self, marks: impl IntoIterator<Item = &'a NoteMark>) -> Vec<usize> {
        let mut notes = Vec::new();
        let mut next = self.claim(marks);
        while let Some(note) = next.pop() {
            notes.push(note);
            let blocks = self.document.blocks_of(Some(note));
            next.extend(self.claim(blocks.iter().flat_map(marks_of)));
        }
        notes
    }

    /// Takes the notes of each mark in `blocks`, except those of the marks before it.
    fn take_each(&mut self, blocks: &'a [Block]) -> Vec<NotesOfMark> {
        let marks = blocks.iter().enumerate().flat_map(|(block, content)| {
            content.paragraphs().flat_map(move |(start, paragraph)| {
                let marks = paragraph.note_marks().iter().enumerate();
                marks.map(move |(index, mark)| ((block, start), index, mark))
            })
        });
        let notes = marks.map(|(paragraph, mark, note)| NotesOfMark {
            paragraph,
            mark,
            notes: self.take([note]),
        });
        notes.filter(|notes| !notes.notes.is_empty()).collect()
    }

    /// Takes the notes that are left: those without a mark, and then those with marks only among
    /// themselves.
    fn take_rest(&mut self) -> Vec<usize> {
        let mut has_mark = vec![false; self.is_taken.len()];
        let blocks = self.document.notes().iter().flat_map(|note| note.blocks());
        for mark in blocks.flat_map(marks_of) {
            if let Some(has_mark) = has_mark.get_mut(mark.note) {
                *has_mark = true;
            }
        }
        let mut notes = Vec::new();
        for takes_marked in [false, true] {
            for (note, &has_mark) in has_mark.iter().enumerate() {
                if !self.is_taken[note] && (takes_marked || !has_mark) {
                    self.is_taken[note] = true;
                    notes.push(note);
                    let blocks = self.document.blocks_of(Some(note));
                    notes.extend(self.take(blocks.iter().flat_map(marks_of)));
                }
            }
        }
        notes
    }

    /// Returns the notes of `marks` that are not taken yet, the first one last.
    fn claim(&mut self, marks: impl IntoIterator<Item = &'a NoteMark>) -> Vec<usize> {
        let mut notes = Vec::new();
        for mark in marks {
            if let Some(is_taken) = self.is_taken.get_mut(mark.note)
                && !std::mem::replace(is_taken, true)
            {
                notes.push(mark.note);
            }
        }
        notes.reverse();
        notes
    }
}
