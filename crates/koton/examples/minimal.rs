//! Writes a page of vertical text with ruby as an SVG image.
//!
//! ```text
//! cargo run --example minimal -- <font file> > page.svg
//! ```

mod svg;

use koton::{Document, Font, Frame, Layout, LayoutOptions, Paragraph, WritingMode};
use svg::Svg;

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
    let mut svg = Svg::new(&layout).ok_or("the font has no outlines")?;
    if let Some(page) = layout.page(0) {
        page.draw(&mut svg);
    }
    let size = layout.page_size();
    println!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 {} {}\">\n{}</svg>",
        size.width, size.height, svg.elements
    );
    Ok(())
}
