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

/// An image that needs places together with its captions.
#[derive(Debug, Clone, Default)]
pub(in crate::layout) struct Figure {
    pub(in crate::layout) size: Option<Size>,
    /// The lines of the captions before the image.
    pub(in crate::layout) before: Vec<CaptionLine>,
    /// The lines of the captions after the image.
    pub(in crate::layout) after: Vec<CaptionLine>,
    /// Whether another figure follows directly.
    pub(in crate::layout) is_before_figure: bool,
    /// Whether neither a line nor an image follows.
    pub(in crate::layout) is_last: bool,
}

/// Where the parts of a [`Figure`] stand.
#[derive(Debug, Clone, PartialEq)]
pub(in crate::layout) struct FigurePlaces {
    pub(in crate::layout) before: Vec<LinePlace>,
    pub(in crate::layout) image_page: usize,
    pub(in crate::layout) image: Rect,
    pub(in crate::layout) after: Vec<LinePlace>,
}

/// The lines on one side of an image, counted from the image.
struct Side {
    /// The distance from the image to the center of each line.
    centers: Vec<f32>,
    /// The extent beside the image that the first lines need, for each number of them.
    extents: Vec<f32>,
}

/// The part of a figure that stands together.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Together {
    /// The number of lines before the image.
    before: usize,
    /// The number of lines after the image.
    after: usize,
    /// The size of the image as a part of that without captions.
    scale: f32,
}

impl Places {
    /// Takes places for an image and its captions, which stand together between equal spaces if a
    /// page holds the captions beside an image of half the size. Otherwise, the lines that are
    /// farther from the image are on the pages before and after it.
    pub(in crate::layout) fn place_figure(&mut self, figure: &Figure) -> FigurePlaces {
        let (along, across) = self.extent_of_image(figure.size, figure.is_last);
        let side_before = self.side_before(&figure.before);
        let side_after = self.side_after(&figure.after);
        let Together {
            before,
            after,
            scale,
        } = self.lines_together(across, &side_before, &side_after);
        let (along, across) = (along * scale, across * scale);
        let has_captions = before + after > 0;
        let (loose_before, near_before) = figure.before.split_at(figure.before.len() - before);
        let (near_after, loose_after) = figure.after.split_at(after);

        let mut lines_before = self.take_caption_lines(loose_before);
        if has_captions && !loose_before.is_empty() {
            self.end_page();
        }

        self.take_left_after();
        let extent = side_before.extents[before] + across + side_after.extents[after];
        let is_before_line = !figure.is_before_figure || !loose_after.is_empty();
        // The space beside the first line separates it from what is before the figure.
        let space_before = is_before_line.then(|| {
            let first = near_before.first();
            first.map_or(0.0, |line| self.space_beside(line))
        });
        let start = self.take_region(extent, space_before, figure.is_last);
        let start = start + side_before.extents[before];
        let image_page = self.page();
        let place = |line: &CaptionLine, center: f32| LinePlace {
            page: image_page,
            distance: center - self.metrics.annotation_band - line.metrics.character_band / 2.0,
        };
        let centers = side_before.centers[..before].iter().rev();
        let near_lines = near_before.iter().zip(centers);
        lines_before.extend(near_lines.map(|(line, center)| place(line, start - center)));
        let near_lines = near_after.iter().zip(&side_after.centers);
        let mut lines_after: Vec<_> = near_lines
            .map(|(line, center)| place(line, start + across + center))
            .collect();

        if let Some(last) = near_after.last() {
            self.left_after = last.spaces_after;
        }
        if has_captions && !loose_after.is_empty() {
            self.end_page();
        }
        lines_after.extend(self.take_caption_lines(loose_after));

        FigurePlaces {
            before: lines_before,
            image_page,
            image: self.rect_of_image((along, across), start),
            after: lines_after,
        }
    }

    /// Takes the places of `lines` as those of other paragraphs.
    fn take_caption_lines(&mut self, lines: &[CaptionLine]) -> Vec<LinePlace> {
        let mut places = Vec::with_capacity(lines.len());
        for line in lines {
            self.left_before = line.spaces_before;
            let distance = self.take_line(line.metrics, line.reach);
            self.left_after = line.spaces_after;
            places.push(LinePlace {
                page: self.page(),
                distance,
            });
        }
        places
    }

    /// Returns the lines that a page holds beside an image with the extent `across`.
    ///
    /// The lines after the image are the first to leave it, and those that are farther from it leave
    /// it before the others.
    fn lines_together(&self, across: f32, before: &Side, after: &Side) -> Together {
        let (count_before, count_after) = (before.centers.len(), after.centers.len());
        let whole = |scale| Together {
            before: count_before,
            after: count_after,
            scale,
        };
        let Some(per_page) = self.per_page else {
            return whole(1.0);
        };
        if count_before + count_after == 0 {
            return whole(1.0);
        }
        let page = self.region_end(per_page, false);
        let room = |lines_before: usize, lines_after: usize| {
            page - before.extents[lines_before] - after.extents[lines_after]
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

    fn side_before(&self, lines: &[CaptionLine]) -> Side {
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

    fn side_after(&self, lines: &[CaptionLine]) -> Side {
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

    fn extent_of_spaces(&self, count: usize) -> f32 {
        count as f32 * self.metrics.line_height
    }

    /// Returns the space between the characters of `line` and what is beside its captions. It is the
    /// one between two lines of the body, or more where the annotations of `line` need it.
    fn space_beside(&self, line: &CaptionLine) -> f32 {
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
