//! Helpers of the unit tests.

use harfrust::{Direction, ShaperFont};
use read_fonts::model::glyph::outline::{DrawMemory, DrawOptions, PathSink};
use read_fonts::types::GlyphId;

use crate::document::{Document, Paragraph, ParagraphFormat};
use crate::drawing::{GlyphOrientation, GlyphRun, Item, Role};
use crate::font::Font;
use crate::layout::{Layout, Page};
use crate::options::{Frame, LayoutOptions, WritingMode};
use crate::position::TextPosition;

use super::character_class::classify;
use super::line::{Justification, Measure};
use super::line_break::TextLine;
use super::line_format::{Alignment, LineFormat};
use super::script::ShapingScript;
use super::shape::{RunGlyph, Shaping, ShapingFont, shape_run};
use super::style::{FontSizes, TextStyle};

const SERIF: &[u8] = include_bytes!("../../../../fixtures/fonts/KotonTestSerif-Regular.otf");
const SANS: &[u8] = include_bytes!("../../../../fixtures/fonts/KotonTestSans-Regular.otf");

pub(crate) const TEST_FONT_SIZE: f32 = 16.0;
pub(crate) const TEST_LINE_HEIGHT: f32 = 24.0;
pub(crate) const TEST_ANNOTATION_EXTENT: f32 = 8.0;
pub(crate) const TEST_ANNOTATION_BAND: f32 = 16.0;
pub(crate) const TEST_CHARACTER_BAND: f32 = 16.0;
pub(crate) const TEST_BODY_ASCENDER: f32 = 14.08;
pub(crate) const TEST_BODY_DESCENDER: f32 = -1.92;
pub(crate) const TEST_ANNOTATION_ASCENDER: f32 = 7.04;
pub(crate) const TEST_ANNOTATION_DESCENDER: f32 = -0.96;

pub(crate) fn test_font() -> Font {
    Font::from_data(SERIF, 0).expect("the serif font loads")
}

pub(crate) fn test_fonts() -> [Font; 2] {
    [
        test_font(),
        Font::from_data(SANS, 0).expect("the sans font loads"),
    ]
}

/// Returns the left, top, right, and bottom of the ink of a glyph drawn
/// upright at the origin, with y growing downward.
pub(crate) fn glyph_ink(font: &Font, glyph_id: u32, font_size: f32) -> [f32; 4] {
    let outlines = font.face().outline_glyphs();
    let outline = outlines
        .get(GlyphId::new(glyph_id))
        .expect("the glyph has an outline");
    let mut points = OutlinePoints::default();
    outline
        .draw(&DrawOptions::new(), DrawMemory::default(), &mut points)
        .expect("the outline is valid");
    let scale = font_size / f32::from(font.face().units_per_em());
    let points = points.0.iter().map(|&(x, y)| [x * scale, -y * scale]);
    points.fold(
        [
            f32::INFINITY,
            f32::INFINITY,
            f32::NEG_INFINITY,
            f32::NEG_INFINITY,
        ],
        |[left, top, right, bottom], [x, y]| [left.min(x), top.min(y), right.max(x), bottom.max(y)],
    )
}

/// Points on an outline, which are close to each other on its curves.
#[derive(Default)]
struct OutlinePoints(Vec<(f32, f32)>);

impl OutlinePoints {
    const PER_CURVE: u16 = 256;

    fn add_curve(&mut self, point: impl Fn(f32) -> (f32, f32)) {
        let places = (1..=Self::PER_CURVE).map(|part| f32::from(part) / f32::from(Self::PER_CURVE));
        self.0.extend(places.map(point));
    }
}

impl PathSink for OutlinePoints {
    fn move_to(&mut self, x: f32, y: f32) {
        self.0.push((x, y));
    }

    fn line_to(&mut self, x: f32, y: f32) {
        self.0.push((x, y));
    }

    fn quad_to(&mut self, cx0: f32, cy0: f32, x: f32, y: f32) {
        let start = *self.0.last().expect("a contour starts with a point");
        let between = |a: f32, b: f32, t: f32| a + (b - a) * t;
        let value = |a, b, c, t| between(between(a, b, t), between(b, c, t), t);
        self.add_curve(|t| (value(start.0, cx0, x, t), value(start.1, cy0, y, t)));
    }

    fn curve_to(&mut self, cx0: f32, cy0: f32, cx1: f32, cy1: f32, x: f32, y: f32) {
        let start = *self.0.last().expect("a contour starts with a point");
        let between = |a: f32, b: f32, t: f32| a + (b - a) * t;
        let quadratic = |a, b, c, t| between(between(a, b, t), between(b, c, t), t);
        let value = |a, b, c, d, t| between(quadratic(a, b, c, t), quadratic(b, c, d, t), t);
        let point = |t| {
            (
                value(start.0, cx0, cx1, x, t),
                value(start.1, cy0, cy1, y, t),
            )
        };
        self.add_curve(point);
    }

    fn close(&mut self) {}
}

pub(crate) fn glyph_h_advance(font: &Font, glyph_id: u32, font_size: f32) -> f32 {
    let shaper = ShaperFont::new(font.face());
    let scale = font_size / f32::from(font.face().units_per_em());
    shaper.default_glyph_h_advance(GlyphId::new(glyph_id)) as f32 * scale
}

pub(crate) fn text_style(font: &Font, font_size: f32, mode: WritingMode) -> TextStyle<'_> {
    TextStyle {
        font,
        fonts: font.into(),
        sizes: FontSizes::new(font_size, f32::MAX),
        font_size,
        mode,
        has_ligatures: true,
    }
}

/// Returns the format of lines that fill `measure`, and that end at the same place with a
/// `justification`.
pub(crate) fn line_format(measure: Measure, justification: Option<Justification>) -> LineFormat {
    let alignment = justification.map_or(Alignment::Start, Alignment::Justify);
    LineFormat::new(
        &ParagraphFormat::default(),
        measure,
        measure.font_size,
        alignment,
        None,
    )
}

/// Returns the format of lines that fill `measure` with the default options.
pub(crate) fn justified(measure: Measure) -> LineFormat {
    line_format(measure, Some(Justification::default()))
}

/// Returns the advances of the glyphs of `text` in a horizontal line.
pub(crate) fn horizontal_advances(font: &Font, text: &str, font_size: f32) -> Vec<f32> {
    shape_letters(font.face(), text, font_size, Direction::LeftToRight)
        .iter()
        .map(|glyph| glyph.advance)
        .collect()
}

/// The conditions of a layout into pages. The pages have the place of the hanging marks in
/// addition to their size.
#[derive(Debug, Clone)]
pub(crate) struct PageOptions {
    pub(crate) page_width: f32,
    pub(crate) page_height: f32,
    pub(crate) font_size: f32,
    pub(crate) line_height: f32,
    pub(crate) mode: WritingMode,
}

impl PageOptions {
    pub(crate) fn options(&self) -> LayoutOptions {
        LayoutOptions::new(self.font_size).with_line_height(self.line_height)
    }

    pub(crate) fn frame(&self) -> Frame {
        let hanging = self.font_size / 2.0;
        let (width, height) = match self.mode {
            WritingMode::HorizontalTb => (self.page_width + hanging, self.page_height),
            WritingMode::VerticalRl => (self.page_width, self.page_height + hanging),
        };
        Frame::page(self.mode, width, height)
    }
}

pub(crate) fn horizontal_options(page_width: f32, page_height: f32) -> PageOptions {
    PageOptions {
        page_width,
        page_height,
        font_size: TEST_FONT_SIZE,
        line_height: TEST_LINE_HEIGHT,
        mode: WritingMode::HorizontalTb,
    }
}

pub(crate) fn vertical_options(page_width: f32, page_height: f32) -> PageOptions {
    PageOptions {
        mode: WritingMode::VerticalRl,
        ..horizontal_options(page_width, page_height)
    }
}

/// The glyphs of a page, divided by their roles.
#[derive(Debug)]
pub(crate) struct PageGlyphs {
    pub(crate) start: TextPosition,
    pub(crate) body: RoleGlyphs,
    pub(crate) ruby: RoleGlyphs,
    pub(crate) emphasis: RoleGlyphs,
}

#[derive(Debug, Default, PartialEq)]
pub(crate) struct RoleGlyphs {
    /// It is 0 without glyphs.
    pub(crate) font_size: f32,
    pub(crate) upright: Vec<PageGlyph>,
    pub(crate) sideways: Vec<PageGlyph>,
}

/// The number and the origin of a glyph.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct PageGlyph {
    pub(crate) glyph_id: u32,
    pub(crate) x: f32,
    pub(crate) y: f32,
}

pub(crate) fn placed_glyphs(run: &GlyphRun<'_>) -> Vec<PageGlyph> {
    run.glyphs()
        .map(|glyph| PageGlyph {
            glyph_id: glyph.id(),
            x: glyph.origin().x,
            y: glyph.origin().y,
        })
        .collect()
}

pub(crate) fn page_glyphs(page: Page<'_>) -> PageGlyphs {
    let mut glyphs = PageGlyphs {
        start: page.range().start(),
        body: RoleGlyphs::default(),
        ruby: RoleGlyphs::default(),
        emphasis: RoleGlyphs::default(),
    };
    for item in page.items() {
        let Item::Glyphs(run) = item else {
            panic!("{item:?} is not a run of glyphs");
        };
        let role = match run.role() {
            Role::Body => &mut glyphs.body,
            Role::Ruby => &mut glyphs.ruby,
            Role::Emphasis => &mut glyphs.emphasis,
            Role::Underline | Role::NoteMark | Role::NoteSeparator | Role::TableRule => {
                panic!("{run:?} is not expected")
            }
        };
        role.font_size = run.size();
        match run.orientation() {
            GlyphOrientation::Upright => role.upright = placed_glyphs(&run),
            GlyphOrientation::Sideways => role.sideways = placed_glyphs(&run),
        }
    }
    glyphs
}

pub(crate) fn layout_pages(
    font: &Font,
    document: &Document,
    options: &PageOptions,
) -> Vec<PageGlyphs> {
    let layout = Layout::new(document, font, &options.options(), options.frame());
    let layout = layout.expect("the layout succeeds");
    layout.pages().map(page_glyphs).collect()
}

pub(crate) fn layout_runs(
    font: &Font,
    paragraph: Paragraph,
    options: PageOptions,
) -> Vec<PageGlyphs> {
    layout_pages(font, &Document::from_iter([paragraph.into()]), &options)
}

pub(crate) fn layout_paragraphs(
    font: &Font,
    paragraphs: &[&str],
    page_width: f32,
    page_height: f32,
) -> Vec<PageGlyphs> {
    let options = horizontal_options(page_width, page_height);
    layout_pages(font, &paragraph_document(paragraphs), &options)
}

pub(crate) fn paragraph_document(paragraphs: &[&str]) -> Document {
    let paragraphs = paragraphs.iter().map(|&text| Paragraph::from(text));
    paragraphs.map(Into::into).collect()
}

/// Returns the block and the offset at which each page starts.
pub(crate) fn page_starts(pages: &[PageGlyphs]) -> Vec<(usize, usize)> {
    pages
        .iter()
        .map(|page| (page.start.block, page.start.offset))
        .collect()
}

pub(crate) fn line_text<'a>(text: &'a str, lines: &[TextLine], index: usize) -> &'a str {
    let start = lines[index].start_byte;
    let end = lines
        .get(index + 1)
        .map_or(text.len(), |next| next.start_byte);
    &text[start..end]
}

/// Shapes `text` in the script of its first letter that is not Japanese, if it has one.
pub(super) fn shape_letters(
    font: &ShapingFont,
    text: &str,
    font_size: f32,
    direction: Direction,
) -> Vec<RunGlyph> {
    let mut scripts = text.chars().map(|character| {
        let class = classify(character, None, None, WritingMode::HorizontalTb);
        ShapingScript::of(character, class)
    });
    let is_other = |script: &ShapingScript| *script != ShapingScript::Japanese;
    let script = scripts.find(is_other).unwrap_or(ShapingScript::Japanese);
    let shaping = Shaping {
        direction,
        script,
        has_ligatures: true,
    };
    shape_run(font, text, font_size, shaping)
}

/// A fixed sequence that looks random.
pub(crate) struct Random(pub(crate) u64);

impl Random {
    /// Returns a number below `limit`.
    pub(crate) fn below(&mut self, limit: usize) -> usize {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        (self.0 >> 33) as usize % limit
    }

    /// Returns one of `items`.
    pub(crate) fn pick<T: Copy>(&mut self, items: &[T]) -> T {
        items[self.below(items.len())]
    }
}
