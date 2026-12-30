//! The places of a heading that other lines stand beside.

use super::{Distance, LineOnPage, LinePlace, LineToPlace, Places, Stack};
use crate::geometry::Rect;
use crate::options::Metrics;
use crate::typeset::LineReach;

/// The places of a heading, which are also those of the lines beside it.
#[derive(Debug, Clone, PartialEq)]
pub(in crate::layout) struct Area {
    pub(in crate::layout) page: usize,
    /// The place after it.
    end: usize,
    /// The places of the lines of the heading.
    pub(in crate::layout) heading: Vec<LinePlace>,
    /// The part of the page from the characters of its first place to those of its last one.
    pub(in crate::layout) rect: Rect,
}

/// Stacks the lines of a heading, which are `line_height` apart, or more where their annotations need
/// it.
fn stack(line_height: f32, reaches: impl Iterator<Item = LineReach>) -> Stack {
    Stack::with_distances(reaches, |before, after| {
        let end = before.characters.max(before.underline);
        let start = after.characters.max(after.annotations);
        line_height.max(end + start)
    })
}

impl Places {
    /// Returns the number of places for a heading with `lines`: `least` or the next greater one that
    /// holds them, or `None` when a page does not have so many.
    pub(in crate::layout) fn count_of_area(
        &self,
        least: usize,
        metrics: Metrics,
        lines: impl Iterator<Item = LineToPlace>,
    ) -> Option<usize> {
        let stack = stack(metrics.line_height, lines.map(|line| line.reach));
        let count = self.count_for(self.needed_extent(&stack), least);
        let holds = |places: usize| count <= places;
        self.places_of_page().is_none_or(holds).then_some(count)
    }

    /// Takes `count` places after `spaces_before` empty ones for a heading with `lines`. The next lines
    /// stand beside it.
    pub(in crate::layout) fn start_area(
        &mut self,
        count: usize,
        spaces_before: usize,
        metrics: Metrics,
        lines: impl Iterator<Item = LineToPlace>,
    ) -> Area {
        let stack = stack(metrics.line_height, lines.map(|line| line.reach));
        self.leave_empty_before(spaces_before);
        let heading = self.take_stack(count, metrics, &stack);
        let end = self.taken;
        self.taken = end.saturating_sub(count);
        let start = self.taken as f32 * self.metrics.line_height + self.metrics.annotation_band;
        let extent = self.metrics.extent_of_places(end) - start;
        self.previous = None;
        Area {
            page: self.page(),
            end,
            heading,
            rect: self.rect((0.0, self.line_length), start, extent),
        }
    }

    /// Returns the number of lines at the start of a paragraph that stand beside the heading of `area`.
    /// The lines have `metrics`, `reaches`, and `places`.
    pub(in crate::layout) fn count_beside(
        &self,
        area: &Area,
        metrics: &Metrics,
        reaches: impl Iterator<Item = LineReach>,
        places: &[LinePlace],
    ) -> usize {
        let end = self.end_of_area(area);
        let to_center = self.metrics.annotation_band + metrics.character_band / 2.0;
        let is_beside = |(reach, place): &(LineReach, &LinePlace)| {
            let start = place.distance + to_center - reach.characters.max(reach.large);
            place.page == area.page && start < end
        };
        reaches.zip(places).take_while(is_beside).count()
    }

    /// Lets the next line stand after `area`. The empty places after the last line are within `area` as
    /// far as they can be.
    pub(in crate::layout) fn end_area(&mut self, area: &Area) {
        let last = self.previous.as_ref();
        let end = last.map_or(0.0, |line| line.end(&self.metrics));
        if self.page() == area.page && end < self.end_of_area(area) {
            let spaces = std::mem::take(&mut self.left_after);
            if spaces > 0 {
                self.left_after = self.place_after_space(spaces).saturating_sub(area.end);
            }
            self.taken = area.end;
            self.previous = Some(LineOnPage {
                metrics: self.metrics,
                reach: self.plain_reach(),
                distance: Distance::Place(area.end - 1),
            });
        }
    }

    /// Returns where the characters of the last place of `area` end, across the lines.
    fn end_of_area(&self, area: &Area) -> f32 {
        self.metrics.extent_of_places(area.end) - self.tolerance()
    }
}
