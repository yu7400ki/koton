//! The pages with columns or with notes at their ends.
//!
//! The text between two spans, which are blocks that stand across all columns, is in columns with the same
//! start and the same end. Each column is like a page. The columns end as early as they can hold their
//! text when a span follows, and at the end of horizontal text before a page break.

use std::mem;
use std::rc::Rc;

use super::blocks::{BlockPlaces, BlockToPlace, place_blocks, take_places};
use super::page_notes::{PageNotes, Unit, needed_count, units};
use super::places::Places;
use crate::geometry::Rect;
use crate::options::{ColumnRoom, WritingMode};

/// A block of the body in the order of the text.
pub(super) struct FlowingBlock<'a> {
    pub(super) block: BlockToPlace<'a>,
    /// Whether the block stands across all columns.
    pub(super) is_span: bool,
}

/// Something that has a place on a page.
#[derive(Clone)]
pub(super) enum Placed<'a> {
    Blocks(Rc<Unit<'a>>, Vec<BlockPlaces>),
    /// The line before the notes of a column.
    NoteSeparator(Rect),
}

/// Something with its place in the column at an index, or across all columns.
pub(super) type PlacedInColumn<'a> = (Option<usize>, Placed<'a>);

/// Blocks that share a page, with their notes.
#[derive(Clone)]
struct UnitWithNotes<'a> {
    blocks: Rc<Unit<'a>>,
    /// The units of all notes.
    notes: Vec<Rc<Unit<'a>>>,
    /// The ends of the units of each note in those of all notes.
    note_ends: Vec<usize>,
}

/// Blocks that follow each other, with the units that they form.
#[derive(Clone)]
enum Segment<'a> {
    InColumns(Vec<UnitWithNotes<'a>>),
    Span(UnitWithNotes<'a>),
}

/// The units in the columns between two spans, and the notes of the page that are not before a span.
#[derive(Clone, Default)]
struct Text<'a> {
    units: Vec<UnitWithNotes<'a>>,
    notes: Vec<Rc<Unit<'a>>>,
    /// The number of the first notes whose marks are before the units.
    carried_count: usize,
}

/// A column with the places of its units.
#[derive(Clone)]
struct Column {
    body: Places,
    notes: Option<Places>,
    units: Vec<Vec<BlockPlaces>>,
    units_of_notes: Vec<Vec<BlockPlaces>>,
    /// Whether the next unit stands in another column.
    is_ended: bool,
}

impl Column {
    fn has_notes(&self) -> bool {
        self.notes.as_ref().is_some_and(Places::has_content)
    }

    fn is_unused(&self) -> bool {
        self.units.is_empty() && self.units_of_notes.is_empty()
    }

    /// Returns whether the page has nothing before the end of the column.
    fn is_empty_page(&self) -> bool {
        !self.body.has_content() && !self.has_notes()
    }

    /// Returns the number of pages up to this one that have a line or an image.
    fn page_count(&self) -> usize {
        let has_only_notes = !self.body.has_content() && self.has_notes();
        self.body.page_count() + usize::from(has_only_notes)
    }
}

/// Columns beside each other that take the units of a [`Text`] one after another.
#[derive(Clone)]
struct Columns {
    page_notes: Option<Rc<PageNotes>>,
    /// A column without a unit.
    empty: Column,
    count: usize,
    /// The columns that nothing else is added to.
    full: Vec<Column>,
    /// Whether something in them ends after the page does.
    is_too_long: bool,
    current: Column,
    /// The number of the notes that have places.
    placed_notes: usize,
    /// The number of the notes whose marks have places.
    marked_notes: usize,
    /// The columns have the same units on a page that has fewer places than this and more than now.
    next_count: usize,
}

impl Columns {
    /// Returns `count` columns that start with the places `body`, with the first ones of the notes of
    /// `text` that are carried.
    fn new(count: usize, body: Places, page_notes: Option<Rc<PageNotes>>, text: &Text<'_>) -> Self {
        let notes = page_notes
            .as_ref()
            .map(|notes| notes.empty_places().clone());
        let empty = Column {
            body,
            notes,
            units: Vec::new(),
            units_of_notes: Vec::new(),
            is_ended: false,
        };
        let mut columns = Self {
            page_notes,
            current: empty.clone(),
            empty,
            count,
            full: Vec::new(),
            is_too_long: false,
            placed_notes: 0,
            marked_notes: text.carried_count,
            next_count: usize::MAX,
        };
        columns.place_waiting_notes(&text.notes);
        columns
    }

    fn has_waiting_notes(&self) -> bool {
        self.placed_notes < self.marked_notes
    }

    /// Places `unit` in the first column from the current one that holds it, and as many of its `notes` as
    /// the column has room for. Returns whether there is such a column.
    fn add<'a>(&mut self, unit: &UnitWithNotes<'a>, notes: &[Rc<Unit<'a>>]) -> bool {
        match unit.blocks[..] {
            [BlockToPlace::PageEnd] => {
                self.current.units.push(Vec::new());
                self.current.is_ended = true;
                return true;
            }
            [BlockToPlace::EmptyLines(_)] => {}
            _ => {
                while !self.holds(unit, notes) {
                    if !self.advance(notes) {
                        return false;
                    }
                }
            }
        }
        let places = take_places(&unit.blocks, &mut self.current.body);
        self.current.units.push(places);
        self.marked_notes += unit.notes.len();
        self.place_waiting_notes(notes);
        true
    }

    /// Returns whether to place `unit` in the current column. A whole page without anything takes any unit.
    fn holds<'a>(&mut self, unit: &UnitWithNotes<'a>, notes: &[Rc<Unit<'a>>]) -> bool {
        let column = &self.current;
        if self.has_waiting_notes() || column.is_ended {
            return false;
        }
        if column.is_empty_page() && column.body.is_whole_page() {
            return true;
        }
        let is_first = !column.body.has_content();
        let page_count = column.body.page_count() + usize::from(is_first);
        let holds = |mut body: Places| {
            let stays = unit.blocks.iter().all(|block| {
                block.take_places(&mut body);
                body.page_count() <= page_count
            });
            stays.then_some(body)
        };
        let mut places = column.notes.clone();
        let body = holds(column.body.clone());
        let Some((page_notes, places)) = self.page_notes.as_ref().zip(places.as_mut()) else {
            if body.is_none() {
                let on_whole_page = holds(column.body.with_whole_page());
                self.expect_count(on_whole_page.map(|body| body.count_to(body.end_of_content())));
            }
            return body.is_some();
        };
        let needed = needed_count(&unit.note_ends, is_first);
        let needed = &notes[self.marked_notes..][..needed];
        if body.is_some_and(|body| page_notes.holds(&body, places.clone(), needed)) {
            return true;
        }
        let count = holds(column.body.with_whole_page()).map(|body| {
            needed.iter().for_each(|unit| {
                take_places(unit, places);
            });
            page_notes.least_count(&body, places)
        });
        self.expect_count(count);
        false
    }

    /// Notes that the current column takes something more on a page of `count` places at the earliest, or on
    /// no page.
    fn expect_count(&mut self, count: Option<usize>) {
        self.next_count = self.next_count.min(count.unwrap_or(usize::MAX));
    }

    /// Places the waiting ones of `notes` in the current column as far as it has room. A page without
    /// anything takes a unit in any case.
    fn place_waiting_notes(&mut self, notes: &[Rc<Unit<'_>>]) {
        let column = &mut self.current;
        let (Some(page_notes), Some(places)) = (&self.page_notes, &mut column.notes) else {
            return;
        };
        for unit in &notes[self.placed_notes..self.marked_notes] {
            let mut next_places = places.clone();
            let taken = take_places(unit, &mut next_places);
            let is_alone = !column.body.has_content() && !places.has_content();
            if !is_alone && !page_notes.has_room(&column.body, &next_places) {
                let count = page_notes.least_count(&column.body, &next_places);
                self.next_count = self.next_count.min(count);
                break;
            }
            *places = next_places;
            column.units_of_notes.push(taken);
            self.placed_notes += 1;
        }
    }

    /// Goes to the next column, which takes the waiting ones of `notes` first. Returns whether there is
    /// one that can hold more than the current one.
    fn advance(&mut self, notes: &[Rc<Unit<'_>>]) -> bool {
        // The columns after an empty one that does not hold what follows do not hold it either.
        if self.full.len() + 1 >= self.count || self.current.is_unused() {
            return false;
        }
        self.is_too_long |= !self.current_ends_in_time();
        let column = mem::replace(&mut self.current, self.empty.clone());
        self.full.push(column);
        self.place_waiting_notes(notes);
        true
    }

    /// Places all waiting ones of `notes` in the next columns. Returns whether the columns hold them.
    fn place_all_notes(&mut self, notes: &[Rc<Unit<'_>>]) -> bool {
        while self.has_waiting_notes() {
            if !self.advance(notes) {
                return false;
            }
        }
        true
    }

    /// Returns columns that end after `count` places of the page with all of `text`. When they do not hold
    /// it, returns the next number of places with which they can hold it.
    fn with_end(&self, count: usize, text: &Text<'_>) -> Result<Self, usize> {
        let body = self.empty.body.with_end(count);
        let mut columns = Self::new(self.count, body, self.page_notes.clone(), text);
        for unit in &text.units {
            if !columns.add(unit, &text.notes) || !columns.end_in_time() {
                return Err(columns.next_count);
            }
        }
        if columns.place_all_notes(&text.notes) && columns.end_in_time() {
            Ok(columns)
        } else {
            Err(columns.next_count)
        }
    }

    /// Returns whether everything ends before the page does.
    fn end_in_time(&mut self) -> bool {
        !self.is_too_long && self.current_ends_in_time()
    }

    /// Returns whether everything in the current column ends before the page does.
    fn current_ends_in_time(&mut self) -> bool {
        let Column { body, notes, .. } = &self.current;
        let notes = self.page_notes.as_ref().zip(notes.as_ref());
        let has_room = notes.is_none_or(|(page_notes, notes)| page_notes.has_room(body, notes));
        if has_room && !body.is_too_long() {
            return true;
        }
        let count = notes.map_or_else(
            || body.count_to(body.end_of_content()),
            |(page_notes, notes)| page_notes.least_count(body, notes),
        );
        self.expect_count(Some(count));
        false
    }

    fn all(&self) -> impl Iterator<Item = &Column> {
        self.full.iter().chain([&self.current])
    }

    /// Lets text that stands across all columns follow them on `page`.
    fn end_on(&self, page: &mut Places) {
        let page_count = self.all().map(Column::page_count).max();
        page.end_columns(&self.empty.body, page_count.unwrap_or(0));
    }
}

/// Puts blocks on pages that have columns or notes at their ends.
#[derive(Clone)]
pub(super) struct Pages<'a> {
    room: ColumnRoom,
    mode: WritingMode,
    /// The places of a column on a page without anything.
    empty_column: Places,
    page_notes: Option<Rc<PageNotes>>,
    /// The places of the current page after the last span.
    page: Places,
    /// The columns after that span, which have the units of `text`.
    columns: Columns,
    text: Text<'a>,
    placed: Vec<PlacedInColumn<'a>>,
}

impl<'a> Pages<'a> {
    /// Returns the pages for text in columns with `room`. `empty_page` is a page without anything.
    /// `note_size` is the font size of the notes at the ends of the pages, if there are any.
    pub(super) fn new(
        empty_page: Places,
        room: ColumnRoom,
        mode: WritingMode,
        note_size: Option<f32>,
    ) -> Self {
        let empty_column = empty_page.for_column(room.line.length);
        let page_notes = note_size.and_then(|size| PageNotes::new(&empty_column, size));
        let page_notes = page_notes.map(Rc::new);
        let text = Text::default();
        Self {
            columns: Columns::new(room.count, empty_column.clone(), page_notes.clone(), &text),
            room,
            mode,
            empty_column,
            page_notes,
            page: empty_page,
            text,
            placed: Vec::new(),
        }
    }

    /// Returns the room for the notes, unless there are none.
    pub(super) fn notes(&self) -> Option<&PageNotes> {
        self.page_notes.as_deref()
    }

    /// Returns the number of places that are taken in the current column.
    pub(super) fn taken(&self) -> usize {
        self.columns.current.body.taken()
    }

    /// Takes what has its final place since the last time, in the order of the columns.
    pub(super) fn take_placed(&mut self) -> Vec<PlacedInColumn<'a>> {
        mem::take(&mut self.placed)
    }

    /// Adds `blocks`, which are one block or headings up to the text or the image that they belong to.
    pub(super) fn add(&mut self, blocks: Vec<FlowingBlock<'a>>) {
        let has_content = blocks.iter().any(|block| block.block.has_content());
        let segments = self.segments(blocks);
        if has_content && segments.len() > 1 && !self.holds(&segments) {
            let mut next = self.clone();
            next.end_page();
            if next.holds(&segments) {
                *self = next;
            }
        }
        for segment in segments {
            self.add_segment(segment);
        }
    }

    fn segments(&self, blocks: Vec<FlowingBlock<'a>>) -> Vec<Segment<'a>> {
        let mut segments = Vec::new();
        let mut blocks = blocks.into_iter().peekable();
        while let Some(FlowingBlock { block, is_span }) = blocks.next() {
            let mut segment = vec![block];
            while let Some(next) = blocks.next_if(|next| next.is_span == is_span) {
                segment.push(next.block);
            }
            segments.push(if is_span {
                Segment::Span(UnitWithNotes::new(segment))
            } else {
                Segment::InColumns(self.units(segment))
            });
        }
        segments
    }

    /// Divides `blocks` into units for the columns.
    fn units(&self, blocks: Vec<BlockToPlace<'a>>) -> Vec<UnitWithNotes<'a>> {
        let blocks = blocks.into_iter().flat_map(|block| self.divided(block));
        let units = units(blocks.collect(), |blocks| self.does_column_hold(blocks));
        units.into_iter().map(UnitWithNotes::new).collect()
    }

    /// Returns whether a column on a page without anything else holds `blocks`.
    fn does_column_hold(&self, blocks: &[BlockToPlace<'a>]) -> bool {
        let mut places = self.empty_column.clone();
        blocks.iter().all(|block| {
            block.take_places(&mut places);
            places.page_count() <= 1
        })
    }

    /// Divides a table between its rows if no column has room for it and its notes. The lines of a
    /// paragraph that a column does not hold in the places of a number of lines of the body are ordinary
    /// ones.
    fn divided(&self, block: BlockToPlace<'a>) -> Vec<BlockToPlace<'a>> {
        match block {
            BlockToPlace::Table(table) if table.is_whole() => {
                let Some(page_notes) = self.notes() else {
                    return vec![BlockToPlace::Table(table)];
                };
                let notes = table
                    .paragraphs()
                    .flat_map(|paragraph| &paragraph.page_notes);
                let mut units: Vec<&Unit<'a>> = Vec::new();
                let mut note_ends = Vec::new();
                for note in notes {
                    units.extend(&note.units);
                    note_ends.push(units.len());
                }
                let needed = &units[..needed_count(&note_ends, false)];
                let mut places = self.empty_column.clone();
                places.place_table(&table);
                let empty_notes = page_notes.empty_places().clone();
                if page_notes.holds(&places, empty_notes, needed) {
                    vec![BlockToPlace::Table(table)]
                } else {
                    table.into_rows(&self.empty_column)
                }
            }
            BlockToPlace::Paragraph(mut paragraph) => {
                if let Some(span) = paragraph.format.line_span
                    && !self.empty_column.has_room_for_span(
                        span,
                        paragraph.metrics,
                        paragraph.lines_to_place(),
                    )
                {
                    paragraph.format.line_span = None;
                }
                vec![BlockToPlace::Paragraph(paragraph)]
            }
            block => vec![block],
        }
    }

    /// Returns whether the current page holds `segments`. The last one needs only the units up to the
    /// first one with text or an image.
    fn holds(&self, segments: &[Segment<'a>]) -> bool {
        let page = self.page_index();
        let mut pages = self.clone();
        for (index, segment) in segments.iter().enumerate() {
            let mut segment = segment.clone();
            if index + 1 == segments.len()
                && let Segment::InColumns(units) = &mut segment
                && let Some(first) = units.iter().position(UnitWithNotes::has_content)
            {
                units.truncate(first + 1);
            }
            pages.add_segment(segment);
        }
        pages.page_index() == page
    }

    /// Returns the index of the current page.
    fn page_index(&self) -> usize {
        let body = &self
            .columns
            .full
            .first()
            .unwrap_or(&self.columns.current)
            .body;
        body.page_count() - usize::from(body.has_content())
    }

    fn add_segment(&mut self, segment: Segment<'a>) {
        match segment {
            Segment::InColumns(units) => {
                for unit in units {
                    self.add_unit(unit);
                }
            }
            Segment::Span(span) => self.add_span(span),
        }
    }

    fn add_unit(&mut self, unit: UnitWithNotes<'a>) {
        // Empty lines after a span are before all columns.
        if let [BlockToPlace::EmptyLines(count)] = unit.blocks[..]
            && self.text.units.is_empty()
        {
            self.page.leave_empty(count);
            self.start_columns();
            return;
        }
        self.text.notes.extend_from_slice(&unit.notes);
        if self.text.units.is_empty() && self.page.has_content() && self.add_after_span(&unit) {
            return;
        }
        while !self.columns.add(&unit, &self.text.notes) {
            self.turn_page(false);
        }
        self.text.units.push(unit);
    }

    /// Adds `unit`, the first one after a span, with the empty lines before it in front of all columns.
    /// Returns whether it has such lines and the page holds it.
    fn add_after_span(&mut self, unit: &UnitWithNotes<'a>) -> bool {
        let mut blocks = Unit::clone(&unit.blocks);
        let count = blocks
            .first_mut()
            .map_or(0, BlockToPlace::take_space_before);
        if count == 0 {
            return false;
        }
        let unit = UnitWithNotes {
            blocks: Rc::new(blocks),
            ..unit.clone()
        };
        let mut page = self.page.clone();
        page.leave_empty(count);
        let mut columns = self.columns_after(&page);
        if !columns.add(&unit, &self.text.notes) {
            return false;
        }
        self.columns = columns;
        self.text.units.push(unit);
        true
    }

    /// Adds blocks that stand across all columns, on the next page if the rest of the current one does not
    /// hold them. Their notes are in the columns that follow.
    fn add_span(&mut self, span: UnitWithNotes<'a>) {
        let mut page = self.page.clone();
        // Notes alone are in the columns after the span.
        let has_columns = !self.text.units.is_empty();
        let mut balanced = None;
        if has_columns {
            self.columns.place_all_notes(&self.text.notes);
            balanced = self.balanced();
            balanced.as_ref().unwrap_or(&self.columns).end_on(&mut page);
        }
        let is_first = !page.has_content();
        let page_count = page.page_count();
        let mut places = place_blocks(&span.blocks, &mut page);
        if !is_first && page.page_count() > page_count {
            self.end_columns_of_page();
            page = self.page.clone();
            places = place_blocks(&span.blocks, &mut page);
        } else if has_columns {
            if let Some(balanced) = balanced {
                self.columns = balanced;
            }
            self.finish_columns(false);
        }
        self.page = page;
        self.text.notes.extend(span.notes);
        self.text.carried_count = self.text.notes.len();
        self.placed
            .push((None, Placed::Blocks(span.blocks, places)));
        self.start_columns();
    }

    /// Returns the columns that have the present text and end as early as possible, or `None` when they can
    /// only end with the page.
    fn balanced(&self) -> Option<Columns> {
        if self.room.count == 1 {
            return None;
        }
        // Every line with the measures of the body has a place of its own.
        let blocks = self.text.units.iter().flat_map(|unit| unit.blocks.iter());
        let line_counts = blocks.map(|block| match block {
            BlockToPlace::Paragraph(paragraph) if self.page.is_of_body(&paragraph.metrics) => {
                paragraph.lines().len()
            }
            _ => 0,
        });
        let least = line_counts.sum::<usize>().div_ceil(self.room.count);
        let mut ends = self.columns.empty.body.ends_of_column(least);
        while let Some(end) = ends.next() {
            match self.columns.with_end(end, &self.text) {
                Ok(columns) => return Some(columns),
                Err(next) => ends.start = ends.start.max(next),
            }
        }
        None
    }

    /// Ends the page, and the pages that the notes before its end need.
    pub(super) fn end_page(&mut self) {
        while !self.columns.place_all_notes(&self.text.notes) {
            self.turn_page(false);
        }
        self.end_columns_of_page();
    }

    /// Ends the page before a page break or a span on the next page.
    fn end_columns_of_page(&mut self) {
        if self.mode == WritingMode::HorizontalTb
            && let Some(columns) = self.balanced()
        {
            self.columns = columns;
        }
        self.turn_page(!self.columns.has_waiting_notes());
    }

    /// Ends the page. The next one starts with the notes that wait. `is_before_break` states whether a page
    /// break, a span, or the end of the document follows the page.
    fn turn_page(&mut self, is_before_break: bool) {
        self.finish_columns(is_before_break);
        self.page.end_page();
        self.start_columns();
    }

    /// Starts columns after the last span.
    fn start_columns(&mut self) {
        self.columns = self.columns_after(&self.page);
    }

    /// Returns columns for the present text after the last span of `page`.
    fn columns_after(&self, page: &Places) -> Columns {
        let body = page.for_column(self.room.line.length);
        let page_notes = self.page_notes.clone();
        Columns::new(self.room.count, body, page_notes, &self.text)
    }

    /// Gives the present text its final places in the columns, which are used up. `is_before_break` states
    /// whether a page break, a span on the next page, or the end of the document follows them.
    fn finish_columns(&mut self, is_before_break: bool) {
        let columns = &mut self.columns;
        columns.end_on(&mut self.page);
        self.text.carried_count = columns.marked_notes - columns.placed_notes;
        let mut units = mem::take(&mut self.text.units).into_iter();
        let mut notes = self.text.notes.drain(..columns.placed_notes);
        let last = columns.full.len();
        let current = mem::replace(&mut columns.current, columns.empty.clone());
        let columns = mem::take(&mut columns.full).into_iter().chain([current]);
        for (index, column) in columns.enumerate() {
            let notes_on_page = self.page_notes.as_ref().zip(column.notes.as_ref());
            let notes_on_page = notes_on_page.filter(|(_, notes)| notes.has_content());
            let notes_on_page = notes_on_page.map(|(page_notes, notes)| {
                page_notes.position(&column.body, notes, is_before_break && index == last)
            });
            let page = column.page_count().saturating_sub(1);
            for (places, unit) in column.units.into_iter().zip(units.by_ref()) {
                let placed = Placed::Blocks(unit.blocks, places);
                self.placed.push((Some(index), placed));
            }
            let Some((shift, separator)) = notes_on_page else {
                continue;
            };
            let separator = Placed::NoteSeparator(separator);
            self.placed.push((Some(index), separator));
            for (places, unit) in column.units_of_notes.into_iter().zip(notes.by_ref()) {
                let places = places.into_iter();
                let places = places.map(|places| places.moved(page, shift, self.mode));
                let placed = Placed::Blocks(unit, places.collect());
                self.placed.push((Some(index), placed));
            }
        }
    }
}

impl<'a> UnitWithNotes<'a> {
    /// Takes the notes out of `blocks`.
    fn new(mut blocks: Unit<'a>) -> Self {
        let mut notes = Vec::new();
        let mut note_ends = Vec::new();
        for paragraph in blocks.iter_mut().flat_map(BlockToPlace::paragraphs_mut) {
            for of_mark in mem::take(&mut paragraph.page_notes) {
                notes.extend(of_mark.units.into_iter().map(Rc::new));
                note_ends.push(notes.len());
            }
        }
        Self {
            blocks: Rc::new(blocks),
            notes,
            note_ends,
        }
    }

    fn has_content(&self) -> bool {
        self.blocks.iter().any(BlockToPlace::has_content)
    }
}
