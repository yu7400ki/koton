mod builder;
mod places;
mod query;
mod strands;

use std::fmt;
use std::ops::Range;
use std::sync::Arc;

use self::builder::{
    BlockToPlace, COUNT_LIMIT, FigureToPlace, LayoutBuilder, ParagraphToPlace, check_count,
};
pub use self::query::{Hit, LineRect};
pub(crate) use self::strands::Strand;
use self::strands::Strands;
use crate::document::{Block, Caption, Document, Image, NoteMark, Paragraph};
use crate::drawing::{GlyphRun, Item, Painter, PlacedImage, Shape, ShapeKind};
use crate::font::Font;
use crate::font_set::FontSet;
use crate::geometry::{Rect, Size};
use crate::options::{Frame, LayoutOptions, Metrics};
use crate::position::{PositionRange, TextPosition};
use crate::typeset::{
    FontSizes, LayoutFonts, LineFormat, TextStyle, compose_paragraph, line_segmenter,
};

/// A document that is laid out. It does not change, and it can be shared between threads.
#[derive(Clone)]
pub struct Layout(Arc<LayoutInner>);

struct LayoutInner {
    document: Document,
    options: LayoutOptions,
    frame: Frame,
    metrics: Metrics,
    fonts: Vec<Font>,
    page_size: Size,
    lines: Vec<PlacedLine>,
    /// The first line of each page, and the number of lines at the end.
    page_starts: Vec<usize>,
    strands: Strands,
    characters: Vec<PlacedCharacter>,
    /// The shapes in the order of the lines.
    shapes: Vec<Shape>,
    images: Vec<LineImage>,
    /// The marks of notes in the order of the lines.
    note_marks: Vec<MarkOnLine>,
    /// The texts of all annotations, one after another.
    annotation_text: String,
    missing_characters: Vec<MissingCharacter>,
}

#[derive(Debug, Clone)]
struct PlacedLine {
    page: usize,
    start: TextPosition,
    rect: Rect,
    /// The indexes in [`LayoutInner::characters`].
    characters: Range<usize>,
}

/// An image that is a line.
#[derive(Debug, Clone)]
struct LineImage {
    line: usize,
    image: Image,
}

/// A mark of a note, or the part of it that is on a line.
#[derive(Debug, Clone)]
struct MarkOnLine {
    line: usize,
    mark: NoteMark,
    /// The coordinates along the line.
    start: f32,
    end: f32,
}

/// The mark of a note and its place on the page.
#[derive(Debug, Clone, Copy, PartialEq)]
#[non_exhaustive]
pub struct PlacedNoteMark<'a> {
    /// The mark of the document.
    pub mark: &'a NoteMark,
    /// The place of the mark in the text.
    pub position: TextPosition,
    /// The index of the line that has the mark.
    pub line: usize,
    /// The rectangle of the mark on the page. Across the line, it has the sides of [`Line::rect`].
    pub rect: Rect,
}

/// The start of the box of a character. The box ends where the next one of the line starts, or
/// at the end of the line. The box of a mark has the offset of the character after it.
#[derive(Debug, Clone, Copy)]
struct PlacedCharacter {
    /// The byte in the block.
    offset: u32,
    /// The coordinate along the line.
    start: f32,
}

/// A character of a paragraph, of a ruby, or of the mark of a note. One of a ruby is at the start of
/// its base.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub struct MissingCharacter {
    /// The character that the font has no glyph for.
    pub character: char,
    /// The start of the character, or of the base of its ruby, or the place of the mark.
    pub position: TextPosition,
}

fn is_caption(block: &Block, caption: Caption) -> bool {
    matches!(block, Block::Paragraph(paragraph) if paragraph.caption() == Some(caption))
}

/// Returns the images of `blocks` with their indexes, each after the range of itself and its captions.
fn figures(blocks: &[Block]) -> impl Iterator<Item = (Range<usize>, usize, &Image)> {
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
        Some((index - count_before..index + 1 + count_after, index, image))
    })
}

/// Returns the first error in the values of `paragraph`, which is the block at `index`, and in its
/// names of `fonts`.
fn check_paragraph(
    paragraph: &Paragraph,
    index: usize,
    fonts: &LayoutFonts,
) -> Result<(), LayoutError> {
    let invalid_value = paragraph.invalid_value();
    let mut names = paragraph.font_names();
    let unknown_name = names.find(|(_, name)| !fonts.have_name(name));
    match (invalid_value, unknown_name) {
        (Some((offset, name, value)), unknown)
            if unknown.is_none_or(|(unknown, _)| offset <= unknown) =>
        {
            Err(LayoutError::InvalidDocument {
                position: TextPosition::new(index, offset),
                name,
                value,
            })
        }
        (_, Some((offset, name))) => Err(LayoutError::UnknownFontName {
            position: TextPosition::new(index, offset),
            name: Arc::clone(name),
        }),
        _ => Ok(()),
    }
}

impl fmt::Debug for Layout {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Layout")
            .field("options", self.options())
            .field("frame", &self.frame())
            .field("pages", &self.page_count())
            .field("lines", &self.line_count())
            .finish_non_exhaustive()
    }
}

impl Layout {
    /// Lays `document` out in `frame`.
    ///
    /// Returns an error when a length of `options` or `frame`, a `scale`, a `line_height_ratio`, or the
    /// scale of a Latin font is not a finite positive number, when an indent of a [`ParagraphFormat`] is
    /// not finite or less than 0, when a count of `frame` is 0, when `fonts` do not have the name of a
    /// font in the document, or when the text or the result is [too large](LayoutError::TooLarge).
    ///
    /// [`ParagraphFormat`]: crate::ParagraphFormat
    pub fn new(
        document: &Document,
        fonts: impl Into<FontSet>,
        options: &LayoutOptions,
        frame: Frame,
    ) -> Result<Self, LayoutError> {
        Self::with_count_limit(document, &fonts.into(), options, frame, COUNT_LIMIT)
    }

    /// Lays `document` out unless it has more than `count_limit` bytes, lines, or glyphs.
    fn with_count_limit<'a>(
        document: &'a Document,
        fonts: &FontSet,
        options: &LayoutOptions,
        frame: Frame,
        count_limit: usize,
    ) -> Result<Self, LayoutError> {
        let metrics = Metrics::of_body(fonts.body(), options)?;
        frame.validate()?;
        fonts.validate()?;
        let layout_fonts = LayoutFonts::new(fonts);
        let mut byte_count = 0usize;
        for (index, block) in document.blocks().iter().enumerate() {
            if let Block::Paragraph(paragraph) = block {
                check_paragraph(paragraph, index, &layout_fonts)?;
                byte_count = byte_count.saturating_add(paragraph.as_str().len());
                for run in paragraph.runs() {
                    let ruby = run.decoration.ruby.as_ref();
                    let ruby_length = ruby.map_or(0, |ruby| ruby.as_str().len());
                    byte_count = byte_count.saturating_add(ruby_length);
                }
            }
        }
        check_count(byte_count, count_limit)?;

        let room = frame.line_room(options);
        let measure = frame.measure(room, &metrics);
        let sizes = FontSizes::new(metrics.font_size, frame.largest_size(measure, &metrics));
        let segmenter = line_segmenter();
        let blocks = document.blocks();
        let last_content = blocks
            .iter()
            .rposition(|block| !matches!(block, Block::PageBreak));
        let compose = |index: usize, paragraph: &'a Paragraph, has_figure: bool| {
            let mut format = paragraph.format().clone();
            if has_figure {
                format.line_span = None;
            }
            let alignment = options.line_alignment(format.alignment, room);
            let font_size = sizes.scaled(sizes.body, format.scale);
            let style = TextStyle {
                font: fonts.body(),
                fonts: layout_fonts.unnamed().with_name(format.font.as_deref()),
                sizes,
                font_size,
                mode: frame.writing_mode(),
                has_ligatures: true,
            };
            let line_format = LineFormat::new(&format, measure, font_size, alignment);
            ParagraphToPlace {
                block: index,
                note_marks: paragraph.note_marks(),
                composed: compose_paragraph(style, paragraph, line_format, segmenter),
                metrics: metrics.of_paragraph(fonts.body(), &format, font_size),
                format,
                is_heading: paragraph.heading().is_some()
                    && paragraph.run_in_heading_end().is_none(),
            }
        };
        let compose_captions = |indexes: Range<usize>| {
            let captions = indexes.filter_map(|index| match &blocks[index] {
                Block::Paragraph(paragraph) => Some(compose(index, paragraph, true)),
                Block::Image(_) | Block::PageBreak => None,
            });
            captions.collect()
        };
        let mut builder = LayoutBuilder::new(frame, metrics, room);
        let mut next = 0;
        let mut figures = figures(blocks).peekable();
        while let Some(block) = blocks.get(next) {
            if let Some((range, index, image)) = figures.next_if(|(range, ..)| range.start == next)
            {
                next = range.end;
                builder.push(BlockToPlace::Figure(FigureToPlace {
                    block: index,
                    image,
                    captions_before: compose_captions(range.start..index),
                    captions_after: compose_captions(index + 1..range.end),
                    is_before_image: matches!(blocks.get(range.end), Some(Block::Image(_))),
                    is_last: last_content.is_some_and(|last| range.contains(&last)),
                }));
                check_count(builder.count(), count_limit)?;
                continue;
            }
            match block {
                Block::Paragraph(paragraph) => {
                    builder.push(BlockToPlace::Paragraph(compose(next, paragraph, false)));
                }
                // An image is a figure.
                Block::Image(_) => {}
                Block::PageBreak => {
                    builder.end_text();
                    check_count(builder.count(), count_limit)?;
                    builder.end_page();
                }
            }
            next += 1;
            check_count(builder.count(), count_limit)?;
        }
        builder.end_text();
        check_count(builder.count(), count_limit)?;
        let fonts = layout_fonts.into_fonts();
        Ok(Self(Arc::new(builder.finish(document, fonts, options))))
    }

    /// Returns the document that is laid out.
    pub fn document(&self) -> &Document {
        &self.0.document
    }

    /// Returns the options of the layout.
    pub fn options(&self) -> &LayoutOptions {
        &self.0.options
    }

    /// Returns the frame of the layout.
    pub fn frame(&self) -> Frame {
        self.0.frame
    }

    /// Returns the measures of the lines.
    pub fn metrics(&self) -> Metrics {
        self.0.metrics
    }

    /// Returns the fonts that [`GlyphRun::font_index`] refers to: the body, the Latin font, and the
    /// fallbacks of the [`FontSet`], and those of each name in the order of the names.
    pub fn fonts(&self) -> &[Font] {
        &self.0.fonts
    }

    /// Returns the size of a page, or of the whole surface of a continuous frame. The commas and
    /// full stops beyond the ends of the lines are inside.
    pub fn page_size(&self) -> Size {
        self.0.page_size
    }

    /// Returns whether there is no glyph, shape, or image to draw.
    pub fn is_blank(&self) -> bool {
        self.0.strands.all().is_empty() && self.0.shapes.is_empty() && self.0.images.is_empty()
    }

    /// Returns the number of pages, which is 1 for a continuous frame with a line and 0 without lines.
    pub fn page_count(&self) -> usize {
        self.0.page_starts.len() - 1
    }

    /// Returns the page at `index`, or `None` without such a page.
    pub fn page(&self, index: usize) -> Option<Page<'_>> {
        (index < self.page_count()).then_some(Page {
            layout: self,
            index,
        })
    }

    /// Returns the pages in their order.
    pub fn pages(&self) -> impl ExactSizeIterator<Item = Page<'_>> + '_ {
        (0..self.page_count()).map(|index| Page {
            layout: self,
            index,
        })
    }

    /// Returns the number of lines on all pages. An image is one line.
    pub fn line_count(&self) -> usize {
        self.0.lines.len()
    }

    /// Returns the line at `index`, counted from the first page, or `None` without such a line.
    pub fn line(&self, index: usize) -> Option<Line<'_>> {
        (index < self.line_count()).then_some(Line {
            layout: self,
            index,
        })
    }

    /// Returns the lines of all pages in their order.
    pub fn lines(&self) -> impl ExactSizeIterator<Item = Line<'_>> + '_ {
        (0..self.line_count()).map(|index| Line {
            layout: self,
            index,
        })
    }

    /// Returns all glyphs, one run for each combination of font, size, role, and orientation.
    pub fn glyph_runs(&self) -> impl ExactSizeIterator<Item = GlyphRun<'_>> + '_ {
        self.0
            .strands
            .all()
            .iter()
            .map(|strand| GlyphRun::new(self, strand, 0..self.line_count()))
    }

    /// Returns the underlines and the shapes that stand in for glyphs, in the order of the lines.
    pub fn shapes(&self) -> impl ExactSizeIterator<Item = Shape> + '_ {
        self.0.shapes.iter().copied()
    }

    fn shapes_of_lines(&self, lines: Range<usize>) -> impl Iterator<Item = Shape> + '_ {
        let index_of = |line| self.0.shapes.partition_point(|shape| shape.line < line);
        let shapes = &self.0.shapes[index_of(lines.start)..index_of(lines.end)];
        shapes.iter().copied()
    }

    /// Returns the images in the order of the lines.
    pub fn images(&self) -> impl ExactSizeIterator<Item = PlacedImage<'_>> + '_ {
        self.images_of_lines(0..self.line_count())
    }

    fn images_of_lines(
        &self,
        lines: Range<usize>,
    ) -> impl ExactSizeIterator<Item = PlacedImage<'_>> + '_ {
        let index_of = |line| self.0.images.partition_point(|image| image.line < line);
        let images = &self.0.images[index_of(lines.start)..index_of(lines.end)];
        images.iter().map(|LineImage { line, image }| {
            let PlacedLine { start, rect, .. } = &self.0.lines[*line];
            PlacedImage {
                image,
                position: *start,
                line: *line,
                rect: *rect,
            }
        })
    }

    /// Returns the marks of notes in the order of the lines. A mark without characters has a rectangle
    /// without an extent along the line.
    pub fn note_marks(&self) -> impl ExactSizeIterator<Item = PlacedNoteMark<'_>> + '_ {
        let mode = self.frame().writing_mode();
        self.0.note_marks.iter().map(move |placed| {
            let line = &self.0.lines[placed.line];
            PlacedNoteMark {
                mark: &placed.mark,
                position: line.start.with_offset(placed.mark.offset),
                line: placed.line,
                rect: Rect::from_sides(mode, (placed.start, placed.end), line.rect.across(mode)),
            }
        })
    }

    /// Returns the visible characters without a glyph in the font, in the order of the text.
    /// Control characters, format characters, line and paragraph separators, and the characters with
    /// the Unicode property `Default_Ignorable_Code_Point` count as invisible.
    pub fn missing_characters(&self) -> &[MissingCharacter] {
        &self.0.missing_characters
    }

    /// Returns the text of the paragraph of the line at `index`.
    pub(crate) fn text_of_line(&self, index: usize) -> &str {
        match self.document().block_at(self.0.lines[index].start) {
            Some(Block::Paragraph(paragraph)) => paragraph.as_str(),
            Some(Block::Image(_) | Block::PageBreak) | None => "",
        }
    }

    /// Returns the texts of all annotations, one after another.
    pub(crate) fn annotation_text(&self) -> &str {
        &self.0.annotation_text
    }

    /// Returns the position where the line at `index` starts, or the end of the document
    /// after the last line.
    fn line_start(&self, index: usize) -> TextPosition {
        self.0
            .lines
            .get(index)
            .map_or_else(|| self.document().end(), |line| line.start)
    }

    fn range_of_lines(&self, lines: Range<usize>) -> PositionRange {
        PositionRange::new(self.line_start(lines.start), self.line_start(lines.end))
    }

    /// Returns the glyphs, shapes, and images of `lines`.
    fn items_of_lines(&self, lines: Range<usize>) -> impl Iterator<Item = Item<'_>> + '_ {
        let glyph_lines = lines.clone();
        self.0
            .strands
            .of_lines(lines.clone())
            .map(move |strand| GlyphRun::new(self, strand, glyph_lines.clone()))
            .map(Item::Glyphs)
            .chain(self.shapes_of_lines(lines.clone()).map(Item::Shape))
            .chain(self.images_of_lines(lines).map(Item::Image))
    }
}

/// A page of a [`Layout`], or the whole surface of a continuous frame.
#[derive(Debug, Clone, Copy)]
pub struct Page<'a> {
    layout: &'a Layout,
    index: usize,
}

impl<'a> Page<'a> {
    /// Returns the number of pages before this one.
    pub fn index(&self) -> usize {
        self.index
    }

    /// Returns the indexes of the lines of the page.
    pub fn lines(&self) -> Range<usize> {
        let starts = &self.layout.0.page_starts;
        starts[self.index]..starts[self.index + 1]
    }

    /// Returns the text from the start of the page to that of the next one, or to the end of the
    /// document.
    pub fn range(&self) -> PositionRange {
        self.layout.range_of_lines(self.lines())
    }

    /// Returns the glyphs, shapes, and images of the page.
    pub fn items(&self) -> impl Iterator<Item = Item<'a>> + use<'a> {
        self.layout.items_of_lines(self.lines())
    }

    /// Passes every item of the page to `painter`.
    pub fn draw(&self, painter: &mut impl Painter) {
        for item in self.items() {
            match item {
                Item::Glyphs(run) => painter.glyphs(run),
                Item::Shape(shape) => match shape.kind {
                    ShapeKind::Rectangle => painter.rectangle(shape),
                    ShapeKind::Ellipse => painter.ellipse(shape),
                },
                Item::Image(image) => painter.image(image),
            }
        }
    }
}

/// A line of characters or an image of a [`Layout`].
#[derive(Debug, Clone, Copy)]
pub struct Line<'a> {
    layout: &'a Layout,
    index: usize,
}

impl<'a> Line<'a> {
    fn placed(&self) -> &'a PlacedLine {
        &self.layout.0.lines[self.index]
    }

    /// Returns the number of lines before this one on all pages.
    pub fn index(&self) -> usize {
        self.index
    }

    /// Returns the index of the page that has the line.
    pub fn page(&self) -> usize {
        self.placed().page
    }

    /// Returns the index of the block that the line is a part of.
    pub fn block(&self) -> usize {
        self.placed().start.block
    }

    /// Returns the text from the start of the line to that of the next one, or to the end of the
    /// document.
    pub fn range(&self) -> PositionRange {
        self.layout.range_of_lines(self.index..self.index + 1)
    }

    /// Returns the rectangle of the characters or the image, without annotations. Across the line, it
    /// holds the largest character and one of the font size of the paragraph.
    pub fn rect(&self) -> Rect {
        self.placed().rect
    }

    /// Returns the glyphs, shapes, and images of the line.
    pub fn items(&self) -> impl Iterator<Item = Item<'a>> + use<'a> {
        self.layout.items_of_lines(self.index..self.index + 1)
    }
}

/// Why a document is not laid out.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub enum LayoutError {
    /// A length, a scale, or a count of the options, the frame, or the fonts is not finite, is negative,
    /// or is 0 where it has to be positive.
    InvalidOption {
        /// The name of the argument, such as `font_size`.
        name: &'static str,
        /// The value that was given.
        value: f32,
    },
    /// A length or a scale in the document is not finite, is negative, or is 0 where it has to be
    /// positive.
    InvalidDocument {
        /// The start of the text or the block that has the value.
        position: TextPosition,
        /// The name of the field, such as `first_indent`.
        name: &'static str,
        /// The value that was given.
        value: f32,
    },
    /// The document names a font that the fonts do not have.
    UnknownFontName {
        /// The start of the text that has the name.
        position: TextPosition,
        /// The name in the document.
        name: Arc<str>,
    },
    /// The text or the result has more than `i32::MAX` bytes, lines, or glyphs. The places of lines that
    /// are left empty count as well.
    TooLarge,
}

impl fmt::Display for LayoutError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidOption { name, value } => write!(f, "`{name}` cannot be {value}"),
            Self::InvalidDocument {
                position,
                name,
                value,
            } => write!(f, "`{name}` cannot be {value} at {}", Place(*position)),
            Self::UnknownFontName { position, name } => {
                write!(f, "the font {name:?} at {} is unknown", Place(*position))
            }
            Self::TooLarge => f.write_str("the document is too large"),
        }
    }
}

impl std::error::Error for LayoutError {}

/// A position in the message of an error.
struct Place(TextPosition);

impl fmt::Display for Place {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let TextPosition {
            note,
            block,
            offset,
        } = self.0;
        write!(f, "byte {offset} of block {block}")?;
        match note {
            Some(note) => write!(f, " of note {note}"),
            None => Ok(()),
        }
    }
}

#[cfg(test)]
mod tests;
