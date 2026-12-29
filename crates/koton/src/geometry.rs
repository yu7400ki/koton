use crate::options::WritingMode;

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Point {
    pub x: f32,
    pub y: f32,
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Size {
    pub width: f32,
    pub height: f32,
}

/// A rectangle. `y` grows downward.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Rect {
    pub left: f32,
    pub top: f32,
    pub right: f32,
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
