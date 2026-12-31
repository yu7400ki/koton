//! Draws the glyphs, shapes, and images of a page as the elements of an SVG image.

use std::fmt::Write;

use koton::{GlyphRun, Painter, PlacedImage, Shape};
use read_fonts::model::glyph::outline::{DrawMemory, DrawOptions, PathSink};
use read_fonts::types::GlyphId;

/// Collects the elements of an SVG image.
#[derive(Default)]
pub struct Svg(pub String);

impl Painter for Svg {
    fn glyphs(&mut self, run: GlyphRun<'_>) {
        let font = run.font();
        let Some(font) = read_fonts::model::Font::new(font.data().to_vec(), font.index()) else {
            return;
        };
        let outlines = font.outline_glyphs();
        let options = DrawOptions::new().with_ppem(Some(run.size()));
        for glyph in run.glyphs() {
            // A space has no outline.
            let Some(outline) = outlines.get(GlyphId::new(glyph.id())) else {
                continue;
            };
            let mut path = Path::default();
            if outline
                .draw(&options, DrawMemory::Scratch, &mut path)
                .is_ok()
            {
                let transform = glyph
                    .transform()
                    .map(|value| round(value).to_string())
                    .join(" ");
                let path = path.0;
                self.0 += &format!("<path transform=\"matrix({transform})\" d=\"{path}\"/>\n");
            }
        }
    }

    fn rectangle(&mut self, shape: Shape) {
        let rect = shape.rect;
        let (width, height) = (rect.right - rect.left, rect.bottom - rect.top);
        self.0 += &format!(
            "<rect x=\"{}\" y=\"{}\" width=\"{width}\" height=\"{height}\"/>\n",
            rect.left, rect.top
        );
    }

    fn ellipse(&mut self, shape: Shape) {
        let rect = shape.rect;
        self.0 += &format!(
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
        self.0 += &format!(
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
