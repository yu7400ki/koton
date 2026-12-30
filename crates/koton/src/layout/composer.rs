//! The composition of the blocks of a document.

use std::collections::VecDeque;
use std::ops::Range;

use icu_segmenter::LineSegmenterBorrowed;

use super::blocks::{FigureToPlace, ParagraphToPlace};
use crate::document::{Block, Caption, Image, Paragraph, ParagraphFormat};
use crate::font::Font;
use crate::options::{Frame, LayoutOptions, LineRoom, Metrics};
use crate::position::TextPosition;
use crate::typeset::{
    ComposedParagraph, FontSizes, LayoutFonts, LineFormat, Measure, TextStyle, compose_paragraph,
    line_segmenter,
};

/// An image with the captions around it.
pub(super) struct Figure<'a> {
    /// The places of the captions and the image in the blocks.
    pub(super) range: Range<usize>,
    /// The place of the image in the blocks.
    index: usize,
    image: &'a Image,
}

/// A block with its index in the body or in a note.
pub(super) type IndexedBlock<'a> = (usize, &'a Block);

/// Returns the images of `blocks` with their captions.
pub(super) fn figures<'a>(blocks: &[IndexedBlock<'a>]) -> impl Iterator<Item = Figure<'a>> {
    blocks
        .iter()
        .enumerate()
        .filter_map(|(index, &(_, block))| {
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

fn is_caption((_, block): &IndexedBlock<'_>, caption: Caption) -> bool {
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
    note_style: NoteStyle,
}

/// How the text of notes differs from that of the body.
#[derive(Debug, Clone, Copy)]
pub(super) struct NoteStyle {
    /// The font size as a multiple of that of the body.
    pub(super) scale: f32,
    /// The space before every line as a multiple of the font size of the body.
    pub(super) indent: f32,
}

impl NoteStyle {
    /// The style of a note that is laid out alone.
    pub(super) const ALONE: Self = Self {
        scale: 1.0,
        indent: 0.0,
    };
}

impl<'a> Composer<'a> {
    pub(super) fn new(
        body_font: &'a Font,
        fonts: &'a LayoutFonts,
        options: &'a LayoutOptions,
        frame: Frame,
        metrics: Metrics,
        room: LineRoom,
        note_style: NoteStyle,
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
            note_style,
        }
    }

    /// Composes `paragraph`, which starts at `start`. A paragraph that `is_caption` takes the
    /// places of its figure instead of a number of lines.
    pub(super) fn paragraph<'d>(
        &self,
        start: TextPosition,
        paragraph: &'d Paragraph,
        is_caption: bool,
    ) -> ParagraphToPlace<'d> {
        let mut format = paragraph.format().clone();
        if is_caption {
            format.line_span = None;
        }
        if start.note.is_some() {
            format.indent += self.note_style.indent;
        }
        let alignment = self.options.line_alignment(format.alignment, self.room);
        let style = self.style_of(start, &format);
        let line_format = LineFormat::new(&format, self.measure, style.font_size, alignment);
        let composed = compose_paragraph(style, paragraph, line_format, self.segmenter);
        let font_size = style.font_size;
        self.to_place(start, paragraph, format, font_size, composed)
    }

    /// Returns the style of the paragraph with `format` at `start`.
    fn style_of<'s>(&'s self, start: TextPosition, format: &'s ParagraphFormat) -> TextStyle<'s> {
        let scale = match start.note {
            Some(_) => format.scale * self.note_style.scale,
            None => format.scale,
        };
        TextStyle {
            font: self.body_font,
            fonts: self.fonts.unnamed().with_name(format.font.as_deref()),
            sizes: self.sizes,
            font_size: self.sizes.scaled(self.sizes.body, scale),
            mode: self.frame.writing_mode(),
            has_ligatures: true,
        }
    }

    /// Returns `composed`, which has the lines of `paragraph` with `format` and `font_size`, ready for
    /// its places.
    fn to_place<'d>(
        &self,
        start: TextPosition,
        paragraph: &'d Paragraph,
        format: ParagraphFormat,
        font_size: f32,
        composed: ComposedParagraph,
    ) -> ParagraphToPlace<'d> {
        ParagraphToPlace {
            start,
            note_marks: paragraph.note_marks(),
            lines: composed.lines.into_iter(),
            annotation_text: composed.annotation_text,
            annotation_start: 0,
            missing_characters: composed.missing_characters.into_iter().peekable(),
            metrics: self
                .metrics
                .of_paragraph(self.body_font, &format, font_size),
            page_notes: VecDeque::new(),
            format,
            is_heading: paragraph.is_heading(),
        }
    }

    /// Composes the captions of `figure`, which is among `blocks` of the body or of `note`. `is_last`
    /// states whether neither a line nor an image follows.
    pub(super) fn figure<'d>(
        &self,
        note: Option<usize>,
        blocks: &[IndexedBlock<'d>],
        figure: Figure<'d>,
        is_last: bool,
    ) -> FigureToPlace<'d> {
        let captions = |places: Range<usize>| {
            let captions = blocks[places]
                .iter()
                .filter_map(|&(index, block)| match block {
                    Block::Paragraph(paragraph) => Some(self.paragraph(
                        TextPosition::start_of_block(note, index),
                        paragraph,
                        true,
                    )),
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
            position: TextPosition::start_of_block(note, blocks[index].0),
            image,
            captions_before: captions(range.start..index),
            captions_after: captions(index + 1..range.end),
            scale: 1.0,
            is_before_image: matches!(blocks.get(range.end), Some((_, Block::Image(_)))),
            is_last,
        }
    }
}
