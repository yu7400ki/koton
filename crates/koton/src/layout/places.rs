//! The places of the lines and the images on pages or on a continuous surface.
//!
//! The lines of the body stand at places that are one line height apart. An image takes one or more of
//! them, and the space around a paragraph one for each empty line. The lines of a paragraph with
//! another font size or line height stand between the places, and the body after it is at a place
//! again. A paragraph can also take the places of a number of lines of the body and stand in the middle
//! of them.

mod columns;
mod cut_in;
mod figure;
mod notes;
mod table;

pub(super) use self::cut_in::{Area, LineBeside};
pub(super) use self::figure::{CaptionLine, Figure, FigurePlaces, Together};
use super::table::TableStack;
use crate::document::ParagraphFormat;
use crate::geometry::{Rect, Size};
use crate::options::{Frame, Metrics, WritingMode};
use crate::typeset::LineReach;

/// The part of an em of the body by which characters can overlap unnoticed.
const TOLERANCE: f32 = 0.01;

/// The rounding error of a distance as a part of it, which an image can be larger than its places by.
const ROUNDING: f32 = 4.0 * f32::EPSILON;

/// The extent of an image on a continuous surface across the lines, as a multiple of the length
/// of the lines, up to which the image is not scaled down.
const CONTINUOUS_IMAGE_LIMIT: f32 = 3.0;

/// Where a line stands.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct LinePlace {
    pub(super) page: usize,
    /// The distance across the lines from the first place of the page.
    pub(super) distance: f32,
}

/// A line that needs a place.
#[derive(Debug, Clone, Copy)]
pub(super) struct LineToPlace {
    pub(super) reach: LineReach,
    /// Whether the line is not the first one of the text between two line ends.
    pub(super) is_continued: bool,
}

/// The distance across the lines from the first place of a page.
#[derive(Debug, Clone, Copy)]
enum Distance {
    /// That of the place at this index.
    Place(usize),
    /// That of the line at `index` in a row of lines at the same distance from each other, the first
    /// of which is at `first`.
    Row { first: f32, index: usize },
}

/// A line with its place on a page.
#[derive(Debug, Clone, Copy)]
struct LineOnPage {
    metrics: Metrics,
    reach: LineReach,
    distance: Distance,
}

impl LineOnPage {
    /// Returns the distance from the first place of the page.
    fn distance(&self, body: &Metrics) -> f32 {
        match self.distance {
            Distance::Place(place) => place as f32 * body.line_height,
            Distance::Row { first, index } => first + index as f32 * self.metrics.line_height,
        }
    }

    /// Returns the distance from the first annotation band of the page to the end of the line.
    fn end(&self, body: &Metrics) -> f32 {
        let is_plain = self.reach.large == 0.0;
        match self.distance {
            Distance::Place(place) if is_plain => body.extent_of_places(place.saturating_add(1)),
            _ => self.center(body) + self.reach.characters,
        }
    }

    /// Returns the distance from the first annotation band of the page to the center of the line.
    fn center(&self, body: &Metrics) -> f32 {
        body.annotation_band + self.distance(body) + self.metrics.character_band / 2.0
    }
}

/// The lines of a paragraph one after another, without regard to what is around them.
struct Stack {
    /// The distances from the start of the characters of the first line to the center of each line.
    centers: Vec<f32>,
    /// The distance from the start of the characters of the first line to the end of the last one.
    extent: f32,
    /// How far the annotations of the first line are before its characters.
    overhang: f32,
    /// How far the first line and the last one reach.
    reaches: Option<(LineReach, LineReach)>,
}

impl Stack {
    /// Stacks lines that are `line_height` apart, or more where larger characters need it.
    fn new(line_height: f32, reaches: impl Iterator<Item = LineReach>) -> Self {
        Self::with_distances(reaches, |before, after| {
            let least = least_between_centers(before, after);
            least.map_or(line_height, |least| least.max(line_height))
        })
    }

    /// Stacks lines whose centers are `between_centers` apart.
    fn with_distances(
        reaches: impl Iterator<Item = LineReach>,
        between_centers: impl Fn(LineReach, LineReach) -> f32,
    ) -> Self {
        let mut stack = Self {
            centers: Vec::new(),
            extent: 0.0,
            overhang: 0.0,
            reaches: None,
        };
        let mut previous: Option<LineReach> = None;
        for reach in reaches {
            let center = match (previous, stack.centers.last()) {
                (Some(previous), Some(center)) => center + between_centers(previous, reach),
                _ => {
                    stack.overhang = reach.overhang();
                    reach.characters
                }
            };
            stack.centers.push(center);
            stack.extent = center + reach.characters;
            let first = stack.reaches.map_or(reach, |(first, _)| first);
            stack.reaches = Some((first, reach));
            previous = Some(reach);
        }
        stack
    }
}

/// Where lines end whose characters can be larger than the others of their paragraph, across the lines.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
struct LineEnds {
    /// The end of the characters and of the underlines below them.
    characters: f32,
    /// The end of the larger characters with the underline below them, or 0 without such characters.
    large: f32,
}

impl LineEnds {
    /// Returns the ends of a line whose center is at `center`.
    fn of_line(center: f32, reach: LineReach) -> Self {
        Self {
            characters: center + reach.characters.max(reach.underline),
            large: if reach.large > 0.0 {
                center + reach.large_end
            } else {
                0.0
            },
        }
    }

    fn max(self, other: Self) -> Self {
        Self {
            characters: self.characters.max(other.characters),
            large: self.large.max(other.large),
        }
    }

    /// Returns the least center of a line after the ends that reaches as far as `reach`, or `None` when
    /// neither it nor the lines have larger characters.
    fn least_center(self, reach: LineReach) -> Option<f32> {
        let of_line = (reach.large > 0.0).then_some(self.characters + reach.large);
        let of_ends =
            (self.large > 0.0).then_some(self.large + reach.characters.max(reach.annotations));
        of_line.into_iter().chain(of_ends).reduce(f32::max)
    }
}

/// The first line in some places.
#[derive(Debug, Clone, Copy)]
struct LineInPlaces {
    reach: LineReach,
    /// The distance from the start of the first place to the center of the line.
    center: f32,
}

/// Returns the least distance between the centers of two lines that follow each other without an
/// overlap, or `None` when neither has a character that is larger than the others of its paragraph.
fn least_between_centers(before: LineReach, after: LineReach) -> Option<f32> {
    let of_after =
        (after.large > 0.0).then(|| before.characters.max(before.underline) + after.large);
    let of_before =
        (before.large > 0.0).then(|| before.large_end + after.characters.max(after.annotations));
    of_after.into_iter().chain(of_before).reduce(f32::max)
}

/// The line before the notes of a page.
#[derive(Debug, Clone, Copy)]
pub(super) struct LineSpace {
    pub(super) thickness: f32,
    /// The least space between the line and the characters after it.
    pub(super) after: f32,
}

/// The part of a page that its notes can take.
#[derive(Debug, Clone, Copy)]
struct NoteRoom {
    /// The number of places in it, one at least.
    places: usize,
    /// The extent for an image.
    extent: f32,
}

/// Where the first line or image of a page starts, across the lines.
#[derive(Debug, Clone, Copy, Default)]
struct ContentStart {
    /// The start of the characters or the image, or of the empty places before them.
    distance: f32,
    /// How far the annotations are before it.
    overhang: f32,
}

/// Gives places to lines and images in the order of the text.
#[derive(Clone)]
pub(super) struct Places {
    frame: Frame,
    /// The measures of the lines of the body.
    metrics: Metrics,
    line_length: f32,
    /// The number of places on a page, or on the part of it that is not left empty. It is `None` on a
    /// continuous surface.
    per_page: Option<usize>,
    /// The number of places on a whole page, which limits the images.
    per_whole_page: Option<usize>,
    /// The room of a page for the notes at its end, whose places do not start another page. It is
    /// `None` for everything else.
    note_room: Option<NoteRoom>,
    /// The number of places on the current page before the first one where a line of the body can
    /// stand.
    taken: usize,
    /// The number of pages with a line or an image.
    page_count: usize,
    /// Whether the current page has a line or an image.
    has_content: bool,
    /// Where the lines and the images of the current page start.
    start: ContentStart,
    /// Where the last image or table of the current page ends with its captions, across the lines.
    end_of_block: f32,
    /// The last table of the current page, unless an image follows it.
    table: Option<TableStack>,
    /// The line before the next one, unless the start of a page, an image, or an empty place is
    /// there.
    previous: Option<LineOnPage>,
    /// Where the lines of the current page end that are in the middle of places or beside a heading.
    ends: LineEnds,
    /// The number of places to leave empty before the next line. All of them are on its page.
    left_before: usize,
    /// The number of places to leave empty after the last line, as far as its page has them.
    left_after: usize,
}

impl Places {
    pub(super) fn new(frame: Frame, metrics: Metrics, line_length: f32) -> Self {
        Self {
            frame,
            metrics,
            line_length,
            per_page: frame.places_per_page(&metrics),
            per_whole_page: frame.places_per_page(&metrics),
            note_room: None,
            taken: 0,
            page_count: 0,
            has_content: false,
            start: ContentStart::default(),
            end_of_block: 0.0,
            table: None,
            previous: None,
            ends: LineEnds::default(),
            left_before: 0,
            left_after: 0,
        }
    }

    /// Returns the number of places that are taken on the current page.
    pub(super) fn taken(&self) -> usize {
        self.taken
    }

    /// Returns the page of the line or the image that has the last taken place.
    pub(super) fn page(&self) -> usize {
        self.page_count.saturating_sub(1)
    }

    /// Lets the next line or image start a page, except on a continuous surface.
    pub(super) fn end_page(&mut self) {
        if self.per_page.is_some() {
            self.taken = 0;
            self.has_content = false;
            self.previous = None;
            self.ends = LineEnds::default();
            self.table = None;
            self.left_after = 0;
        }
    }

    /// Leaves `count` more places empty after the last line, as far as its page has them.
    pub(super) fn leave_empty(&mut self, count: usize) {
        if self.has_content {
            self.left_after = self.left_after.saturating_add(count);
        }
    }

    /// Leaves `count` places empty before the next line.
    fn leave_empty_before(&mut self, count: usize) {
        self.left_before = match self.note_room {
            Some(room) => count.min(room.places),
            None => count,
        };
    }

    /// Places the `lines` of a paragraph, which have `metrics`, with the empty lines of `format` around
    /// them.
    pub(super) fn place_paragraph(
        &mut self,
        format: &ParagraphFormat,
        metrics: Metrics,
        lines: impl Iterator<Item = LineToPlace> + Clone,
    ) -> Vec<LinePlace> {
        self.leave_empty_before(format.lines_before as usize);
        let in_span = format
            .line_span
            .and_then(|span| self.take_span(span, metrics, lines.clone()));
        let places = in_span.unwrap_or_else(|| {
            let places = lines.map(|line| {
                let distance = self.take_line(metrics, line.reach);
                LinePlace {
                    page: self.page(),
                    distance,
                }
            });
            places.collect()
        });
        self.left_after = format.lines_after as usize;
        places
    }

    /// Takes the places of `span` lines of the body, or of more if `lines` need them, and puts the
    /// lines in the middle. Returns `None` when a page does not hold the lines in this way.
    fn take_span(
        &mut self,
        span: u32,
        metrics: Metrics,
        lines: impl Iterator<Item = LineToPlace> + Clone,
    ) -> Option<Vec<LinePlace>> {
        let stack = Stack::new(metrics.line_height, lines.clone().map(|line| line.reach));
        let count = self.count_of_span(span, metrics, &stack, lines)?;
        Some(self.take_stack(count, metrics, &stack, None))
    }

    /// Returns whether a page holds `lines`, which have `metrics`, in the places of `span` lines of the body
    /// or more.
    pub(super) fn has_room_for_span(
        &self,
        span: u32,
        metrics: Metrics,
        lines: impl Iterator<Item = LineToPlace> + Clone,
    ) -> bool {
        let stack = Stack::new(metrics.line_height, lines.clone().map(|line| line.reach));
        self.count_of_span(span, metrics, &stack, lines).is_some()
    }

    /// Takes `count` places, which a page has, and puts the lines of `stack` in the middle. `beside` is
    /// the first line beside them, which does not overlap the line before the places either.
    fn take_stack(
        &mut self,
        count: usize,
        metrics: Metrics,
        stack: &Stack,
        beside: Option<LineInPlaces>,
    ) -> Vec<LinePlace> {
        let margin = (self.extent_of_span(count) - stack.extent) / 2.0;
        let of_stack = stack.reaches.map(|(reach, _)| LineInPlaces {
            reach,
            center: self.metrics.annotation_band + margin + reach.characters,
        });
        let before = std::mem::take(&mut self.left_before);
        let after = std::mem::take(&mut self.left_after);
        let places = of_stack
            .into_iter()
            .chain(beside)
            .map(|line| self.place_for(line));
        let mut first = places.fold(self.place_of_body(before.saturating_add(after)), usize::max);
        if let Some(per_page) = self.per_page
            && first.saturating_add(count) > per_page
        {
            self.end_page();
            first = before.min(per_page.saturating_sub(count));
        }
        self.start_content(ContentStart {
            distance: self.metrics.annotation_band
                + (first - before.min(first)) as f32 * self.metrics.line_height,
            overhang: (stack.overhang - margin).max(0.0),
        });
        self.taken = first.saturating_add(count);
        // What follows has the distance from the span that it has from a line of the body.
        self.previous = Some(LineOnPage {
            metrics: self.metrics,
            reach: self.plain_reach(),
            distance: Distance::Place(self.taken - 1),
        });
        let start = first as f32 * self.metrics.line_height + margin;
        if let (Some(center), Some((_, last))) = (stack.centers.last(), stack.reaches) {
            let center = self.metrics.annotation_band + start + center;
            self.ends = self.ends.max(LineEnds::of_line(center, last));
        }
        let page = self.page();
        let places = stack.centers.iter().map(|center| LinePlace {
            page,
            distance: start + center - metrics.character_band / 2.0,
        });
        places.collect()
    }

    /// Returns the first one of some places in which `line` does not overlap the previous line because of a
    /// character that is larger than the others of its paragraph.
    fn place_for(&self, line: LineInPlaces) -> usize {
        let least = self.least_center(line.reach);
        least.map_or(0, |least| self.place_from(least - line.center))
    }

    /// Returns the least center of a line that reaches as far as `reach` after the lines of the page, or
    /// `None` when neither it nor they have larger characters.
    fn least_center(&self, reach: LineReach) -> Option<f32> {
        let after_previous = self.previous.as_ref().and_then(|previous| {
            let between_centers = least_between_centers(previous.reach, reach)?;
            Some(previous.center(&self.metrics) + between_centers)
        });
        let after_ends = self.ends.least_center(reach);
        after_previous
            .into_iter()
            .chain(after_ends)
            .reduce(f32::max)
    }

    /// Returns the number of places for `lines`, which form `stack`: `span` or the least greater one
    /// that holds them, or `None` when that of a page does not.
    ///
    /// The space beside lines that continue others is as large as without the
    /// breaks between them, unless a page does not have it.
    fn count_of_span(
        &self,
        span: u32,
        metrics: Metrics,
        stack: &Stack,
        lines: impl Iterator<Item = LineToPlace>,
    ) -> Option<usize> {
        let needed = |stack: &Stack| self.needed_extent(stack);
        let count_for = |extent: f32| self.count_for(extent, span as usize);

        let mut whole_lines: Vec<LineReach> = Vec::new();
        for line in lines {
            match whole_lines.last_mut() {
                Some(whole) if line.is_continued => *whole = whole.union(line.reach),
                _ => whole_lines.push(line.reach),
            }
        }
        let count = if whole_lines.len() == stack.centers.len() {
            count_for(needed(stack))
        } else {
            let whole = Stack::new(metrics.line_height, whole_lines.into_iter());
            let margins = self.extent_of_span(count_for(needed(&whole))) - whole.extent;
            count_for(needed(stack).max(stack.extent + margins))
        };
        match self.per_whole_page {
            Some(per_page) if count > per_page => {
                let room = self.extent_of_span(per_page) + self.tolerance();
                (needed(stack) <= room).then_some(per_page)
            }
            _ => Some(count),
        }
    }

    /// Returns the extent of places that `stack` can stand in the middle of.
    ///
    /// The annotations of its first line reach over the start as far as those of the body reach
    /// between two lines.
    fn needed_extent(&self, stack: &Stack) -> f32 {
        let between_lines = self.metrics.line_height - self.metrics.character_band;
        let overhang_limit = between_lines.min(self.metrics.annotation_band).max(0.0);
        stack.extent + 2.0 * (stack.overhang - overhang_limit).max(0.0)
    }

    /// Returns the number of places with `extent`, `least` at least.
    fn count_for(&self, extent: f32, least: usize) -> usize {
        let rest = extent - self.metrics.character_band - self.tolerance();
        let more = (rest / self.metrics.line_height).ceil().max(0.0) as usize;
        more.saturating_add(1).max(least)
    }

    /// Returns the distance from the start of the characters of the first of `count` places to the end
    /// of those of the last one.
    fn extent_of_span(&self, count: usize) -> f32 {
        count.saturating_sub(1) as f32 * self.metrics.line_height + self.metrics.character_band
    }

    /// Returns how far a line of the body reaches that has neither larger characters nor annotations.
    fn plain_reach(&self) -> LineReach {
        LineReach::of_characters(self.metrics.character_band / 2.0)
    }

    /// Returns the extent of the lines and the images of the last page across the lines.
    pub(super) fn extent(&self) -> f32 {
        match &self.previous {
            Some(line) => line.end(&self.metrics),
            None if self.table.is_some() => self.end_of_block,
            None => self.metrics.extent_of_places(self.taken),
        }
    }

    /// Leaves the places after the last line empty.
    fn take_left_after(&mut self) {
        let count = std::mem::take(&mut self.left_after);
        if count > 0 {
            self.taken = self.place_after_space(count);
            self.previous = None;
        }
    }

    /// Returns the first place whose annotation band starts after `spaces` empty places and the
    /// characters of the previous line.
    fn place_after_space(&self, spaces: usize) -> usize {
        let place = self.place_of_body(spaces);
        let after_line = match &self.previous {
            Some(line) if !self.is_plain(line) => self.place_from(line.end(&self.metrics)),
            _ => 0,
        };
        place
            .max(after_line)
            .min(self.per_page.unwrap_or(usize::MAX))
    }

    /// Returns whether `line` is a line of the body without larger characters.
    fn is_plain(&self, line: &LineOnPage) -> bool {
        line.metrics == self.metrics && line.reach.large == 0.0
    }

    fn start_content(&mut self, start: ContentStart) {
        if !self.has_content {
            self.has_content = true;
            self.start = start;
            self.page_count += 1;
        }
    }

    /// Takes the place of the next line, which has `metrics` and reaches as far as `reach`. Returns
    /// its distance from the first place of the page.
    fn take_line(&mut self, metrics: Metrics, reach: LineReach) -> f32 {
        let before = std::mem::take(&mut self.left_before);
        let after = std::mem::take(&mut self.left_after);
        let mut line = self.next_line(metrics, reach, before.saturating_add(after));
        if self.has_content && !self.holds(&line) {
            self.end_page();
            line = self.next_line(metrics, reach, before);
        }
        if !self.holds(&line) {
            line = self.line_on_empty_page(metrics, reach, before);
        }
        let spaces_before = before as f32 * self.metrics.line_height;
        self.start_content(ContentStart {
            distance: line.center(&self.metrics) - reach.characters - spaces_before,
            overhang: reach.overhang(),
        });
        self.previous = Some(line);
        self.taken = self.place_of_body(0);
        line.distance(&self.metrics)
    }

    /// Returns the line after the present ones, without regard to the end of the page. `spaces` places
    /// are empty before it.
    fn next_line(&self, metrics: Metrics, reach: LineReach, spaces: usize) -> LineOnPage {
        let least = self.least_distance(&metrics, reach);
        let distance = if metrics == self.metrics {
            let place = self.place_after_line().saturating_add(spaces);
            Distance::Place(place.max(least.map_or(0, |least| self.place_from(least))))
        } else {
            let row = self.row_after_line(&metrics, spaces);
            let line = LineOnPage {
                metrics,
                reach,
                distance: row,
            };
            match least {
                Some(least) if least > line.distance(&self.metrics) + self.tolerance() => {
                    Distance::Row {
                        first: least,
                        index: 0,
                    }
                }
                _ => row,
            }
        };
        LineOnPage {
            metrics,
            reach,
            distance,
        }
    }

    /// Returns the first place where a line of the body without large characters and annotations can
    /// stand after `spaces` empty places.
    fn place_of_body(&self, spaces: usize) -> usize {
        let line = self.next_line(self.metrics, self.plain_reach(), spaces);
        let place = match line.distance {
            Distance::Place(place) => place,
            Distance::Row { first, .. } => self.place_from(first),
        };
        place.min(self.per_page.unwrap_or(usize::MAX))
    }

    /// Returns the first place whose space from the previous line is that of the body.
    fn place_after_line(&self) -> usize {
        match &self.previous {
            None => self.taken,
            Some(line) => match line.distance {
                Distance::Place(place) => place.saturating_add(1),
                Distance::Row { .. } => self.place_from(self.distance_after(line, &self.metrics)),
            },
        }
    }

    /// Returns the distance of a line with `metrics`, which are not those of the body, after `spaces`
    /// empty places.
    fn row_after_line(&self, metrics: &Metrics, spaces: usize) -> Distance {
        let spaces_extent = spaces as f32 * self.metrics.line_height;
        let first = match &self.previous {
            Some(line) => match line.distance {
                Distance::Row { first, index } if spaces == 0 && line.metrics == *metrics => {
                    let index = index + 1;
                    return Distance::Row { first, index };
                }
                _ => self.distance_after(line, metrics) + spaces_extent,
            },
            None => self.start_of_content(metrics) + spaces_extent,
        };
        Distance::Row { first, index: 0 }
    }

    /// Returns the distance of the first line with `metrics` after the start of the page, an image, or
    /// an empty place. The larger annotation band of the body and the line is before it.
    fn start_of_content(&self, metrics: &Metrics) -> f32 {
        let larger_band = (metrics.annotation_band - self.metrics.annotation_band).max(0.0);
        self.taken as f32 * self.metrics.line_height + larger_band
    }

    /// Returns the distance of a line with `metrics` that follows `line` without an empty place.
    fn distance_after(&self, line: &LineOnPage, metrics: &Metrics) -> f32 {
        let distance = line.distance(&self.metrics);
        if line.metrics == *metrics {
            return distance + metrics.line_height;
        }
        let space = self.metrics.line_height - self.metrics.character_band;
        distance + line.metrics.character_band + space.max(metrics.font_size / 2.0)
    }

    /// Returns the least distance at which the line does not overlap the previous one because of a
    /// character that is larger than the others of its paragraph, or `None` without such a character.
    fn least_distance(&self, metrics: &Metrics, reach: LineReach) -> Option<f32> {
        let to_center = self.metrics.annotation_band + metrics.character_band / 2.0;
        let after_lines = self.least_center(reach);
        let after_start = (self.previous.is_none() && reach.large > 0.0)
            .then_some(self.taken as f32 * self.metrics.line_height + reach.large);
        let least = after_lines
            .into_iter()
            .chain(after_start)
            .reduce(f32::max)?;
        Some(least - to_center)
    }

    /// Returns the first place that is at `distance` or after it.
    fn place_from(&self, distance: f32) -> usize {
        ((distance - self.tolerance()) / self.metrics.line_height)
            .ceil()
            .max(0.0) as usize
    }

    fn tolerance(&self) -> f32 {
        TOLERANCE * self.metrics.font_size
    }

    /// Returns whether `line` ends before the characters of the last place of the page do.
    fn holds(&self, line: &LineOnPage) -> bool {
        let Some(per_page) = self.per_page else {
            return true;
        };
        let is_plain = line.reach.large == 0.0;
        match line.distance {
            Distance::Place(place) if is_plain || place >= per_page => place < per_page,
            _ => {
                let end = self.metrics.extent_of_places(per_page);
                line.end(&self.metrics) <= end + self.tolerance()
            }
        }
    }

    /// Returns a line on an empty page that is too small for the line after `spaces` empty places.
    /// There are as many empty places as the page has room for.
    fn line_on_empty_page(&self, metrics: Metrics, reach: LineReach, spaces: usize) -> LineOnPage {
        let per_page = self.per_whole_page.unwrap_or(usize::MAX);
        let line_height = self.metrics.line_height;
        let to_center = self.metrics.annotation_band + metrics.character_band / 2.0;
        let greatest = self.metrics.extent_of_places(per_page) - to_center - reach.characters
            + self.tolerance();
        let start = self.start_of_content(&metrics);
        let start = self
            .least_distance(&metrics, reach)
            .map_or(start, |least| least.max(start));
        let distance = if metrics == self.metrics {
            let last = if reach.large > 0.0 {
                (greatest / line_height).floor()
            } else {
                f32::INFINITY
            };
            let first = self.place_from(start);
            let last = (last as usize).min(per_page.saturating_sub(1));
            if last >= first && greatest >= 0.0 {
                Distance::Place(spaces.clamp(first, last))
            } else {
                Distance::Row {
                    first: start,
                    index: 0,
                }
            }
        } else {
            let room = ((greatest - start) / line_height).floor().max(0.0);
            Distance::Row {
                first: start + room.min(spaces as f32) * line_height,
                index: 0,
            }
        };
        LineOnPage {
            metrics,
            reach,
            distance,
        }
    }

    /// Returns the number of places on a page that has nothing else, or `None` on a continuous surface.
    fn places_of_page(&self) -> Option<usize> {
        let room = self.note_room.map(|room| room.places);
        self.per_whole_page.or(room)
    }

    /// Returns the lengths of an image of `size` along and across the lines. A line and a page hold
    /// it. `is_last` states whether neither a line nor an image follows the image.
    fn extent_of_image(&self, size: Option<Size>, is_last: bool) -> (f32, f32) {
        let mode = self.frame.writing_mode();
        let line_length = self.line_length;
        let limit = match self.places_of_page() {
            Some(count) => {
                self.region_end_on(self.per_whole_page, count, is_last)
                    - self.first_region_start(0.0)
            }
            None => CONTINUOUS_IMAGE_LIMIT * line_length,
        };
        match size {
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
            None if self.places_of_page().is_some() => (line_length, limit),
            None => (line_length, line_length),
        }
    }

    /// Takes the least number of places that hold something with the extent `across`, all of them on
    /// one page. Returns the start of it across the lines.
    ///
    /// The spaces before and after it are equal as far as the places have room. The first
    /// `space_before` of the extent is a part of the space before it, and the annotation band of the
    /// place that follows on the page is a part of the space after it. Before another image, which can
    /// start in the annotation band, the extent is in the middle of its places.
    fn take_region(
        &mut self,
        across: f32,
        space_before: f32,
        is_before_image: bool,
        is_last: bool,
    ) -> f32 {
        let count = self
            .places_for(across, space_before, is_last)
            .unwrap_or_else(|| {
                self.end_page();
                let whole_page = self.per_page.unwrap_or(1);
                self.places_for(across, space_before, is_last)
                    .unwrap_or(whole_page)
            });
        let start = self.region_start(space_before);
        self.taken = self.taken.saturating_add(count);
        self.previous = None;
        self.table = None;
        let room = (self.region_end(self.taken, is_last) - start - across).max(0.0);
        let shift = if is_before_image || self.ends_with_characters(self.taken, is_last) {
            room / 2.0
        } else {
            let between_characters = room + self.metrics.annotation_band - space_before;
            (between_characters / 2.0).min(room).max(0.0)
        };
        self.start_content(ContentStart {
            distance: start + shift,
            overhang: 0.0,
        });
        self.end_of_block = start + shift + across;
        start + shift
    }

    /// Returns the rectangle of an image in the middle of the line. It has the lengths `along` and
    /// `across` the lines, and starts at `from` across them.
    fn rect_of_image(&self, (along, across): (f32, f32), from: f32) -> Rect {
        let margin = (self.line_length - along) / 2.0;
        self.rect((margin, margin + along), from, across)
    }

    /// Returns the rectangle on a page between the distances `along` the lines from their start that
    /// starts at `from` across them and has the extent `across`.
    fn rect(&self, along: (f32, f32), from: f32, across: f32) -> Rect {
        let mode = self.frame.writing_mode();
        let sides = match mode {
            WritingMode::HorizontalTb => (from, from + across),
            WritingMode::VerticalRl => {
                let right = self.frame.extent_across(&self.metrics, 0.0) - from;
                (right - across, right)
            }
        };
        Rect::from_sides(mode, along, sides)
    }

    /// Returns the least number of places from the next one that hold something with the extent
    /// `across`, which starts with `space_before`, or `None` when the rest of the page does not hold it.
    fn places_for(&self, across: f32, space_before: f32, is_last: bool) -> Option<usize> {
        let first = self.taken;
        let start = self.region_start(space_before);
        let holds = |count: &usize| {
            let end = self.region_end(first.saturating_add(*count), is_last);
            across <= end - start + ROUNDING * end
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
                let rest = per_page.saturating_sub(first);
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

    /// Returns where something with an image that starts with `space_before` can start at the next place,
    /// across the lines.
    fn region_start(&self, space_before: f32) -> f32 {
        match &self.previous {
            Some(line) => {
                let end_of_underline = line.center(&self.metrics) + line.reach.underline;
                line.end(&self.metrics).max(end_of_underline)
            }
            None => {
                let start = self.taken as f32 * self.metrics.line_height;
                start.max(self.first_region_start(space_before))
            }
        }
    }

    /// Returns [`Places::region_start`] at the start of a page. What follows the space starts where the
    /// characters of the first line do, or before that on a page that is smaller than a line. In the
    /// notes of a page, it starts with the annotation band, whose place is that of the space after the
    /// line before them.
    fn first_region_start(&self, space_before: f32) -> f32 {
        if self.note_room.is_some() {
            return 0.0;
        }
        let page_extent = self.frame.extent_across(&self.metrics, f32::INFINITY);
        let band = self.metrics.annotation_band;
        (band.min(page_extent - self.metrics.character_band) - space_before).max(0.0)
    }

    /// Returns whether the region of an image before the place at `next` ends with the characters of its
    /// last place, because no other place follows.
    fn ends_with_characters(&self, next: usize, is_last: bool) -> bool {
        self.per_page.map_or(is_last, |per_page| next >= per_page)
    }

    /// Returns where an image before the place at `next` has to end, across the lines.
    ///
    /// It is where the annotations of that place start, or where the characters of the last
    /// place end.
    fn region_end(&self, next: usize, is_last: bool) -> f32 {
        self.region_end_on(self.per_page, next, is_last)
    }

    /// Returns [`Places::region_end`] on a page with `per_page` places.
    fn region_end_on(&self, per_page: Option<usize>, next: usize, is_last: bool) -> f32 {
        let ends_with_characters = per_page.map_or(is_last, |per_page| next >= per_page);
        if !ends_with_characters {
            return next as f32 * self.metrics.line_height;
        }
        match per_page {
            Some(per_page) => {
                let page_extent = self.frame.extent_across(&self.metrics, 0.0);
                self.metrics.extent_of_places(per_page).min(page_extent)
            }
            None => {
                let end = self.metrics.extent_of_places(next);
                self.note_room.map_or(end, |room| end.min(room.extent))
            }
        }
    }
}

#[cfg(test)]
mod tests;
