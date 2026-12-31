//! The composition of tables.

use super::Composer;
use crate::document::{ParagraphFormat, Table, TableCell};
use crate::layout::blocks::{ParagraphToPlace, SidesAlong};
use crate::layout::table::{
    ColumnNeeds, RowToPlace, TableFrame, TableToPlace, divide_columns, greatest_repeated,
};
use crate::position::TextPosition;
use crate::typeset::{
    Alignment, LineCharacter, LineFormat, Measure, compose_paragraph, measure_paragraph,
};

/// The length by which lines can be longer than their column, in ems of the smaller characters. It is less than
/// what they can be longer than their measure.
const ACCURACY: f32 = 0.002;

/// The font size of a table.
#[derive(Debug, Clone, Copy)]
struct TableSize {
    /// The size as a multiple of that of the body.
    scale: f32,
    em: f32,
}

/// The room for the characters of a cell along the lines.
#[derive(Debug, Clone, Copy)]
struct CellRoom {
    start: f32,
    length: f32,
}

impl Composer<'_> {
    /// Composes the table at `position` for pages with the extent `room` for a table, or for a continuous
    /// surface without it. The columns that do not fit beside each other are in tables of their own. A
    /// table without cells gives none.
    ///
    /// The columns that name the rows are in each of these tables unless they are too high for the pages.
    pub(in crate::layout) fn table<'d>(
        &self,
        position: TextPosition,
        table: &'d Table,
        room: Option<f32>,
    ) -> Vec<TableToPlace<'d>> {
        let tables = self.tables(position, table, table.header_columns());
        let can_repeat = |table: &TableToPlace<'_>| {
            room.is_none_or(|room| table.extent_of_repeated_cells() <= greatest_repeated(room))
        };
        if tables.iter().all(can_repeat) {
            tables
        } else {
            self.tables(position, table, 0)
        }
    }

    /// Composes the table at `position`. The first `header_columns` columns are in each of the tables.
    fn tables<'d>(
        &self,
        position: TextPosition,
        table: &'d Table,
        header_columns: usize,
    ) -> Vec<TableToPlace<'d>> {
        let scale = table.scale() * self.scale_at(position);
        let em = self.sizes.scaled(self.sizes.body, scale);
        let size = TableSize { scale, em };
        let indent = match position.note {
            Some(_) => self.note_style.indent * self.sizes.body,
            None => 0.0,
        };
        let room = (self.measure.length() - indent).max(0.0);
        let needs = self.needs_of_columns(table, size);
        let mut next_column = 0;
        let mut tables = Vec::new();
        for columns in divide_columns(&needs, header_columns, room / em) {
            // The columns before it stand in another table as well.
            let first_column = next_column;
            next_column = columns.indexes.last().map_or(0, |last| last + 1);
            let widths = columns.widths.iter().map(|&width| width as f32 * em);
            let space = columns.space * em;
            let length: f32 = widths.clone().map(|width| width + 2.0 * space).sum();
            let mut sides = vec![indent + ((room - length) / 2.0).max(0.0)];
            for width in widths.clone() {
                let start = sides.last().copied().unwrap_or(0.0);
                sides.push(start + width + 2.0 * space);
            }
            let widths: Vec<f32> = widths.collect();
            let last_place = widths.len() - 1;
            let rows = (0..table.row_count()).map(|row| {
                let cells = columns.indexes.iter().enumerate();
                let cells = cells.filter_map(|(place, &column)| {
                    let cell = table.cell(row, column)?;
                    let room = CellRoom {
                        start: sides[place] + space,
                        length: widths[place],
                    };
                    let mut composed = self.cell(position, table, cell, size, room);
                    if place > 0 {
                        composed.sides.start = sides[place];
                    }
                    if place < last_place {
                        composed.sides.end = sides[place + 1];
                    }
                    if column < first_column {
                        composed.is_repeated = true;
                        composed.missing_characters = Vec::new().into_iter().peekable();
                    }
                    Some(composed)
                });
                RowToPlace::new(row, cells.collect())
            });
            let rows = rows.collect();
            let frame = TableFrame {
                rules: table.rules(),
                row_count: table.row_count(),
                header_rows: table.header_rows(),
                sides,
                font_size: em,
            };
            tables.push(TableToPlace::new(frame, rows));
        }
        tables
    }

    /// Returns the part of the format of `cell` that has an effect in a table.
    fn format_of_cell(table: &Table, cell: &TableCell<'_>) -> ParagraphFormat {
        let format = cell.paragraph.format();
        let of_column = table.alignments().get(cell.column).copied();
        ParagraphFormat {
            alignment: format.alignment.or(of_column),
            lines_before: 0,
            lines_after: 0,
            line_span: None,
            is_cut_in: false,
            ..format.clone()
        }
    }

    fn alignment_of_cell(&self, format: &ParagraphFormat) -> Alignment {
        let alignment = self.options.line_alignment(format.alignment, self.room);
        alignment.without_hanging()
    }

    /// Returns the lengths that the cells of the columns need.
    fn needs_of_columns(&self, table: &Table, size: TableSize) -> Vec<ColumnNeeds> {
        let mut lengths = vec![(0, 0); table.column_count()];
        for cell in table.cells() {
            let format = Self::format_of_cell(table, &cell);
            let style = self.style_of(&format, size.scale);
            let text = measure_paragraph(style, cell.paragraph, size.em, self.segmenter);
            let around = (format.indent + format.end_indent) * size.em;
            let is_justified = matches!(self.alignment_of_cell(&format), Alignment::Justify(_));
            let em = style.font_size;
            let accuracy = ACCURACY * em.min(size.em);
            let ems_of = |length: f32, em: f32| ((length - accuracy) / em).ceil().max(0.0);
            // Returns the number of characters of the table that hold a line.
            let width = |own_indent: f32, length: f32| {
                let mut length = own_indent * em + length;
                if is_justified {
                    // The lines that end together have a whole number of characters.
                    length = ems_of(length, em) * em;
                }
                ems_of(around + length, size.em) as u32
            };
            let whole = text
                .others
                .map_or(0, |length| width(format.rest_indent, length));
            let whole = whole.max(width(format.first_indent, text.first));
            let indent = format.first_indent.max(format.rest_indent);
            let undivided = width(indent, text.undivided);
            let (of_whole, of_undivided) = &mut lengths[cell.column];
            *of_whole = whole.max(*of_whole);
            *of_undivided = undivided.max(*of_undivided);
        }
        let needs = lengths.into_iter();
        needs
            .map(|(whole, undivided)| ColumnNeeds::new(whole, undivided))
            .collect()
    }

    /// Composes `cell` of the table at `position`.
    fn cell<'d>(
        &self,
        position: TextPosition,
        table: &Table,
        cell: TableCell<'d>,
        size: TableSize,
        room: CellRoom,
    ) -> ParagraphToPlace<'d> {
        let format = Self::format_of_cell(table, &cell);
        let style = self.style_of(&format, size.scale);
        let font_size = style.font_size;
        let measure = Measure::of_length(room.length, size.em);
        let alignment = self.alignment_of_cell(&format);
        let line_format =
            LineFormat::after_start(room.start, &format, measure, font_size, alignment);
        let mut composed = compose_paragraph(style, cell.paragraph, line_format, self.segmenter);
        let is_last = cell.bytes.end == table.as_str().len();
        if let Some(line) = composed.lines.last_mut().filter(|_| !is_last) {
            line.characters.push(LineCharacter {
                start_byte: cell.paragraph.as_str().len(),
                start: line.extent,
            });
        }
        let start = position.with_offset(cell.bytes.start);
        let mut placed = self.to_place(start, cell.paragraph, format, font_size, composed);
        placed.end = cell.bytes.end + usize::from(!is_last);
        placed.is_heading = false;
        placed.sides = SidesAlong::WHOLE;
        placed
    }
}
