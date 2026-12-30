//! The places of the columns of a page.

use std::ops::Range;

use super::{Distance, LineOnPage, Places};
use crate::options::Metrics;

impl Places {
    /// Returns the places of a column with lines of `line_length`. It starts after the present text, which
    /// stands across all columns.
    pub(in crate::layout) fn for_column(&self, line_length: f32) -> Self {
        Self {
            line_length,
            ..self.clone()
        }
    }

    /// Returns whether `metrics` are those of the lines of the body.
    pub(in crate::layout) fn is_of_body(&self, metrics: &Metrics) -> bool {
        self.metrics == *metrics
    }

    /// Returns the numbers of places from the start of the page after which this column, which has no line
    /// yet, can end before the page does. It has `least` places at least.
    pub(in crate::layout) fn ends_of_column(&self, least: usize) -> Range<usize> {
        let first = self.place_after_space(self.left_after);
        first.saturating_add(least.max(1))..self.per_page.unwrap_or(0)
    }

    /// Returns the same places with only `count` of them on the page.
    pub(in crate::layout) fn with_end(&self, count: usize) -> Self {
        Self {
            per_page: Some(count),
            ..self.clone()
        }
    }

    /// Returns whether the page has the places of a whole one.
    pub(in crate::layout) fn is_whole_page(&self) -> bool {
        self.per_page == self.per_whole_page
    }

    /// Returns the same places with all of those of a whole page.
    pub(in crate::layout) fn with_whole_page(&self) -> Self {
        Self {
            per_page: self.per_whole_page,
            ..self.clone()
        }
    }

    /// Returns whether the last line or image ends after the last place of the page.
    pub(in crate::layout) fn is_too_long(&self) -> bool {
        let end_of_page = self.end_of_page().unwrap_or(f32::INFINITY);
        self.has_content && self.end_of_content() > end_of_page + self.tolerance()
    }

    /// Returns a number of places. A page with fewer of them ends before `end`, which is a distance across
    /// the lines.
    pub(in crate::layout) fn count_to(&self, end: f32) -> usize {
        let rest = end - self.metrics.line_extent() - 2.0 * self.tolerance();
        let more = (rest / self.metrics.line_height).ceil().max(0.0) as usize;
        more.saturating_add(1)
    }

    /// Lets text that stands across all columns follow those that started like `column`. There are
    /// `page_count` pages with a line or an image up to that of the columns.
    pub(in crate::layout) fn end_columns(&mut self, column: &Self, page_count: usize) {
        if !self.has_content && page_count == self.page_count {
            return;
        }
        self.has_content = true;
        self.page_count = page_count;
        self.taken = column.per_page.unwrap_or(self.taken);
        self.previous = Some(LineOnPage {
            metrics: self.metrics,
            reach: self.plain_reach(),
            distance: Distance::Place(self.taken.saturating_sub(1)),
        });
        self.table = None;
        self.left_after = 0;
    }
}
