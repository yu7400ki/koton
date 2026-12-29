//! The places of the lines and the images on pages or on a continuous surface.
//!
//! The places are one line height apart. A line takes one of them, and an image one or more.

use crate::geometry::{Rect, Size};
use crate::options::{Frame, Metrics, WritingMode};

/// The extent of an image on a continuous surface across the lines, as a multiple of the length
/// of the lines, up to which the image is not scaled down.
const CONTINUOUS_IMAGE_LIMIT: f32 = 3.0;

/// Gives places to lines and images in the order of the text.
pub(super) struct Places {
    frame: Frame,
    metrics: Metrics,
    /// It is `None` on a continuous surface.
    per_page: Option<usize>,
    /// The number of places that are taken on the current page.
    taken: usize,
    /// Whether a line, not an image, has the last taken place.
    ends_with_line: bool,
}

impl Places {
    pub(super) fn new(frame: Frame, metrics: Metrics) -> Self {
        Self {
            frame,
            metrics,
            per_page: frame.places_per_page(&metrics),
            taken: 0,
            ends_with_line: false,
        }
    }

    /// Returns the number of places that are taken on the current page.
    pub(super) fn taken(&self) -> usize {
        self.taken
    }

    /// Lets the next line or image start a page, except on a continuous surface.
    pub(super) fn end_page(&mut self) {
        if self.per_page.is_some() {
            self.taken = 0;
        }
    }

    /// Takes a place for a line and returns its index on the page.
    pub(super) fn take_line(&mut self) -> usize {
        if self.per_page == Some(self.taken) {
            self.end_page();
        }
        let place = self.taken;
        self.taken += 1;
        self.ends_with_line = true;
        place
    }

    /// Takes places for an image of `size` and returns the first of them and the rectangle of
    /// the image. `is_last` states whether neither a line nor an image follows.
    pub(super) fn take_image(&mut self, size: Option<Size>, is_last: bool) -> (usize, Rect) {
        let mode = self.frame.writing_mode();
        let line_length = self.frame.line_length(&self.metrics);
        let limit = match self.per_page {
            Some(count) => self.region_end(count, is_last),
            None => CONTINUOUS_IMAGE_LIMIT * line_length,
        };
        let is_length = |length: f32| length.is_finite() && length > 0.0;
        let known = size.filter(|size| is_length(size.width) && is_length(size.height));
        let (along, across) = match known {
            Some(Size { width, height }) => {
                let (along, across) = match mode {
                    WritingMode::HorizontalTb => (width, height),
                    WritingMode::VerticalRl => (height, width),
                };
                let scale = (line_length / along).min(limit / across).min(1.0);
                // The products can be greater than the limits by a rounding error.
                (
                    (along * scale).min(line_length),
                    (across * scale).min(limit),
                )
            }
            None if self.per_page.is_some() => (line_length, limit),
            None => (line_length, line_length),
        };

        let count = self.places_for(across, is_last).unwrap_or_else(|| {
            self.end_page();
            let whole_page = self.per_page.unwrap_or(1);
            self.places_for(across, is_last).unwrap_or(whole_page)
        });
        let first = self.taken;
        let start = self.region_start();
        self.taken = first.saturating_add(count);
        self.ends_with_line = false;
        let end = self.region_end(self.taken, is_last);

        let from = start + ((end - start - across) / 2.0).max(0.0);
        let sides = match mode {
            WritingMode::HorizontalTb => (from, from + across),
            WritingMode::VerticalRl => {
                let right = self.frame.page_size(&self.metrics, 0).width - from;
                (right - across, right)
            }
        };
        let margin = (line_length - along) / 2.0;
        (
            first,
            Rect::from_sides(mode, (margin, margin + along), sides),
        )
    }

    /// Returns the least number of places from the next one that hold an image with the extent
    /// `across`, or `None` when the rest of the page does not hold it.
    fn places_for(&self, across: f32, is_last: bool) -> Option<usize> {
        let first = self.taken;
        let start = self.region_start();
        let holds = |count: &usize| {
            let end = self.region_end(first.saturating_add(*count), is_last);
            across <= end - start
        };
        // The number of whole line heights that the region needs, without the place that ends
        // with its characters.
        let needed = |extent_of_last: f32| {
            let lines = (start + across - extent_of_last) / self.metrics.line_height;
            (lines - first as f32).ceil().max(1.0) as usize
        };
        // Rounding can make the number greater or less by one.
        let least =
            |count: usize| (count.saturating_sub(1).max(1)..=count.saturating_add(1)).find(holds);
        match self.per_page {
            Some(per_page) => {
                let rest = per_page - first;
                least(needed(0.0))
                    .filter(|&count| count < rest)
                    .or_else(|| (rest > 0 && holds(&rest)).then_some(rest))
            }
            None if is_last => {
                let last = self.metrics.line_extent() - self.metrics.line_height;
                let count = needed(last);
                Some(least(count).unwrap_or(count))
            }
            None => {
                let count = needed(0.0);
                Some(least(count).unwrap_or(count))
            }
        }
    }

    /// Returns where an image at the next place can start, across the lines.
    fn region_start(&self) -> f32 {
        if self.ends_with_line {
            self.metrics.extent_of_places(self.taken)
        } else {
            self.taken as f32 * self.metrics.line_height
        }
    }

    /// Returns where an image before the place at `next` has to end, across the lines.
    ///
    /// It is where the annotations of that place start, or where the characters of the last
    /// place end.
    fn region_end(&self, next: usize, is_last: bool) -> f32 {
        match self.per_page {
            Some(per_page) if next >= per_page => {
                let size = self.frame.page_size(&self.metrics, 0);
                let page_extent = match self.frame.writing_mode() {
                    WritingMode::HorizontalTb => size.height,
                    WritingMode::VerticalRl => size.width,
                };
                self.metrics.extent_of_places(per_page).min(page_extent)
            }
            None if is_last => self.metrics.extent_of_places(next),
            _ => next as f32 * self.metrics.line_height,
        }
    }
}

#[cfg(test)]
mod tests;
