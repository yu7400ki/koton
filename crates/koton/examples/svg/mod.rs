//! Draws the glyphs, shapes, and images of a page as the elements of an SVG image.

use std::fmt::Write;

use koton::{GlyphRun, Layout, Painter, PlacedImage, Shape};
use read_fonts::model::Font;
use read_fonts::model::glyph::outline::{DrawMemory, DrawOptions, PathSink};
use read_fonts::types::GlyphId;

/// Collects the elements of an SVG image.
pub struct Svg {
    pub elements: String,
    /// The fonts of the layout, which are read once and not for every run.
    fonts: Vec<Font>,
}

impl Svg {
    /// Makes an image without elements for the pages of `layout`, or `None` when one of its fonts cannot be
    /// read.
    pub fn new(layout: &Layout) -> Option<Self> {
        let fonts = layout.fonts().iter();
        let fonts = fonts.map(|font| Font::new(font.data().to_vec(), font.index()));
        Some(Self {
            elements: String::new(),
            fonts: fonts.collect::<Option<_>>()?,
        })
    }
}

impl Painter for Svg {
    fn glyphs(&mut self, run: GlyphRun<'_>) {
        let outlines = self.fonts[run.font_index()].outline_glyphs();
        let options = DrawOptions::new().with_ppem(Some(run.size()));
        for glyph in run.glyphs() {
            let mut path = Path::default();
            let is_drawn = outlines
                .get(GlyphId::new(glyph.id()))
                .is_some_and(|outline| {
                    let drawn = outline.draw(&options, DrawMemory::Scratch, &mut path);
                    drawn.is_ok()
                });
            // The outline of a space is empty.
            if !is_drawn || path.0.is_empty() {
                continue;
            }
            let transform = glyph.transform().map(|value| round(value).to_string());
            let (transform, path) = (transform.join(" "), path.0);
            self.elements += &format!("<path transform=\"matrix({transform})\" d=\"{path}\"/>\n");
        }
    }

    fn rectangle(&mut self, shape: Shape) {
        let rect = shape.rect;
        let (width, height) = (rect.right - rect.left, rect.bottom - rect.top);
        self.elements += &format!(
            "<rect x=\"{}\" y=\"{}\" width=\"{width}\" height=\"{height}\"/>\n",
            rect.left, rect.top
        );
    }

    fn ellipse(&mut self, shape: Shape) {
        let rect = shape.rect;
        self.elements += &format!(
            "<ellipse cx=\"{}\" cy=\"{}\" rx=\"{}\" ry=\"{}\"/>\n",
            (rect.left + rect.right) / 2.0,
            (rect.top + rect.bottom) / 2.0,
            (rect.right - rect.left) / 2.0,
            (rect.bottom - rect.top) / 2.0
        );
    }

    /// Places the symbol whose name is the key of the image.
    fn image(&mut self, image: PlacedImage<'_>) {
        let (key, rect) = (&image.image.key, image.rect);
        let (width, height) = (rect.right - rect.left, rect.bottom - rect.top);
        self.elements += &format!(
            "<use href=\"#{key}\" x=\"{}\" y=\"{}\" width=\"{width}\" height=\"{height}\"/>\n",
            rect.left, rect.top
        );
    }
}

/// Returns `value` with two decimals at most, which keeps the image small.
fn round(value: f32) -> f32 {
    (value * 100.0).round() / 100.0
}

/// The commands of an SVG path. An outline has `y` upward and SVG has it downward.
#[derive(Default)]
struct Path(String);

impl Path {
    fn push(&mut self, command: char, points: &[(f32, f32)]) {
        self.0.push(command);
        for &(x, y) in points {
            // Writing to a string does not fail.
            let _ = write!(self.0, "{} {} ", round(x), round(-y));
        }
    }
}

impl PathSink for Path {
    fn move_to(&mut self, x: f32, y: f32) {
        self.push('M', &[(x, y)]);
    }

    fn line_to(&mut self, x: f32, y: f32) {
        self.push('L', &[(x, y)]);
    }

    fn quad_to(&mut self, cx0: f32, cy0: f32, x: f32, y: f32) {
        self.push('Q', &[(cx0, cy0), (x, y)]);
    }

    fn curve_to(&mut self, cx0: f32, cy0: f32, cx1: f32, cy1: f32, x: f32, y: f32) {
        self.push('C', &[(cx0, cy0), (cx1, cy1), (x, y)]);
    }

    fn close(&mut self) {
        self.push('Z', &[]);
    }
}
