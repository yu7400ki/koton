//! The assembly of a layout from its blocks.

use super::places::{CaptionLine, Figure, FigurePlaces, LinePlace, LineToPlace, Places};
use super::reading_order::ReadingOrder;
use super::strands::StrandsBuilder;
use super::{
    ImageOnLine, LayoutError, LayoutInner, MarkOnLine, MissingCharacter, PlacedCharacter,
    PlacedLine, RowOnLine,
};
use crate::document::{Document, Image, NoteMark, ParagraphFormat};
use crate::drawing::{Role, Shape};
use crate::font::Font;
use crate::geometry::Rect;
use crate::options::{Frame, LayoutOptions, LineRoom, Metrics, WritingMode};
use crate::position::TextPosition;
use crate::typeset::{ComposedParagraph, LineReach, LineRow};

/// The greatest number of bytes, lines, or glyphs of a layout.
///
/// It lets the offsets in the texts fit in `u32`.
pub(crate) const COUNT_LIMIT: usize = i32::MAX as usize;

pub(super) fn check_count(count: usize, limit: usize) -> Result<(), LayoutError> {
    if count <= limit {
        Ok(())
    } else {
        Err(LayoutError::TooLarge)
    }
}

/// A composed paragraph.
pub(super) struct ParagraphToPlace<'a> {
    pub(super) start: TextPosition,
    pub(super) note_marks: &'a [NoteMark],
    pub(super) composed: ComposedParagraph,
    pub(super) format: ParagraphFormat,
    pub(super) metrics: Metrics,
    pub(super) is_heading: bool,
}

/// An image with its captions.
pub(super) struct FigureToPlace<'a> {
    /// The position of the image.
    pub(super) position: TextPosition,
    pub(super) image: &'a Image,
    pub(super) captions_before: Vec<ParagraphToPlace<'a>>,
    pub(super) captions_after: Vec<ParagraphToPlace<'a>>,
    /// Whether another image follows directly.
    pub(super) is_before_image: bool,
    /// Whether neither a line nor an image follows.
    pub(super) is_last: bool,
}

/// A part of a document that needs a place.
pub(super) enum BlockToPlace<'a> {
    Paragraph(ParagraphToPlace<'a>),
    Figure(FigureToPlace<'a>),
    /// The number of places for lines of the body to leave empty, as far as the page has them.
    EmptyLines(usize),
}

impl BlockToPlace<'_> {
    fn is_heading(&self) -> bool {
        matches!(self, Self::Paragraph(paragraph) if paragraph.is_heading)
    }

    /// Returns whether the block has the text or the image that the headings before it belong to.
    fn has_content(&self) -> bool {
        match self {
            Self::Paragraph(paragraph) => {
                !paragraph.is_heading && paragraph.composed.lines.iter().any(|line| line.has_text)
            }
            Self::Figure(_) => true,
            Self::EmptyLines(_) => false,
        }
    }

    /// Takes the places of the block. Returns the first and the last page of the part of it that shares
    /// a page with the headings before it, which is all of a heading.
    fn take_places(&self, places: &mut Places) -> (usize, usize) {
        match self {
            Self::Paragraph(paragraph) => {
                let lines = &paragraph.composed.lines;
                let taken = paragraph.take_places(places);
                let first_with_text = lines.iter().position(|line| line.has_text);
                let last = first_with_text
                    .filter(|_| !paragraph.is_heading)
                    .and_then(|index| taken.get(index))
                    .or(taken.last());
                let page =
                    |place: Option<&LinePlace>| place.map_or(places.page(), |place| place.page);
                (page(taken.first()), page(last))
            }
            Self::Figure(figure) => {
                let places = figure.take_places(places);
                let page = |place: &LinePlace| place.page;
                let captions = figure.captions_before.iter();
                let mut lines = captions.flat_map(|caption| &caption.composed.lines);
                let first_with_text = lines.position(|line| line.has_text);
                let first_with_text = first_with_text.and_then(|index| places.before.get(index));
                (
                    places.before.first().map_or(places.image_page, page),
                    first_with_text.map_or(places.image_page, page),
                )
            }
            Self::EmptyLines(count) => {
                places.leave_empty(*count);
                (places.page(), places.page())
            }
        }
    }
}

impl<'a> BlockToPlace<'a> {
    /// Returns the last paragraph if the block ends with one.
    fn last_paragraph(&mut self) -> Option<&mut ParagraphToPlace<'a>> {
        match self {
            Self::Paragraph(paragraph) => Some(paragraph),
            Self::Figure(figure) => figure.captions_after.last_mut(),
            Self::EmptyLines(_) => None,
        }
    }

    /// Removes the empty lines after the block.
    pub(super) fn remove_space_after(&mut self) {
        if let Some(paragraph) = self.last_paragraph() {
            paragraph.format.lines_after = 0;
        }
    }
}

impl FigureToPlace<'_> {
    fn take_places(&self, places: &mut Places) -> FigurePlaces {
        let lines_of = |captions: &[ParagraphToPlace<'_>]| {
            let lines = captions.iter().flat_map(ParagraphToPlace::caption_lines);
            lines.collect()
        };
        places.place_figure(&Figure {
            size: self.image.size,
            before: lines_of(&self.captions_before),
            after: lines_of(&self.captions_after),
            is_before_image: self.is_before_image,
            is_last: self.is_last,
        })
    }
}

impl ParagraphToPlace<'_> {
    fn take_places(&self, places: &mut Places) -> Vec<LinePlace> {
        let lines = self.composed.lines.iter().map(|line| LineToPlace {
            reach: line.reach,
            is_continued: line.is_continued,
        });
        places.place_paragraph(&self.format, self.metrics, lines)
    }

    fn caption_lines(&self) -> impl Iterator<Item = CaptionLine> {
        let lines = &self.composed.lines;
        let spaces = |is_there: bool, count: u32| if is_there { count as usize } else { 0 };
        lines
            .iter()
            .enumerate()
            .map(move |(index, line)| CaptionLine {
                metrics: self.metrics,
                reach: line.reach,
                spaces_before: spaces(index == 0, self.format.lines_before),
                spaces_after: spaces(index + 1 == lines.len(), self.format.lines_after),
            })
    }
}

/// Returns whether `blocks` start on one page of `places`, and whether the headings among them end on
/// it as well.
fn share_page(blocks: &[BlockToPlace<'_>], mut places: Places) -> bool {
    let mut page = None;
    blocks.iter().all(|block| {
        let (first, last) = block.take_places(&mut places);
        let page = *page.get_or_insert(first);
        (first, last) == (page, page)
    })
}

/// Puts the lines and the images of a document in their places.
pub(super) struct LayoutBuilder<'a> {
    frame: Frame,
    metrics: Metrics,
    room: LineRoom,
    places: Places,
    strands: StrandsBuilder,
    shapes: Vec<Shape>,
    lines: Vec<PlacedLine>,
    page_starts: Vec<usize>,
    characters: Vec<PlacedCharacter>,
    images: Vec<ImageOnLine>,
    note_marks: Vec<MarkOnLine>,
    rows: Vec<RowOnLine>,
    annotation_text: String,
    missing_characters: Vec<MissingCharacter>,
    /// A heading and the blocks after it, up to the one whose page it shares.
    held: Vec<BlockToPlace<'a>>,
}

impl<'a> LayoutBuilder<'a> {
    pub(super) fn new(frame: Frame, metrics: Metrics, room: LineRoom) -> Self {
        Self {
            frame,
            metrics,
            room,
            places: Places::new(frame, metrics, room.length),
            strands: StrandsBuilder::default(),
            shapes: Vec::new(),
            lines: Vec::new(),
            page_starts: Vec::new(),
            characters: Vec::new(),
            images: Vec::new(),
            note_marks: Vec::new(),
            rows: Vec::new(),
            annotation_text: String::new(),
            missing_characters: Vec::new(),
            held: Vec::new(),
        }
    }

    /// Returns the greatest of the numbers that the layout limits.
    pub(super) fn count(&self) -> usize {
        self.lines
            .len()
            .max(self.places.taken())
            .max(self.strands.glyph_count())
    }

    /// Notes that the next line is on `page`.
    fn enter_page(&mut self, page: usize) {
        if page == self.page_starts.len() {
            self.page_starts.push(self.lines.len());
        }
    }

    /// Adds `block` after those before it. A heading and what follows it wait for the text or the image
    /// that the heading belongs to.
    pub(super) fn push(&mut self, block: BlockToPlace<'a>) {
        let waits = !self.held.is_empty() || (block.is_heading());
        if !waits {
            self.place(block);
            return;
        }
        let has_content = block.has_content();
        self.held.push(block);
        if has_content {
            self.place_held(true);
        }
    }

    /// Places the blocks that wait, after which the page or the document ends.
    pub(super) fn end_text(&mut self) {
        self.place_held(false);
    }

    /// Places the blocks that wait. `has_content` states whether the last one has the text or the image
    /// that the headings belong to.
    fn place_held(&mut self, has_content: bool) {
        let mut held = std::mem::take(&mut self.held).into_iter();
        while let Some(first) = held.as_slice().first() {
            let count = if first.is_heading() {
                self.find_page_of_heading(held.as_slice(), has_content)
            } else {
                1
            };
            for block in held.by_ref().take(count) {
                self.place(block);
            }
        }
    }

    /// Ends the page if the heading that `blocks` start with has to start one. Returns the number of
    /// the blocks that share the page with it.
    ///
    /// The heading shares a page with all of `blocks` if they have content and a page holds them.
    /// Otherwise, its own lines share a page if one holds them.
    fn find_page_of_heading(&mut self, blocks: &[BlockToPlace<'a>], has_content: bool) -> usize {
        let groups = [has_content.then_some(blocks), blocks.get(..1)];
        for group in groups.into_iter().flatten() {
            if share_page(group, self.places.clone()) {
                return group.len();
            }
            let mut next_page = self.places.clone();
            next_page.end_page();
            if share_page(group, next_page.clone()) {
                self.places = next_page;
                return group.len();
            }
        }
        1
    }

    fn place(&mut self, block: BlockToPlace<'a>) {
        match block {
            BlockToPlace::Paragraph(paragraph) => {
                let places = paragraph.take_places(&mut self.places);
                self.add_paragraph(paragraph, places);
            }
            BlockToPlace::Figure(figure) => self.place_figure(figure),
            BlockToPlace::EmptyLines(count) => self.places.leave_empty(count),
        }
    }

    fn place_figure(&mut self, figure: FigureToPlace<'a>) {
        let places = figure.take_places(&mut self.places);
        self.add_captions(figure.captions_before, places.before);
        self.add_image(
            figure.position,
            figure.image,
            places.image_page,
            places.image,
        );
        self.add_captions(figure.captions_after, places.after);
    }

    /// Adds `captions`, whose lines have `places`.
    fn add_captions(&mut self, captions: Vec<ParagraphToPlace<'a>>, places: Vec<LinePlace>) {
        let mut places = places.into_iter();
        for caption in captions {
            let count = caption.composed.lines.len();
            self.add_paragraph(caption, places.by_ref().take(count));
        }
    }

    /// Adds the lines of `paragraph`, which have `places`.
    fn add_paragraph(
        &mut self,
        paragraph: ParagraphToPlace<'a>,
        places: impl IntoIterator<Item = LinePlace>,
    ) {
        let ParagraphToPlace {
            start,
            note_marks,
            composed: paragraph,
            metrics,
            ..
        } = paragraph;
        let missing = paragraph.missing_characters.into_iter();
        self.missing_characters
            .extend(missing.map(|(offset, character)| MissingCharacter {
                character,
                position: start.with_offset(offset),
            }));
        for (line, LinePlace { page, distance }) in paragraph.lines.into_iter().zip(places) {
            self.enter_page(page);
            let origin = self
                .frame
                .line_origin(&self.metrics, &metrics, distance, line.start);
            self.strands
                .push_line(origin, &line.glyphs, self.annotation_text.len());
            let shapes = line.shapes.iter().map(|shape| Shape {
                kind: shape.kind,
                role: shape.role,
                line: self.lines.len(),
                rect: shape.rect.shifted(origin),
            });
            self.shapes.extend(shapes);
            let images = line.images.into_iter().map(|image| ImageOnLine {
                line: self.lines.len(),
                position: start.with_offset(image.start_byte),
                image: image.image,
                rect: image.rect.shifted(origin),
            });
            self.images.extend(images);
            let first_character = self.characters.len();
            let characters = line.characters.iter().map(|character| PlacedCharacter {
                offset: character.start_byte as u32,
                start: line.start + character.start,
            });
            self.characters.extend(characters);
            let across = self.sides_across(&metrics, distance, origin, line.reach);
            let first_row = self.rows.len();
            let rows = line.rows.iter().map(|row| RowOnLine {
                line: self.lines.len(),
                characters: first_character + row.characters.start
                    ..first_character + row.characters.end,
                end: line.start + row.end,
                area_end: line.start + row.area_end,
                across: self.sides_of_row(across, row),
            });
            let rows: Vec<RowOnLine> = rows.collect();
            self.rows.extend(rows);
            let rows = &self.rows[first_row..];
            let marks = line.note_marks.iter().map(|mark| MarkOnLine {
                line: self.lines.len(),
                mark: note_marks[mark.mark].clone(),
                start: line.start + mark.start,
                end: line.start + mark.end,
                across: mark.row.map_or(across, |row| rows[row].across),
            });
            self.note_marks.extend(marks);
            self.lines.push(PlacedLine {
                page,
                start: start.with_offset(line.start_byte),
                rect: Rect::from_sides(
                    self.frame.writing_mode(),
                    (line.start, line.start + line.extent),
                    across,
                ),
                characters: first_character..self.characters.len(),
            });
        }
        self.annotation_text.push_str(&paragraph.annotation_text);
    }

    /// Adds the image at `position`, which is at `rect` on `page`.
    fn add_image(&mut self, position: TextPosition, image: &Image, page: usize, rect: Rect) {
        self.enter_page(page);
        self.images.push(ImageOnLine {
            line: self.lines.len(),
            position,
            image: image.clone(),
            rect,
        });
        self.strands.push_line((0.0, 0.0), &[], 0);
        self.lines.push(PlacedLine {
            page,
            start: position,
            rect,
            characters: self.characters.len()..self.characters.len(),
        });
    }

    pub(super) fn end_page(&mut self) {
        self.places.end_page();
    }

    pub(super) fn finish(
        mut self,
        document: &Document,
        fonts: Vec<Font>,
        options: &LayoutOptions,
    ) -> LayoutInner {
        self.page_starts.push(self.lines.len());
        let content = self.places.extent();
        self.keep_underlines_on_pages(self.frame.extent_across(&self.metrics, content));
        LayoutInner {
            document: document.clone(),
            options: options.clone(),
            frame: self.frame,
            metrics: self.metrics,
            fonts,
            page_size: self.frame.page_size(self.room, &self.metrics, content),
            reading_order: ReadingOrder::new(&self.lines),
            lines: self.lines,
            page_starts: self.page_starts,
            strands: self.strands.finish(),
            shapes: self.shapes,
            characters: self.characters,
            images: self.images,
            note_marks: self.note_marks,
            rows: self.rows,
            annotation_text: self.annotation_text,
            missing_characters: self.missing_characters,
        }
    }

    /// Moves the underlines that leave the bottom of their page, whose height is `height`, up to it.
    fn keep_underlines_on_pages(&mut self, height: f32) {
        if self.frame.writing_mode() != WritingMode::HorizontalTb {
            return;
        }
        for shape in &mut self.shapes {
            let excess = shape.rect.bottom - height;
            if shape.role == Role::Underline && excess > 0.0 {
                shape.rect = Rect {
                    top: shape.rect.top - excess,
                    bottom: height,
                    ..shape.rect
                };
            }
        }
    }

    /// Returns the sides of `row` in a line whose sides are `across`.
    fn sides_of_row(&self, across: (f32, f32), row: &LineRow) -> (f32, f32) {
        let center = (across.0 + across.1) / 2.0;
        let center = match self.frame.writing_mode() {
            WritingMode::HorizontalTb => center + row.center,
            WritingMode::VerticalRl => center - row.center,
        };
        (center - row.half, center + row.half)
    }

    /// Returns the sides of a line at `distance` from the first place of its page across it. The line
    /// has `metrics` and starts at `origin`.
    fn sides_across(
        &self,
        metrics: &Metrics,
        distance: f32,
        origin: (f32, f32),
        reach: LineReach,
    ) -> (f32, f32) {
        match self.frame.writing_mode() {
            WritingMode::HorizontalTb => {
                // The part of a larger character on each side of those of the paragraph.
                let excess = reach.characters - metrics.character_band / 2.0;
                let top = self.metrics.annotation_band + distance;
                (top - excess, top + metrics.character_band + excess)
            }
            WritingMode::VerticalRl => (origin.0 - reach.characters, origin.0 + reach.characters),
        }
    }
}
