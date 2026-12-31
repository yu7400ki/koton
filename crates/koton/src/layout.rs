mod areas;
mod blocks;
mod builder;
mod composer;
mod flow;
mod notes;
mod page_notes;
mod pages;
mod places;
mod query;
mod reading_order;
mod strands;
mod table;
mod threads;

use std::fmt;
use std::ops::Range;
use std::sync::Arc;

use self::blocks::SidesAlong;
pub(crate) use self::builder::COUNT_LIMIT;
use self::builder::{LayoutBuilder, check_count};
use self::composer::{Composer, Composers, NoteStyle};
use self::flow::place_parts;
use self::notes::{Part, parts};
pub use self::query::{Hit, LineRect};
use self::reading_order::ReadingOrder;
pub(crate) use self::strands::Strand;
use self::strands::Strands;
use self::threads::Threads;
use crate::document::{Block, Document, Image, NoteMark, Paragraph};
use crate::drawing::{GlyphRun, Item, Painter, PlacedImage, Shape, ShapeKind};
use crate::font::Font;
use crate::font_set::FontSet;
use crate::geometry::{Rect, Size};
use crate::options::{Frame, LayoutOptions, Metrics, NotePlacement, is_positive};
use crate::position::{PositionRange, TextPosition};
use crate::typeset::LayoutFonts;

/// A document that is laid out. It does not change, and it can be shared between threads.
#[derive(Clone)]
pub struct Layout(Arc<LayoutInner>);

#[cfg_attr(test, derive(Debug))]
struct LayoutInner {
    document: Document,
    /// The text of the note or the block that is laid out alone, if it is one.
    alone: Option<PositionRange>,
    options: LayoutOptions,
    frame: Frame,
    metrics: Metrics,
    fonts: Vec<Font>,
    page_size: Size,
    lines: Vec<PlacedLine>,
    /// The lines of each column and of each block across the columns, or nothing when a page has only one
    /// column.
    columns: Vec<ColumnLines>,
    /// The lines of each area with lines beside each other.
    areas: Vec<AreaLines>,
    reading_order: ReadingOrder,
    /// The first line of each page, and the number of lines at the end.
    page_starts: Vec<usize>,
    /// The ranks in the reading order of the lines of the body on each page, or of those of the note or
    /// the block that is laid out alone.
    ranks_of_pages: Vec<Range<usize>>,
    strands: Strands,
    characters: Vec<PlacedCharacter>,
    /// The shapes in the order of the lines.
    shapes: Vec<Shape>,
    images: Vec<ImageOnLine>,
    /// The marks of notes in the order of the lines.
    note_marks: Vec<MarkOnLine>,
    /// The rows of the notes in two small lines, in the order of the lines.
    rows: Vec<RowOnLine>,
    /// The spaces before the parts at the ends of lines, in the order of the lines.
    spaces: Vec<SpaceOnLine>,
    /// The texts of all annotations, one after another.
    annotation_text: String,
    missing_characters: Vec<MissingCharacter>,
}

#[derive(Debug, Clone)]
struct PlacedLine {
    page: usize,
    start: TextPosition,
    /// The offset of the end of the line if the same text stands on a line before.
    repeated_to: Option<usize>,
    rect: Rect,
    /// The indexes in [`LayoutInner::characters`].
    characters: Range<usize>,
    sides: SidesAlong,
}

/// The lines of a column that follow each other on a page, or those of the blocks across the columns.
#[derive(Debug, Clone)]
struct ColumnLines {
    lines: Range<usize>,
    page: usize,
    /// The index of the column, or `None` for blocks across all of them.
    column: Option<usize>,
    sides: SidesAlong,
}

/// The lines of the cells of a row on a page, or those of a heading and the ones beside it.
#[derive(Debug, Clone)]
struct AreaLines {
    lines: Range<usize>,
    /// The coordinates of the sides of the area across the lines.
    across: (f32, f32),
}

/// An image that is a line, or that is within one.
#[derive(Debug, Clone)]
struct ImageOnLine {
    line: usize,
    position: TextPosition,
    image: Image,
    rect: Rect,
}

/// A mark of a note, or the part of it that is on a line.
#[derive(Debug, Clone)]
struct MarkOnLine {
    line: usize,
    position: TextPosition,
    mark: NoteMark,
    /// The coordinates along the line.
    start: f32,
    end: f32,
    /// The coordinates of the sides across the line.
    across: (f32, f32),
}

/// One of the two small lines of a note, or the part of it that is on a line.
#[derive(Debug, Clone)]
struct RowOnLine {
    line: usize,
    /// The indexes in the characters of the layout.
    characters: Range<usize>,
    /// The end of the last character along the line, and that of the longer row.
    end: f32,
    area_end: f32,
    /// The coordinates of the sides across the line.
    across: (f32, f32),
}

/// The space before a part at the end of a line. No character has it.
#[derive(Debug, Clone)]
struct SpaceOnLine {
    line: usize,
    /// The index of the first character after it in those of the layout.
    next: usize,
    /// The coordinate along the line.
    start: f32,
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
    /// The rectangle of the mark on the page. Across the line, it has the sides of [`Line::rect`], or
    /// those of one of the two lines of a note within the line.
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

/// What a layout uses at most.
#[derive(Debug, Clone, Copy)]
struct Limits {
    /// The number of bytes, of lines, and of glyphs.
    count: usize,
    threads: Threads,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            count: COUNT_LIMIT,
            threads: Threads::DEFAULT,
        }
    }
}

/// Returns the first error in the values of `paragraph`, which starts at `start`, and in its names of
/// `fonts`.
fn check_paragraph(
    paragraph: &Paragraph,
    start: TextPosition,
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
                position: start.with_offset(start.offset + offset),
                name,
                value,
            })
        }
        (_, Some((offset, name))) => Err(LayoutError::UnknownFontName {
            position: start.with_offset(start.offset + offset),
            name: Arc::clone(name),
        }),
        _ => Ok(()),
    }
}

/// Returns the first error in the values of `document`, and in its names of `fonts`. The text cannot
/// have more than `count_limit` bytes.
fn check_document(
    document: &Document,
    fonts: &LayoutFonts,
    count_limit: usize,
) -> Result<(), LayoutError> {
    let notes = 0..document.notes().len();
    let mut byte_count = 0usize;
    for note in std::iter::once(None).chain(notes.map(Some)) {
        for (block, content) in document.blocks_of(note).iter().enumerate() {
            let start = TextPosition::start_of_block(note, block);
            let invalid_field = match content {
                Block::Table(table) if !is_positive(table.scale()) => {
                    Some(("scale", table.scale()))
                }
                Block::Image(image) => image.invalid_field(),
                _ => None,
            };
            if let Some((name, value)) = invalid_field {
                return Err(LayoutError::InvalidDocument {
                    position: start,
                    name,
                    value,
                });
            }
            for (offset, paragraph) in content.paragraphs() {
                check_paragraph(paragraph, start.with_offset(offset), fonts)?;
                let rubies = paragraph.runs().iter().filter_map(|run| {
                    let ruby = run.decoration.ruby.as_ref();
                    ruby.map(|ruby| ruby.as_str().len())
                });
                let marks = paragraph.note_marks().iter().map(|mark| mark.text.len());
                byte_count = rubies.chain(marks).fold(byte_count, usize::saturating_add);
            }
            let text = content.as_str().unwrap_or_default();
            byte_count = byte_count.saturating_add(text.len());
        }
    }
    check_count(byte_count, count_limit)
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
    /// The paragraphs of a document with more than 64 KiB of text are laid out in up to 4 threads, but not
    /// in more than [`available_parallelism`] returns. The result and the error do not depend on the
    /// number of threads.
    ///
    /// Returns an error when a length of `options`, `frame`, or an image, a `scale`, a `line_height_ratio`,
    /// or the scale of a Latin font is not a finite positive number, when the line height of `options` is
    /// less than their font size, when the scale of a Latin font makes its characters too large for finite
    /// positions, when the indent of the notes, an indent of a [`ParagraphFormat`] or of an [`EndAlignment`],
    /// or the gap between two columns is not finite or less than 0, when a count of `frame` is 0, when
    /// `fonts` have some for [`FontSet::UNNAMED`] or do not have the name of a font in the document, or when
    /// the text or the result is [too large](LayoutError::TooLarge).
    ///
    /// [`EndAlignment`]: crate::EndAlignment
    /// [`ParagraphFormat`]: crate::ParagraphFormat
    /// [`available_parallelism`]: std::thread::available_parallelism
    pub fn new(
        document: &Document,
        fonts: impl Into<FontSet>,
        options: &LayoutOptions,
        frame: Frame,
    ) -> Result<Self, LayoutError> {
        Self::with_limits(document, &fonts.into(), options, frame, Limits::default())
    }

    /// Lays the note at `note` out alone in `frame`, with the font size of `options` as the size of its
    /// text. A document without the note gives a layout without lines.
    ///
    /// Returns the errors of [`Layout::new`].
    pub fn of_note(
        document: &Document,
        note: usize,
        fonts: impl Into<FontSet>,
        options: &LayoutOptions,
        frame: Frame,
    ) -> Result<Self, LayoutError> {
        let parts = [Part::Note(note)];
        let is_there = note < document.notes().len();
        Self::of_parts(
            document,
            if is_there { &parts } else { &[] },
            NoteStyle::ALONE,
            &fonts.into(),
            options,
            frame,
            Limits::default(),
        )
    }

    /// Lays the block that `position` is in out alone in `frame`. A position without a block gives a
    /// layout without lines.
    ///
    /// Returns the errors of [`Layout::new`].
    pub fn of_block(
        document: &Document,
        position: TextPosition,
        fonts: impl Into<FontSet>,
        options: &LayoutOptions,
        frame: Frame,
    ) -> Result<Self, LayoutError> {
        let TextPosition { note, block, .. } = document.resolve(position);
        Self::of_parts(
            document,
            &[Part::Block { note, block }],
            NoteStyle::ALONE,
            &fonts.into(),
            options,
            frame,
            Limits::default(),
        )
    }

    /// Lays `document` out within `limits`.
    fn with_limits(
        document: &Document,
        fonts: &FontSet,
        options: &LayoutOptions,
        frame: Frame,
        limits: Limits,
    ) -> Result<Self, LayoutError> {
        let note_style = NoteStyle {
            scale: options.note_scale(),
            indent: options.note_indent(),
        };
        let placement = match options.note_placement() {
            // A continuous surface has no end of a page.
            NotePlacement::PageEnd if frame.is_continuous() => NotePlacement::End,
            placement => placement,
        };
        let parts = parts(document, placement);
        Self::of_parts(document, &parts, note_style, fonts, options, frame, limits)
    }

    /// Lays `parts` of `document` out.
    fn of_parts(
        document: &Document,
        parts: &[Part],
        note_style: NoteStyle,
        fonts: &FontSet,
        options: &LayoutOptions,
        frame: Frame,
        Limits {
            count: count_limit,
            threads,
        }: Limits,
    ) -> Result<Self, LayoutError> {
        let metrics = Metrics::of_body(fonts.body(), options)?;
        options.validate_notes()?;
        frame.validate()?;
        fonts.validate(metrics.font_size)?;
        let layout_fonts = LayoutFonts::new(fonts);
        check_document(document, &layout_fonts, count_limit)?;

        let columns = frame.columns(options);
        let composer = Composer::new(
            fonts.body(),
            &layout_fonts,
            options,
            frame,
            metrics,
            columns.line,
            note_style,
        );
        let composers = Composers::new(composer, columns, threads);
        let has_page_notes = parts.iter().any(Part::has_page_notes);
        let note_size = has_page_notes.then_some(note_style.scale * metrics.font_size);
        let mut builder = LayoutBuilder::new(frame, metrics, columns, note_size);
        place_parts(document, parts, &composers, &mut builder, count_limit)?;
        let alone = match parts {
            [part] => part.range_alone(document),
            _ => None,
        };
        let fonts = layout_fonts.into_fonts();
        let inner = builder.finish(document, alone, fonts, options);
        Ok(Self(Arc::new(inner)))
    }

    /// Returns the document that is laid out.
    #[must_use]
    pub fn document(&self) -> &Document {
        &self.0.document
    }

    /// Returns the options of the layout.
    #[must_use]
    pub fn options(&self) -> &LayoutOptions {
        &self.0.options
    }

    /// Returns the frame of the layout.
    #[must_use]
    pub fn frame(&self) -> Frame {
        self.0.frame
    }

    /// Returns the measures of the lines.
    #[must_use]
    pub fn metrics(&self) -> Metrics {
        self.0.metrics
    }

    /// Returns the fonts that [`GlyphRun::font_index`] refers to: the body, the Latin font, and the
    /// fallbacks of the [`FontSet`], and those of each name in the order in which the names were added
    /// last.
    #[must_use]
    pub fn fonts(&self) -> &[Font] {
        &self.0.fonts
    }

    /// Returns the size of a page, or of the whole surface of a continuous frame. The commas and
    /// full stops beyond the ends of the lines are inside.
    #[must_use]
    pub fn page_size(&self) -> Size {
        self.0.page_size
    }

    /// Returns whether there is no glyph, shape, or image to draw.
    #[must_use]
    pub fn is_blank(&self) -> bool {
        self.0.strands.all().is_empty() && self.0.shapes.is_empty() && self.0.images.is_empty()
    }

    /// Returns the number of pages, which is 1 for a continuous frame with a line and 0 without lines.
    #[must_use]
    pub fn page_count(&self) -> usize {
        self.0.page_starts.len() - 1
    }

    /// Returns the page at `index`, or `None` without such a page.
    #[must_use]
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
    #[must_use]
    pub fn line_count(&self) -> usize {
        self.0.lines.len()
    }

    /// Returns the line at `index`, counted from the first page, or `None` without such a line.
    #[must_use]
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

    /// Returns the underlines, the rules of tables, the lines before the notes of the pages, and the shapes
    /// that stand in for glyphs, in the order of the lines.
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
        images.iter().map(|placed| PlacedImage {
            image: &placed.image,
            position: placed.position,
            line: placed.line,
            rect: placed.rect,
        })
    }

    /// Returns the marks of notes in the order of the lines, and each part of a mark that is on several
    /// lines. A mark without characters has a rectangle without an extent along the line.
    pub fn note_marks(&self) -> impl ExactSizeIterator<Item = PlacedNoteMark<'_>> + '_ {
        let mode = self.frame().writing_mode();
        self.0.note_marks.iter().map(move |placed| PlacedNoteMark {
            mark: &placed.mark,
            position: placed.position,
            line: placed.line,
            rect: Rect::from_sides(mode, (placed.start, placed.end), placed.across),
        })
    }

    /// Returns the visible characters without a glyph in any of their fonts, in the order of the lines.
    /// Control characters, format characters, line and paragraph separators, and the characters with
    /// the Unicode property `Default_Ignorable_Code_Point` count as invisible.
    #[must_use]
    pub fn missing_characters(&self) -> &[MissingCharacter] {
        &self.0.missing_characters
    }

    /// Returns the text of the block of the line at `index`.
    pub(crate) fn text_of_line(&self, index: usize) -> &str {
        let block = self.document().block_at(self.0.lines[index].start);
        block.and_then(Block::as_str).unwrap_or_default()
    }

    /// Returns the texts of all annotations, one after another.
    pub(crate) fn annotation_text(&self) -> &str {
        &self.0.annotation_text
    }

    /// Returns the start of the line at `rank` in the order of the text, or the end of the body or of
    /// `note` when the line is not a part of it.
    fn start_of_rank(&self, rank: usize, note: Option<usize>) -> TextPosition {
        let line = self.0.reading_order.line(rank);
        let start = line.map(|line| self.0.lines[line].start);
        start
            .filter(|start| start.note == note)
            .or(self.0.alone.map(|alone| alone.end()))
            .unwrap_or_else(|| self.document().end_of(note))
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
    #[must_use]
    pub fn index(&self) -> usize {
        self.index
    }

    /// Returns the indexes of the lines of the page.
    #[must_use]
    pub fn lines(&self) -> Range<usize> {
        let starts = &self.layout.0.page_starts;
        starts[self.index]..starts[self.index + 1]
    }

    /// Returns the start of the first line that is not repeated, which can be in a note. For a page that has
    /// only repeated lines, the line is the next one after the page, or the last one before it when nothing
    /// else follows.
    ///
    /// [`Layout::page_of`] returns this page for the start, except for such a page and for one that starts
    /// with a line of nothing but a mark of a note.
    #[must_use]
    pub fn start(&self) -> TextPosition {
        let (before, lines) = self.layout.0.lines.split_at(self.lines().start);
        let is_new = |line: &&PlacedLine| line.repeated_to.is_none();
        let line = lines.iter().find(is_new);
        let line = line.or_else(|| before.iter().rfind(is_new));
        line.unwrap_or(&lines[0]).start
    }

    /// Returns the smallest range with the lines of the body on the page that are not repeated. The range is
    /// empty on a page with nothing but notes. In a layout of a note or a block alone, the lines are those
    /// of the note or the block.
    #[must_use]
    pub fn range(&self) -> PositionRange {
        let inner = &self.layout.0;
        let ranks = &inner.ranks_of_pages[self.index];
        let note = inner.alone.and_then(|alone| alone.start().note);
        let start_of = |rank| self.layout.start_of_rank(rank, note);
        PositionRange::new(start_of(ranks.start), start_of(ranks.end))
    }

    /// Returns the glyphs, shapes, and images of the page.
    pub fn items(&self) -> impl Iterator<Item = Item<'a>> + use<'a> {
        self.layout.items_of_lines(self.lines())
    }

    /// Passes every item of the page to `painter`.
    pub fn draw(&self, painter: &mut (impl Painter + ?Sized)) {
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

/// A line of characters or an image of a [`Layout`]. Each line of a cell of a table is one.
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
    #[must_use]
    pub fn index(&self) -> usize {
        self.index
    }

    /// Returns the index of the page that has the line.
    #[must_use]
    pub fn page(&self) -> usize {
        self.placed().page
    }

    /// Returns the index of the note that the line is a part of, or `None` for the body.
    #[must_use]
    pub fn note(&self) -> Option<usize> {
        self.placed().start.note
    }

    /// Returns the index of the block that the line is a part of, in the body or in the note.
    #[must_use]
    pub fn block(&self) -> usize {
        self.placed().start.block
    }

    /// Returns whether the line shows again a cell that names a row or a column of a table.
    /// [`Layout::line_of`] returns the line that shows it first.
    #[must_use]
    pub fn is_repeated(&self) -> bool {
        self.placed().repeated_to.is_some()
    }

    /// Returns the text from the start of the line to that of the next one of the body or of the note,
    /// or to the end of it. In a layout of a block alone, the last line ends with the block.
    #[must_use]
    pub fn range(&self) -> PositionRange {
        let PlacedLine {
            start, repeated_to, ..
        } = *self.placed();
        let end = match repeated_to {
            Some(end) => start.with_offset(end),
            None => {
                let next = self.layout.0.reading_order.rank(self.index) + 1;
                self.layout.start_of_rank(next, start.note)
            }
        };
        PositionRange::new(start, end)
    }

    /// Returns the rectangle of the characters or the image, without annotations. Across the line, it
    /// holds the largest character and one of the font size of the paragraph.
    #[must_use]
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
    /// or is 0 where it has to be positive, or the scale of a Latin font makes its characters too large
    /// for finite positions.
    InvalidOption {
        /// The name of the argument, such as `font_size`.
        name: &'static str,
        /// The value that was given.
        value: f32,
    },
    /// The line height of the options is less than the font size. Both are in layout units.
    LineHeightTooSmall {
        /// The line height that was given.
        line_height: f32,
        /// The font size of the options.
        font_size: f32,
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
    /// Fonts were added with the name [`FontSet::UNNAMED`], which stands for the fonts without a name.
    EmptyFontName,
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
            Self::LineHeightTooSmall {
                line_height,
                font_size,
            } => write!(
                f,
                "the line height {line_height} is less than the font size {font_size}; it is a \
                 distance in layout units and not a multiple of the font size"
            ),
            Self::InvalidDocument {
                position,
                name,
                value,
            } => write!(f, "`{name}` cannot be {value} at {}", Place(*position)),
            Self::EmptyFontName => f.write_str(
                "the empty name stands for the fonts without a name, and others cannot have it",
            ),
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
#[cfg(test)]
mod thread_tests;
