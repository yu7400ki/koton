//! The order of the lines in the text, which differs from that on the pages around notes.

use std::ops::Range;

use super::PlacedLine;

/// The lines in the order of their positions.
#[derive(Debug)]
pub(super) struct ReadingOrder {
    line_count: usize,
    /// It is `None` when the lines are in this order on the pages.
    sorted: Option<Sorted>,
}

#[derive(Debug)]
struct Sorted {
    /// The indexes of the lines.
    lines: Vec<usize>,
    /// The index in `lines` of each line.
    ranks: Vec<usize>,
}

impl ReadingOrder {
    pub(super) fn new(lines: &[PlacedLine]) -> Self {
        let sorted = (!lines.is_sorted_by_key(|line| line.start)).then(|| {
            let mut indexes: Vec<usize> = (0..lines.len()).collect();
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
            line_count: lines.len(),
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

    /// Returns the place of `line` in the order.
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
