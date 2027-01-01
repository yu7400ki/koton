//! The composition of the blocks of a document.

use std::borrow::Cow;
use std::collections::VecDeque;
use std::ops::Range;

use icu_segmenter::LineSegmenterBorrowed;

use super::blocks::{CutInToPlace, ParagraphToPlace, SidesAlong};
use super::places::Places;
use super::threads::Threads;
use crate::document::{Block, Caption, Paragraph, ParagraphFormat};
use crate::font::Font;
use crate::options::{ColumnRoom, Frame, LayoutOptions, LineRoom, Metrics};
use crate::position::TextPosition;
use crate::typeset::{
    ComposedParagraph, CutInHeading, FontSizes, LayoutFonts, LineFormat, Measure, SpaceBeside,
    TextStyle, compose_cut_in_heading, compose_paragraph, ems_for, line_segmenter, whole_ems,
};

mod table;

/// The space before a heading that other lines stand beside, in ems of the body.
const SPACE_BEFORE_CUT_IN: f32 = 0.5;

/// The least space between such a heading and the lines beside it in ems of the body.
const SPACE_AFTER_CUT_IN: f32 = 1.0;

/// The least length of the lines beside a heading in ems of the body, without their indents.
const LEAST_LENGTH_BESIDE: f32 = 8.0;

/// The space between the lines of a heading that other lines stand beside, in ems of the heading.
const SPACE_BETWEEN_LINES_OF_CUT_IN: f32 = 0.25;

/// An image or a table with the captions around it.
pub(super) struct Figure {
    /// The places of the captions and the image or the table in the blocks.
    pub(super) range: Range<usize>,
    /// The place of the image or the table in the blocks.
    pub(super) index: usize,
}

/// A block with its index in the body or in a note.
pub(super) type IndexedBlock<'a> = (usize, &'a Block);

/// Returns the images and the tables of `blocks` with their captions.
pub(super) fn figures(blocks: &[IndexedBlock<'_>]) -> impl Iterator<Item = Figure> {
    blocks
        .iter()
        .enumerate()
        .filter_map(|(index, &(_, block))| {
            if !matches!(block, Block::Image(_) | Block::Table(_)) {
                return None;
            }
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
            })
        })
}

/// Returns whether the block can stand beside a heading.
fn can_stand_beside((_, block): &IndexedBlock<'_>) -> bool {
    matches!(block, Block::Paragraph(paragraph)
        if !paragraph.is_heading()
            && !paragraph.format().is_cut_in
            && paragraph.format().line_span.is_none())
}

fn is_caption((_, block): &IndexedBlock<'_>, caption: Caption) -> bool {
    matches!(block, Block::Paragraph(paragraph) if paragraph.caption() == Some(caption))
}

/// The composers for the text in the columns and for that across all columns.
pub(super) struct Composers<'a> {
    column: Composer<'a>,
    /// It is `None` when a page has only one column.
    page: Option<Composer<'a>>,
    threads: Threads,
}

impl<'a> Composers<'a> {
    /// Returns the composers for the columns that `composer` is for, on pages with `columns`.
    pub(super) fn new(composer: Composer<'a>, columns: ColumnRoom, threads: Threads) -> Self {
        let has_columns = columns.count > 1;
        Self {
            page: has_columns.then(|| composer.for_room(columns.page)),
            column: composer,
            threads,
        }
    }

    /// Returns the composers for text without blocks that stand across all columns.
    pub(super) fn without_spans(&self) -> Self {
        Self {
            column: self.column.clone(),
            page: None,
            threads: self.threads,
        }
    }

    /// Returns the threads that compose the text.
    pub(super) fn threads(&self) -> Threads {
        self.threads
    }

    /// Returns whether `block` stands across all columns.
    pub(super) fn is_span(&self, block: &Block) -> bool {
        self.page.is_some()
            && match block {
                Block::Paragraph(paragraph) => paragraph.format().spans_columns,
                Block::Image(image) => image.spans_columns,
                Block::Table(table) => table.spans_columns(),
                Block::PageBreak => false,
            }
    }

    /// Returns the composer for text that stands across all columns if `is_span`, or for that of a column.
    pub(super) fn composer(&self, is_span: bool) -> &Composer<'a> {
        let page = self.page.as_ref().filter(|_| is_span);
        page.unwrap_or(&self.column)
    }
}

/// Divides the text of a document into lines.
#[derive(Clone)]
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

    /// Returns the composer for lines with `room`.
    fn for_room(&self, room: LineRoom) -> Self {
        let measure = Measure::new(room.length, self.metrics.font_size);
        let largest_size = self.frame.largest_size(measure, &self.metrics);
        Self {
            room,
            measure,
            sizes: FontSizes::new(self.metrics.font_size, largest_size),
            ..self.clone()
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
        self.paragraph_beside(start, paragraph, is_caption, None)
    }

    /// Composes `paragraph` like [`Composer::paragraph`]. `beside` takes a part of its first lines.
    fn paragraph_beside<'d>(
        &self,
        start: TextPosition,
        paragraph: &'d Paragraph,
        is_caption: bool,
        beside: Option<SpaceBeside>,
    ) -> ParagraphToPlace<'d> {
        let mut format = self.format_at(start, paragraph);
        if is_caption {
            format.line_span = None;
        }
        let composed = self.lines_of(start, paragraph, &format, beside);
        let font_size = self.style_of(&format, self.scale_at(start)).font_size;
        self.to_place(start, paragraph, format, font_size, composed)
    }

    /// Returns the lines that [`Composer::paragraph`] makes of `paragraph`, which starts at `start`.
    pub(super) fn lines_of_paragraph(
        &self,
        start: TextPosition,
        paragraph: &Paragraph,
    ) -> ComposedParagraph {
        self.lines_of(start, paragraph, &self.format_at(start, paragraph), None)
    }

    /// Returns what [`Composer::paragraph`] does for a paragraph with the lines of `composed`.
    pub(super) fn paragraph_with_lines<'d>(
        &self,
        start: TextPosition,
        paragraph: &'d Paragraph,
        composed: ComposedParagraph,
    ) -> ParagraphToPlace<'d> {
        let format = self.format_at(start, paragraph);
        let font_size = self.style_of(&format, self.scale_at(start)).font_size;
        self.to_place(start, paragraph, format, font_size, composed)
    }

    /// Returns the format of `paragraph`, which starts at `start`, with the indent of the notes.
    fn format_at(&self, start: TextPosition, paragraph: &Paragraph) -> ParagraphFormat {
        let mut format = paragraph.format().clone();
        if start.note.is_some() {
            format.indent += self.note_style.indent;
        }
        format
    }

    /// Divides `paragraph` with `format`, which starts at `start`, into lines.
    fn lines_of(
        &self,
        start: TextPosition,
        paragraph: &Paragraph,
        format: &ParagraphFormat,
        beside: Option<SpaceBeside>,
    ) -> ComposedParagraph {
        let alignment = self.options.line_alignment(format.alignment, self.room);
        let style = self.style_of(format, self.scale_at(start));
        let line_format = LineFormat::new(format, self.measure, style.font_size, alignment, beside);
        let paragraph = if format.is_cut_in {
            paragraph.without_end_alignments()
        } else {
            Cow::Borrowed(paragraph)
        };
        compose_paragraph(style, &paragraph, line_format, self.segmenter)
    }

    /// Returns the font size of the text at `position` as a multiple of that of the body.
    fn scale_at(&self, position: TextPosition) -> f32 {
        position.note.map_or(1.0, |_| self.note_style.scale)
    }

    /// Returns the style of a paragraph with `format` in text whose font size is `scale` times that of the
    /// body.
    fn style_of<'s>(&'s self, format: &'s ParagraphFormat, scale: f32) -> TextStyle<'s> {
        TextStyle {
            font: self.body_font,
            fonts: self.fonts.unnamed().with_name(format.font.as_deref()),
            sizes: self.sizes,
            font_size: self.sizes.scaled(self.sizes.body, format.scale * scale),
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
            sides: SidesAlong::WHOLE,
            end: start.offset + paragraph.as_str().len(),
            is_repeated: false,
        }
    }

    /// Composes the heading that `blocks` of the body or of `note` start with, and the paragraphs beside
    /// it. The heading is on a page of `places`, which has nothing. No image and no caption is among
    /// `blocks`. A paragraph whose indents leave no room beside the heading is after it.
    ///
    /// Returns `None` when the heading stands on lines of its own.
    pub(super) fn cut_in<'d>(
        &self,
        note: Option<usize>,
        blocks: &[IndexedBlock<'d>],
        places: &Places,
    ) -> Option<CutInToPlace<'d>> {
        let (&(index, Block::Paragraph(heading)), following) = blocks.split_first()? else {
            return None;
        };
        if !heading.format().is_cut_in {
            return None;
        }
        following.first().filter(|block| can_stand_beside(block))?;

        let em = self.sizes.body;
        let indent = note.map_or(0.0, |_| self.note_style.indent * em);
        let ems = whole_ems(self.measure.length() - indent, em) - LEAST_LENGTH_BESIDE;
        let limit = (ems - SPACE_BEFORE_CUT_IN - SPACE_AFTER_CUT_IN) * em;
        let heading = self.heading_of_cut_in(
            TextPosition::start_of_block(note, index),
            heading,
            indent + SPACE_BEFORE_CUT_IN * em,
            limit,
        )?;
        let (mut heading, length) = heading;
        let ends = length / em + SPACE_BEFORE_CUT_IN + SPACE_AFTER_CUT_IN;
        let length = ems_for(ends * em, em) * em;
        let least_count = if heading.lines().len() == 1 { 2 } else { 3 };
        let span = heading.format.line_span.unwrap_or(0) as usize;
        let place_count = heading.count_of_area(least_count.max(span), places)?;
        heading.sides.end = indent + length;

        let mut places = places.clone();
        let area = heading.start_area(place_count, None, &mut places);
        let mut cut_in = CutInToPlace {
            heading,
            place_count,
            beside: Vec::new(),
            last_count: 0,
            is_passed: false,
        };
        let following = following.iter().take_while(|block| can_stand_beside(block));
        for &(index, block) in following {
            let Block::Paragraph(paragraph) = block else {
                break;
            };
            let start = TextPosition::start_of_block(note, index);
            let room = self.measure.length() - indent - length;
            if whole_ems(room - self.indents(start, paragraph), em) < LEAST_LENGTH_BESIDE {
                break;
            }
            let compose = |line_count: usize| {
                let beside = SpaceBeside { length, line_count };
                let mut composed = self.paragraph_beside(start, paragraph, false, Some(beside));
                composed.sides.start = indent + length;
                let mut places = places.clone();
                let count = composed.take_places_beside(&area, &mut places);
                (composed, count, places)
            };
            let (mut composed, mut count, mut next_places) = compose(usize::MAX);
            if 0 < count && count < composed.lines().len() {
                let next;
                (composed, next, next_places) = compose(count);
                // The next line has the whole length now. When it has larger characters there and
                // starts beside the heading, it stays short.
                if next > count {
                    count += 1;
                    (composed, _, next_places) = compose(count);
                }
            }
            if count == 0 {
                break;
            }
            places = next_places;
            cut_in.is_passed = count < composed.lines().len();
            cut_in.last_count = count;
            cut_in.beside.push(composed);
            if cut_in.is_passed {
                break;
            }
        }
        (!cut_in.beside.is_empty()).then_some(cut_in)
    }

    /// Returns the length of the indents of the shortest line of `paragraph`, which is at `start`.
    fn indents(&self, start: TextPosition, paragraph: &Paragraph) -> f32 {
        let format = paragraph.format();
        let of_all_lines = (format.indent + format.end_indent) * self.sizes.body;
        let font_size = self.style_of(format, self.scale_at(start)).font_size;
        of_all_lines + format.first_indent.max(format.rest_indent) * font_size
    }

    /// Composes `heading`, which starts at `start` and stands beside other lines. Its lines start after
    /// `indent`. Returns it with the length of its lines, or `None` when they are longer than `limit`.
    fn heading_of_cut_in<'d>(
        &self,
        start: TextPosition,
        heading: &'d Paragraph,
        indent: f32,
        limit: f32,
    ) -> Option<(ParagraphToPlace<'d>, f32)> {
        let format = heading.format().clone();
        let alignment = self.options.line_alignment(format.alignment, self.room);
        let style = self.style_of(&format, self.scale_at(start));
        let font_size = style.font_size;
        let CutInHeading { composed, length } = compose_cut_in_heading(
            style,
            &heading.without_end_alignments(),
            indent,
            limit,
            alignment,
            self.segmenter,
        )?;
        let has_line_height = format.line_height_ratio.is_some();
        let mut heading = self.to_place(start, heading, format, font_size, composed);
        if !has_line_height {
            let metrics = &mut heading.metrics;
            metrics.line_height =
                metrics.character_band + SPACE_BETWEEN_LINES_OF_CUT_IN * font_size;
        }
        Some((heading, length))
    }

    /// Composes the captions before and after `figure`, which is among `blocks` of the body or of `note`.
    pub(super) fn captions<'d>(
        &self,
        note: Option<usize>,
        blocks: &[IndexedBlock<'d>],
        figure: &Figure,
    ) -> [Vec<ParagraphToPlace<'d>>; 2] {
        let Figure { range, index } = figure;
        [range.start..*index, index + 1..range.end].map(|places| {
            let captions = blocks[places]
                .iter()
                .filter_map(|&(index, block)| match block {
                    Block::Paragraph(paragraph) => Some(self.paragraph(
                        TextPosition::start_of_block(note, index),
                        paragraph,
                        true,
                    )),
                    Block::Image(_) | Block::Table(_) | Block::PageBreak => None,
                });
            captions.collect()
        })
    }
}
