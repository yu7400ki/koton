use std::iter;
use std::ops::Range;

use super::Paragraph;
use crate::options::TextAlignment;

/// The font size of a table as a multiple of that of the body.
const SCALE: f32 = 0.8;

/// Text in rows and columns. Its text is that of the cells from the first row to the last one, with
/// `\t` between two cells of a row and `\n` between two rows.
///
/// A row with fewer cells than another one has empty cells at its end.
#[derive(Debug, Clone, PartialEq)]
pub struct Table {
    /// The cells of the rows one after another. All rows have the same number of them.
    cells: Vec<Cell>,
    text: String,
    row_count: usize,
    column_count: usize,
    header_rows: usize,
    header_columns: usize,
    /// One for each column at least.
    alignments: Vec<TextAlignment>,
    scale: f32,
    rules: TableRules,
    spans_columns: bool,
}

#[derive(Debug, Clone, PartialEq)]
struct Cell {
    /// The offset in the text of the table.
    start: usize,
    paragraph: Paragraph,
}

/// A cell of a [`Table`].
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub struct TableCell<'a> {
    /// The number of rows before the cell, with those that name the columns.
    pub row: usize,
    /// The number of columns before the cell.
    pub column: usize,
    /// The bytes of [`Table::as_str`] that are the cell.
    pub bytes: Range<usize>,
    /// The text of the cell.
    pub paragraph: &'a Paragraph,
}

/// The rules of a [`Table`].
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum TableRules {
    /// Before the first row, between two rows, and after the last row.
    #[default]
    Rows,
    /// Before the first row, after the rows that name the columns, and after the last row.
    Header,
    /// Around every cell.
    Grid,
    /// None.
    None,
}

impl Default for Table {
    fn default() -> Self {
        Self {
            cells: Vec::new(),
            text: String::new(),
            row_count: 0,
            column_count: 0,
            header_rows: 0,
            header_columns: 0,
            alignments: Vec::new(),
            scale: SCALE,
            rules: TableRules::default(),
            spans_columns: false,
        }
    }
}

impl Table {
    /// Makes a table without cells.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Appends a row after the other ones. A `\n` in a cell ends the line there.
    #[must_use]
    pub fn row<C: Into<Paragraph>>(self, cells: impl IntoIterator<Item = C>) -> Self {
        let place = self.row_count;
        self.with_row_at(place, cells.into_iter().map(Into::into).collect())
    }

    /// Appends a row to those that name the columns, which stand before the others and again at the
    /// start of each page of the table, unless they take more than a half of it.
    #[must_use]
    pub fn header_row<C: Into<Paragraph>>(mut self, cells: impl IntoIterator<Item = C>) -> Self {
        let place = self.header_rows;
        self.header_rows += 1;
        self.with_row_at(place, cells.into_iter().map(Into::into).collect())
    }

    /// Adds a row before the one at `place`, or after all of them.
    fn with_row_at(mut self, place: usize, row: Vec<Paragraph>) -> Self {
        let new_cell = |paragraph| Cell {
            start: 0,
            paragraph,
        };
        // The first cell whose place in the text changes.
        let mut first_moved = place * self.column_count;
        if row.len() > self.column_count {
            let count = row.len();
            let mut cells = std::mem::take(&mut self.cells).into_iter();
            for _ in 0..self.row_count {
                self.cells.extend(cells.by_ref().take(self.column_count));
                let added = iter::repeat_with(|| new_cell(Paragraph::new()));
                self.cells.extend(added.take(count - self.column_count));
            }
            self.column_count = count;
            first_moved = 0;
        }
        self.alignments.resize(
            self.alignments.len().max(self.column_count),
            TextAlignment::Start,
        );
        let row = row.into_iter().chain(iter::repeat_with(Paragraph::new));
        let row = row.take(self.column_count).map(new_cell);
        let index = place * self.column_count;
        self.cells.splice(index..index, row);
        self.row_count += 1;
        self.join_text(first_moved);
        self
    }

    /// Sets the text from the cell at `first` on, and the places of these cells in it.
    fn join_text(&mut self, first: usize) {
        match self.cells[..first].last() {
            Some(last) => self
                .text
                .truncate(last.start + last.paragraph.as_str().len()),
            None => self.text.clear(),
        }
        for index in first..self.cells.len() {
            if index > 0 {
                let is_first_of_row = index.is_multiple_of(self.column_count);
                self.text.push(if is_first_of_row { '\n' } else { '\t' });
            }
            let cell = &mut self.cells[index];
            cell.start = self.text.len();
            self.text.push_str(cell.paragraph.as_str());
        }
    }

    /// Makes the first `count` columns name the rows. When the columns do not fit beside each other,
    /// those that name the rows stand again before the ones that follow below, unless a row of them takes
    /// more than a half of a page.
    #[must_use]
    pub fn with_header_columns(mut self, count: usize) -> Self {
        self.header_columns = count;
        self
    }

    /// Sets where the lines end in the cells of each column, from the first one. The others are
    /// [`TextAlignment::Start`]. The format of the cell comes first.
    #[must_use]
    pub fn with_alignments(mut self, alignments: impl IntoIterator<Item = TextAlignment>) -> Self {
        self.alignments = alignments.into_iter().collect();
        let count = self.alignments.len().max(self.column_count);
        self.alignments.resize(count, TextAlignment::Start);
        self
    }

    /// Sets the font size as a multiple of that of the body. The default is 0.8.
    #[must_use]
    pub fn with_scale(mut self, scale: f32) -> Self {
        self.scale = scale;
        self
    }

    /// Sets which rules are drawn.
    #[must_use]
    pub fn with_rules(mut self, rules: TableRules) -> Self {
        self.rules = rules;
        self
    }

    /// Makes the table stand across all columns of the page.
    #[must_use]
    pub fn with_column_span(mut self) -> Self {
        self.spans_columns = true;
        self
    }

    /// Returns the number of rows, with those that name the columns.
    #[must_use]
    pub fn row_count(&self) -> usize {
        self.row_count
    }

    /// Returns the number of columns.
    #[must_use]
    pub fn column_count(&self) -> usize {
        self.column_count
    }

    /// Returns the number of rows at the start that name the columns.
    #[must_use]
    pub fn header_rows(&self) -> usize {
        self.header_rows
    }

    /// Returns the number of columns at the start that name the rows.
    #[must_use]
    pub fn header_columns(&self) -> usize {
        self.header_columns.min(self.column_count)
    }

    /// Returns where the lines end in the cells of each column.
    #[must_use]
    pub fn alignments(&self) -> &[TextAlignment] {
        &self.alignments[..self.column_count]
    }

    /// Returns the font size as a multiple of that of the body.
    #[must_use]
    pub fn scale(&self) -> f32 {
        self.scale
    }

    /// Returns which rules are drawn.
    #[must_use]
    pub fn rules(&self) -> TableRules {
        self.rules
    }

    /// Returns whether the table stands across all columns of the page.
    #[must_use]
    pub fn spans_columns(&self) -> bool {
        self.spans_columns
    }

    /// Returns the cell, or `None` outside the table.
    #[must_use]
    pub fn cell(&self, row: usize, column: usize) -> Option<TableCell<'_>> {
        let is_there = row < self.row_count && column < self.column_count;
        is_there.then(|| self.cell_of_index(row * self.column_count + column))
    }

    /// Returns the cell with the byte of [`Table::as_str`] at `offset`, or with the end before it.
    /// Returns `None` without cells.
    #[must_use]
    pub fn cell_at(&self, offset: usize) -> Option<TableCell<'_>> {
        let next = self.cells.partition_point(|cell| cell.start <= offset);
        (next > 0).then(|| self.cell_of_index(next - 1))
    }

    /// Returns the text of all cells.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.text
    }

    fn cell_of_index(&self, index: usize) -> TableCell<'_> {
        let Cell { start, paragraph } = &self.cells[index];
        TableCell {
            row: index / self.column_count,
            column: index % self.column_count,
            bytes: *start..start + paragraph.as_str().len(),
            paragraph,
        }
    }

    /// Returns the cells in the order of the text.
    pub(crate) fn cells(&self) -> impl DoubleEndedIterator<Item = TableCell<'_>> + Clone {
        (0..self.cells.len()).map(|index| self.cell_of_index(index))
    }

    /// Appends the part `bytes` of the text to `text`, in the form that spreadsheets paste. The
    /// characters that would end a cell are in quotes when the part has more than one cell.
    pub(super) fn push_for_copy(&self, bytes: Range<usize>, text: &mut String) {
        let cells = self.cells().filter_map(|cell| {
            let is_wanted = cell.bytes.start <= bytes.end && bytes.start <= cell.bytes.end;
            is_wanted.then(|| cell.bytes.start.max(bytes.start)..cell.bytes.end.min(bytes.end))
        });
        if cells.clone().nth(1).is_none() {
            text.push_str(&self.text[bytes]);
            return;
        }
        let mut end = bytes.start;
        for cell in cells {
            // The separator before the cell.
            text.push_str(&self.text[end..cell.start]);
            end = cell.end;
            let cell = &self.text[cell];
            if cell.contains(['\t', '\n', '\r', '"']) {
                text.push('"');
                text.push_str(&cell.replace('"', "\"\""));
                text.push('"');
            } else {
                text.push_str(cell);
            }
        }
        text.push_str(&self.text[end..bytes.end]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn texts(table: &Table) -> Vec<Vec<&str>> {
        let rows = (0..table.row_count()).map(|row| {
            let cells = (0..table.column_count()).filter_map(|column| table.cell(row, column));
            cells.map(|cell| &table.as_str()[cell.bytes]).collect()
        });
        rows.collect()
    }

    #[test]
    fn the_text_has_the_cells_in_order() {
        let table = Table::new()
            .row(["一", "二\n三"])
            .header_row(["あ"])
            .row(["四", "", "五"])
            .header_row(["い", "う"]);
        assert_eq!(table.as_str(), "あ\t\t\nい\tう\t\n一\t二\n三\t\n四\t\t五");
        assert_eq!(
            texts(&table),
            [
                ["あ", "", ""],
                ["い", "う", ""],
                ["一", "二\n三", ""],
                ["四", "", "五"]
            ]
        );
        assert_eq!((table.header_rows(), table.row_count()), (2, 4));
        assert_eq!(table.cell(4, 0), None);
        assert_eq!(table.cell(0, 3), None);
        for cell in table.cells() {
            assert_eq!(cell.paragraph.as_str(), &table.as_str()[cell.bytes.clone()]);
            assert_eq!(table.cell(cell.row, cell.column), Some(cell));
        }
    }

    #[test]
    fn an_offset_is_in_the_cell_before_the_next_one() {
        let table = Table::new().row(["ab", ""]).row(["\t", "c"]);
        assert_eq!(table.as_str(), "ab\t\n\t\tc");
        let places = [0, 1, 2, 3, 4, 5, 6, 7, 99].map(|offset| {
            let cell = table.cell_at(offset).expect("a cell");
            (cell.row, cell.column)
        });
        let expected = [
            (0, 0),
            (0, 0),
            (0, 0),
            (0, 1),
            (1, 0),
            (1, 0),
            (1, 1),
            (1, 1),
            (1, 1),
        ];
        assert_eq!(places, expected);
        assert_eq!(Table::new().cell_at(0), None);
    }

    #[test]
    fn a_table_can_have_no_columns() {
        let table = Table::new().row([""; 0]).header_row([""; 0]);
        assert_eq!((table.row_count(), table.column_count()), (2, 0));
        assert_eq!((table.as_str(), table.cell(0, 0)), ("", None));
        assert_eq!(texts(&table.row(["一"])), [[""], [""], ["一"]]);
    }

    #[test]
    fn what_names_the_columns_and_rows_is_in_the_table() {
        let table = Table::new()
            .with_header_columns(3)
            .with_alignments([TextAlignment::End, TextAlignment::Center]);
        assert_eq!((table.header_columns(), table.alignments()), (0, &[][..]));
        let table = table.row(["一"]);
        assert_eq!(table.header_columns(), 1);
        assert_eq!(table.alignments(), [TextAlignment::End]);
        let table = table.row(["一", "二", "三", "四"]);
        assert_eq!(table.header_columns(), 3);
        assert_eq!(
            table.alignments(),
            [
                TextAlignment::End,
                TextAlignment::Center,
                TextAlignment::Start,
                TextAlignment::Start
            ]
        );
        let table = table.with_alignments([TextAlignment::Justify]);
        assert_eq!(
            table.alignments()[..2],
            [TextAlignment::Justify, TextAlignment::Start]
        );
    }
}
