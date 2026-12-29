mod builder;
mod places;
mod query;

use std::fmt;
use std::ops::Range;
use std::sync::Arc;

use self::builder::{COUNT_LIMIT, LayoutBuilder, check_count};
pub use self::query::{Hit, LineRect};
use crate::document::{Block, Document, Image};
use crate::drawing::{GlyphRun, Item, Painter, PlacedImage, Shape, ShapeKind, Strand};
use crate::font::Font;
use crate::geometry::{Rect, Size};
use crate::options::{Frame, LayoutOptions, Metrics};
use crate::position::{PositionRange, TextPosition};
use crate::typeset::{TextStyle, compose_paragraph, line_segmenter};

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
    /// The strands that have a glyph.
    strands: Vec<Strand>,
    characters: Vec<PlacedCharacter>,
    /// The shapes in the order of the lines.
    shapes: Vec<Shape>,
    images: Vec<LineImage>,
    /// The texts of all rubies, one after another.
    ruby_text: String,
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

/// The start of the box of a character. The box ends where the next one of the line starts, or
/// at the end of the line.
#[derive(Debug, Clone, Copy)]
struct PlacedCharacter {
    /// The byte in the block.
    offset: u32,
    /// The coordinate along the line.
    start: f32,
}

/// A character of the body or of a ruby. One of a ruby is at the start of its base.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub struct MissingCharacter {
    pub character: char,
    pub position: TextPosition,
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
    pub fn new(
        document: &Document,
        font: &Font,
        options: &LayoutOptions,
        frame: Frame,
    ) -> Result<Self, LayoutError> {
        Self::with_count_limit(document, font, options, frame, COUNT_LIMIT)
    }

    /// Lays `document` out unless it has more than `count_limit` bytes, lines, or glyphs.
    fn with_count_limit(
        document: &Document,
        font: &Font,
        options: &LayoutOptions,
        frame: Frame,
        count_limit: usize,
    ) -> Result<Self, LayoutError> {
        let metrics = Metrics::new(font, options)?;
        frame.validate()?;
        let mut byte_count = 0usize;
        for block in document.blocks() {
            if let Block::Paragraph(paragraph) = block {
                byte_count = byte_count.saturating_add(paragraph.as_str().len());
                for run in paragraph.runs() {
                    let ruby = run.decoration.ruby.as_deref().unwrap_or_default();
                    byte_count = byte_count.saturating_add(ruby.len());
                }
            }
        }
        check_count(byte_count, count_limit)?;

        let measure = frame.measure(&metrics);
        let style = TextStyle {
            font,
            font_size: metrics.font_size,
            mode: frame.writing_mode(),
        };
        let segmenter = line_segmenter();
        let blocks = document.blocks();
        let last_content = blocks
            .iter()
            .rposition(|block| !matches!(block, Block::PageBreak));
        let mut builder = LayoutBuilder::new(frame, metrics);
        for (index, block) in blocks.iter().enumerate() {
            match block {
                Block::Paragraph(paragraph) => {
                    let composed = compose_paragraph(style, paragraph, measure, segmenter);
                    builder.push_paragraph(index, composed);
                }
                Block::Image(image) => {
                    builder.push_image(index, image, last_content == Some(index));
                }
                Block::PageBreak => builder.end_page(),
            }
            check_count(builder.count(), count_limit)?;
        }
        Ok(Self(Arc::new(builder.finish(document, font, options))))
    }

    pub fn document(&self) -> &Document {
        &self.0.document
    }

    pub fn options(&self) -> &LayoutOptions {
        &self.0.options
    }

    pub fn frame(&self) -> Frame {
        self.0.frame
    }

    pub fn metrics(&self) -> Metrics {
        self.0.metrics
    }

    /// Returns the fonts that [`GlyphRun::font_index`] refers to.
    pub fn fonts(&self) -> &[Font] {
        &self.0.fonts
    }

    /// Returns the size of a page, or of the whole surface of a continuous frame.
    pub fn page_size(&self) -> Size {
        self.0.page_size
    }

    /// Returns whether there is no glyph, shape, or image to draw.
    pub fn is_blank(&self) -> bool {
        self.0.strands.is_empty() && self.0.shapes.is_empty() && self.0.images.is_empty()
    }

    /// Returns the number of pages, which is 1 for a continuous frame with a line and 0 without lines.
    pub fn page_count(&self) -> usize {
        self.0.page_starts.len() - 1
    }

    pub fn page(&self, index: usize) -> Option<Page<'_>> {
        (index < self.page_count()).then_some(Page {
            layout: self,
            index,
        })
    }

    pub fn pages(&self) -> impl ExactSizeIterator<Item = Page<'_>> + '_ {
        (0..self.page_count()).map(|index| Page {
            layout: self,
            index,
        })
    }

    pub fn line_count(&self) -> usize {
        self.0.lines.len()
    }

    pub fn line(&self, index: usize) -> Option<Line<'_>> {
        (index < self.line_count()).then_some(Line {
            layout: self,
            index,
        })
    }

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
            .iter()
            .map(|strand| GlyphRun::new(self, strand, 0..self.line_count()))
    }

    /// Returns the shapes that stand in for glyphs, in the order of the lines.
    pub fn shapes(&self) -> impl ExactSizeIterator<Item = Shape> + '_ {
        self.0.shapes.iter().copied()
    }

    fn shapes_of_lines(&self, lines: Range<usize>) -> impl Iterator<Item = Shape> + '_ {
        let index_of = |line| self.0.shapes.partition_point(|shape| shape.line < line);
        let shapes = &self.0.shapes[index_of(lines.start)..index_of(lines.end)];
        shapes.iter().copied()
    }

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
                block: start.block,
                line: *line,
                rect: *rect,
            }
        })
    }

    /// Returns the visible characters without a glyph in the font, in the order of the text.
    pub fn missing_characters(&self) -> &[MissingCharacter] {
        &self.0.missing_characters
    }

    /// Returns the text of the paragraph of the line at `index`.
    pub(crate) fn text_of_line(&self, index: usize) -> &str {
        match &self.document().blocks()[self.0.lines[index].start.block] {
            Block::Paragraph(paragraph) => paragraph.as_str(),
            Block::Image(_) | Block::PageBreak => "",
        }
    }

    /// Returns the texts of all rubies, one after another.
    pub(crate) fn ruby_text(&self) -> &str {
        &self.0.ruby_text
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
            .iter()
            .map(move |strand| GlyphRun::new(self, strand, glyph_lines.clone()))
            .filter(|run| !run.glyph_range().is_empty())
            .map(Item::Glyphs)
            .chain(self.shapes_of_lines(lines.clone()).map(Item::Shape))
            .chain(self.images_of_lines(lines).map(Item::Image))
    }
}

#[derive(Debug, Clone, Copy)]
pub struct Page<'a> {
    layout: &'a Layout,
    index: usize,
}

impl<'a> Page<'a> {
    pub fn index(&self) -> usize {
        self.index
    }

    pub fn lines(&self) -> Range<usize> {
        let starts = &self.layout.0.page_starts;
        starts[self.index]..starts[self.index + 1]
    }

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

#[derive(Debug, Clone, Copy)]
pub struct Line<'a> {
    layout: &'a Layout,
    index: usize,
}

impl<'a> Line<'a> {
    fn placed(&self) -> &'a PlacedLine {
        &self.layout.0.lines[self.index]
    }

    pub fn index(&self) -> usize {
        self.index
    }

    pub fn page(&self) -> usize {
        self.placed().page
    }

    pub fn block(&self) -> usize {
        self.placed().start.block
    }

    pub fn range(&self) -> PositionRange {
        self.layout.range_of_lines(self.index..self.index + 1)
    }

    /// Returns the rectangle of the characters or the image, without annotations.
    pub fn rect(&self) -> Rect {
        self.placed().rect
    }

    pub fn items(&self) -> impl Iterator<Item = Item<'a>> + use<'a> {
        self.layout.items_of_lines(self.index..self.index + 1)
    }
}

#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub enum LayoutError {
    /// The length is not a finite positive number.
    InvalidLength { name: &'static str, value: f32 },
    /// The count is 0.
    InvalidCount { name: &'static str },
    /// The text or the result has more than `i32::MAX` bytes, lines, or glyphs.
    TooLarge,
}

impl fmt::Display for LayoutError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidLength { name, value } => {
                write!(f, "`{name}` is {value}, which is not finite and positive")
            }
            Self::InvalidCount { name } => write!(f, "`{name}` is 0"),
            Self::TooLarge => f.write_str("the document is too large"),
        }
    }
}

impl std::error::Error for LayoutError {}

#[cfg(test)]
mod tests;
