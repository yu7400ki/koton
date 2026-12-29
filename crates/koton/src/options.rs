use crate::font::Font;
use crate::geometry::Size;
use crate::layout::LayoutError;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum WritingMode {
    /// Horizontal lines from top to bottom.
    HorizontalTb,
    /// Vertical lines from right to left.
    VerticalRl,
}

#[derive(Debug, Clone, PartialEq)]
pub struct LayoutOptions {
    font_size: f32,
    line_height: Option<f32>,
}

/// The default line height as a multiple of the font size.
const LINE_HEIGHT_RATIO: f32 = 1.7;

impl LayoutOptions {
    /// Makes options with a line height of 1.7 times `font_size`.
    pub fn new(font_size: f32) -> Self {
        Self {
            font_size,
            line_height: None,
        }
    }

    /// Sets the distance between the starts of two lines.
    pub fn with_line_height(mut self, line_height: f32) -> Self {
        self.line_height = Some(line_height);
        self
    }

    pub fn font_size(&self) -> f32 {
        self.font_size
    }

    pub fn line_height(&self) -> f32 {
        self.line_height
            .unwrap_or(self.font_size * LINE_HEIGHT_RATIO)
    }
}

/// The area to set text in.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Frame(FrameKind);

#[derive(Debug, Clone, Copy, PartialEq)]
enum FrameKind {
    Page {
        mode: WritingMode,
        width: f32,
        height: f32,
    },
    Continuous {
        line_length: f32,
    },
}

impl Frame {
    /// Pages of `width` by `height` that hold as many lines and characters as fit.
    pub fn page(mode: WritingMode, width: f32, height: f32) -> Self {
        Self(FrameKind::Page {
            mode,
            width,
            height,
        })
    }

    /// One surface of horizontal lines of `line_length`.
    pub fn continuous(line_length: f32) -> Self {
        Self(FrameKind::Continuous { line_length })
    }

    pub fn writing_mode(&self) -> WritingMode {
        match self.0 {
            FrameKind::Page { mode, .. } => mode,
            FrameKind::Continuous { .. } => WritingMode::HorizontalTb,
        }
    }

    pub(crate) fn validate(&self) -> Result<(), LayoutError> {
        match self.0 {
            FrameKind::Page { width, height, .. } => {
                validate_length("width", width)?;
                validate_length("height", height)
            }
            FrameKind::Continuous { line_length } => validate_length("line_length", line_length),
        }
    }

    /// Returns the length that the lines have to fit in.
    pub(crate) fn line_limit(&self) -> f32 {
        match self.0 {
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
            FrameKind::Continuous { line_length } => line_length,
        }
    }

    /// Returns the number of lines on a page, or `None` for one page with all lines.
    pub(crate) fn lines_per_page(&self, metrics: &Metrics) -> Option<usize> {
        match self.0 {
            FrameKind::Page {
                mode: WritingMode::HorizontalTb,
                height,
                ..
            } => {
                let available = height - metrics.annotation_band;
                let fit = (available / metrics.line_height).floor();
                Some(if fit < 1.0 { 1 } else { fit as usize })
            }
            FrameKind::Page {
                mode: WritingMode::VerticalRl,
                width,
                ..
            } => {
                let available = width - metrics.annotation_band - metrics.column_width;
                Some(if available < 0.0 {
                    1
                } else {
                    ((available / metrics.line_height).floor() as usize).saturating_add(1)
                })
            }
            FrameKind::Continuous { .. } => None,
        }
    }

    /// Returns the origin of the line at `index` on its page. It is at the start of the
    /// line, on the baseline of a horizontal line and in the center of a vertical one.
    pub(crate) fn line_origin(&self, metrics: &Metrics, index: usize) -> (f32, f32) {
        match self.0 {
            FrameKind::Page {
                mode: WritingMode::VerticalRl,
                width,
                ..
            } => (
                width
                    - metrics.annotation_band
                    - metrics.column_width / 2.0
                    - index as f32 * metrics.line_height,
                0.0,
            ),
            FrameKind::Page { .. } | FrameKind::Continuous { .. } => (
                0.0,
                metrics.annotation_band
                    + index as f32 * metrics.line_height
                    + metrics.column_ascent,
            ),
        }
    }

    /// Returns the size of a page of a layout with `line_count` lines.
    pub(crate) fn page_size(&self, metrics: &Metrics, line_count: usize) -> Size {
        match self.0 {
            FrameKind::Page { width, height, .. } => Size { width, height },
            FrameKind::Continuous { line_length } => Size {
                width: line_length,
                height: line_count.checked_sub(1).map_or(0.0, |last| {
                    let line_extent = metrics.annotation_band + metrics.column_width;
                    last as f32 * metrics.line_height + line_extent
                }),
            },
        }
    }
}

/// The measures of the lines, in layout units.
#[derive(Debug, Clone, Copy, PartialEq)]
#[non_exhaustive]
pub struct Metrics {
    pub font_size: f32,
    pub line_height: f32,
    /// The space for ruby and emphasis marks beside a line: above a horizontal one, at the right of a vertical one.
    pub annotation_band: f32,
    /// The size of the characters of a line across the line.
    pub column_width: f32,
    /// The distance from the top of a horizontal line without its annotation band to its baseline.
    pub column_ascent: f32,
}

impl Metrics {
    pub fn new(font: &Font, options: &LayoutOptions) -> Result<Self, LayoutError> {
        let font_size = options.font_size();
        let line_height = options.line_height();
        validate_length("font_size", font_size)?;
        validate_length("line_height", line_height)?;
        Ok(Self {
            font_size,
            line_height,
            annotation_band: font.annotation_band(font_size),
            column_width: font.column_width(font_size),
            column_ascent: font.column_ascent(font_size),
        })
    }
}

fn validate_length(name: &'static str, value: f32) -> Result<(), LayoutError> {
    if value.is_finite() && value > 0.0 {
        Ok(())
    } else {
        Err(LayoutError::InvalidLength { name, value })
    }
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
    fn metrics_are_those_of_the_font() {
        let options = LayoutOptions::new(TEST_FONT_SIZE);
        let metrics = Metrics::new(&test_font(), &options).expect("the lengths are valid");
        for (actual, expected) in [
            (metrics.font_size, TEST_FONT_SIZE),
            (metrics.line_height, TEST_FONT_SIZE * 1.7),
            (metrics.annotation_band, TEST_ANNOTATION_BAND),
            (metrics.column_width, TEST_COLUMN_WIDTH),
            (metrics.column_ascent, TEST_BODY_ASCENDER),
        ] {
            assert!((actual - expected).abs() < 1e-3, "{actual} != {expected}");
        }
    }

    #[test]
    fn a_page_has_a_line_however_small_it_is() {
        let options = LayoutOptions::new(TEST_FONT_SIZE);
        let metrics = Metrics::new(&test_font(), &options).expect("the lengths are valid");
        for mode in [WritingMode::HorizontalTb, WritingMode::VerticalRl] {
            for (size, expected) in [(0.1, 1), (f32::MAX, usize::MAX)] {
                let lines = Frame::page(mode, size, size).lines_per_page(&metrics);
                assert_eq!(lines, Some(expected), "{mode:?} {size}");
            }
        }
        assert_eq!(Frame::continuous(1.0).lines_per_page(&metrics), None);
    }
}
