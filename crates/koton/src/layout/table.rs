//! The tables of a document that are ready for their places.

mod stack;
mod widths;

use std::rc::Rc;

pub(super) use self::stack::{RowPlaces, StackedRow, TableStack};
pub(super) use self::widths::{ColumnNeeds, divide_columns};
use super::blocks::{BlockToPlace, ParagraphToPlace};
use super::places::{LinePlace, Places};
use crate::document::TableRules;
use crate::typeset::UNDERLINE_THICKNESS;

/// The part of an em by which the ends of lines beside each other can differ.
const TOLERANCE: f32 = 0.01;

/// Returns the greatest extent of the cells that a page repeats when it has the extent `room` for a table.
/// The other cells need the rest.
pub(super) fn greatest_repeated(room: f32) -> f32 {
    room / 2.0
}

/// What the rows of a table have in common.
#[derive(Debug)]
pub(super) struct TableFrame {
    pub(super) rules: TableRules,
    pub(super) row_count: usize,
    /// The number of rows at the start that name the columns.
    pub(super) header_rows: usize,
    /// The coordinates along the lines of the sides of the columns, one more than there are columns.
    pub(super) sides: Vec<f32>,
    pub(super) font_size: f32,
}

impl TableFrame {
    fn thickness(&self) -> f32 {
        UNDERLINE_THICKNESS * self.font_size
    }

    /// Returns whether a rule stands between the row at `row` and the one after it, or after the last
    /// one.
    fn has_rule_after(&self, row: usize) -> bool {
        match self.rules {
            TableRules::Rows | TableRules::Grid => true,
            TableRules::Header => row + 1 == self.header_rows || row + 1 == self.row_count,
            TableRules::None => false,
        }
    }

    /// Returns whether a rule stands before a row that follows the one at `previous`, or the start of the
    /// table on a page.
    fn has_rule_after_previous(&self, previous: Option<usize>) -> bool {
        match previous {
            Some(previous) => self.has_rule_after(previous),
            None => self.rules != TableRules::None,
        }
    }
}

/// The composed lines of a row of a table, or a part of them.
#[derive(Clone)]
pub(super) struct RowToPlace<'a> {
    pub(super) index: usize,
    /// One for each column. Only a part of a row has cells without lines.
    pub(super) cells: Vec<ParagraphToPlace<'a>>,
    /// The start of the lines that follow in the row.
    head: Head,
    /// Whether the lines are the first ones of the row, and whether they are the last ones.
    is_start: bool,
    is_end: bool,
}

/// How far the first lines of the cells reach, whose centers are beside each other.
#[derive(Debug, Clone, Copy)]
struct Head {
    characters: f32,
    annotations: f32,
}

impl Head {
    fn of_cells(cells: &[ParagraphToPlace<'_>]) -> Self {
        let first_lines = cells.iter().filter_map(|cell| cell.lines().first());
        let start = Self {
            characters: 0.0,
            annotations: 0.0,
        };
        first_lines.fold(start, |head, line| Self {
            characters: head.characters.max(line.reach.characters),
            annotations: head.annotations.max(line.reach.annotations),
        })
    }

    fn overhang(self) -> f32 {
        (self.annotations - self.characters).max(0.0)
    }
}

impl<'a> RowToPlace<'a> {
    /// Returns the row at `index` with `cells`, each of which has a line.
    pub(super) fn new(index: usize, cells: Vec<ParagraphToPlace<'a>>) -> Self {
        Self {
            index,
            head: Head::of_cells(&cells),
            cells,
            is_start: true,
            is_end: true,
        }
    }

    /// Returns whether the lines are the first ones of the row.
    pub(super) fn is_start(&self) -> bool {
        self.is_start
    }

    /// Returns the same lines for another page.
    pub(super) fn repeated(&self) -> Self {
        Self {
            index: self.index,
            cells: self.cells.iter().map(ParagraphToPlace::repeated).collect(),
            head: self.head,
            is_start: self.is_start,
            is_end: self.is_end,
        }
    }

    /// Divides the row into the least parts that can stand on different pages, which have the extent
    /// `room` for them.
    ///
    /// The lines of each part end before those of the next one do. When `room` does not hold the first of
    /// these parts, a part has one line of each cell.
    fn into_steps(self, frame: &TableFrame, room: f32) -> impl Iterator<Item = Self> {
        let ends = TableStack::new(0.0).ends_of_lines(frame, &self);
        let tolerance = TOLERANCE * frame.font_size;
        let mut limits: Vec<f32> = ends.iter().flatten().copied().collect();
        limits.sort_by(f32::total_cmp);
        limits.dedup_by(|next, limit| *next - *limit <= tolerance);
        let counts = if limits.first().is_some_and(|&end| end <= room + tolerance) {
            let count_to = |limit: f32, ends: &Vec<f32>| {
                let is_before = |end: &&f32| **end <= limit + tolerance;
                ends.iter().take_while(is_before).count()
            };
            let counts = limits.iter().map(|&limit| {
                let counts = ends.iter().map(|ends| count_to(limit, ends));
                counts.collect()
            });
            counts.collect()
        } else {
            let most = ends.iter().map(Vec::len).max().unwrap_or(0);
            let counts = (1..=most).map(|limit| {
                let counts = ends.iter().map(|ends| ends.len().min(limit));
                counts.collect()
            });
            counts.collect()
        };
        self.into_parts(counts)
    }

    /// Divides the row after each of `counts`, which are numbers of lines of the cells from the start of
    /// the row. The last ones are all lines.
    fn into_parts(mut self, counts: Vec<Vec<usize>>) -> impl Iterator<Item = Self> {
        let mut taken = vec![0; self.cells.len()];
        let last = counts.len().saturating_sub(1);
        counts.into_iter().enumerate().map(move |(part, counts)| {
            let head = Head::of_cells(&self.cells);
            let cells = if part == last {
                std::mem::take(&mut self.cells)
            } else {
                let counts = counts.into_iter().zip(&mut taken).map(|(count, taken)| {
                    let next = count - *taken;
                    *taken = count;
                    next
                });
                let cells = self.cells.iter_mut().zip(counts);
                cells.map(|(cell, count)| cell.take_lines(count)).collect()
            };
            Self {
                index: self.index,
                cells,
                head,
                is_start: self.is_start && part == 0,
                is_end: self.is_end && part == last,
            }
        })
    }
}

/// Rows of a table that stand on one page, with the captions beside them.
#[derive(Clone)]
pub(super) struct TableToPlace<'a> {
    pub(super) frame: Rc<TableFrame>,
    pub(super) rows: Vec<RowToPlace<'a>>,
    /// The rows that stand again before the others at the start of a page.
    header: Option<Rc<[RowToPlace<'a>]>>,
    pub(super) captions_before: Vec<ParagraphToPlace<'a>>,
    pub(super) captions_after: Vec<ParagraphToPlace<'a>>,
}

/// Where the parts of a [`TableToPlace`] stand.
#[derive(Clone)]
pub(super) struct TablePlaces {
    pub(super) before: Vec<LinePlace>,
    /// The places of the repeated rows, if they are there.
    pub(super) header: Vec<RowPlaces>,
    pub(super) rows: Vec<RowPlaces>,
    pub(super) after: Vec<LinePlace>,
}

impl<'a> TableToPlace<'a> {
    /// Returns a table with all of its rows.
    pub(super) fn new(frame: TableFrame, rows: Vec<RowToPlace<'a>>) -> Self {
        Self::of_rows(&Rc::new(frame), None, rows)
    }

    fn of_rows(
        frame: &Rc<TableFrame>,
        header: Option<Rc<[RowToPlace<'a>]>>,
        rows: Vec<RowToPlace<'a>>,
    ) -> Self {
        Self {
            frame: Rc::clone(frame),
            rows,
            header,
            captions_before: Vec::new(),
            captions_after: Vec::new(),
        }
    }

    /// Returns whether the table starts with the rows.
    pub(super) fn is_start(&self) -> bool {
        self.rows
            .first()
            .is_none_or(|row| row.index == 0 && row.is_start)
    }

    /// Returns whether the table has all lines of all rows.
    pub(super) fn is_whole(&self) -> bool {
        let last = self.rows.last();
        self.is_start()
            && last.is_none_or(|row| row.index + 1 == self.frame.row_count && row.is_end)
    }

    /// Returns the paragraphs of the captions and the cells.
    pub(super) fn paragraphs(&self) -> impl Iterator<Item = &ParagraphToPlace<'a>> {
        let cells = self.rows.iter().flat_map(|row| &row.cells);
        let paragraphs = self.captions_before.iter().chain(cells);
        paragraphs.chain(&self.captions_after)
    }

    /// Returns the extent of the highest row with only the cells that another table has as well, or 0
    /// without such cells.
    pub(super) fn extent_of_repeated_cells(&self) -> f32 {
        let rows = self.rows.iter().map(|row| {
            let cells = row.cells.iter().filter(|cell| cell.is_repeated);
            RowToPlace::new(row.index, cells.cloned().collect())
        });
        let extents = rows.filter(|row| !row.cells.is_empty()).map(|row| {
            let mut stack = TableStack::new(0.0);
            stack.add(&self.frame, &row);
            stack.end()
        });
        extents.fold(0.0, f32::max)
    }

    /// Returns the rows that stand again before the others at the start of a page.
    pub(super) fn header(&self) -> &[RowToPlace<'a>] {
        self.header.as_deref().unwrap_or_default()
    }

    /// Divides the table between its rows, unless a page of `places` holds it.
    pub(super) fn into_parts(self, places: &Places) -> Vec<BlockToPlace<'a>> {
        if places.holds_table(&self) {
            vec![BlockToPlace::Table(self)]
        } else {
            self.into_rows(places)
        }
    }

    /// Divides the table between its rows, and those that are too high for a page of `places` between
    /// their lines.
    ///
    /// The rows that name the columns are together with the first row after them and the captions, as far
    /// as a page holds them.
    pub(super) fn into_rows(self, places: &Places) -> Vec<BlockToPlace<'a>> {
        let Some(room) = places.room_for_table() else {
            return vec![BlockToPlace::Table(self)];
        };
        let Self {
            frame,
            rows,
            captions_before,
            captions_after,
            ..
        } = self;
        let header_count = frame.header_rows.min(rows.len());
        let mut header_stack = TableStack::new(0.0);
        for row in &rows[..header_count] {
            header_stack.add(&frame, row);
        }
        let is_repeated =
            header_count < rows.len() && header_stack.end() <= greatest_repeated(room);
        let header = rows[..header_count].iter().map(RowToPlace::repeated);
        let header: Option<Rc<[_]>> = (is_repeated && header_count > 0).then(|| header.collect());

        let mut pieces = Vec::new();
        // The number of pieces up to the first one after the rows that name the columns.
        let mut lead_count = 0;
        for row in rows {
            let index = row.index;
            let has_header = index == header_count || is_repeated && index > header_count;
            let mut stack = if has_header {
                header_stack.clone()
            } else {
                TableStack::new(0.0)
            };
            let rest = room - stack.end();
            stack.add(&frame, &row);
            if index <= header_count {
                lead_count = pieces.len() + 1;
            }
            if stack.end() <= room + TOLERANCE * frame.font_size {
                pieces.push(row);
            } else {
                pieces.extend(row.into_steps(&frame, rest));
            }
        }

        let others = pieces.split_off(lead_count);
        let part = |row: RowToPlace<'a>| {
            let header = header.clone().filter(|_| row.index >= header_count);
            Self::of_rows(&frame, header, vec![row])
        };
        let mut blocks = Vec::new();
        let mut lead = Self::of_rows(&frame, None, pieces);
        lead.captions_before = captions_before;
        if !places.holds_table(&lead) {
            let captions = std::mem::take(&mut lead.captions_before);
            blocks.extend(captions.into_iter().map(BlockToPlace::Paragraph));
        }
        let mut parts = if places.holds_table(&lead) {
            vec![lead]
        } else {
            lead.rows.into_iter().map(part).collect()
        };
        parts.extend(others.into_iter().map(part));
        let mut loose_captions = Vec::new();
        if let Some(last) = parts.last_mut() {
            last.captions_after = captions_after;
            if !places.holds_table(last) {
                loose_captions = std::mem::take(&mut last.captions_after);
            }
        }
        blocks.extend(parts.into_iter().map(BlockToPlace::Table));
        blocks.extend(loose_captions.into_iter().map(BlockToPlace::Paragraph));
        blocks
    }
}
