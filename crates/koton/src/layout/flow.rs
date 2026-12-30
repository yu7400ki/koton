//! The blocks of the body and the notes one after another.

use std::iter;

use super::LayoutError;
use super::blocks::{BlockToPlace, ComposedNotes};
use super::builder::{LayoutBuilder, check_count};
use super::composer::{Composer, IndexedBlock, figures};
use super::notes::{NotesOfMark, Part};
use super::places::Places;
use crate::document::{Block, Document};
use crate::position::TextPosition;

/// Composes and places `parts` of `document` until `builder` has more than `count_limit` bytes, lines,
/// or glyphs.
pub(super) fn place_parts<'d>(
    document: &'d Document,
    parts: &[Part],
    composer: &Composer<'_>,
    builder: &mut LayoutBuilder<'d>,
    count_limit: usize,
) -> Result<(), LayoutError> {
    let blocks: Vec<_> = parts.iter().map(|part| blocks_of(document, part)).collect();
    let are_followed = are_followed(parts, &blocks);
    for ((part, blocks), is_followed) in parts.iter().zip(blocks).zip(are_followed) {
        match part {
            Part::Body(_)
            | Part::BodyWithPageNotes(..)
            | Part::BodyBeforeNotes(_)
            | Part::Note(_) => {
                let page_notes = match part {
                    Part::BodyWithPageNotes(_, notes) => notes.as_slice(),
                    _ => &[],
                };
                let run = BlockRun {
                    note: part.note(),
                    blocks: &blocks,
                    is_followed,
                    keeps_space_after: !matches!(part, Part::BodyBeforeNotes(_)),
                };
                run.place(document, page_notes, composer, builder, count_limit)?;
                if run.note.is_some() {
                    builder.end_text();
                }
            }
            Part::EmptyLines(count) => builder.push(BlockToPlace::EmptyLines(*count as usize)),
            Part::EndOfBody => builder.end_text(),
        }
        check_count(builder.count(), count_limit)?;
    }
    builder.end_page();
    check_count(builder.count(), count_limit)
}

/// Returns the blocks of `part` with their indexes. The page breaks of a note have no effect.
fn blocks_of<'d>(document: &'d Document, part: &Part) -> Vec<IndexedBlock<'d>> {
    let blocks = document.blocks_of(part.note());
    match part {
        Part::Body(range) | Part::BodyWithPageNotes(range, _) | Part::BodyBeforeNotes(range) => {
            range.clone().zip(&blocks[range.clone()]).collect()
        }
        Part::Note(_) => without_page_breaks(blocks),
        Part::EmptyLines(_) | Part::EndOfBody => Vec::new(),
    }
}

fn without_page_breaks(blocks: &[Block]) -> Vec<IndexedBlock<'_>> {
    let blocks = blocks.iter().enumerate();
    let blocks = blocks.filter(|(_, block)| !matches!(block, Block::PageBreak));
    blocks.collect()
}

/// Returns the place of the last block of `blocks` that has a line or an image.
fn last_content(blocks: &[IndexedBlock<'_>]) -> Option<usize> {
    blocks
        .iter()
        .rposition(|(_, block)| !matches!(block, Block::PageBreak))
}

/// Returns for each of `parts` whether a line or an image follows it. Those after the end of the body
/// do not count for the body.
fn are_followed(parts: &[Part], blocks: &[Vec<IndexedBlock<'_>>]) -> Vec<bool> {
    let mut is_followed = false;
    let parts = parts.iter().zip(blocks).rev();
    let mut are_followed: Vec<bool> = parts
        .map(|(part, blocks)| {
            let is_part_followed = is_followed;
            is_followed = match part {
                Part::EndOfBody => false,
                _ => is_followed || last_content(blocks).is_some(),
            };
            is_part_followed
        })
        .collect();
    are_followed.reverse();
    are_followed
}

/// Blocks of the body or of a note that follow each other.
struct BlockRun<'a, 'd> {
    note: Option<usize>,
    blocks: &'a [IndexedBlock<'d>],
    /// Whether a line or an image follows the blocks.
    is_followed: bool,
    /// Whether the empty lines after the last block follow it directly.
    keeps_space_after: bool,
}

impl<'a, 'd> BlockRun<'a, 'd> {
    /// Composes and places the blocks. `page_notes` are the notes of `document` that stand at the ends
    /// of their pages.
    fn place(
        &self,
        document: &'d Document,
        page_notes: &[NotesOfMark],
        composer: &Composer<'_>,
        builder: &mut LayoutBuilder<'d>,
        count_limit: usize,
    ) -> Result<(), LayoutError> {
        let empty_page = builder.empty_places(false).clone();
        for block in self.compose(composer, &empty_page) {
            match block {
                Some(mut block) => {
                    if !page_notes.is_empty() {
                        add_page_notes(document, page_notes, composer, builder, &mut block);
                    }
                    builder.push(block);
                }
                None => {
                    builder.end_text();
                    check_count(builder.count(), count_limit)?;
                    builder.end_page();
                }
            }
            check_count(builder.count(), count_limit)?;
        }
        Ok(())
    }

    /// Composes the blocks one after another for pages like `empty_page`. A page break gives `None`.
    fn compose(
        &self,
        composer: &Composer<'_>,
        empty_page: &Places,
    ) -> impl Iterator<Item = Option<BlockToPlace<'d>>> {
        let last_content = last_content(self.blocks).filter(|_| !self.is_followed);
        let mut figures = figures(self.blocks).peekable();
        let mut next = 0;
        iter::from_fn(move || {
            let &(index, block) = self.blocks.get(next)?;
            let figure = figures.next_if(|figure| figure.range.start == next);
            let next_figure = figures.peek().map(|figure| figure.range.start);
            let text = next..next_figure.unwrap_or(self.blocks.len());
            let mut end = next + 1;
            let mut block = if let Some(figure) = figure {
                end = figure.range.end;
                let is_last = last_content.is_some_and(|last| figure.range.contains(&last));
                let figure = composer.figure(self.note, self.blocks, figure, is_last);
                Some(BlockToPlace::Figure(figure))
            } else if let Some(cut_in) = composer.cut_in(self.note, &self.blocks[text], empty_page)
            {
                end += cut_in.beside.len();
                Some(BlockToPlace::CutIn(cut_in))
            } else {
                match block {
                    Block::Paragraph(paragraph) => {
                        let start = TextPosition::start_of_block(self.note, index);
                        let paragraph = composer.paragraph(start, paragraph, false);
                        Some(BlockToPlace::Paragraph(paragraph))
                    }
                    // An image is a figure.
                    Block::Image(_) | Block::PageBreak => None,
                }
            };
            if let Some(block) = &mut block
                && end == self.blocks.len()
                && !self.keeps_space_after
            {
                block.remove_space_after();
            }
            next = end;
            Some(block)
        })
    }
}

/// Composes those of `page_notes` whose marks are in `block`, and adds them to its paragraphs.
fn add_page_notes<'d>(
    document: &'d Document,
    page_notes: &[NotesOfMark],
    composer: &Composer<'_>,
    builder: &mut LayoutBuilder<'d>,
    block: &mut BlockToPlace<'d>,
) {
    let page_of_notes = builder.empty_places(true).clone();
    let mut compose = |note: usize| {
        let run = BlockRun {
            note: Some(note),
            blocks: &without_page_breaks(document.blocks_of(Some(note))),
            is_followed: false,
            keeps_space_after: true,
        };
        let blocks = run.compose(composer, &page_of_notes).flatten().collect();
        builder.units_of_note(blocks)
    };
    for paragraph in block.paragraphs_mut() {
        let index = paragraph.start.block;
        let first = page_notes.partition_point(|notes| notes.block < index);
        let of_paragraph = page_notes[first..].iter();
        let of_paragraph = of_paragraph.take_while(|notes| notes.block == index);
        paragraph.page_notes = of_paragraph
            .map(|notes| ComposedNotes {
                mark: notes.mark,
                units: notes.notes.iter().copied().flat_map(&mut compose).collect(),
            })
            .collect();
    }
}
