//! The assembly of a layout from its blocks.

use super::blocks::{
    BlockPlaces, BlockToPlace, FigureToPlace, ParagraphToPlace, SidesAlong, share_page,
};
use super::page_notes::{PageNotes, Unit, units};
use super::places::{FigurePlaces, LinePlace, Places};
use super::reading_order::ReadingOrder;
use super::strands::StrandsBuilder;
use super::table::{RowPlaces, RowToPlace, TablePlaces, TableToPlace};
use super::{
    ImageOnLine, LayoutError, LayoutInner, MarkOnLine, MissingCharacter, PlacedCharacter,
    PlacedLine, RowOnLine,
};
use crate::document::{Document, Image};
use crate::drawing::{Role, Shape, ShapeKind};
use crate::font::Font;
use crate::geometry::Rect;
use crate::options::{Frame, LayoutOptions, LineRoom, Metrics, WritingMode};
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

/// Puts the lines and the images of a document in their places.
pub(super) struct LayoutBuilder<'a> {
    frame: Frame,
    metrics: Metrics,
    room: LineRoom,
    /// The places of a page without a line.
    empty_page: Places,
    places: Places,
    /// The notes at the ends of the pages, unless the document has none.
    page_notes: Option<PageNotes<'a>>,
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
    /// Returns a builder for a layout in `frame`. `page_note_size` is the font size of the notes that
    /// stand at the ends of the pages, if there are any.
    pub(super) fn new(
        frame: Frame,
        metrics: Metrics,
        room: LineRoom,
        page_note_size: Option<f32>,
    ) -> Self {
        let places = Places::new(frame, metrics, room.length);
        Self {
            page_notes: page_note_size.and_then(|size| PageNotes::new(&places, size)),
            empty_page: places.clone(),
            frame,
            metrics,
            room,
            places,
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

    /// Returns the places of a page without a line, those for its notes if `is_for_notes`.
    pub(super) fn empty_places(&self, is_for_notes: bool) -> &Places {
        let page_notes = self.page_notes.as_ref().filter(|_| is_for_notes);
        page_notes.map_or(&self.empty_page, PageNotes::empty_places)
    }

    /// Notes that the next line is on `page`.
    fn enter_page(&mut self, page: usize) {
        if page == self.page_starts.len() {
            self.page_starts.push(self.lines.len());
        }
    }

    /// Adds `block` after those before it. A heading and what follows it wait for the text or the image
    /// that the heading belongs to.
    pub(super) fn push(&mut self, mut block: BlockToPlace<'a>) {
        self.take_annotations(&mut block);
        match block {
            BlockToPlace::Figure(_) | BlockToPlace::CutIn(_) | BlockToPlace::Table(_) => {
                for part in block.into_parts(&self.places) {
                    self.push_part(part);
                }
            }
            block => self.push_part(block),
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

    fn push_part(&mut self, block: BlockToPlace<'a>) {
        let waits = !self.held.is_empty() || block.is_heading();
        if !waits {
            self.place_blocks(vec![block]);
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
        let held = std::mem::take(&mut self.held);
        if self.page_notes.is_some() {
            self.place_blocks(held);
            return;
        }
        let mut held = held.into_iter();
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

    /// Places `blocks`, of which only the last one can have what the headings among them belong to.
    fn place_blocks(&mut self, blocks: Vec<BlockToPlace<'a>>) {
        let Some(mut page_notes) = self.page_notes.take() else {
            for block in blocks {
                self.place(block);
            }
            return;
        };
        let blocks = blocks.into_iter();
        let blocks = blocks.flat_map(|block| self.divide_table_with_notes(block, &page_notes));
        let units = units(blocks.collect(), |blocks| {
            let mut places = self.empty_page.clone();
            blocks.iter().all(|block| {
                block.take_places(&mut places);
                places.page_count() <= 1
            })
        });
        for unit in units {
            self.place_unit(unit, &mut page_notes);
        }
        self.page_notes = Some(page_notes);
    }

    /// Divides a table between its rows if no page has room for it and its notes.
    fn divide_table_with_notes(
        &self,
        block: BlockToPlace<'a>,
        page_notes: &PageNotes<'a>,
    ) -> Vec<BlockToPlace<'a>> {
        let table = match block {
            BlockToPlace::Table(table) if table.is_whole() => table,
            block => return vec![block],
        };
        let cells = table.rows.iter().flat_map(|row| &row.cells);
        let paragraphs = table.captions_before.iter().chain(cells);
        let paragraphs = paragraphs.chain(&table.captions_after);
        let notes = paragraphs.flat_map(|paragraph| &paragraph.page_notes);
        let notes: Vec<&[Unit<'a>]> = notes.map(|notes| &*notes.units).collect();
        let mut places = self.empty_page.clone();
        places.place_table(&table);
        if page_notes.holds(&places, &notes) {
            vec![BlockToPlace::Table(table)]
        } else {
            table.into_rows(&self.empty_page)
        }
    }

    /// Places `unit` on a page with room for its notes, and as many of them as fit.
    fn place_unit(&mut self, mut unit: Unit<'a>, page_notes: &mut PageNotes<'a>) {
        match unit.as_slice() {
            [BlockToPlace::EmptyLines(count)] => {
                self.places.leave_empty(*count);
                return;
            }
            [BlockToPlace::PageEnd] => {
                self.turn_page(page_notes);
                return;
            }
            _ => {}
        }
        let paragraphs = unit.iter_mut().flat_map(BlockToPlace::paragraphs_mut);
        let notes = paragraphs.flat_map(|paragraph| std::mem::take(&mut paragraph.page_notes));
        let notes: Vec<_> = notes.map(|notes| notes.units).collect();
        while !self.has_room_for(&unit, &notes, page_notes) {
            self.turn_page(page_notes);
        }
        for block in unit {
            self.place(block);
        }
        page_notes.push(notes);
        page_notes.place_waiting(&self.places);
    }

    /// Returns whether to place `unit`, which has the marks of `notes`, on the current page. A page
    /// without anything takes any unit.
    fn has_room_for(
        &self,
        unit: &[BlockToPlace<'a>],
        notes: &[Vec<Unit<'a>>],
        page_notes: &PageNotes<'a>,
    ) -> bool {
        if page_notes.has_waiting() {
            return false;
        }
        let is_first = !self.places.has_content();
        if is_first && page_notes.is_page_empty() {
            return true;
        }
        let page_count = self.places.page_count() + usize::from(is_first);
        let mut places = self.places.clone();
        let stays = unit.iter().all(|block| {
            block.take_places(&mut places);
            places.page_count() <= page_count
        });
        stays && page_notes.has_room_for(&places, notes, is_first)
    }

    /// Divides the blocks of a note for the ends of the pages into units.
    pub(super) fn units_of_note(&mut self, mut blocks: Vec<BlockToPlace<'a>>) -> Vec<Unit<'a>> {
        for block in &mut blocks {
            self.take_annotations(block);
        }
        let Some(page_notes) = &self.page_notes else {
            return vec![blocks];
        };
        let empty = page_notes.empty_places();
        let parts = blocks.into_iter().flat_map(|block| block.into_parts(empty));
        page_notes.units(parts.collect(), &self.empty_page)
    }

    /// Ends the page, and starts the next one with the notes that wait.
    fn turn_page(&mut self, page_notes: &mut PageNotes<'a>) {
        self.end_page_with(page_notes, false);
        page_notes.place_waiting(&self.places);
    }

    /// Ends the page after adding its notes. `is_before_break` states whether a page break or the end of
    /// the document follows it.
    fn end_page_with(&mut self, page_notes: &mut PageNotes<'a>, is_before_break: bool) {
        if let Some(notes) = page_notes.take_page(&self.places, is_before_break) {
            let page = self.places.page_of_notes();
            self.shapes.push(Shape {
                kind: ShapeKind::Rectangle,
                role: Role::NoteSeparator,
                line: self.lines.len(),
                rect: notes.separator,
            });
            for (block, places) in notes.blocks {
                let mode = self.frame.writing_mode();
                self.add(block, places.moved(page, notes.shift, mode));
            }
        }
        self.places.end_page();
    }

    fn place(&mut self, block: BlockToPlace<'a>) {
        let places = block.take_places(&mut self.places);
        self.add(block, places);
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
                self.add_paragraph(cut_in.heading, places.heading);
                self.add_paragraphs(cut_in.beside, places.beside);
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
        let rules = places.rules.into_iter().map(|rect| Shape {
            kind: ShapeKind::Rectangle,
            role: Role::TableRule,
            line: self.lines.len(),
            rect,
        });
        self.shapes.extend(rules);
        self.add_paragraphs(row.cells, places.lines);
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
        let mut lines = lines.peekable();
        for LinePlace { page, distance } in places {
            let Some(line) = lines.next() else {
                break;
            };
            let next_start = lines.peek().map(|line| line.start_byte);
            self.enter_page(page);
            let origin = self
                .frame
                .line_origin(&self.metrics, &metrics, distance, line.start);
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
                position: position_at(note_marks[mark.mark].offset),
                mark: note_marks[mark.mark].clone(),
                start: line.start + mark.start,
                end: line.start + mark.end,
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
                    (line.start, line.start + line.extent),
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
        if let Some(mut page_notes) = self.page_notes.take() {
            while page_notes.has_waiting() {
                self.turn_page(&mut page_notes);
            }
            self.end_page_with(&mut page_notes, true);
            self.page_notes = Some(page_notes);
        }
        self.places.end_page();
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
            page_size: self.frame.page_size(self.room, &self.metrics, content),
            reading_order,
            ranks_of_pages,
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
