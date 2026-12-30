//! The composition of the blocks of a document.

use std::ops::Range;

use icu_segmenter::LineSegmenterBorrowed;

use super::builder::{FigureToPlace, ParagraphToPlace};
use crate::document::{Block, Caption, Image, Paragraph};
use crate::font::Font;
use crate::options::{Frame, LayoutOptions, LineRoom, Metrics};
use crate::typeset::{
    FontSizes, LayoutFonts, LineFormat, Measure, TextStyle, compose_paragraph, line_segmenter,
};

/// An image with the captions around it.
pub(super) struct Figure<'a> {
    /// The indexes of the captions and the image.
    pub(super) range: Range<usize>,
    /// The index of the image.
    index: usize,
    image: &'a Image,
}

/// Returns the images of `blocks` with their captions.
pub(super) fn figures(blocks: &[Block]) -> impl Iterator<Item = Figure<'_>> {
    blocks.iter().enumerate().filter_map(|(index, block)| {
        let Block::Image(image) = block else {
            return None;
        };
        let before = blocks[..index].iter().rev();
        let count_before = before
            .take_while(|block| is_caption(block, Caption::OfNext))
            .count();
        let after = blocks[index + 1..].iter();
        let count_after = after
            .take_while(|block| is_caption(block, Caption::OfPrevious))
            .count();
        Some(Figure {
            range: index - count_before..index + 1 + count_after,
            index,
            image,
        })
    })
}

fn is_caption(block: &Block, caption: Caption) -> bool {
    matches!(block, Block::Paragraph(paragraph) if paragraph.caption() == Some(caption))
}

/// Divides the text of a document into lines.
pub(super) struct Composer<'a> {
    body_font: &'a Font,
    fonts: &'a LayoutFonts,
    options: &'a LayoutOptions,
    frame: Frame,
    metrics: Metrics,
    room: LineRoom,
    measure: Measure,
    sizes: FontSizes,
    segmenter: LineSegmenterBorrowed<'static>,
}

impl<'a> Composer<'a> {
    pub(super) fn new(
        body_font: &'a Font,
        fonts: &'a LayoutFonts,
        options: &'a LayoutOptions,
        frame: Frame,
        metrics: Metrics,
        room: LineRoom,
    ) -> Self {
        let measure = frame.measure(room, &metrics);
        Self {
            body_font,
            fonts,
            options,
            frame,
            metrics,
            room,
            measure,
            sizes: FontSizes::new(metrics.font_size, frame.largest_size(measure, &metrics)),
            segmenter: line_segmenter(),
        }
    }
    /// Composes `paragraph`, which is the block at `block`. A paragraph that `is_caption` takes the
    /// places of its figure instead of a number of lines.
    pub(super) fn paragraph<'d>(
        &self,
        block: usize,
        paragraph: &'d Paragraph,
        is_caption: bool,
    ) -> ParagraphToPlace<'d> {
        let mut format = paragraph.format().clone();
        if is_caption {
            format.line_span = None;
        }
        let alignment = self.options.line_alignment(format.alignment, self.room);
        let font_size = self.sizes.scaled(self.sizes.body, format.scale);
        let style = TextStyle {
            font: self.body_font,
            fonts: self.fonts.unnamed().with_name(format.font.as_deref()),
            sizes: self.sizes,
            font_size,
            mode: self.frame.writing_mode(),
            has_ligatures: true,
        };
        let line_format = LineFormat::new(&format, self.measure, font_size, alignment);
        ParagraphToPlace {
            block,
            note_marks: paragraph.note_marks(),
            composed: compose_paragraph(style, paragraph, line_format, self.segmenter),
            metrics: self
                .metrics
                .of_paragraph(self.body_font, &format, font_size),
            format,
            is_heading: paragraph.heading().is_some() && paragraph.run_in_heading_end().is_none(),
        }
    }

    /// Composes the captions of `figure`, which is among `blocks`. `is_last` states whether neither a
    /// line nor an image follows.
    pub(super) fn figure<'d>(
        &self,
        blocks: &'d [Block],
        figure: Figure<'d>,
        is_last: bool,
    ) -> FigureToPlace<'d> {
        let captions = |indexes: Range<usize>| {
            let captions = indexes.filter_map(|index| match &blocks[index] {
                Block::Paragraph(paragraph) => Some(self.paragraph(index, paragraph, true)),
                Block::Image(_) | Block::PageBreak => None,
            });
            captions.collect()
        };
        let Figure {
            range,
            index,
            image,
        } = figure;
        FigureToPlace {
            block: index,
            image,
            captions_before: captions(range.start..index),
            captions_after: captions(index + 1..range.end),
            is_before_image: matches!(blocks.get(range.end), Some(Block::Image(_))),
            is_last,
        }
    }
}
