//! The blocks of the body and the notes one after another.

use std::collections::VecDeque;
use std::iter;

use super::LayoutError;
use super::blocks::{BlockToPlace, ComposedNotes, FigureToPlace};
use super::builder::{LayoutBuilder, check_count};
use super::composer::{Composers, Figure, IndexedBlock, figures};
use super::notes::{NotesOfMark, Part};
use super::pages::FlowingBlock;
use super::places::Places;
use crate::document::{Block, Document};
use crate::position::TextPosition;

/// The number of empty lines between the parts of a table whose columns do not fit beside each other.
const LINES_BETWEEN_TABLES: usize = 1;

/// Composes and places `parts` of `document` until `builder` has more than `count_limit` bytes, lines,
/// or glyphs.
pub(super) fn place_parts<'d>(
    document: &'d Document,
    parts: &[Part],
    composers: &Composers<'_>,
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
            | Part::Note(_)
            | Part::Block { .. } => {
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
                run.place(document, page_notes, composers, builder, count_limit)?;
                if matches!(part, Part::Note(_) | Part::Block { .. }) {
                    builder.end_text();
                }
            }
            Part::EmptyLines(count) => builder.push(FlowingBlock {
                block: BlockToPlace::EmptyLines(*count as usize),
                is_span: false,
            }),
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
        Part::Block { block, .. } => blocks
            .get(*block)
            .map(|of_part| (*block, of_part))
            .into_iter()
            .collect(),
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
        composers: &Composers<'_>,
        builder: &mut LayoutBuilder<'d>,
        count_limit: usize,
    ) -> Result<(), LayoutError> {
        let empty_page = builder.empty_places(false).clone();
        for block in self.compose(composers, &empty_page) {
            match block {
                Some(mut block) => {
                    if !page_notes.is_empty() {
                        add_page_notes(document, page_notes, composers, builder, &mut block.block);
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
        composers: &Composers<'_>,
        empty_page: &Places,
    ) -> impl Iterator<Item = Option<FlowingBlock<'d>>> {
        let last_content = last_content(self.blocks).filter(|_| !self.is_followed);
        let mut figures = figures(self.blocks).peekable();
        let mut next = 0;
        // The composed blocks before the next one.
        let mut composed = VecDeque::new();
        let mut is_composed_span = false;
        iter::from_fn(move || {
            while composed.is_empty() {
                let &(index, block) = self.blocks.get(next)?;
                let figure = figures.next_if(|figure| figure.range.start == next);
                let next_figure = figures.peek().map(|figure| figure.range.start);
                let is_span = |&(_, block): &IndexedBlock<'d>| composers.is_span(block);
                let has_span = is_span(&self.blocks[figure.as_ref().map_or(next, |f| f.index)]);
                let composer = composers.composer(has_span);
                let text = &self.blocks[next..next_figure.unwrap_or(self.blocks.len())];
                let next_span = text.iter().position(is_span);
                let mut end = next + 1;
                if let Some(figure) = figure {
                    end = figure.range.end;
                    let is_last = last_content.is_some_and(|last| figure.range.contains(&last));
                    composed.extend(self.compose_figure(composers, &figure, empty_page, is_last));
                } else if let Some(cut_in) = composer.cut_in(
                    self.note,
                    &text[..next_span.unwrap_or(text.len())],
                    empty_page,
                ) {
                    end += cut_in.beside.len();
                    composed.push_back(BlockToPlace::CutIn(cut_in));
                } else if let Block::Paragraph(paragraph) = block {
                    let start = TextPosition::start_of_block(self.note, index);
                    let paragraph = composer.paragraph(start, paragraph, false);
                    composed.push_back(BlockToPlace::Paragraph(paragraph));
                }
                is_composed_span = has_span;
                if let Some(last) = composed.back_mut()
                    && end == self.blocks.len()
                    && !self.keeps_space_after
                {
                    last.remove_space_after();
                }
                next = end;
                if matches!(block, Block::PageBreak) {
                    return Some(None);
                }
            }
            let block = composed.pop_front()?;
            Some(Some(FlowingBlock {
                block,
                is_span: is_composed_span,
            }))
        })
    }

    /// Composes `figure` for pages like `empty_page`. `is_last` states whether neither a line nor an image
    /// follows it.
    fn compose_figure(
        &self,
        composers: &Composers<'_>,
        figure: &Figure,
        empty_page: &Places,
        is_last: bool,
    ) -> Vec<BlockToPlace<'d>> {
        let (index, block) = self.blocks[figure.index];
        let is_span = composers.is_span(block);
        let composer = composers.composer(is_span);
        let position = TextPosition::start_of_block(self.note, index);
        let [captions_before, captions_after] = composer.captions(self.note, self.blocks, figure);
        let mut tables = match block {
            Block::Image(image) => {
                let next = self.blocks.get(figure.range.end).map(|&(_, next)| next);
                let next = next.filter(|next| composers.is_span(next) == is_span);
                return vec![BlockToPlace::Figure(FigureToPlace {
                    position,
                    image,
                    captions_before,
                    captions_after,
                    scale: 1.0,
                    is_before_image: matches!(next, Some(Block::Image(_))),
                    is_last,
                })];
            }
            Block::Table(table) => composer.table(position, table, empty_page.room_for_table()),
            Block::Paragraph(_) | Block::PageBreak => Vec::new(),
        };
        if tables.is_empty() {
            let captions = captions_before.into_iter().chain(captions_after);
            return captions.map(BlockToPlace::Paragraph).collect();
        }
        if let Some(first) = tables.first_mut() {
            first.captions_before = captions_before;
        }
        if let Some(last) = tables.last_mut() {
            last.captions_after = captions_after;
        }
        let mut blocks = Vec::new();
        for table in tables {
            if !blocks.is_empty() {
                blocks.push(BlockToPlace::EmptyLines(LINES_BETWEEN_TABLES));
            }
            blocks.push(BlockToPlace::Table(table));
        }
        blocks
    }
}

/// Composes those of `page_notes` whose marks are in `block`, and adds them to its paragraphs.
fn add_page_notes<'d>(
    document: &'d Document,
    page_notes: &[NotesOfMark],
    composers: &Composers<'_>,
    builder: &mut LayoutBuilder<'d>,
    block: &mut BlockToPlace<'d>,
) {
    let page_of_notes = builder.empty_places(true).clone();
    let composers = composers.without_spans();
    let mut compose = |note: usize| {
        let run = BlockRun {
            note: Some(note),
            blocks: &without_page_breaks(document.blocks_of(Some(note))),
            is_followed: false,
            keeps_space_after: true,
        };
        let blocks = run.compose(&composers, &page_of_notes).flatten();
        builder.units_of_note(blocks.map(|block| block.block).collect())
    };
    for paragraph in block.paragraphs_mut() {
        if paragraph.is_repeated {
            continue;
        }
        let start = (paragraph.start.block, paragraph.start.offset);
        let first = page_notes.partition_point(|notes| notes.paragraph < start);
        let of_paragraph = page_notes[first..].iter();
        let of_paragraph = of_paragraph.take_while(|notes| notes.paragraph == start);
        paragraph.page_notes = of_paragraph
            .map(|notes| ComposedNotes {
                mark: notes.mark,
                units: notes.notes.iter().copied().flat_map(&mut compose).collect(),
            })
            .collect();
    }
}
