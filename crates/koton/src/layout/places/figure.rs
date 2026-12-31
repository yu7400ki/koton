//! The places of an image with its captions.

use super::{Distance, LineOnPage, LinePlace, Places, least_between_centers};
use crate::geometry::{Rect, Size};
use crate::options::Metrics;
use crate::typeset::LineReach;

/// The part of its size without captions down to which an image is scaled to make room for them.
const LEAST_SCALE: f32 = 0.5;

/// A line of a caption that needs a place.
#[derive(Debug, Clone, Copy)]
pub(in crate::layout) struct CaptionLine {
    pub(in crate::layout) metrics: Metrics,
    pub(in crate::layout) reach: LineReach,
    /// The number of empty places before the line.
    pub(in crate::layout) spaces_before: usize,
    /// The number of empty places after the line.
    pub(in crate::layout) spaces_after: usize,
}

/// An image that needs places together with the captions that a page holds beside it.
#[derive(Debug, Clone)]
pub(in crate::layout) struct Figure {
    pub(in crate::layout) size: Option<Size>,
    /// The size of the image as a part of that without captions.
    pub(in crate::layout) scale: f32,
    /// The lines of the captions before the image.
    pub(in crate::layout) before: Vec<CaptionLine>,
    /// The lines of the captions after the image.
    pub(in crate::layout) after: Vec<CaptionLine>,
    /// Whether another image follows directly.
    pub(in crate::layout) is_before_image: bool,
    /// Whether neither a line nor an image follows.
    pub(in crate::layout) is_last: bool,
}

/// Where the parts of a [`Figure`] stand.
#[derive(Debug, Clone, PartialEq)]
pub(in crate::layout) struct FigurePlaces {
    pub(in crate::layout) before: Vec<LinePlace>,
    pub(in crate::layout) page: usize,
    pub(in crate::layout) image: Rect,
    pub(in crate::layout) after: Vec<LinePlace>,
}

/// The lines on one side of an image or a table, counted from it.
pub(super) struct Side {
    /// The distance from the image to the center of each line.
    pub(super) centers: Vec<f32>,
    /// The extent beside the image that the first lines need, for each number of them.
    extents: Vec<f32>,
}

/// The part of a figure that stands together.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(in crate::layout) struct Together {
    /// The number of lines before the image.
    pub(in crate::layout) before: usize,
    /// The number of lines after the image.
    pub(in crate::layout) after: usize,
    /// The size of the image as a part of that without captions.
    pub(in crate::layout) scale: f32,
}

impl Side {
    /// Returns the extent beside the image that all lines need.
    pub(super) fn extent(&self) -> f32 {
        self.extents.last().copied().unwrap_or(0.0)
    }
}

impl Places {
    /// Takes places for an image and its captions, which stand together on a page between equal spaces.
    pub(in crate::layout) fn place_figure(&mut self, figure: &Figure) -> FigurePlaces {
        let Figure { before, after, .. } = figure;
        // An image can be as large as the room for the notes of a page, and another note can follow it.
        let is_in_notes = self.note_room.is_some();
        let is_last = figure.is_last && !is_in_notes;
        let (along, across) = self.extent_of_image(figure.size, is_last || is_in_notes);
        let (along, across) = (along * figure.scale, across * figure.scale);
        let side_before = self.side_before(before);
        let side_after = self.side_after(after);

        self.take_left_after();
        let (extent_before, extent_after) = (side_before.extent(), side_after.extent());
        let extent = extent_before + across + extent_after;
        // The space beside the first line separates it from what is before the figure.
        let first = before.first();
        let space_before = first.map_or(0.0, |line| self.space_beside(line));
        let start = self.take_region(extent, space_before, figure.is_before_image, is_last);
        let start = start + extent_before;
        let page = self.page();
        let place = |line: &CaptionLine, center: f32| LinePlace {
            page,
            distance: center - self.metrics.annotation_band - line.metrics.character_band / 2.0,
        };
        let centers = side_before.centers.iter().rev();
        let lines_before = before.iter().zip(centers);
        let lines_after = after.iter().zip(&side_after.centers);
        let places = FigurePlaces {
            before: lines_before
                .map(|(line, center)| place(line, start - center))
                .collect(),
            page,
            image: self.rect_of_image((along, across), start),
            after: lines_after
                .map(|(line, center)| place(line, start + across + center))
                .collect(),
        };
        if let Some(last) = after.last() {
            self.left_after = last.spaces_after;
        }
        places
    }

    /// Returns the lines of the captions `before` and `after` an image of `size` that a page holds beside
    /// it. The image is not less than half as large as without them. The other lines are on the pages
    /// before and after it.
    ///
    /// The lines after the image are the first to leave it, and those that are farther from it leave
    /// it before the others.
    pub(in crate::layout) fn lines_together(
        &self,
        size: Option<Size>,
        before: &[CaptionLine],
        after: &[CaptionLine],
    ) -> Together {
        let (count_before, count_after) = (before.len(), after.len());
        let whole = |scale| Together {
            before: count_before,
            after: count_after,
            scale,
        };
        let Some(per_page) = self.places_of_page() else {
            return whole(1.0);
        };
        if count_before + count_after == 0 {
            return whole(1.0);
        }
        let is_last = self.note_room.is_some();
        let (_, across) = self.extent_of_image(size, is_last);
        let (side_before, side_after) = (self.side_before(before), self.side_after(after));
        let page = self.region_end_on(self.per_whole_page, per_page, is_last);
        let room = |lines_before: usize, lines_after: usize| {
            let first = before[count_before - lines_before..].first();
            let space_before = first.map_or(0.0, |line| self.space_beside(line));
            let start = self.first_region_start(space_before);
            page - start - side_before.extents[lines_before] - side_after.extents[lines_after]
        };
        let least = LEAST_SCALE * across - self.tolerance();
        let room_of_all = room(count_before, count_after);
        if room_of_all >= least && room_of_all > 0.0 {
            return whole((room_of_all / across).min(1.0));
        }

        let with_all_before = (0..count_after).rev().map(|after| (count_before, after));
        let with_some_before = (0..count_before).rev().map(|before| (before, 0));
        let with_none_before = (1..=count_after).rev().map(|after| (0, after));
        let parts = with_all_before
            .chain(with_some_before)
            .chain(with_none_before)
            .filter(|&(before, after)| before + after > 0);
        let nearest = parts
            .into_iter()
            .find(|&(before, after)| room(before, after) >= least);
        match nearest {
            Some((before, after)) => Together {
                before,
                after,
                scale: LEAST_SCALE,
            },
            None => Together {
                before: 0,
                after: 0,
                scale: 1.0,
            },
        }
    }

    pub(super) fn side_before(&self, lines: &[CaptionLine]) -> Side {
        let mut side = Side {
            centers: Vec::with_capacity(lines.len()),
            extents: vec![0.0],
        };
        let mut next: Option<&CaptionLine> = None;
        for line in lines.iter().rev() {
            let center = match (next, side.centers.last()) {
                (Some(next), Some(center)) => center + self.between_centers(line, next),
                _ => {
                    self.space_beside(line)
                        + self.extent_of_spaces(line.spaces_after)
                        + line.reach.characters
                }
            };
            side.centers.push(center);
            let space = self.space_beside(line) + self.extent_of_spaces(line.spaces_before);
            side.extents.push(center + line.reach.characters + space);
            next = Some(line);
        }
        side
    }

    pub(super) fn side_after(&self, lines: &[CaptionLine]) -> Side {
        let mut side = Side {
            centers: Vec::with_capacity(lines.len()),
            extents: vec![0.0],
        };
        let mut previous: Option<&CaptionLine> = None;
        for line in lines {
            let center = match (previous, side.centers.last()) {
                (Some(previous), Some(center)) => center + self.between_centers(previous, line),
                _ => {
                    self.space_beside(line)
                        + self.extent_of_spaces(line.spaces_before)
                        + line.reach.characters
                }
            };
            side.centers.push(center);
            side.extents.push(center + line.reach.characters);
            previous = Some(line);
        }
        side
    }

    pub(super) fn extent_of_spaces(&self, count: usize) -> f32 {
        count as f32 * self.metrics.line_height
    }

    /// Returns the space between the characters of `line` and what is beside its captions. It is the
    /// one between two lines of the body, or more where the annotations of `line` need it.
    pub(super) fn space_beside(&self, line: &CaptionLine) -> f32 {
        (self.metrics.line_height - self.metrics.character_band)
            .max(line.metrics.annotation_band)
            .max(line.reach.overhang())
    }

    /// Returns the distance between the centers of two lines that follow each other on a page.
    fn between_centers(&self, before: &CaptionLine, after: &CaptionLine) -> f32 {
        let line = |line: &CaptionLine, first: f32| LineOnPage {
            metrics: line.metrics,
            reach: line.reach,
            distance: Distance::Row { first, index: 0 },
        };
        let first = line(before, 0.0);
        let spaces = before.spaces_after.saturating_add(after.spaces_before);
        let distance = self.distance_after(&first, &after.metrics) + self.extent_of_spaces(spaces);
        let second = line(after, distance);
        let between = second.center(&self.metrics) - first.center(&self.metrics);
        least_between_centers(before.reach, after.reach).map_or(between, |least| least.max(between))
    }
}
