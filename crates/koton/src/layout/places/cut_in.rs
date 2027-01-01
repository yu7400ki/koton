//! The places of a heading that other lines stand beside.

use super::{Distance, LineEnds, LineInPlaces, LineOnPage, LinePlace, LineToPlace, Places, Stack};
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
    /// Where the lines of the heading and those before it end.
    ends: LineEnds,
}

/// The first line beside a heading.
#[derive(Debug, Clone, Copy)]
pub(in crate::layout) struct LineBeside {
    pub(in crate::layout) metrics: Metrics,
    pub(in crate::layout) reach: LineReach,
    /// The number of empty places before the line.
    pub(in crate::layout) spaces_before: usize,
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
    /// stand beside it, and the first of them is `beside`, if it is known.
    pub(in crate::layout) fn start_area(
        &mut self,
        count: usize,
        spaces_before: usize,
        metrics: Metrics,
        lines: impl Iterator<Item = LineToPlace>,
        beside: Option<LineBeside>,
    ) -> Area {
        let stack = stack(metrics.line_height, lines.map(|line| line.reach));
        self.leave_empty_before(spaces_before);
        let beside = beside.map(|beside| self.line_in_area(beside));
        let heading = self.take_stack(count, metrics, &stack, beside);
        // The lines beside the heading are as far from those before it as the first of them.
        let ends = std::mem::take(&mut self.ends);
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
            ends,
        }
    }

    /// Returns where `beside` stands in an area.
    fn line_in_area(&self, beside: LineBeside) -> LineInPlaces {
        let LineBeside {
            metrics,
            reach,
            spaces_before,
        } = beside;
        let area = Self::new(self.frame, self.metrics, self.line_length);
        let line = area.next_line(metrics, reach, spaces_before);
        LineInPlaces {
            reach,
            center: line.center(&self.metrics),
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
            let center = place.distance + to_center;
            let start = center - reach.characters.max(reach.large);
            let least = area.ends.least_center(*reach);
            let overlaps = least.is_some_and(|least| center < least - self.tolerance());
            place.page == area.page && (start < end || overlaps)
        };
        reaches.zip(places).take_while(is_beside).count()
    }

    /// Lets the next line stand after `area`. The empty places after the last line are within `area` as
    /// far as they can be.
    pub(in crate::layout) fn end_area(&mut self, area: &Area) {
        if self.page() != area.page {
            return;
        }
        self.ends = self.ends.max(area.ends);
        let last = self.previous.as_ref();
        let end = last.map_or(0.0, |line| line.end(&self.metrics));
        if end < self.end_of_area(area) {
            if let Some(line) = last {
                let ends = LineEnds::of_line(line.center(&self.metrics), line.reach);
                self.ends = self.ends.max(ends);
            }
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
