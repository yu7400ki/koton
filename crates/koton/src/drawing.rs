use std::ops::Range;

use crate::document::Image;
use crate::font::Font;
use crate::geometry::{Point, Rect};
use crate::layout::Layout;

/// Receives what a page consists of.
pub trait Painter {
    /// Fills the glyphs of `run`, each at [`Glyph::transform`].
    fn glyphs(&mut self, run: GlyphRun<'_>);
    fn rectangle(&mut self, shape: Shape);
    /// Fills the ellipse that touches the four sides of the rectangle of `shape`.
    fn ellipse(&mut self, shape: Shape);
    fn image(&mut self, image: PlacedImage<'_>);
}

#[derive(Debug, Clone)]
#[non_exhaustive]
pub enum Item<'a> {
    Glyphs(GlyphRun<'a>),
    Shape(Shape),
    Image(PlacedImage<'a>),
}

/// The glyphs of a layout with one font, size, role, and orientation.
#[derive(Debug)]
pub(crate) struct Strand {
    pub(crate) font_index: usize,
    pub(crate) size: f32,
    pub(crate) role: Role,
    pub(crate) orientation: Orientation,
    pub(crate) glyphs: Vec<PlacedGlyph>,
    /// The first glyph of each line, and the number of glyphs at the end.
    pub(crate) line_starts: Vec<usize>,
}

/// A glyph and its origin on the page.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct PlacedGlyph {
    pub(crate) glyph_id: u32,
    pub(crate) x: f32,
    pub(crate) y: f32,
    /// The bytes that the glyph stands for: of the block for the body, and of the text of all
    /// rubies for ruby.
    pub(crate) text_start: u32,
    pub(crate) text_end: u32,
}

/// Glyphs with one font, size, role, and orientation, in the order of the text.
#[derive(Debug, Clone)]
pub struct GlyphRun<'a> {
    layout: &'a Layout,
    strand: &'a Strand,
    lines: Range<usize>,
}

impl<'a> GlyphRun<'a> {
    /// `lines` are lines of `layout`, which has `strand`.
    pub(crate) fn new(layout: &'a Layout, strand: &'a Strand, lines: Range<usize>) -> Self {
        Self {
            layout,
            strand,
            lines,
        }
    }

    pub fn font(&self) -> &'a Font {
        &self.layout.fonts()[self.strand.font_index]
    }

    pub fn font_index(&self) -> usize {
        self.strand.font_index
    }

    pub fn size(&self) -> f32 {
        self.strand.size
    }

    pub fn role(&self) -> Role {
        self.strand.role
    }

    pub fn orientation(&self) -> Orientation {
        self.strand.orientation
    }

    pub fn lines(&self) -> Range<usize> {
        self.lines.clone()
    }

    pub fn glyphs(&self) -> impl ExactSizeIterator<Item = Glyph<'a>> + use<'a> {
        let Self { layout, strand, .. } = *self;
        self.glyph_range().map(move |index| Glyph {
            layout,
            strand,
            index,
        })
    }

    /// Returns the glyphs of `line`, counted from the first glyph of the run.
    pub fn glyphs_of_line(&self, line: usize) -> Range<usize> {
        if !self.lines.contains(&line) {
            return 0..0;
        }
        let first = self.glyph_range().start;
        let starts = &self.strand.line_starts;
        starts[line] - first..starts[line + 1] - first
    }

    /// Returns the glyphs of the run, counted from the first glyph of the layout.
    pub(crate) fn glyph_range(&self) -> Range<usize> {
        let starts = &self.strand.line_starts;
        starts[self.lines.start]..starts[self.lines.end]
    }
}

#[derive(Debug, Clone, Copy)]
pub struct Glyph<'a> {
    layout: &'a Layout,
    strand: &'a Strand,
    index: usize,
}

impl<'a> Glyph<'a> {
    fn placed(&self) -> PlacedGlyph {
        self.strand.glyphs[self.index]
    }

    pub fn id(&self) -> u32 {
        self.placed().glyph_id
    }

    /// Returns the origin of the glyph on the page.
    pub fn origin(&self) -> Point {
        let PlacedGlyph { x, y, .. } = self.placed();
        Point { x, y }
    }

    /// Returns `[a, b, c, d, e, f]`, which moves a point `(x, y)` of the outline at the size of the run,
    /// with `y` downward, to `(a * x + c * y + e, b * x + d * y + f)` on the page.
    pub fn transform(&self) -> [f32; 6] {
        let Point { x, y } = self.origin();
        match self.strand.orientation {
            Orientation::Upright => [1.0, 0.0, 0.0, 1.0, x, y],
            Orientation::Sideways => [0.0, 1.0, -1.0, 0.0, x, y],
        }
    }

    /// Returns the characters that the glyph stands for. When several glyphs stand for the same
    /// characters, the first one returns them. An emphasis mark returns `None`.
    pub fn text(&self) -> Option<&'a str> {
        let glyph = self.placed();
        let range = glyph.text_start as usize..glyph.text_end as usize;
        let text = match self.strand.role {
            Role::Body => {
                // The last line that starts at the glyph or before it has the glyph.
                let starts = &self.strand.line_starts;
                let line = starts.partition_point(|&start| start <= self.index) - 1;
                self.layout.text_of_line(line)
            }
            Role::Ruby => self.layout.ruby_text(),
            Role::Emphasis => return None,
        };
        text.get(range).filter(|text| !text.is_empty())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Role {
    Body,
    Ruby,
    Emphasis,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Orientation {
    Upright,
    /// Turned clockwise by 90 degrees.
    Sideways,
}

/// A figure that stands in for glyphs.
#[derive(Debug, Clone, Copy, PartialEq)]
#[non_exhaustive]
pub struct Shape {
    pub kind: ShapeKind,
    pub role: Role,
    pub line: usize,
    pub rect: Rect,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum ShapeKind {
    Rectangle,
    Ellipse,
}

#[derive(Debug, Clone, Copy, PartialEq)]
#[non_exhaustive]
pub struct PlacedImage<'a> {
    pub image: &'a Image,
    pub block: usize,
    pub line: usize,
    pub rect: Rect,
}
