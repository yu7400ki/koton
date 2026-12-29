//! Writes a page of vertical text with ruby as an SVG image.
//!
//! ```text
//! cargo run --example minimal -- <font file> > page.svg
//! ```

use std::fmt::Write;

use koton::{
    Document, Font, Frame, GlyphRun, Layout, LayoutOptions, Painter, Paragraph, PlacedImage, Shape,
    WritingMode,
};
use read_fonts::model::glyph::outline::{DrawMemory, DrawOptions, PathSink};
use read_fonts::types::GlyphId;

/// Collects the elements of an SVG image.
#[derive(Default)]
struct Svg(String);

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
                let transform = glyph.transform().map(|value| value.to_string()).join(" ");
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

    fn image(&mut self, _image: PlacedImage<'_>) {}
}

/// The commands of an SVG path. An outline has `y` upward and SVG has it downward.
#[derive(Default)]
struct Path(String);

impl Path {
    fn push(&mut self, command: char, points: &[(f32, f32)]) {
        self.0.push(command);
        for (x, y) in points {
            // Writing to a string does not fail.
            let _ = write!(self.0, "{x} {} ", -y);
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

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let path = std::env::args().nth(1).ok_or("the font file is missing")?;
    let font = Font::from_data(std::fs::read(path)?, 0)?;

    let mut document = Document::new();
    document.push(
        Paragraph::new()
            .text("　")
            .ruby("吾輩", "わがはい")
            .text("は")
            .ruby("猫", "ねこ")
            .text("である。"),
    );
    document.push(
        Paragraph::new()
            .text("　名前は")
            .emphasis("まだ無い")
            .text("。「どこで生れたか」――頓と見当がつかぬ。12月のWi-Fiも、2026年の話も知らない。"),
    );

    let frame = Frame::page(WritingMode::VerticalRl, 300.0, 340.0);
    let layout = Layout::new(&document, &font, &LayoutOptions::new(24.0), frame)?;
    let mut svg = Svg::default();
    if let Some(page) = layout.page(0) {
        page.draw(&mut svg);
    }
    // A comma or a full stop may hang outside the page.
    let margin = layout.metrics().font_size;
    let size = layout.page_size();
    println!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"-{margin} -{margin} {} {}\">\n{}</svg>",
        size.width + 2.0 * margin,
        size.height + 2.0 * margin,
        svg.0
    );
    Ok(())
}
