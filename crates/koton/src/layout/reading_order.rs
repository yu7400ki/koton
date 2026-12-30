//! The order of the lines in the text, which differs from that on the pages around notes and in tables.

use std::ops::Range;

use super::PlacedLine;

/// The lines that are not repeated in the order of their positions.
#[derive(Debug)]
pub(super) struct ReadingOrder {
    line_count: usize,
    /// It is `None` when all lines are in this order on the pages.
    sorted: Option<Sorted>,
}

#[derive(Debug)]
struct Sorted {
    /// The indexes of the lines.
    lines: Vec<usize>,
    /// The index in `lines` of each line, or 0 for a repeated one.
    ranks: Vec<usize>,
}

impl ReadingOrder {
    pub(super) fn new(lines: &[PlacedLine]) -> Self {
        let is_repeated = |line: &PlacedLine| line.repeated_to.is_some();
        let is_sorted = lines.is_sorted_by_key(|line| line.start) && !lines.iter().any(is_repeated);
        let sorted = (!is_sorted).then(|| {
            let indexes = (0..lines.len()).filter(|&index| !is_repeated(&lines[index]));
            let mut indexes: Vec<usize> = indexes.collect();
            indexes.sort_by_key(|&index| lines[index].start);
            let mut ranks = vec![0; lines.len()];
            for (rank, &index) in indexes.iter().enumerate() {
                ranks[index] = rank;
            }
            Sorted {
                lines: indexes,
                ranks,
            }
        });
        Self {
            line_count: sorted
                .as_ref()
                .map_or(lines.len(), |sorted| sorted.lines.len()),
            sorted,
        }
    }

    /// Returns the index of the line at `rank` in the order.
    pub(super) fn line(&self, rank: usize) -> Option<usize> {
        match &self.sorted {
            Some(sorted) => sorted.lines.get(rank).copied(),
            None => (rank < self.line_count).then_some(rank),
        }
    }

    /// Returns the index of the last line in the order.
    pub(super) fn last_line(&self) -> Option<usize> {
        self.line(self.line_count.checked_sub(1)?)
    }

    /// Returns the place in the order of `line`, which is not repeated.
    pub(super) fn rank(&self, line: usize) -> usize {
        match &self.sorted {
            Some(sorted) => sorted.ranks[line],
            None => line,
        }
    }

    /// Returns the ranks of the lines of the body or of the note `note`.
    pub(super) fn ranks_of(&self, lines: &[PlacedLine], note: Option<usize>) -> Range<usize> {
        let start = self.count_before(0..self.line_count, |line| lines[line].start.note < note);
        let end = self.count_before(start..self.line_count, |line| {
            lines[line].start.note == note
        });
        start..end
    }

    /// Returns the ranks of the lines of the body or of the note `note` on each page, from the first one of
    /// the page to the last one. The first lines of the pages are `page_starts`. A page without such a line
    /// has the start of those of the pages after it.
    pub(super) fn ranks_of_pages(
        &self,
        lines: &[PlacedLine],
        page_starts: &[usize],
        note: Option<usize>,
    ) -> Vec<Range<usize>> {
        let mut next = self.ranks_of(lines, note).end;
        let pages = page_starts.windows(2).rev().map(|page| {
            let of_page = (page[0]..page[1]).filter(|&line| {
                let line = &lines[line];
                line.start.note == note && line.repeated_to.is_none()
            });
            let ranks = of_page.map(|line| self.rank(line));
            let ends = ranks.map(|rank| (rank, rank + 1));
            let ranks = ends.reduce(|(start, end), (rank, next)| (start.min(rank), end.max(next)));
            let (start, end) = ranks.unwrap_or((next, next));
            next = start;
            start..end
        });
        let mut pages: Vec<_> = pages.collect();
        pages.reverse();
        pages
    }

    /// Returns the end of the first part of `ranks` whose lines satisfy `is_before`. No line after it
    /// does.
    pub(super) fn count_before(
        &self,
        ranks: Range<usize>,
        is_before: impl Fn(usize) -> bool,
    ) -> usize {
        let Range { mut start, mut end } = ranks;
        while start < end {
            let middle = start + (end - start) / 2;
            if self.line(middle).is_some_and(&is_before) {
                start = middle + 1;
            } else {
                end = middle;
            }
        }
        start
    }
}
