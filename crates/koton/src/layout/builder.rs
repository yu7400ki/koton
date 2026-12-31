//! The assembly of a layout from its blocks.

use std::rc::Rc;

use super::blocks::{
    BlockPlaces, BlockToPlace, FigureToPlace, ParagraphToPlace, SidesAlong, place_blocks,
};
use super::page_notes::{PageNotes, Unit};
use super::pages::{FlowingBlock, Pages, Placed};
use super::places::{FigurePlaces, LinePlace, Places};
use super::reading_order::ReadingOrder;
use super::strands::StrandsBuilder;
use super::table::{RowPlaces, RowToPlace, TablePlaces, TableToPlace};
use super::{
    AreaLines, ColumnLines, ImageOnLine, LayoutError, LayoutInner, MarkOnLine, MissingCharacter,
    PlacedCharacter, PlacedLine, RowOnLine, SpaceOnLine,
};
use crate::document::{Document, Image};
use crate::drawing::{Role, Shape, ShapeKind};
use crate::font::Font;
use crate::geometry::Rect;
use crate::options::{ColumnRoom, Frame, LayoutOptions, Metrics, WritingMode};
use crate::position::{PositionRange, TextPosition};
use crate::typeset::{LineReach, LineRow};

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

/// The part of a page along the lines that has the text of a column.
#[derive(Debug, Clone, Copy)]
struct ColumnArea {
    /// The index of the column, or `None` for the whole page.
    index: Option<usize>,
    /// How far the lines are from those of the first column.
    start: f32,
    sides: SidesAlong,
}

impl ColumnArea {
    const WHOLE_PAGE: Self = Self {
        index: None,
        start: 0.0,
        sides: SidesAlong::WHOLE,
    };
}

/// Puts the lines and the images of a document in their places.
pub(super) struct LayoutBuilder<'a> {
    frame: Frame,
    metrics: Metrics,
    columns: ColumnRoom,
    /// The places of a column on a page without a line.
    empty_column: Places,
    /// The places of a page without a line for blocks that stand across all columns.
    empty_page: Places,
    /// The places of the present text without `pages`.
    places: Places,
    /// The pages of text in columns or with notes at the ends of the pages.
    pages: Option<Pages<'a>>,
    strands: StrandsBuilder,
    shapes: Vec<Shape>,
    lines: Vec<PlacedLine>,
    column_lines: Vec<ColumnLines>,
    areas: Vec<AreaLines>,
    /// The page and the column of the last one of them.
    place_of_row: Option<(usize, Option<usize>)>,
    page_starts: Vec<usize>,
    characters: Vec<PlacedCharacter>,
    images: Vec<ImageOnLine>,
    note_marks: Vec<MarkOnLine>,
    rows: Vec<RowOnLine>,
    spaces: Vec<SpaceOnLine>,
    annotation_text: String,
    missing_characters: Vec<MissingCharacter>,
    /// A heading and the blocks after it, up to the one whose page it shares.
    held: Vec<FlowingBlock<'a>>,
    /// The column of the lines that are added.
    column: ColumnArea,
}

impl<'a> LayoutBuilder<'a> {
    /// Returns a builder for a layout in `frame`. `page_note_size` is the font size of the notes that
    /// stand at the ends of the pages, if there are any.
    pub(super) fn new(
        frame: Frame,
        metrics: Metrics,
        columns: ColumnRoom,
        page_note_size: Option<f32>,
    ) -> Self {
        let empty_page = Places::new(frame, metrics, columns.page.length);
        let empty_column = empty_page.for_column(columns.line.length);
        let has_pages = columns.count > 1 || page_note_size.is_some();
        Self {
            pages: has_pages.then(|| {
                let mode = frame.writing_mode();
                Pages::new(empty_page.clone(), columns, mode, page_note_size)
            }),
            places: empty_column.clone(),
            empty_column,
            empty_page,
            frame,
            metrics,
            columns,
            strands: StrandsBuilder::default(),
            shapes: Vec::new(),
            lines: Vec::new(),
            column_lines: Vec::new(),
            areas: Vec::new(),
            place_of_row: None,
            page_starts: Vec::new(),
            characters: Vec::new(),
            images: Vec::new(),
            note_marks: Vec::new(),
            rows: Vec::new(),
            spaces: Vec::new(),
            annotation_text: String::new(),
            missing_characters: Vec::new(),
            held: Vec::new(),
            column: ColumnArea::WHOLE_PAGE,
        }
    }

    /// Returns the greatest of the numbers that the layout limits.
    pub(super) fn count(&self) -> usize {
        let pages = self.pages.as_ref();
        self.lines
            .len()
            .max(pages.map_or(self.places.taken(), Pages::taken))
            .max(self.strands.glyph_count())
    }

    /// Returns the places of a column on a page without a line, those for its notes if `is_for_notes`.
    pub(super) fn empty_places(&self, is_for_notes: bool) -> &Places {
        let pages = self.pages.as_ref().filter(|_| is_for_notes);
        let page_notes = pages.and_then(Pages::notes);
        page_notes.map_or(&self.empty_column, PageNotes::empty_places)
    }

    /// Notes that the next line is on `page`.
    fn enter_page(&mut self, page: usize) {
        if page == self.page_starts.len() {
            self.page_starts.push(self.lines.len());
        }
    }

    /// Adds `block` after those before it. A heading and what follows it wait for the text or the image
    /// that the heading belongs to.
    pub(super) fn push(&mut self, FlowingBlock { mut block, is_span }: FlowingBlock<'a>) {
        self.take_annotations(&mut block);
        if is_span {
            let parts = block.into_parts(&self.empty_page);
            self.push_parts(parts, true);
        } else {
            for part in block.into_parts(&self.empty_column) {
                self.push_parts(vec![part], false);
            }
        }
    }

    /// Takes the texts of the annotations of `block`.
    fn take_annotations(&mut self, block: &mut BlockToPlace<'a>) {
        for paragraph in block.paragraphs_mut() {
            paragraph.annotation_start = self.annotation_text.len();
            let text = std::mem::take(&mut paragraph.annotation_text);
            self.annotation_text.push_str(&text);
        }
    }

    /// Adds the `parts` of a block.
    fn push_parts(&mut self, parts: Vec<BlockToPlace<'a>>, is_span: bool) {
        let is_heading = parts.first().is_some_and(BlockToPlace::is_heading);
        let waits = !self.held.is_empty() || is_heading;
        let has_content = parts.iter().any(BlockToPlace::has_content);
        let parts = parts.into_iter();
        self.held
            .extend(parts.map(|block| FlowingBlock { block, is_span }));
        if !waits || has_content {
            self.place_held();
        }
    }

    /// Places the blocks that wait, after which the page or the document ends.
    pub(super) fn end_text(&mut self) {
        self.place_held();
    }

    /// Places the blocks that wait.
    fn place_held(&mut self) {
        let held = std::mem::take(&mut self.held);
        if let Some(pages) = &mut self.pages {
            pages.add(held);
            self.add_placed();
        } else {
            let blocks: Vec<_> = held.into_iter().map(|held| held.block).collect();
            let places = place_blocks(&blocks, &mut self.places);
            for (block, places) in blocks.into_iter().zip(places) {
                self.add(block, places);
            }
        }
    }

    /// Adds what has its final place on the pages.
    fn add_placed(&mut self) {
        let Some(pages) = &mut self.pages else {
            return;
        };
        for (column, placed) in pages.take_placed() {
            self.column = column.map_or(ColumnArea::WHOLE_PAGE, |column| {
                let (start, end) = self.columns.sides_of(column);
                ColumnArea {
                    index: Some(column),
                    start: self.columns.start_of(column),
                    sides: SidesAlong { start, end },
                }
            });
            let first = self.lines.len();
            match placed {
                Placed::Blocks(blocks, places) => {
                    let blocks = Rc::unwrap_or_clone(blocks);
                    for (block, places) in blocks.into_iter().zip(places) {
                        self.add(block, places);
                    }
                }
                Placed::NoteSeparator(rect) => self.add_rectangle(Role::NoteSeparator, rect),
            }
            if self.columns.count > 1 {
                self.add_lines_of_column(first);
            }
        }
    }

    /// Notes that the lines from the one at `first` on are in the present column, or those of blocks
    /// across all columns.
    fn add_lines_of_column(&mut self, first: usize) {
        let column = self.column.index;
        let mut next = first;
        for lines in self.lines[first..].chunk_by(|line, next| line.page == next.page) {
            let page = lines[0].page;
            let end = next + lines.len();
            match self.column_lines.last_mut() {
                Some(last) if (last.page, last.column) == (page, column) => {
                    last.lines.end = end;
                }
                _ => self.column_lines.push(ColumnLines {
                    lines: next..end,
                    page,
                    column,
                    sides: self.column.sides,
                }),
            }
            next = end;
        }
    }

    /// Adds a rectangle to the next line. `rect` is that in the first column.
    fn add_rectangle(&mut self, role: Role, rect: Rect) {
        let mode = self.frame.writing_mode();
        self.shapes.push(Shape {
            kind: ShapeKind::Rectangle,
            role,
            line: self.lines.len(),
            rect: rect.shifted_along(self.column.start, mode),
        });
    }

    /// Divides the blocks of a note for the ends of the pages into units.
    pub(super) fn units_of_note(&mut self, mut blocks: Vec<BlockToPlace<'a>>) -> Vec<Unit<'a>> {
        for block in &mut blocks {
            self.take_annotations(block);
        }
        let Some(page_notes) = self.pages.as_ref().and_then(Pages::notes) else {
            return vec![blocks];
        };
        let empty = page_notes.empty_places();
        let parts = blocks.into_iter().flat_map(|block| block.into_parts(empty));
        page_notes.units(parts.collect(), &self.empty_column)
    }

    /// Adds `block`, which has `places`.
    fn add(&mut self, block: BlockToPlace<'a>, places: BlockPlaces) {
        match (block, places) {
            (BlockToPlace::Paragraph(paragraph), BlockPlaces::Lines(places)) => {
                self.add_paragraph(paragraph, places);
            }
            (BlockToPlace::Figure(figure), BlockPlaces::Figure(places)) => {
                self.add_figure(figure, places);
            }
            (BlockToPlace::CutIn(cut_in), BlockPlaces::CutIn(places)) => {
                let first = self.lines.len();
                self.add_paragraph(cut_in.heading, places.heading);
                self.add_paragraphs(cut_in.beside, places.beside);
                self.areas.push(AreaLines {
                    lines: first..self.lines.len(),
                    across: places.area.across(self.frame.writing_mode()),
                });
            }
            (BlockToPlace::Table(table), BlockPlaces::Table(places)) => {
                self.add_table(table, places);
            }
            // Empty lines have nothing to add.
            _ => {}
        }
    }

    fn add_figure(&mut self, figure: FigureToPlace<'a>, places: FigurePlaces) {
        self.add_paragraphs(figure.captions_before, places.before);
        self.add_image(figure.position, figure.image, places.page, places.image);
        self.add_paragraphs(figure.captions_after, places.after);
    }

    fn add_table(&mut self, table: TableToPlace<'a>, places: TablePlaces) {
        for (row, places) in table.header().iter().zip(places.header) {
            self.add_row(row.repeated(), places);
        }
        self.add_paragraphs(table.captions_before, places.before);
        for (row, places) in table.rows.into_iter().zip(places.rows) {
            self.add_row(row, places);
        }
        self.add_paragraphs(table.captions_after, places.after);
    }

    fn add_row(&mut self, row: RowToPlace<'a>, places: RowPlaces) {
        for rect in places.rules {
            self.add_rectangle(Role::TableRule, rect);
        }
        let first = self.lines.len();
        let is_start = row.is_start();
        self.add_paragraphs(row.cells, places.lines);
        let Some(line) = self.lines.get(first) else {
            return;
        };
        let across = places.area.across(self.frame.writing_mode());
        let lines = first..self.lines.len();
        let place = (line.page, self.column.index);
        let is_same_place = self.place_of_row.replace(place) == Some(place);
        // The parts of a row in a column of a page are one row there.
        if !is_start
            && is_same_place
            && let Some(last) = self.areas.last_mut()
        {
            last.lines.end = lines.end;
            last.across = (last.across.0.min(across.0), last.across.1.max(across.1));
        } else {
            self.areas.push(AreaLines { lines, across });
        }
    }

    /// Adds `paragraphs`, whose lines have `places`.
    fn add_paragraphs(&mut self, paragraphs: Vec<ParagraphToPlace<'a>>, places: Vec<LinePlace>) {
        let mut places = places.into_iter();
        for paragraph in paragraphs {
            let count = paragraph.lines().len();
            self.add_paragraph(paragraph, places.by_ref().take(count));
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
            lines,
            annotation_start,
            missing_characters,
            metrics,
            sides,
            end,
            is_repeated,
            ..
        } = paragraph;
        let position_at = |offset: usize| start.with_offset(start.offset + offset);
        let missing = missing_characters.map(|(offset, character)| MissingCharacter {
            character,
            position: position_at(offset),
        });
        self.missing_characters.extend(missing);
        let sides = sides.shifted(self.column.start);
        let mut lines = lines.peekable();
        for LinePlace { page, distance } in places {
            let Some(line) = lines.next() else {
                break;
            };
            let next_start = lines.peek().map(|line| line.start_byte);
            let line_start = line.start + self.column.start;
            self.enter_page(page);
            let origin = self
                .frame
                .line_origin(&self.metrics, &metrics, distance, line_start);
            self.strands
                .push_line(origin, &line.glyphs, start.offset, annotation_start);
            let shapes = line.shapes.iter().map(|shape| Shape {
                kind: shape.kind,
                role: shape.role,
                line: self.lines.len(),
                rect: shape.rect.shifted(origin),
            });
            self.shapes.extend(shapes);
            let images = line.images.into_iter().map(|image| ImageOnLine {
                line: self.lines.len(),
                position: position_at(image.start_byte),
                image: image.image,
                rect: image.rect.shifted(origin),
            });
            self.images.extend(images);
            let first_character = self.characters.len();
            let characters = line.characters.iter().map(|character| PlacedCharacter {
                offset: (start.offset + character.start_byte) as u32,
                start: line_start + character.start,
            });
            self.characters.extend(characters);
            let across = self.sides_across(&metrics, distance, origin, line.reach);
            let first_row = self.rows.len();
            let rows = line.rows.iter().map(|row| RowOnLine {
                line: self.lines.len(),
                characters: first_character + row.characters.start
                    ..first_character + row.characters.end,
                end: line_start + row.end,
                area_end: line_start + row.area_end,
                across: self.sides_of_row(across, row),
            });
            let rows: Vec<RowOnLine> = rows.collect();
            self.rows.extend(rows);
            let rows = &self.rows[first_row..];
            let spaces = line.spaces.iter().map(|space| SpaceOnLine {
                line: self.lines.len(),
                next: first_character + space.next,
                start: line_start + space.start,
            });
            self.spaces.extend(spaces);
            let marks = line.note_marks.iter().map(|mark| MarkOnLine {
                line: self.lines.len(),
                position: position_at(note_marks[mark.mark].offset),
                mark: note_marks[mark.mark].clone(),
                start: line_start + mark.start,
                end: line_start + mark.end,
                across: mark.row.map_or(across, |row| rows[row].across),
            });
            self.note_marks.extend(marks);
            self.lines.push(PlacedLine {
                page,
                start: position_at(line.start_byte),
                repeated_to: is_repeated
                    .then(|| next_start.map_or(end, |next| start.offset + next)),
                rect: Rect::from_sides(
                    self.frame.writing_mode(),
                    (line_start, line_start + line.extent),
                    across,
                ),
                characters: first_character..self.characters.len(),
                sides,
            });
        }
    }

    /// Adds the image at `position`, which is at `rect` on `page`.
    fn add_image(&mut self, position: TextPosition, image: &Image, page: usize, rect: Rect) {
        self.enter_page(page);
        let rect = rect.shifted_along(self.column.start, self.frame.writing_mode());
        self.images.push(ImageOnLine {
            line: self.lines.len(),
            position,
            image: image.clone(),
            rect,
        });
        self.strands.push_line((0.0, 0.0), &[], 0, 0);
        self.lines.push(PlacedLine {
            page,
            start: position,
            repeated_to: None,
            rect,
            characters: self.characters.len()..self.characters.len(),
            sides: SidesAlong::WHOLE,
        });
    }

    /// Ends the page, and the pages that the notes before its end need.
    pub(super) fn end_page(&mut self) {
        if let Some(pages) = &mut self.pages {
            pages.end_page();
            self.add_placed();
        } else {
            self.places.end_page();
        }
    }

    pub(super) fn finish(
        mut self,
        document: &Document,
        alone: Option<PositionRange>,
        fonts: Vec<Font>,
        options: &LayoutOptions,
    ) -> LayoutInner {
        self.page_starts.push(self.lines.len());
        let content = self.places.extent();
        self.keep_underlines_on_pages(self.frame.extent_across(&self.metrics, content));
        let reading_order = ReadingOrder::new(&self.lines);
        let note = alone.and_then(|alone| alone.start().note);
        let ranks_of_pages = reading_order.ranks_of_pages(&self.lines, &self.page_starts, note);
        LayoutInner {
            document: document.clone(),
            alone,
            options: options.clone(),
            frame: self.frame,
            metrics: self.metrics,
            fonts,
            page_size: self
                .frame
                .page_size(self.columns.page, &self.metrics, content),
            reading_order,
            ranks_of_pages,
            lines: self.lines,
            columns: self.column_lines,
            areas: self.areas,
            page_starts: self.page_starts,
            strands: self.strands.finish(),
            shapes: self.shapes,
            characters: self.characters,
            images: self.images,
            note_marks: self.note_marks,
            rows: self.rows,
            spaces: self.spaces,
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
