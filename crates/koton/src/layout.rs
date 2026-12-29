mod query;

use std::fmt;
use std::ops::Range;
use std::sync::Arc;

pub use self::query::{Hit, LineRect};
use crate::document::{Block, Document};
use crate::drawing::{GlyphRun, Item, Orientation, Painter, PlacedGlyph, Role, ShapeKind, Strand};
use crate::font::Font;
use crate::geometry::{Rect, Size};
use crate::options::{Frame, LayoutOptions, Metrics, WritingMode};
use crate::position::{PositionRange, TextPosition};
use crate::typeset::{
    GlyphPlacement, LineGlyph, Measure, TextStyle, compose_paragraph, line_segmenter,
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
    /// The strands that have a glyph.
    strands: Vec<Strand>,
    characters: Vec<PlacedCharacter>,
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

/// The greatest number of bytes, lines, or glyphs of a layout.
///
/// It lets the offsets in the texts fit in `u32`.
const COUNT_LIMIT: usize = i32::MAX as usize;

fn check_count(count: usize, limit: usize) -> Result<(), LayoutError> {
    if count <= limit {
        Ok(())
    } else {
        Err(LayoutError::TooLarge)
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

        let mode = frame.writing_mode();
        let style = TextStyle {
            font,
            font_size: metrics.font_size,
            mode,
        };
        let lines_per_page = frame.lines_per_page(&metrics).unwrap_or(usize::MAX);
        let mut strands = Strands::new(metrics.font_size);
        let mut lines = Vec::new();
        let mut page_starts = Vec::new();
        let mut characters = Vec::new();
        let mut ruby_text = String::new();
        let mut missing_characters = Vec::new();
        let measure = Measure::new(frame.line_limit(), metrics.font_size);
        let segmenter = line_segmenter();
        for (block, content) in document.blocks().iter().enumerate() {
            let Block::Paragraph(paragraph) = content else {
                continue;
            };
            let composed = compose_paragraph(style, paragraph, measure, segmenter);
            let missing = composed.missing_characters.into_iter();
            missing_characters.extend(missing.map(|(offset, character)| MissingCharacter {
                character,
                position: TextPosition { block, offset },
            }));
            for line in composed.lines {
                let index_on_page = lines.len() % lines_per_page;
                if index_on_page == 0 {
                    page_starts.push(lines.len());
                }
                let origin = frame.line_origin(&metrics, index_on_page);
                strands.push_line(origin, &line.glyphs, ruby_text.len());
                let first_character = characters.len();
                characters.extend(line.characters.iter().map(|character| PlacedCharacter {
                    offset: character.start_byte as u32,
                    start: character.start,
                }));
                lines.push(PlacedLine {
                    page: page_starts.len() - 1,
                    start: TextPosition {
                        block,
                        offset: line.start_byte,
                    },
                    rect: line_rect(mode, &metrics, index_on_page, origin, line.extent),
                    characters: first_character..characters.len(),
                });
            }
            ruby_text.push_str(&composed.ruby_text);
            check_count(lines.len(), count_limit)?;
            check_count(strands.glyph_count(), count_limit)?;
        }
        page_starts.push(lines.len());
        Ok(Self(Arc::new(LayoutInner {
            document: document.clone(),
            options: options.clone(),
            frame,
            metrics,
            fonts: vec![font.clone()],
            page_size: frame.page_size(&metrics, lines.len()),
            lines,
            page_starts,
            strands: strands.finish(),
            characters,
            ruby_text,
            missing_characters,
        })))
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
        self.0.strands.is_empty()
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
        self.0
            .strands
            .iter()
            .map(move |strand| GlyphRun::new(self, strand, lines.clone()))
            .filter(|run| !run.glyph_range().is_empty())
            .map(Item::Glyphs)
    }
}

/// Returns the rectangle of a line of `extent` at `index` on a page.
fn line_rect(
    mode: WritingMode,
    metrics: &Metrics,
    index: usize,
    origin: (f32, f32),
    extent: f32,
) -> Rect {
    let across = match mode {
        WritingMode::HorizontalTb => {
            let top = metrics.annotation_band + index as f32 * metrics.line_height;
            (top, top + metrics.column_width)
        }
        WritingMode::VerticalRl => {
            let half = metrics.column_width / 2.0;
            (origin.0 - half, origin.0 + half)
        }
    };
    Rect::from_sides(mode, (0.0, extent), across)
}

/// Every combination of role and orientation, in the order of [`Layout::glyph_runs`].
const STRANDS: [(Role, Orientation); 6] = [
    (Role::Body, Orientation::Upright),
    (Role::Body, Orientation::Sideways),
    (Role::Ruby, Orientation::Upright),
    (Role::Ruby, Orientation::Sideways),
    (Role::Emphasis, Orientation::Upright),
    (Role::Emphasis, Orientation::Sideways),
];

/// Collects the glyphs of the lines of a layout.
struct Strands([Strand; STRANDS.len()]);

impl Strands {
    fn new(font_size: f32) -> Self {
        Self(STRANDS.map(|(role, orientation)| Strand {
            font_index: 0,
            size: match role {
                Role::Body => font_size,
                Role::Ruby | Role::Emphasis => Font::annotation_font_size(font_size),
            },
            role,
            orientation,
            glyphs: Vec::new(),
            line_starts: Vec::new(),
        }))
    }

    /// Adds a line with `glyphs`, which are relative to `origin`. The text of its rubies starts
    /// at `ruby_start` of that of all rubies.
    fn push_line(&mut self, origin: (f32, f32), glyphs: &[LineGlyph], ruby_start: usize) {
        for strand in &mut self.0 {
            strand.line_starts.push(strand.glyphs.len());
        }
        let (origin_x, origin_y) = origin;
        for glyph in glyphs {
            let (orientation, x, y) = match glyph.placement {
                GlyphPlacement::Upright { x, y } => (Orientation::Upright, x, y),
                GlyphPlacement::Sideways { x, y } => (Orientation::Sideways, x, y),
            };
            let strand = self
                .0
                .iter_mut()
                .find(|strand| strand.role == glyph.role && strand.orientation == orientation);
            let text_start = match glyph.role {
                Role::Ruby => ruby_start,
                Role::Body | Role::Emphasis => 0,
            };
            if let Some(strand) = strand {
                strand.glyphs.push(PlacedGlyph {
                    glyph_id: glyph.glyph_id,
                    x: origin_x + x,
                    y: origin_y + y,
                    text_start: (text_start + glyph.text.start) as u32,
                    text_end: (text_start + glyph.text.end) as u32,
                });
            }
        }
    }

    fn glyph_count(&self) -> usize {
        self.0.iter().map(|strand| strand.glyphs.len()).sum()
    }

    /// Returns the strands with a glyph.
    fn finish(self) -> Vec<Strand> {
        self.0
            .into_iter()
            .filter(|strand| !strand.glyphs.is_empty())
            .map(|mut strand| {
                strand.line_starts.push(strand.glyphs.len());
                strand
            })
            .collect()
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
    /// The text or the result has more than `i32::MAX` bytes, lines, or glyphs.
    TooLarge,
}

impl fmt::Display for LayoutError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidLength { name, value } => {
                write!(f, "`{name}` is {value}, which is not finite and positive")
            }
            Self::TooLarge => f.write_str("the document is too large"),
        }
    }
}

impl std::error::Error for LayoutError {}

#[cfg(test)]
mod tests;
