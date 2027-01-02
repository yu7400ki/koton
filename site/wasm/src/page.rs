//! Lays out a text and writes one of its pages as JSON.

use std::fmt::Write;

use koton::{
    Block, Document, Font, Frame, Item, Layout, LayoutOptions, NotePlacement, Painter,
    PositionRange, ShapeKind, TextPosition, WritingMode,
};

use crate::markup;
use crate::svg::{Svg, round};

pub struct Options {
    pub width: f32,
    pub height: f32,
    pub size: f32,
    /// The height of a line, in sizes of the characters.
    pub line: f32,
    /// The size of a heading, in sizes of the characters.
    pub heading: f32,
    pub columns: u32,
    pub is_vertical: bool,
    pub has_notes_at_end: bool,
    pub has_boxes: bool,
    /// Whether `width` is the number of characters in a line, and `height` the number of lines.
    pub is_grid: bool,
    pub page: usize,
}

/// Returns `{pages, width, height, lines, boxes, missing}`. `lines` has the SVG elements of each line.
pub fn lay_out(text: &str, font: &Font, options: &Options) -> Result<String, String> {
    let document = markup::read(text, options.heading);
    let layout = Layout::new(&document, font, &layout_options(options), frame(options))
        .map_err(|error| error.to_string())?;
    let size = layout.page_size();
    let missing: String = layout
        .missing_characters()
        .iter()
        .map(|missing| missing.character)
        .collect();
    Ok(format!(
        "{{\"pages\":{},\"width\":{},\"height\":{},\"lines\":[{}],\"boxes\":[{}],\"missing\":{}}}",
        layout.page_count(),
        round(size.width),
        round(size.height),
        lines(&layout, options.page)?,
        if options.has_boxes {
            boxes(&layout, &document, options.page)
        } else {
            String::new()
        },
        quoted(&missing),
    ))
}

fn frame(options: &Options) -> Frame {
    let mode = if options.is_vertical {
        WritingMode::VerticalRl
    } else {
        WritingMode::HorizontalTb
    };
    let frame = if options.is_grid {
        Frame::grid(mode, options.width as u32, options.height as u32)
    } else {
        Frame::page(mode, options.width, options.height)
    };
    if options.columns > 1 {
        frame.with_columns(options.columns, options.size * 2.0)
    } else {
        frame
    }
}

fn layout_options(options: &Options) -> LayoutOptions {
    let layout_options =
        LayoutOptions::new(options.size).with_line_height(options.size * options.line);
    if options.has_notes_at_end {
        layout_options.with_note_placement(NotePlacement::PageEnd)
    } else {
        layout_options
    }
}

/// Returns the strings of the SVG elements of each line of the page.
fn lines(layout: &Layout, page: usize) -> Result<String, String> {
    let mut svg = Svg::new(layout).ok_or("the font cannot be read")?;
    let mut lines = Vec::new();
    for index in layout.page(page).iter().flat_map(|page| page.lines()) {
        svg.elements.clear();
        for item in layout.line(index).iter().flat_map(|line| line.items()) {
            match item {
                Item::Glyphs(run) => svg.glyphs(run),
                Item::Shape(shape) if shape.kind == ShapeKind::Ellipse => svg.ellipse(shape),
                Item::Shape(shape) => svg.rectangle(shape),
                _ => {}
            }
        }
        lines.push(quoted(&svg.elements));
    }
    Ok(lines.join(","))
}

/// Returns the `[x, y, width, height]` of each character on the page.
fn boxes(layout: &Layout, document: &Document, page: usize) -> String {
    let mut boxes = Vec::new();
    for (index, block) in document.blocks().iter().enumerate() {
        let Block::Paragraph(paragraph) = block else {
            continue;
        };
        for (start, character) in paragraph.as_str().char_indices() {
            let end = start + character.len_utf8();
            let range = PositionRange::new(
                TextPosition::new(index, start),
                TextPosition::new(index, end),
            );
            for line in layout
                .rects(range)
                .into_iter()
                .filter(|rect| rect.page == page)
            {
                let rect = line.rect;
                let (width, height) = (rect.right - rect.left, rect.bottom - rect.top);
                let values =
                    [rect.left, rect.top, width, height].map(|value| round(value).to_string());
                boxes.push(format!("[{}]", values.join(",")));
            }
        }
    }
    boxes.join(",")
}

/// Returns `text` as a string of JSON.
pub fn quoted(text: &str) -> String {
    let mut quoted = String::from('"');
    for character in text.chars() {
        match character {
            '"' | '\\' => quoted.extend(['\\', character]),
            '\0'..='\x1f' => {
                // Writing to a string does not fail.
                let _ = write!(quoted, "\\u{:04x}", character as u32);
            }
            _ => quoted.push(character),
        }
    }
    quoted.push('"');
    quoted
}
