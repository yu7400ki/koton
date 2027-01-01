//! What the tests of the places of lines share.

use std::ops::Range;

use koton::{
    Block, Caption, Decoration, Document, Frame, GlyphRun, Layout, LayoutOptions, Paragraph,
    ParagraphFormat, Point, Rect, WritingMode,
};
use read_fonts::model::glyph::outline::{DrawMemory, DrawOptions, PathSink};
use read_fonts::types::GlyphId;

use crate::fixtures::serif;
pub use crate::random::{rebuilt, with_decorations};

pub const EM: f32 = 16.0;
pub const LINE_HEIGHT: f32 = 1.7;
pub const MODES: [WritingMode; 2] = [WritingMode::HorizontalTb, WritingMode::VerticalRl];

pub fn options() -> LayoutOptions {
    LayoutOptions::new(EM).with_line_height(LINE_HEIGHT * EM)
}

pub fn lay_out<const N: usize>(blocks: [impl Into<Block>; N], frame: Frame) -> Layout {
    let document = Document::from_iter(blocks.map(Into::into));
    Layout::new(&document, serif(), &options(), frame).expect("the document is laid out")
}

pub fn body() -> Paragraph {
    Paragraph::from("山")
}

pub fn scaled(text: &str, scale: f32) -> Paragraph {
    Paragraph::from(text).with_format(ParagraphFormat::new().with_scale(scale))
}

/// Returns the sides of `rect` across the lines, from the start of its page.
pub fn across(layout: &Layout, rect: Rect) -> (f32, f32) {
    match layout.frame().writing_mode() {
        WritingMode::HorizontalTb => (rect.top, rect.bottom),
        WritingMode::VerticalRl => {
            let width = layout.page_size().width;
            (width - rect.right, width - rect.left)
        }
    }
}

pub fn page_extent(layout: &Layout) -> f32 {
    match layout.frame().writing_mode() {
        WritingMode::HorizontalTb => layout.page_size().height,
        WritingMode::VerticalRl => layout.page_size().width,
    }
}

pub fn is_near(a: f32, b: f32) -> bool {
    (a - b).abs() < 0.01
}

/// Checks the page of each line and its sides across the lines, in ems from the place of the first
/// line of the body on a page.
pub fn assert_places<const N: usize>(
    blocks: [impl Into<Block> + Clone; N],
    lines: u32,
    expected: &[(usize, f32, f32)],
) {
    for mode in MODES {
        let layout = lay_out(blocks.clone(), Frame::grid(mode, 7, lines));
        let band = layout.metrics().annotation_band;
        let actual: Vec<_> = layout
            .lines()
            .map(|line| {
                let (start, end) = across(&layout, line.rect());
                (line.page(), (start - band) / EM, (end - band) / EM)
            })
            .collect();
        let is_equal = |(a, b): (&(usize, f32, f32), &(usize, f32, f32))| {
            a.0 == b.0 && is_near(a.1, b.1) && is_near(a.2, b.2)
        };
        assert!(
            actual.len() == expected.len() && actual.iter().zip(expected).all(is_equal),
            "{mode:?}: {actual:?} are not at {expected:?}"
        );
    }
}

/// Returns the indexes of the image or the table that the block at `index` is or belongs to, and of its captions.
/// Returns `None` for other blocks.
pub fn figure_of(blocks: &[Block], index: usize) -> Option<Range<usize>> {
    let caption = |index: usize| match blocks.get(index) {
        Some(Block::Paragraph(paragraph)) => paragraph.caption(),
        _ => None,
    };
    let mut content = index;
    while caption(content) == Some(Caption::OfNext) {
        content += 1;
    }
    while content > 0 && caption(content) == Some(Caption::OfPrevious) {
        content -= 1;
    }
    if !matches!(blocks.get(content), Some(Block::Image(_) | Block::Table(_))) {
        return None;
    }
    let mut figure = content..content + 1;
    while figure.start > 0 && caption(figure.start - 1) == Some(Caption::OfNext) {
        figure.start -= 1;
    }
    while caption(figure.end) == Some(Caption::OfPrevious) {
        figure.end += 1;
    }
    figure.contains(&index).then_some(figure)
}

pub fn scale(scale: f32) -> Decoration {
    Decoration::new().with_scale(scale)
}

/// Returns the start and the end of `rect` along the lines.
pub fn along(rect: Rect, mode: WritingMode) -> (f32, f32) {
    match mode {
        WritingMode::HorizontalTb => (rect.left, rect.right),
        WritingMode::VerticalRl => (rect.top, rect.bottom),
    }
}

/// The ends of the lines and the curves of an outline.
#[derive(Default)]
struct Ends(Vec<(f32, f32)>);

impl PathSink for Ends {
    fn move_to(&mut self, x: f32, y: f32) {
        self.0.push((x, y));
    }

    fn line_to(&mut self, x: f32, y: f32) {
        self.0.push((x, y));
    }

    fn quad_to(&mut self, _: f32, _: f32, x: f32, y: f32) {
        self.0.push((x, y));
    }

    fn curve_to(&mut self, _: f32, _: f32, _: f32, _: f32, x: f32, y: f32) {
        self.0.push((x, y));
    }

    fn close(&mut self) {}
}

/// Returns the glyphs of `run` with the ends of their outlines around their origins, whose `y` is downward.
pub fn outlines_of<'a>(run: &GlyphRun<'a>) -> Vec<(koton::Glyph<'a>, Vec<Point>)> {
    let font = run.font();
    let face = read_fonts::model::Font::new(font.data().to_vec(), font.index());
    let face = face.expect("the font is valid");
    let outlines = face.outline_glyphs();
    let options = DrawOptions::new().with_ppem(Some(run.size()));
    let glyphs = run.glyphs().map(|glyph| {
        let mut ends = Ends::default();
        if let Some(outline) = outlines.get(GlyphId::new(glyph.id())) {
            let drawn = outline.draw(&options, DrawMemory::Scratch, &mut ends);
            drawn.expect("the glyph is drawn");
        }
        // The outline has `y` upward.
        let ends = ends.0.into_iter().map(|(x, y)| Point { x, y: -y });
        (glyph, ends.collect())
    });
    glyphs.collect()
}

/// Returns `point` of the outline of `glyph` on the page.
pub fn on_page(glyph: &koton::Glyph<'_>, point: Point) -> Point {
    let [a, b, c, d, e, f] = glyph.transform();
    Point {
        x: a * point.x + c * point.y + e,
        y: b * point.x + d * point.y + f,
    }
}
