use crate::document::ParagraphFormat;
use crate::font::Font;
use crate::font_set::FontSet;
use crate::geometry::Size;
use crate::layout::LayoutError;
use crate::typeset::{Alignment, Justification, Measure, whole_ems};

/// The direction of the lines.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum WritingMode {
    /// Horizontal lines from top to bottom.
    HorizontalTb,
    /// Vertical lines from right to left.
    VerticalRl,
}

/// The size and the distance of the lines, and how they fill their length.
#[derive(Debug, Clone, PartialEq)]
pub struct LayoutOptions {
    font_size: f32,
    line_height: Option<f32>,
    alignment: TextAlignment,
    line_adjustment: LineAdjustment,
    hanging_punctuation: bool,
    note_placement: NotePlacement,
    note_scale: f32,
    note_indent: Option<f32>,
}

/// The default line height as a multiple of the font size.
const LINE_HEIGHT_RATIO: f32 = 1.7;

/// The default font size of the notes as a multiple of that of the body.
const NOTE_SCALE: f32 = 0.8;

/// The default indent of the notes as a multiple of the font size of the body. Those at the ends of the
/// pages have none.
const NOTE_INDENT: f32 = 2.0;

impl LayoutOptions {
    /// Makes options with a line height of 1.7 times `font_size`, and with lines that end at the
    /// same place.
    #[must_use]
    pub fn new(font_size: f32) -> Self {
        Self {
            font_size,
            line_height: None,
            alignment: TextAlignment::default(),
            line_adjustment: LineAdjustment::default(),
            hanging_punctuation: true,
            note_placement: NotePlacement::default(),
            note_scale: NOTE_SCALE,
            note_indent: None,
        }
    }

    /// Sets the distance between the starts of two lines in layout units, like the font size. One that is
    /// less than the font size is an error of the layout.
    #[must_use]
    pub fn with_line_height(mut self, line_height: f32) -> Self {
        self.line_height = Some(line_height);
        self
    }

    /// Sets where the lines end.
    #[must_use]
    pub fn with_alignment(mut self, alignment: TextAlignment) -> Self {
        self.alignment = alignment;
        self
    }

    /// Sets how the lines of [`TextAlignment::Justify`] reach their end.
    #[must_use]
    pub fn with_line_adjustment(mut self, adjustment: LineAdjustment) -> Self {
        self.line_adjustment = adjustment;
        self
    }

    /// Sets whether a comma or a full stop may stand beyond the end of a line of
    /// [`TextAlignment::Justify`]. By default, it may. None does when these options have another
    /// alignment, not even in a paragraph that is justified.
    #[must_use]
    pub fn with_hanging_punctuation(mut self, hangs: bool) -> Self {
        self.hanging_punctuation = hangs;
        self
    }

    /// Sets where the notes stand.
    #[must_use]
    pub fn with_note_placement(mut self, placement: NotePlacement) -> Self {
        self.note_placement = placement;
        self
    }

    /// Sets the font size of the notes among the body as a multiple of that of the body. The default
    /// is 0.8.
    #[must_use]
    pub fn with_note_scale(mut self, scale: f32) -> Self {
        self.note_scale = scale;
        self
    }

    /// Sets the space before every line of the notes among the body as a multiple of the font size of
    /// the body. The default is 0 for [`NotePlacement::PageEnd`] and 2 for the others.
    #[must_use]
    pub fn with_note_indent(mut self, indent: f32) -> Self {
        self.note_indent = Some(indent);
        self
    }

    /// Returns the length of one em.
    #[must_use]
    pub fn font_size(&self) -> f32 {
        self.font_size
    }

    /// Returns the distance between the starts of two lines.
    #[must_use]
    pub fn line_height(&self) -> f32 {
        self.line_height
            .unwrap_or(self.font_size * LINE_HEIGHT_RATIO)
    }

    /// Returns where the lines end.
    #[must_use]
    pub fn alignment(&self) -> TextAlignment {
        self.alignment
    }

    /// Returns how the lines of [`TextAlignment::Justify`] reach their end.
    #[must_use]
    pub fn line_adjustment(&self) -> LineAdjustment {
        self.line_adjustment
    }

    /// Returns whether a comma or a full stop may stand beyond the end of a line.
    #[must_use]
    pub fn hanging_punctuation(&self) -> bool {
        self.hanging_punctuation
    }

    /// Returns where the notes stand.
    #[must_use]
    pub fn note_placement(&self) -> NotePlacement {
        self.note_placement
    }

    /// Returns the font size of the notes among the body as a multiple of that of the body.
    #[must_use]
    pub fn note_scale(&self) -> f32 {
        self.note_scale
    }

    /// Returns the space before every line of the notes among the body.
    #[must_use]
    pub fn note_indent(&self) -> f32 {
        self.note_indent.unwrap_or(match self.note_placement {
            NotePlacement::PageEnd => 0.0,
            NotePlacement::End | NotePlacement::AfterParagraph | NotePlacement::Hidden => {
                NOTE_INDENT
            }
        })
    }

    /// Returns an error when the font size or the indent of the notes is out of range.
    pub(crate) fn validate_notes(&self) -> Result<(), LayoutError> {
        validate_length("note_scale", self.note_scale)?;
        validate_space("note_indent", self.note_indent())
    }

    /// Returns where lines with `room` end in a paragraph with its own alignment `of_paragraph`.
    pub(crate) fn line_alignment(
        &self,
        of_paragraph: Option<TextAlignment>,
        room: LineRoom,
    ) -> Alignment {
        match of_paragraph.unwrap_or(self.alignment) {
            TextAlignment::Justify => Alignment::Justify(Justification {
                adjustment: self.line_adjustment,
                hangs: room.hanging > 0.0,
            }),
            TextAlignment::Start => Alignment::Start,
            TextAlignment::Center => Alignment::Center,
            TextAlignment::End => Alignment::End,
        }
    }

    /// Returns the length that a comma or a full stop needs beyond the end of a line.
    fn hanging_extent(&self) -> f32 {
        if self.alignment == TextAlignment::Justify && self.hanging_punctuation {
            self.font_size / 2.0
        } else {
            0.0
        }
    }
}

/// Where the notes of a document stand.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum NotePlacement {
    /// After the body.
    #[default]
    End,
    /// After the paragraph with the first mark of the note. The notes without a mark are after the body.
    AfterParagraph,
    /// At the end of the page with the first mark of the note, below a line: at the bottom of
    /// horizontal text, and at the left of vertical text. The lines that do not fit are on the pages
    /// that follow. The notes without a mark are after the body, and so are all in a continuous frame.
    ///
    /// On a page with columns, the note is at the end of the column with the mark, and the note of a mark in
    /// a block across all columns is in the first column after the block.
    PageEnd,
    /// Nowhere in the layout. [`Layout::of_note`](crate::Layout::of_note) lays a note out alone.
    Hidden,
}

/// Where the lines of a paragraph end.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum TextAlignment {
    /// At the same place, except the last line of each paragraph.
    #[default]
    Justify,
    /// Wherever the characters end that have their natural spaces.
    Start,
    /// As far from the end as the line starts from the start. The characters have their natural
    /// spaces.
    Center,
    /// At the same place. The characters have their natural spaces, and a line starts wherever they
    /// start.
    End,
}

/// How a line changes the spaces between its characters to reach its end.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum LineAdjustment {
    /// The spaces shrink or grow, whichever changes them less. The spaces of punctuation stay more
    /// even.
    #[default]
    LeastChange,
    /// The spaces shrink when that is enough, and grow only when it is not. More characters keep
    /// their natural distance.
    ShrinkFirst,
}

/// The area to set text in.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Frame {
    kind: FrameKind,
    column_count: u32,
    /// The space between two columns as a multiple of the font size.
    column_gap: f32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum FrameKind {
    Page {
        mode: WritingMode,
        width: f32,
        height: f32,
    },
    Grid {
        mode: WritingMode,
        characters: u32,
        lines: u32,
    },
    Continuous {
        line_length: f32,
    },
}

impl Frame {
    /// Pages of `width` by `height` that hold as many lines and characters as fit. When punctuation
    /// may hang, as by default, the last half of an em of the length of the lines is the place for it,
    /// so that a length of 20 em has lines of 19 characters.
    ///
    /// A page has the lines of the largest [`Frame::grid`] that fits it. The square frames of the Japanese
    /// characters of the last line are on the page. The parts of Latin letters below their baseline, such as
    /// that of `g`, can stand beyond its edge: at the bottom in horizontal lines, and at the left in vertical
    /// ones, by about 0.15 em in usual fonts. Draw into the margin around the page, without a clip at its
    /// size, to keep them whole.
    #[must_use]
    pub fn page(mode: WritingMode, width: f32, height: f32) -> Self {
        Self::of_kind(FrameKind::Page {
            mode,
            width,
            height,
        })
    }

    /// Pages of exactly `lines` lines of `characters` full-width characters. The Latin letters of the last
    /// line can stand beyond the edge of the page as in [`Frame::page`].
    #[must_use]
    pub fn grid(mode: WritingMode, characters: u32, lines: u32) -> Self {
        Self::of_kind(FrameKind::Grid {
            mode,
            characters,
            lines,
        })
    }

    /// One surface of horizontal lines of `line_length`. When punctuation may hang, as by default, the
    /// last half of an em is the place for it, so that a length of 20 em has lines of 19 characters.
    #[must_use]
    pub fn continuous(line_length: f32) -> Self {
        Self::of_kind(FrameKind::Continuous { line_length })
    }

    fn of_kind(kind: FrameKind) -> Self {
        Self {
            kind,
            column_count: 1,
            column_gap: 0.0,
        }
    }

    /// Divides each page into `count` columns with `gap` between them. The characters of [`Frame::grid`]
    /// are then those of a column. A continuous frame stays the same.
    ///
    /// `gap` is a multiple of the font size of the options, and not a length like those of
    /// [`Frame::page`]. A page of that kind has fewer columns when `count` of them would not hold a character
    /// each, besides the place for punctuation that hangs.
    #[must_use]
    pub fn with_columns(self, count: u32, gap: f32) -> Self {
        if self.is_continuous() {
            return self;
        }
        Self {
            column_count: count,
            column_gap: gap,
            ..self
        }
    }

    /// Returns the direction of the lines.
    #[must_use]
    pub fn writing_mode(&self) -> WritingMode {
        match self.kind {
            FrameKind::Page { mode, .. } | FrameKind::Grid { mode, .. } => mode,
            FrameKind::Continuous { .. } => WritingMode::HorizontalTb,
        }
    }

    pub(crate) fn is_continuous(&self) -> bool {
        matches!(self.kind, FrameKind::Continuous { .. })
    }

    pub(crate) fn validate(&self) -> Result<(), LayoutError> {
        validate_count("count", self.column_count)?;
        validate_space("gap", self.column_gap)?;
        match self.kind {
            FrameKind::Page { width, height, .. } => {
                validate_length("width", width)?;
                validate_length("height", height)
            }
            FrameKind::Grid {
                characters, lines, ..
            } => {
                validate_count("characters", characters)?;
                validate_count("lines", lines)
            }
            FrameKind::Continuous { line_length } => validate_length("line_length", line_length),
        }
    }

    /// Returns the columns of a page of a layout with `options`.
    ///
    /// A page has fewer columns if they would not hold a character each. Marks do not hang when the space
    /// between two columns is less than they need.
    pub(crate) fn columns(&self, options: &LayoutOptions) -> ColumnRoom {
        let font_size = options.font_size();
        let count = self.column_count as usize;
        let room = self.line_room(font_size, options.hanging_extent());
        let single = ColumnRoom {
            count: 1,
            gap: self.column_gap * font_size,
            line: room,
            page: room,
        };
        if count == 1 {
            return single;
        }
        let mut columns = single;
        if columns.gap < options.hanging_extent() {
            columns.page = self.line_room(font_size, 0.0);
        }
        let LineRoom { length, hanging } = columns.page;
        if let FrameKind::Grid { .. } = self.kind {
            columns.line = columns.page;
            columns.count = count;
            columns.page.length = length * count as f32 + columns.gap * (count - 1) as f32;
            return columns;
        }
        // More columns than these have less than a character each.
        let most = ((length + columns.gap) / (font_size + columns.gap)).ceil();
        let counts = (2..=count.min(most as usize)).rev();
        let length_for = |count: usize| (length - columns.gap * (count - 1) as f32) / count as f32;
        let mut counts = counts.filter(|&count| whole_ems(length_for(count), font_size) >= 1.0);
        let Some(count) = counts.next() else {
            return single;
        };
        columns.count = count;
        columns.line = LineRoom {
            length: length_for(count),
            hanging,
        };
        columns
    }

    /// Returns the room for a line, or for a line of a column of a grid. A mark needs `hanging` to hang.
    ///
    /// A page or a surface that would have no room for a character beside a hanging mark has no
    /// hanging marks.
    fn line_room(&self, font_size: f32, hanging: f32) -> LineRoom {
        let extent = match self.kind {
            FrameKind::Page {
                mode: WritingMode::HorizontalTb,
                width,
                ..
            } => width,
            FrameKind::Page {
                mode: WritingMode::VerticalRl,
                height,
                ..
            } => height,
            FrameKind::Grid { characters, .. } => {
                return LineRoom {
                    length: characters as f32 * font_size,
                    hanging,
                };
            }
            FrameKind::Continuous { line_length } => line_length,
        };
        if whole_ems(extent - hanging, font_size) < 1.0 {
            LineRoom {
                length: extent,
                hanging: 0.0,
            }
        } else {
            LineRoom {
                length: extent - hanging,
                hanging,
            }
        }
    }

    /// Returns the length that the characters of lines with `room` have to fit in.
    pub(crate) fn measure(&self, room: LineRoom, metrics: &Metrics) -> Measure {
        match self.kind {
            FrameKind::Grid { characters, .. } => {
                Measure::of_characters(characters, metrics.font_size)
            }
            FrameKind::Page { .. } | FrameKind::Continuous { .. } => {
                Measure::new(room.length, metrics.font_size)
            }
        }
    }

    /// Returns the largest font size of which a character fits a line of `measure`, and a line with
    /// its annotations fits a page.
    pub(crate) fn largest_size(&self, measure: Measure, metrics: &Metrics) -> f32 {
        let line = measure.length();
        match self.places_per_page(metrics) {
            Some(count) => {
                let lines = metrics.extent_of_places(count) / metrics.line_extent();
                line.min(lines * metrics.font_size)
            }
            None => line,
        }
    }

    /// Returns the number of places for lines on a page, or `None` for one page with all lines.
    ///
    /// A page has the most places that a grid of its size or a smaller one has, and one at least.
    pub(crate) fn places_per_page(&self, metrics: &Metrics) -> Option<usize> {
        let extent = match self.kind {
            FrameKind::Page {
                mode: WritingMode::HorizontalTb,
                height,
                ..
            } => height,
            FrameKind::Page {
                mode: WritingMode::VerticalRl,
                width,
                ..
            } => width,
            FrameKind::Grid { lines, .. } => return Some(lines as usize),
            FrameKind::Continuous { .. } => return None,
        };
        let after_first = (extent - metrics.line_extent()) / metrics.line_height;
        let count = (after_first.max(0.0) as usize).saturating_add(1);
        // The quotient can be rounded across a whole number.
        let is_held = |count: usize| metrics.extent_of_places(count) <= extent;
        Some(if is_held(count.saturating_add(1)) {
            count.saturating_add(1)
        } else if is_held(count) {
            count
        } else {
            (count - 1).max(1)
        })
    }

    /// Returns the origin of the line at `distance` from the first place of its page, which starts
    /// at the distance `start` from the edge. The origin is on the baseline of a horizontal line and
    /// in the center of a vertical one. The line has the measures `line` in a layout with `metrics`.
    pub(crate) fn line_origin(
        &self,
        metrics: &Metrics,
        line: &Metrics,
        distance: f32,
        start: f32,
    ) -> (f32, f32) {
        match self.writing_mode() {
            WritingMode::HorizontalTb => (
                start,
                metrics.annotation_band + distance + line.character_ascent,
            ),
            WritingMode::VerticalRl => {
                let width = self.extent_across(metrics, 0.0);
                let band = metrics.annotation_band;
                (width - band - line.character_band / 2.0 - distance, start)
            }
        }
    }

    /// Returns the extent of a page across the lines. It is that of the `content` for a continuous
    /// surface.
    pub(crate) fn extent_across(&self, metrics: &Metrics, content: f32) -> f32 {
        match self.kind {
            FrameKind::Page {
                mode: WritingMode::HorizontalTb,
                height,
                ..
            } => height,
            FrameKind::Page {
                mode: WritingMode::VerticalRl,
                width,
                ..
            } => width,
            FrameKind::Grid { lines, .. } => metrics.extent_of_places(lines as usize),
            FrameKind::Continuous { .. } => content,
        }
    }

    /// Returns the size of a page of a layout whose lines have `room` from one side of the page to the
    /// other, and whose last page has `content` with this extent across the lines.
    pub(crate) fn page_size(&self, room: LineRoom, metrics: &Metrics, content: f32) -> Size {
        let across = self.extent_across(metrics, content);
        match self.kind {
            FrameKind::Page { width, height, .. } => Size { width, height },
            FrameKind::Grid { mode, .. } => {
                let along = room.length + room.hanging;
                let (width, height) = match mode {
                    WritingMode::HorizontalTb => (along, across),
                    WritingMode::VerticalRl => (across, along),
                };
                Size { width, height }
            }
            FrameKind::Continuous { line_length } => Size {
                width: line_length,
                height: across,
            },
        }
    }
}

/// The columns of a page, which have the same length.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct ColumnRoom {
    pub(crate) count: usize,
    /// The space between two of them.
    gap: f32,
    /// The room for a line of a column.
    pub(crate) line: LineRoom,
    /// The room for a line that spans all columns.
    pub(crate) page: LineRoom,
}

impl ColumnRoom {
    /// Returns the distance of the column at `index` from the start of a line that spans all columns.
    pub(crate) fn start_of(&self, index: usize) -> f32 {
        match index {
            0 => 0.0,
            _ => index as f32 * (self.line.length + self.gap),
        }
    }

    /// Returns the coordinates along the lines between which a point is nearer to the column at `index`
    /// than to the others.
    pub(crate) fn sides_of(&self, index: usize) -> (f32, f32) {
        let start_of_next = |index: usize| self.start_of(index) - self.gap / 2.0;
        let start = match index {
            0 => f32::NEG_INFINITY,
            _ => start_of_next(index),
        };
        let end = if index + 1 < self.count {
            start_of_next(index + 1)
        } else {
            f32::INFINITY
        };
        (start, end)
    }
}

/// The room for a line along it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct LineRoom {
    /// The length for characters and images.
    pub(crate) length: f32,
    /// The length after `length` for a comma or a full stop, or 0 when none hangs.
    pub(crate) hanging: f32,
}

/// The part of an em by which line heights can differ that are the same.
const SAME_LINE_HEIGHT: f32 = 0.001;

/// The measures of the lines with the font size and the line height of the options, in layout units.
#[derive(Debug, Clone, Copy, PartialEq)]
#[non_exhaustive]
pub struct Metrics {
    /// The length of one em.
    pub font_size: f32,
    /// The distance between the starts of two lines.
    pub line_height: f32,
    /// The space for ruby and emphasis marks beside a line: above a horizontal one, at the right of a vertical one.
    pub annotation_band: f32,
    /// The size of the characters of a line across the line.
    pub character_band: f32,
    /// The distance from the top of a horizontal line without its annotation band to its baseline.
    pub character_ascent: f32,
}

impl Metrics {
    /// Returns the measures that a layout with `fonts` and `options` has. A length of `options` that
    /// is not a finite positive number is an error, and so is a line height that is less than the font size.
    pub fn new(fonts: impl Into<FontSet>, options: &LayoutOptions) -> Result<Self, LayoutError> {
        Self::of_body(fonts.into().body(), options)
    }

    /// Returns the measures that a layout with the font `font` of the body has.
    pub(crate) fn of_body(font: &Font, options: &LayoutOptions) -> Result<Self, LayoutError> {
        let font_size = options.font_size();
        let line_height = options.line_height();
        validate_length("font_size", font_size)?;
        validate_length("line_height", line_height)?;
        if line_height < font_size {
            return Err(LayoutError::LineHeightTooSmall {
                line_height,
                font_size,
            });
        }
        Ok(Self {
            font_size,
            line_height,
            annotation_band: font.annotation_band(font_size),
            character_band: font.character_band(font_size),
            character_ascent: font.character_ascent(font_size),
        })
    }

    /// Returns the measures of the lines of a paragraph with `format` and characters of `font_size` in
    /// a layout with these measures.
    pub(crate) fn of_paragraph(
        &self,
        font: &Font,
        format: &ParagraphFormat,
        font_size: f32,
    ) -> Self {
        let has_body_size = font_size == self.font_size;
        let line_height = match format.line_height_ratio {
            Some(ratio) => {
                let line_height = (ratio * font_size).min(f32::MAX);
                let difference = (line_height - self.line_height).abs();
                if has_body_size && difference <= SAME_LINE_HEIGHT * font_size {
                    self.line_height
                } else {
                    line_height
                }
            }
            None if has_body_size && format.line_span.is_none() => self.line_height,
            None => font.character_band(font_size) + font_size / 2.0,
        };
        Self {
            font_size,
            line_height,
            annotation_band: font.annotation_band(font_size),
            character_band: font.character_band(font_size),
            character_ascent: font.character_ascent(font_size),
        }
    }

    /// Returns the extent of a line with its annotation band.
    pub(crate) fn line_extent(&self) -> f32 {
        self.annotation_band + self.character_band
    }

    /// Returns the distance from the annotation band of the first of `count` lines to the end
    /// of the last one.
    pub(crate) fn extent_of_places(&self, count: usize) -> f32 {
        count.checked_sub(1).map_or(0.0, |last| {
            last as f32 * self.line_height + self.line_extent()
        })
    }
}

fn validate_count(name: &'static str, count: u32) -> Result<(), LayoutError> {
    if count > 0 {
        Ok(())
    } else {
        Err(LayoutError::InvalidOption { name, value: 0.0 })
    }
}

pub(crate) fn validate_length(name: &'static str, value: f32) -> Result<(), LayoutError> {
    if is_positive(value) {
        Ok(())
    } else {
        Err(LayoutError::InvalidOption { name, value })
    }
}

fn validate_space(name: &'static str, value: f32) -> Result<(), LayoutError> {
    if is_space(value) {
        Ok(())
    } else {
        Err(LayoutError::InvalidOption { name, value })
    }
}

/// Returns whether `value` is the length of a space.
pub(crate) fn is_space(value: f32) -> bool {
    value.is_finite() && value >= 0.0
}

/// Returns whether `value` is a length or a scale of something that has an extent.
pub(crate) fn is_positive(value: f32) -> bool {
    value.is_finite() && value > 0.0
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::typeset::test_support::*;

    #[test]
    fn the_line_height_follows_the_font_size_unless_it_is_set() {
        let options = LayoutOptions::new(20.0);
        assert_eq!((options.font_size(), options.line_height()), (20.0, 34.0));
        assert_eq!(options.with_line_height(30.0).line_height(), 30.0);
    }

    #[test]
    fn the_order_of_the_settings_does_not_matter() {
        let options = LayoutOptions::new(20.0)
            .with_line_height(30.0)
            .with_alignment(TextAlignment::Start)
            .with_line_adjustment(LineAdjustment::ShrinkFirst)
            .with_hanging_punctuation(false);
        let reversed = LayoutOptions::new(20.0)
            .with_hanging_punctuation(false)
            .with_line_adjustment(LineAdjustment::ShrinkFirst)
            .with_alignment(TextAlignment::Start)
            .with_line_height(30.0);
        assert_eq!(options, reversed);
        assert_eq!(options.alignment(), TextAlignment::Start);
        assert_eq!(options.line_adjustment(), LineAdjustment::ShrinkFirst);
        assert!(!options.hanging_punctuation());
    }

    #[test]
    fn metrics_are_those_of_the_font() {
        let options = LayoutOptions::new(TEST_FONT_SIZE);
        let metrics = Metrics::new(test_font(), &options).expect("the lengths are valid");
        for (actual, expected) in [
            (metrics.font_size, TEST_FONT_SIZE),
            (metrics.line_height, TEST_FONT_SIZE * 1.7),
            (metrics.annotation_band, TEST_ANNOTATION_BAND),
            (metrics.character_band, TEST_CHARACTER_BAND),
            (metrics.character_ascent, TEST_BODY_ASCENDER),
        ] {
            assert!((actual - expected).abs() < 1e-3, "{actual} != {expected}");
        }
    }

    #[test]
    fn a_grid_has_lines_of_the_given_length() {
        for font_size in [0.1, 7.3, 16.0, 23.7] {
            let options = LayoutOptions::new(font_size);
            let metrics = Metrics::new(test_font(), &options).expect("the lengths are valid");
            for characters in (1..100).chain(335_800..335_900) {
                let frame = Frame::grid(WritingMode::VerticalRl, characters, 1);
                let room = frame.columns(&options).line;
                let length = characters as f32 * font_size;
                assert!(frame.measure(room, &metrics).holds(length));
                let height = frame.page_size(room, &metrics, 0.0).height;
                assert_eq!(height, length + font_size / 2.0);
            }
        }
    }

    #[test]
    fn a_line_has_the_place_of_a_hanging_mark_beside_its_characters() {
        let options = LayoutOptions::new(16.0);
        let without_marks = [
            options.clone().with_hanging_punctuation(false),
            options.clone().with_alignment(TextAlignment::Start),
        ];
        let frames = |length| {
            [
                Frame::page(WritingMode::HorizontalTb, length, 50.0),
                Frame::page(WritingMode::VerticalRl, 50.0, length),
                Frame::continuous(length),
            ]
        };
        for (extent, length, hanging) in [
            (168.0, 160.0, 8.0),
            (160.0, 152.0, 8.0),
            (24.0, 16.0, 8.0),
            // No character fits beside the place.
            (23.0, 23.0, 0.0),
            (16.0, 16.0, 0.0),
            (3.0, 3.0, 0.0),
        ] {
            for frame in frames(extent) {
                let room = frame.columns(&options).line;
                assert_eq!(room, LineRoom { length, hanging }, "{frame:?}");
                let Alignment::Justify(justification) = options.line_alignment(None, room) else {
                    panic!("the lines end at different places");
                };
                assert_eq!(justification.hangs, hanging > 0.0, "{frame:?}");
                for options in &without_marks {
                    let (length, hanging) = (extent, 0.0);
                    let room = frame.columns(options).line;
                    assert_eq!(room, LineRoom { length, hanging }, "{frame:?}");
                }
            }
        }
        for mode in [WritingMode::HorizontalTb, WritingMode::VerticalRl] {
            let grid = Frame::grid(mode, 1, 4);
            let (length, hanging) = (16.0, 8.0);
            assert_eq!(grid.columns(&options).line, LineRoom { length, hanging });
            for options in &without_marks {
                let hanging = 0.0;
                assert_eq!(grid.columns(options).line, LineRoom { length, hanging });
            }
        }
    }

    #[test]
    fn a_page_has_a_line_however_small_it_is() {
        let options = LayoutOptions::new(TEST_FONT_SIZE);
        let metrics = Metrics::new(test_font(), &options).expect("the lengths are valid");
        for mode in [WritingMode::HorizontalTb, WritingMode::VerticalRl] {
            for (size, expected) in [(0.1, 1), (f32::MAX, usize::MAX)] {
                let lines = Frame::page(mode, size, size).places_per_page(&metrics);
                assert_eq!(lines, Some(expected), "{mode:?} {size}");
            }
        }
        assert_eq!(Frame::continuous(1.0).places_per_page(&metrics), None);
    }
}
