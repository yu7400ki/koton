use crate::options::WritingMode;

/// A place on a page.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Point {
    /// The distance from the left side of the page.
    pub x: f32,
    /// The distance from the top of the page.
    pub y: f32,
}

/// The size of a page or an image.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Size {
    /// The horizontal extent.
    pub width: f32,
    /// The vertical extent.
    pub height: f32,
}

/// A rectangle. `y` grows downward.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Rect {
    /// The `x` of the left side.
    pub left: f32,
    /// The `y` of the upper side.
    pub top: f32,
    /// The `x` of the right side.
    pub right: f32,
    /// The `y` of the lower side.
    pub bottom: f32,
}

impl Point {
    /// Returns the coordinate along the lines and the one across them.
    pub(crate) fn along_and_across(self, mode: WritingMode) -> (f32, f32) {
        match mode {
            WritingMode::HorizontalTb => (self.x, self.y),
            WritingMode::VerticalRl => (self.y, self.x),
        }
    }
}

impl Rect {
    /// Makes a rectangle from its sides along the lines and those across them.
    pub(crate) fn from_sides(mode: WritingMode, along: (f32, f32), across: (f32, f32)) -> Self {
        let ((left, right), (top, bottom)) = match mode {
            WritingMode::HorizontalTb => (along, across),
            WritingMode::VerticalRl => (across, along),
        };
        Self {
            left,
            top,
            right,
            bottom,
        }
    }

    pub(crate) fn shifted(self, (dx, dy): (f32, f32)) -> Self {
        Self {
            left: self.left + dx,
            top: self.top + dy,
            right: self.right + dx,
            bottom: self.bottom + dy,
        }
    }

    /// Returns the rectangle `shift` farther along the lines.
    pub(crate) fn shifted_along(self, shift: f32, mode: WritingMode) -> Self {
        self.shifted(match mode {
            WritingMode::HorizontalTb => (shift, 0.0),
            WritingMode::VerticalRl => (0.0, shift),
        })
    }

    /// Returns the start and the end along the lines.
    pub(crate) fn along(self, mode: WritingMode) -> (f32, f32) {
        match mode {
            WritingMode::HorizontalTb => (self.left, self.right),
            WritingMode::VerticalRl => (self.top, self.bottom),
        }
    }

    /// Returns the lesser and the greater coordinate across the lines.
    pub(crate) fn across(self, mode: WritingMode) -> (f32, f32) {
        match mode {
            WritingMode::HorizontalTb => (self.top, self.bottom),
            WritingMode::VerticalRl => (self.left, self.right),
        }
    }
}
