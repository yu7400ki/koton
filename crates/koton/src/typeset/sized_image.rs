//! The size and the place of an image within a line.

use super::style::TextStyle;
use crate::document::Image;
use crate::geometry::{Rect, Size};
use crate::options::{WritingMode, is_positive};

/// An image in the place of characters.
#[derive(Debug, Clone)]
pub(super) struct SizedImage {
    pub(super) image: Image,
    /// The extent along the line.
    pub(super) length: f32,
    /// The extent across the line.
    width: f32,
    /// The distance from the glyph origins across the line to the center of the image.
    center: f32,
}

impl SizedImage {
    /// Returns `image` in a text with `style`. It is one em wide across the line, and a square when its
    /// size is unknown.
    pub(super) fn new(image: &Image, style: TextStyle<'_>) -> Self {
        let size = image
            .size
            .filter(|size| is_positive(size.width) && is_positive(size.height));
        let ratio = size.map_or(1.0, |Size { width, height }| {
            let (width, height) = (f64::from(width), f64::from(height));
            match style.mode {
                WritingMode::HorizontalTb => width / height,
                WritingMode::VerticalRl => height / width,
            }
        });
        Self {
            image: image.clone(),
            length: (f64::from(style.font_size) * ratio) as f32,
            width: style.font_size,
            center: match style.mode {
                WritingMode::HorizontalTb => -style.font.character_center(style.font_size),
                WritingMode::VerticalRl => 0.0,
            },
        }
    }

    /// Shrinks the image to `length` if it is longer.
    pub(super) fn shrink_to(&mut self, length: f32) {
        if self.length > length {
            self.width *= length / self.length;
            self.length = length;
        }
    }

    /// Moves the image in a line of `mode` by the part of `offset` that is across the line.
    pub(super) fn shift(&mut self, mode: WritingMode, (dx, dy): (f32, f32)) {
        self.center += match mode {
            WritingMode::HorizontalTb => dy,
            WritingMode::VerticalRl => dx,
        };
    }

    /// Returns the rectangle of the image, which is at `position` along a line of `mode`, from the start
    /// of the line.
    pub(super) fn rect(&self, mode: WritingMode, position: f32) -> Rect {
        let half = self.width / 2.0;
        Rect::from_sides(
            mode,
            (position, position + self.length),
            (self.center - half, self.center + half),
        )
    }
}
