//! The places of a table with its captions.

use super::figure::CaptionLine;
use super::{ContentStart, LinePlace, Places};
use crate::layout::blocks::caption_lines;
use crate::layout::table::{
    RowPlaces, RowToPlace, StackedRow, TablePlaces, TableStack, TableToPlace,
};

/// A table after the present lines of a page, without regard to the end of the page.
struct Arrangement {
    places: TablePlaces,
    stack: TableStack,
    start: ContentStart,
    /// The end of the last row or caption, across the lines.
    end: f32,
}

impl Places {
    /// Takes the places of the rows of `table` and of its captions, all of them on one page. Rows that do
    /// not start their table go on after those before them.
    pub(in crate::layout) fn place_table(&mut self, table: &TableToPlace<'_>) -> TablePlaces {
        if table.is_start() {
            self.take_left_after();
            self.table = None;
        }
        let mut arrangement = self.arrange(table);
        let is_last_try = !self.has_content || self.per_page.is_none();
        if !is_last_try && !self.holds_end_of_table(arrangement.end) {
            self.end_page();
            arrangement = self.arrange(table);
        }
        let Arrangement {
            places,
            stack,
            start,
            end,
        } = arrangement;
        self.start_content(start);
        self.previous = None;
        self.end_of_block = end;
        self.table = Some(stack);
        self.taken = self.place_after_table(end);
        let last_caption = table.captions_after.last();
        self.left_after = last_caption.map_or(0, |caption| caption.format.lines_after as usize);
        places
    }

    /// Returns whether a page with nothing else holds `table`.
    pub(in crate::layout) fn holds_table(&self, table: &TableToPlace<'_>) -> bool {
        let mut empty_page = self.clone();
        empty_page.end_page();
        empty_page.holds_end_of_table(empty_page.arrange(table).end)
    }

    /// Returns the extent for the rows of a table on a page with nothing else, or `None` on a continuous
    /// surface.
    pub(in crate::layout) fn room_for_table(&self) -> Option<f32> {
        let end = self.end_for_table()?;
        Some(end - self.metrics.annotation_band)
    }

    /// Returns whether a table that ends at `end` across the lines is within the page.
    fn holds_end_of_table(&self, end: f32) -> bool {
        let end_of_page = self.end_for_table();
        end_of_page.is_none_or(|end_of_page| end <= end_of_page + self.tolerance())
    }

    /// Returns where a table on a page can end, across the lines.
    fn end_for_table(&self) -> Option<f32> {
        let end_of_notes = self
            .note_room
            .map(|room| self.metrics.annotation_band + room.extent);
        self.end_of_page().or(end_of_notes)
    }

    /// Returns the first place after a table that ends at `end`. The annotations of a line there do not
    /// touch the table.
    fn place_after_table(&self, end: f32) -> usize {
        let with_space = end + self.space_between_lines() - self.metrics.annotation_band;
        let place = self.place_from(end.max(with_space));
        place.min(self.per_page.unwrap_or(usize::MAX))
    }

    /// Returns the space between the characters of two lines of the body.
    fn space_between_lines(&self) -> f32 {
        (self.metrics.line_height - self.metrics.character_band).max(0.0)
    }

    fn arrange(&self, table: &TableToPlace<'_>) -> Arrangement {
        let page = self.page_count - usize::from(self.has_content);
        let open = self.table.as_ref().filter(|_| !table.is_start());
        let before = caption_lines(&table.captions_before);
        let after = caption_lines(&table.captions_after);
        let place = |line: &CaptionLine, center: f32| LinePlace {
            page,
            distance: self.distance_of(line.metrics.character_band, center),
        };
        let row_places = |row: &RowToPlace<'_>, stacked: StackedRow| {
            let cells = row.cells.iter().zip(stacked.centers);
            let lines = cells.flat_map(|(cell, centers)| {
                let band = cell.metrics.character_band;
                let centers = centers.into_iter();
                centers.map(move |center| LinePlace {
                    page,
                    distance: self.distance_of(band, center),
                })
            });
            let rules = stacked.rules.into_iter().map(|rule| {
                let (start, end) = rule.across;
                self.rect(rule.along, start, end - start)
            });
            let (start, end) = stacked.sides;
            RowPlaces {
                lines: lines.collect(),
                rules: rules.collect(),
                area: self.rect((0.0, self.line_length), start, end - start),
            }
        };

        let mut places_before = Vec::new();
        let mut header = Vec::new();
        let mut start = ContentStart::default();
        let mut stack = if let Some(open) = open {
            open.clone()
        } else {
            let first = before.first();
            let (space, overhang) = first.map_or((self.space_between_lines(), 0.0), |line| {
                (self.space_beside(line), line.reach.overhang())
            });
            let spaces = first.map_or(0.0, |line| self.extent_of_spaces(line.spaces_before));
            let first_start = self.start_after(space, overhang) + spaces;
            let side = self.side_before(&before);
            let rows_start = match first {
                Some(_) => first_start + side.extent() - space - spaces,
                None => first_start,
            };
            start = ContentStart {
                distance: first_start - spaces,
                overhang,
            };
            let lines = before.iter().zip(side.centers.iter().rev());
            places_before = lines
                .map(|(line, center)| place(line, rows_start - center))
                .collect();
            let mut stack = TableStack::new(rows_start);
            for row in table.header() {
                let stacked = stack.add(&table.frame, row);
                header.push(row_places(row, stacked));
            }
            stack
        };
        let rows = table.rows.iter().map(|row| {
            let stacked = stack.add(&table.frame, row);
            row_places(row, stacked)
        });
        let rows = rows.collect();
        let side = self.side_after(&after);
        let lines = after.iter().zip(&side.centers);
        let places_after = lines.map(|(line, center)| place(line, stack.end() + center));
        Arrangement {
            places: TablePlaces {
                before: places_before,
                header,
                rows,
                after: places_after.collect(),
            },
            start,
            end: stack.end() + side.extent(),
            stack,
        }
    }

    /// Returns where characters can start after the present lines with `space` before them, across the
    /// lines. Their annotations reach over `overhang` before them.
    fn start_after(&self, space: f32, overhang: f32) -> f32 {
        match &self.previous {
            Some(line) => self.region_start(0.0).max(line.end(&self.metrics) + space),
            None => {
                let band = self.metrics.annotation_band.max(overhang);
                self.taken as f32 * self.metrics.line_height + band
            }
        }
    }

    /// Returns the distance of a line whose characters of the size `band` across it have their center at
    /// `center`.
    fn distance_of(&self, band: f32, center: f32) -> f32 {
        center - self.metrics.annotation_band - band / 2.0
    }
}
