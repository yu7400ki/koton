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
//! A font gives the outline of each glyph. [`Glyph::transform`] says how the outline is placed on the page.
//!
//! # Places in the text
//!
//! A [`TextPosition`] is a place in a [`Document`], and does not depend on a layout. A table of contents
//! has the pages of the headings:
//!
//! ```
//! use koton::{Block, TextPosition};
//! # use koton::{Document, Font, Frame, Layout, LayoutOptions, Paragraph, WritingMode};
//! # let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../fixtures/fonts/minimal/complete.ttf");
//! # let font = Font::from_data(std::fs::read(path)?, 0)?;
//! # let mut document = Document::new();
//! # for title in ["山", "川"] {
//! #     document.push(Paragraph::from(title).with_heading(1));
//! #     document.push(Paragraph::from("山".repeat(100).as_str()));
//! # }
//! # let frame = Frame::grid(WritingMode::VerticalRl, 10, 8);
//! # let layout = Layout::new(&document, &font, &LayoutOptions::new(16.0), frame)?;
//!
//! let mut contents = Vec::new();
//! for (index, block) in document.blocks().iter().enumerate() {
//!     let Block::Paragraph(paragraph) = block else { continue };
//!     let Some(heading) = paragraph.heading() else { continue };
//!     let position = TextPosition::new(index, heading.bytes.start);
//!     if let Some(page) = layout.page_of(position) {
//!         contents.push((&paragraph.as_str()[heading.bytes], page));
//!     }
//! }
//! assert_eq!(contents, [("山", 0), ("川", 1)]);
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
//!
//! [`Layout::hit_test`] finds the character at a point:
//!
//! ```
//! use koton::Point;
//! # use koton::{Document, Font, Frame, Layout, LayoutOptions, Paragraph, WritingMode};
//! # let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../fixtures/fonts/minimal/complete.ttf");
//! # let font = Font::from_data(std::fs::read(path)?, 0)?;
//! # let document = Document::from_iter([Paragraph::from("山川").into()]);
//!
//! let frame = Frame::grid(WritingMode::HorizontalTb, 10, 8);
//! let layout = Layout::new(&document, &font, &LayoutOptions::new(16.0), frame)?;
//! // In the second character of the first line.
//! let rect = layout.line(0).ok_or("a line")?.rect();
//! let point = Point { x: rect.left + 24.0, y: rect.top + 8.0 };
//! let hit = layout.hit_test(0, point).ok_or("a page")?;
//! assert!(hit.is_inside);
//! assert_eq!(document.text(hit.character), "川");
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
//!
//! A reader stays at its place when the font size changes, or when it opens the document again. The page
//! with the position from before is the one to show:
//!
//! ```
//! # use koton::{Document, Font, Frame, Layout, LayoutOptions, Paragraph, WritingMode};
//! # let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../fixtures/fonts/minimal/complete.ttf");
//! # let font = Font::from_data(std::fs::read(path)?, 0)?;
//! # let document = Document::from_iter([Paragraph::from("山".repeat(300).as_str()).into()]);
//!
//! let frame = Frame::page(WritingMode::VerticalRl, 200.0, 200.0);
//! let small = Layout::new(&document, &font, &LayoutOptions::new(16.0), frame)?;
//! let start = small.page(2).ok_or("a page")?.start();
//!
//! let large = Layout::new(&document, &font, &LayoutOptions::new(24.0), frame)?;
//! let page = large.page_of(start).ok_or("a page")?;
//! let range = large.page(page).ok_or("a page")?.range();
//! assert!(range.start() <= start && start < range.end());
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
    Block, Caption, Decoration, Document, Emphasis, EndAlignment, Heading, Image, Note, NoteMark,
    Paragraph, ParagraphFormat, Ruby, RubyPart, Run, ScriptPosition, Table, TableCell, TableRules,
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

// The random documents of `tests/layouts`, which use the name of the crate.
#[cfg(test)]
extern crate self as koton;
#[cfg(test)]
#[path = "../tests/layouts/random.rs"]
#[allow(dead_code, reason = "the other tests use the rest")]
mod random;

/// Compiles the example of the README.
#[cfg(doctest)]
#[doc = include_str!("../../../README.md")]
struct Readme;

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
