//! Japanese text layout.
//!
//! The library sets Japanese text, with ruby and emphasis marks, in vertical
//! or horizontal lines.
//!
//! A [`Layout`] sets a [`Document`] with a [`Font`], or with the several ones of a [`FontSet`], in
//! the pages of a [`Frame`]. A [`Painter`] receives the glyphs and the other things to draw:
//!
//! ```
//! use koton::{
//!     Document, Font, Frame, GlyphRun, Layout, LayoutOptions, Painter, Paragraph, PlacedImage,
//!     Shape, WritingMode,
//! };
//!
//! struct Printer;
//!
//! impl Painter for Printer {
//!     fn glyphs(&mut self, run: GlyphRun<'_>) {
//!         for glyph in run.glyphs() {
//!             println!("glyph {} at {:?}, size {}", glyph.id(), glyph.transform(), run.size());
//!         }
//!     }
//!     fn rectangle(&mut self, shape: Shape) {
//!         println!("rectangle {:?}", shape.rect);
//!     }
//!     fn ellipse(&mut self, shape: Shape) {
//!         println!("ellipse {:?}", shape.rect);
//!     }
//!     fn image(&mut self, image: PlacedImage<'_>) {
//!         println!("image {} in {:?}", image.image.key, image.rect);
//!     }
//! }
//!
//! # let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../fixtures/fonts/minimal/complete.ttf");
//! let font = Font::from_data(std::fs::read(path)?, 0)?;
//! let mut document = Document::new();
//! document.push(Paragraph::new().text("　").ruby("山川", "かき").text("か。"));
//!
//! // Pages of 16 vertical lines of 40 characters.
//! let frame = Frame::grid(WritingMode::VerticalRl, 40, 16);
//! let layout = Layout::new(&document, &font, &LayoutOptions::new(16.0), frame)?;
//! assert_eq!(layout.page_count(), 1);
//! for page in layout.pages() {
//!     page.draw(&mut Printer);
//! }
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
//!
//! # Coordinates
//!
//! The caller chooses the unit of the lengths. With one unit for the font size, the frame, and the
//! images, the coordinates of the result have it too.
//!
//! The origin is the upper left corner of each page. `x` grows to the right, and `y` grows
//! downward. The first vertical line is at the right side of its page, and pages of vertical lines
//! follow each other from right to left.

#![forbid(unsafe_code)]
#![deny(
    missing_docs,
    clippy::expect_used,
    clippy::must_use_candidate,
    clippy::panic,
    clippy::return_self_not_must_use,
    clippy::todo,
    clippy::unimplemented,
    clippy::unreachable,
    clippy::unwrap_used
)]
#![cfg_attr(test, allow(clippy::expect_used, clippy::panic, clippy::unwrap_used))]

mod document;
mod drawing;
mod font;
mod font_set;
mod geometry;
mod layout;
mod options;
mod position;
mod typeset;

pub use document::{
    Block, Caption, Decoration, Document, Emphasis, Heading, Image, Note, NoteMark, Paragraph,
    ParagraphFormat, Ruby, RubyPart, Run, ScriptPosition, Table, TableCell, TableRules,
    TextOrientation, Underline,
};
pub use drawing::{
    Glyph, GlyphOrientation, GlyphRun, Item, Painter, PlacedImage, Role, Shape, ShapeKind,
};
pub use font::{Axis, Font, FontData, FontError, Substitution, Variation};
pub use font_set::FontSet;
pub use geometry::{Point, Rect, Size};
pub use layout::{
    Hit, Layout, LayoutError, Line, LineRect, MissingCharacter, Page, PlacedNoteMark,
};
pub use options::{
    Frame, LayoutOptions, LineAdjustment, Metrics, NotePlacement, TextAlignment, WritingMode,
};
pub use position::{PositionRange, TextPosition};

#[cfg(test)]
mod tests {
    use super::*;

    fn assert_send_sync<T: Send + Sync>() {}

    #[test]
    fn public_types_cross_threads() {
        assert_send_sync::<(Document, Font, FontSet, FontData, FontError)>();
        assert_send_sync::<(LayoutOptions, Frame, Layout, LayoutError)>();
        assert_send_sync::<(Page<'_>, Line<'_>, GlyphRun<'_>, Glyph<'_>, Item<'_>)>();
    }
}
