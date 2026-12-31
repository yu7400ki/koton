use std::ops::Range;

use crate::document::Image;
use crate::font::Font;
use crate::geometry::{Point, Rect};
use crate::layout::{Layout, Strand};
use crate::position::TextPosition;

/// Receives what a page consists of.
pub trait Painter {
    /// Fills the glyphs of `run`, each at [`Glyph::transform`].
    fn glyphs(&mut self, run: GlyphRun<'_>);
    /// Fills the rectangle of `shape`.
    fn rectangle(&mut self, shape: Shape);
    /// Fills the ellipse that touches the four sides of the rectangle of `shape`.
    fn ellipse(&mut self, shape: Shape);
    /// Draws the image into its rectangle.
    fn image(&mut self, image: PlacedImage<'_>);
}

/// Something to draw.
#[derive(Debug, Clone)]
#[non_exhaustive]
pub enum Item<'a> {
    /// Glyphs of the font.
    Glyphs(GlyphRun<'a>),
    /// A line, or a figure that stands in for glyphs.
    Shape(Shape),
    /// An image of the document.
    Image(PlacedImage<'a>),
}

/// A glyph and its origin on the page.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct PlacedGlyph {
    pub(crate) glyph_id: u32,
    pub(crate) x: f32,
    pub(crate) y: f32,
    /// The bytes that the glyph stands for: of the block for the body, and of the text of all
    /// annotations for ruby and the marks of notes.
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

    /// Returns the font of the glyphs.
    #[must_use]
    pub fn font(&self) -> &'a Font {
        &self.layout.fonts()[self.strand.font_index]
    }

    /// Returns the index of the font in [`Layout::fonts`].
    #[must_use]
    pub fn font_index(&self) -> usize {
        self.strand.font_index
    }

    /// Returns the font size of the glyphs.
    #[must_use]
    pub fn size(&self) -> f32 {
        self.strand.size
    }

    /// Returns what the glyphs are in the text.
    #[must_use]
    pub fn role(&self) -> Role {
        self.strand.role
    }

    /// Returns whether the glyphs are turned.
    #[must_use]
    pub fn orientation(&self) -> GlyphOrientation {
        self.strand.orientation
    }

    /// Returns the lines that the run is taken from.
    #[must_use]
    pub fn lines(&self) -> Range<usize> {
        self.lines.clone()
    }

    /// Returns the glyphs of the run.
    pub fn glyphs(&self) -> impl ExactSizeIterator<Item = Glyph<'a>> + use<'a> {
        let Self { layout, strand, .. } = *self;
        self.glyph_range().map(move |index| Glyph {
            layout,
            strand,
            index,
        })
    }

    /// Returns the glyphs of `line`, counted from the first glyph of the run.
    #[must_use]
    pub fn glyphs_of_line(&self, line: usize) -> Range<usize> {
        if !self.lines.contains(&line) {
            return 0..0;
        }
        let first = self.glyph_range().start;
        let glyphs = self.strand.glyphs_of_lines(line..line + 1);
        glyphs.start - first..glyphs.end - first
    }

    /// Returns the glyphs of the run, counted from the first glyph of the layout.
    fn glyph_range(&self) -> Range<usize> {
        self.strand.glyphs_of_lines(self.lines.clone())
    }
}

/// A glyph and its place on the page.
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

    /// Returns the number of the glyph in the font. A damaged font can have numbers beyond those
    /// of its glyphs.
    #[must_use]
    pub fn id(&self) -> u32 {
        self.placed().glyph_id
    }

    /// Returns the origin of the glyph on the page.
    #[must_use]
    pub fn origin(&self) -> Point {
        let PlacedGlyph { x, y, .. } = self.placed();
        Point { x, y }
    }

    /// Returns `[a, b, c, d, e, f]`, which moves a point `(x, y)` of the outline at the size of the run,
    /// with `y` downward, to `(a * x + c * y + e, b * x + d * y + f)` on the page.
    ///
    /// The outlines in a font have `y` upward, so that a program that draws them changes the sign of `y`:
    ///
    /// ```
    /// use koton::{Glyph, Point};
    ///
    /// /// Returns the place on the page of a point of an outline, whose coordinates are in the units of
    /// /// the font.
    /// fn place(glyph: Glyph<'_>, size: f32, units_per_em: f32, (x, y): (f32, f32)) -> Point {
    ///     let (x, y) = (x * size / units_per_em, -y * size / units_per_em);
    ///     let [a, b, c, d, e, f] = glyph.transform();
    ///     Point { x: a * x + c * y + e, y: b * x + d * y + f }
    /// }
    /// # let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../fixtures/fonts/minimal/complete.ttf");
    /// # let font = koton::Font::from_data(std::fs::read(path)?, 0)?;
    /// # let document = koton::Document::from_iter([koton::Paragraph::from("山abc川").into()]);
    /// # let frame = koton::Frame::grid(koton::WritingMode::VerticalRl, 10, 1);
    /// # let layout = koton::Layout::new(&document, &font, &koton::LayoutOptions::new(16.0), frame)?;
    /// # let page = layout.page(0).ok_or("a page")?;
    /// # let mut turned = 0;
    /// # for item in page.items() {
    /// #     let koton::Item::Glyphs(run) = item else { continue };
    /// #     for glyph in run.glyphs() {
    /// #         let origin = glyph.origin();
    /// #         let above = place(glyph, run.size(), 1000.0, (0.0, 500.0));
    /// #         match run.orientation() {
    /// #             koton::GlyphOrientation::Upright => assert_eq!((above.x, above.y), (origin.x, origin.y - 8.0)),
    /// #             koton::GlyphOrientation::Sideways => {
    /// #                 assert_eq!((above.x, above.y), (origin.x + 8.0, origin.y));
    /// #                 turned += 1;
    /// #             }
    /// #         }
    /// #     }
    /// # }
    /// # assert_eq!(turned, 3);
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    ///
    /// The module [`svg`] of the examples draws the outlines of a page with the crate `read-fonts`.
    ///
    /// [`svg`]: https://github.com/yu7400ki/koton/blob/main/crates/koton/examples/svg/mod.rs
    #[must_use]
    pub fn transform(&self) -> [f32; 6] {
        let Point { x, y } = self.origin();
        match self.strand.orientation {
            GlyphOrientation::Upright => [1.0, 0.0, 0.0, 1.0, x, y],
            GlyphOrientation::Sideways => [0.0, 1.0, -1.0, 0.0, x, y],
        }
    }

    /// Returns the characters that the glyph stands for. When several glyphs stand for the same
    /// characters, the first one returns them. An emphasis mark returns `None`.
    ///
    /// The invisible characters that the font lacks can have no glyph. [`Document::text`] returns
    /// the whole text of a range.
    ///
    /// [`Document::text`]: crate::Document::text
    #[must_use]
    pub fn text(&self) -> Option<&'a str> {
        let glyph = self.placed();
        let range = glyph.text_start as usize..glyph.text_end as usize;
        let text = match self.strand.role {
            Role::Body => {
                let line = self.strand.line_of_glyph(self.index);
                self.layout.text_of_line(line)
            }
            Role::Ruby | Role::NoteMark => self.layout.annotation_text(),
            Role::Emphasis | Role::Underline | Role::NoteSeparator | Role::TableRule => {
                return None;
            }
        };
        text.get(range).filter(|text| !text.is_empty())
    }
}

/// What a glyph or a shape is in the text.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Role {
    /// A character of a paragraph.
    Body,
    /// A character of a ruby.
    Ruby,
    /// A mark that emphasizes a character.
    Emphasis,
    /// A line along the characters of a paragraph.
    Underline,
    /// A character of the mark of a note.
    NoteMark,
    /// The line between the body and the notes of a page.
    NoteSeparator,
    /// A rule of a table.
    TableRule,
}

/// The direction of a glyph on the page.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum GlyphOrientation {
    /// As in the font.
    Upright,
    /// Turned clockwise by 90 degrees.
    Sideways,
}

/// A line, or a figure that stands in for glyphs.
#[derive(Debug, Clone, Copy, PartialEq)]
#[non_exhaustive]
pub struct Shape {
    /// The figure to fill.
    pub kind: ShapeKind,
    /// What the shape is in the text.
    pub role: Role,
    /// The index of the line that has the shape. For [`Role::NoteSeparator`], it is the first line of the
    /// notes, and for [`Role::TableRule`], a line of a row beside the rule.
    pub line: usize,
    /// The sides of the shape on the page.
    pub rect: Rect,
}

/// The figure of a [`Shape`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum ShapeKind {
    /// The rectangle of the shape, which is a line or stands in for a dash.
    Rectangle,
    /// The ellipse that touches the four sides of the rectangle. It stands in for an emphasis mark.
    Ellipse,
}

/// An image and its place on the page.
#[derive(Debug, Clone, Copy, PartialEq)]
#[non_exhaustive]
pub struct PlacedImage<'a> {
    /// The image of the document.
    pub image: &'a Image,
    /// The start of the characters in the place of which the image is, or of the block that is the
    /// image.
    pub position: TextPosition,
    /// The index of the line that has the image.
    pub line: usize,
    /// The rectangle to draw the image into.
    pub rect: Rect,
}
