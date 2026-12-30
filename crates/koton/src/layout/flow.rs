//! The blocks of the body and the notes one after another.

use super::LayoutError;
use super::blocks::BlockToPlace;
use super::builder::{LayoutBuilder, check_count};
use super::composer::{Composer, IndexedBlock, figures};
use super::notes::Part;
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
            Part::Body(_) | Part::BodyBeforeNotes(_) | Part::Note(_) => {
                let run = BlockRun {
                    note: part.note(),
                    blocks: &blocks,
                    is_followed,
                    keeps_space_after: !matches!(part, Part::BodyBeforeNotes(_)),
                };
                run.place(composer, builder, count_limit)?;
                if run.note.is_some() {
                    builder.end_text();
                }
            }
            Part::EmptyLines(count) => builder.push(BlockToPlace::EmptyLines(*count as usize)),
            Part::EndOfBody => builder.end_text(),
        }
        check_count(builder.count(), count_limit)?;
    }
    Ok(())
}

/// Returns the blocks of `part` with their indexes. The page breaks of a note have no effect.
fn blocks_of<'d>(document: &'d Document, part: &Part) -> Vec<IndexedBlock<'d>> {
    let blocks = document.blocks_of(part.note());
    match part {
        Part::Body(range) | Part::BodyBeforeNotes(range) => {
            range.clone().zip(&blocks[range.clone()]).collect()
        }
        Part::Note(_) => {
            let blocks = blocks.iter().enumerate();
            let blocks = blocks.filter(|(_, block)| !matches!(block, Block::PageBreak));
            blocks.collect()
        }
        Part::EmptyLines(_) | Part::EndOfBody => Vec::new(),
    }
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

impl<'d> BlockRun<'_, 'd> {
    fn place(
        &self,
        composer: &Composer<'_>,
        builder: &mut LayoutBuilder<'d>,
        count_limit: usize,
    ) -> Result<(), LayoutError> {
        let last_content = last_content(self.blocks).filter(|_| !self.is_followed);
        let mut figures = figures(self.blocks).peekable();
        let mut next = 0;
        while let Some(&(index, block)) = self.blocks.get(next) {
            let mut end = next + 1;
            let block = if let Some(figure) = figures.next_if(|figure| figure.range.start == next) {
                end = figure.range.end;
                let is_last = last_content.is_some_and(|last| figure.range.contains(&last));
                let figure = composer.figure(self.note, self.blocks, figure, is_last);
                Some(BlockToPlace::Figure(figure))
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
            match block {
                Some(mut block) => {
                    if end == self.blocks.len() && !self.keeps_space_after {
                        block.remove_space_after();
                    }
                    builder.push(block);
                }
                None => {
                    builder.end_text();
                    check_count(builder.count(), count_limit)?;
                    builder.end_page();
                }
            }
            next = end;
            check_count(builder.count(), count_limit)?;
        }
        Ok(())
    }
}
