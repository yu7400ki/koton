//! The assembly of a layout from its blocks.

use super::places::Places;
use super::{LayoutError, LayoutInner, LineImage, MissingCharacter, PlacedCharacter, PlacedLine};
use crate::document::{Document, Image};
use crate::drawing::{Orientation, PlacedGlyph, Role, Strand};
use crate::font::Font;
use crate::geometry::Rect;
use crate::options::{Frame, LayoutOptions, Metrics, WritingMode};
use crate::position::TextPosition;
use crate::typeset::{ComposedParagraph, GlyphPlacement, LineGlyph};

/// The greatest number of bytes, lines, or glyphs of a layout.
///
/// It lets the offsets in the texts fit in `u32`.
pub(super) const COUNT_LIMIT: usize = i32::MAX as usize;

pub(super) fn check_count(count: usize, limit: usize) -> Result<(), LayoutError> {
    if count <= limit {
        Ok(())
    } else {
        Err(LayoutError::TooLarge)
    }
}

/// Puts the lines and the images of a document in their places.
pub(super) struct LayoutBuilder {
    frame: Frame,
    metrics: Metrics,
    places: Places,
    strands: Strands,
    lines: Vec<PlacedLine>,
    page_starts: Vec<usize>,
    characters: Vec<PlacedCharacter>,
    images: Vec<LineImage>,
    ruby_text: String,
    missing_characters: Vec<MissingCharacter>,
}

impl LayoutBuilder {
    pub(super) fn new(frame: Frame, metrics: Metrics) -> Self {
        Self {
            frame,
            metrics,
            places: Places::new(frame, metrics),
            strands: Strands::new(metrics.font_size),
            lines: Vec::new(),
            page_starts: Vec::new(),
            characters: Vec::new(),
            images: Vec::new(),
            ruby_text: String::new(),
            missing_characters: Vec::new(),
        }
    }

    /// Returns the greatest of the numbers that the layout limits.
    pub(super) fn count(&self) -> usize {
        self.lines
            .len()
            .max(self.places.taken())
            .max(self.strands.glyph_count())
    }

    /// Returns the page of the next line, which takes the place at `place` of it.
    fn page_with(&mut self, place: usize) -> usize {
        if place == 0 {
            self.page_starts.push(self.lines.len());
        }
        self.page_starts.len() - 1
    }

    /// Adds the lines of the paragraph at `block`.
    pub(super) fn push_paragraph(&mut self, block: usize, paragraph: ComposedParagraph) {
        let missing = paragraph.missing_characters.into_iter();
        self.missing_characters
            .extend(missing.map(|(offset, character)| MissingCharacter {
                character,
                position: TextPosition { block, offset },
            }));
        for line in paragraph.lines {
            let place = self.places.take_line();
            let page = self.page_with(place);
            let origin = self.frame.line_origin(&self.metrics, place);
            self.strands
                .push_line(origin, &line.glyphs, self.ruby_text.len());
            let first_character = self.characters.len();
            let characters = line.characters.iter().map(|character| PlacedCharacter {
                offset: character.start_byte as u32,
                start: character.start,
            });
            self.characters.extend(characters);
            self.lines.push(PlacedLine {
                page,
                start: TextPosition {
                    block,
                    offset: line.start_byte,
                },
                rect: self.line_rect(place, origin, line.extent),
                characters: first_character..self.characters.len(),
            });
        }
        self.ruby_text.push_str(&paragraph.ruby_text);
    }

    /// Adds the image at `block`. `is_last` states whether neither a line nor an image follows.
    pub(super) fn push_image(&mut self, block: usize, image: &Image, is_last: bool) {
        let (place, rect) = self.places.take_image(image.size, is_last);
        let page = self.page_with(place);
        self.images.push(LineImage {
            line: self.lines.len(),
            image: image.clone(),
        });
        self.strands.push_line((0.0, 0.0), &[], 0);
        self.lines.push(PlacedLine {
            page,
            start: TextPosition { block, offset: 0 },
            rect,
            characters: self.characters.len()..self.characters.len(),
        });
    }

    pub(super) fn end_page(&mut self) {
        self.places.end_page();
    }

    pub(super) fn finish(
        mut self,
        document: &Document,
        font: &Font,
        options: &LayoutOptions,
    ) -> LayoutInner {
        self.page_starts.push(self.lines.len());
        LayoutInner {
            document: document.clone(),
            options: options.clone(),
            frame: self.frame,
            metrics: self.metrics,
            fonts: vec![font.clone()],
            page_size: self.frame.page_size(&self.metrics, self.places.taken()),
            lines: self.lines,
            page_starts: self.page_starts,
            strands: self.strands.finish(),
            characters: self.characters,
            images: self.images,
            ruby_text: self.ruby_text,
            missing_characters: self.missing_characters,
        }
    }

    /// Returns the rectangle of a line of `extent` at `place` on its page.
    fn line_rect(&self, place: usize, origin: (f32, f32), extent: f32) -> Rect {
        let mode = self.frame.writing_mode();
        let metrics = &self.metrics;
        let across = match mode {
            WritingMode::HorizontalTb => {
                let top = metrics.annotation_band + place as f32 * metrics.line_height;
                (top, top + metrics.column_width)
            }
            WritingMode::VerticalRl => {
                let half = metrics.column_width / 2.0;
                (origin.0 - half, origin.0 + half)
            }
        };
        Rect::from_sides(mode, (0.0, extent), across)
    }
}

/// Every combination of role and orientation, in the order of [`Layout::glyph_runs`].
const STRANDS: [(Role, Orientation); 6] = [
    (Role::Body, Orientation::Upright),
    (Role::Body, Orientation::Sideways),
    (Role::Ruby, Orientation::Upright),
    (Role::Ruby, Orientation::Sideways),
    (Role::Emphasis, Orientation::Upright),
    (Role::Emphasis, Orientation::Sideways),
];

/// Collects the glyphs of the lines of a layout.
struct Strands([Strand; STRANDS.len()]);

impl Strands {
    fn new(font_size: f32) -> Self {
        Self(STRANDS.map(|(role, orientation)| Strand {
            font_index: 0,
            size: match role {
                Role::Body => font_size,
                Role::Ruby | Role::Emphasis => Font::annotation_font_size(font_size),
            },
            role,
            orientation,
            glyphs: Vec::new(),
            line_starts: Vec::new(),
        }))
    }

    /// Adds a line with `glyphs`, which are relative to `origin`. The text of its rubies starts
    /// at `ruby_start` of that of all rubies.
    fn push_line(&mut self, origin: (f32, f32), glyphs: &[LineGlyph], ruby_start: usize) {
        for strand in &mut self.0 {
            strand.line_starts.push(strand.glyphs.len());
        }
        let (origin_x, origin_y) = origin;
        for glyph in glyphs {
            let (orientation, x, y) = match glyph.placement {
                GlyphPlacement::Upright { x, y } => (Orientation::Upright, x, y),
                GlyphPlacement::Sideways { x, y } => (Orientation::Sideways, x, y),
            };
            let strand = self
                .0
                .iter_mut()
                .find(|strand| strand.role == glyph.role && strand.orientation == orientation);
            let text_start = match glyph.role {
                Role::Ruby => ruby_start,
                Role::Body | Role::Emphasis => 0,
            };
            if let Some(strand) = strand {
                strand.glyphs.push(PlacedGlyph {
                    glyph_id: glyph.glyph_id,
                    x: origin_x + x,
                    y: origin_y + y,
                    text_start: (text_start + glyph.text.start) as u32,
                    text_end: (text_start + glyph.text.end) as u32,
                });
            }
        }
    }

    fn glyph_count(&self) -> usize {
        self.0.iter().map(|strand| strand.glyphs.len()).sum()
    }

    /// Returns the strands with a glyph.
    fn finish(self) -> Vec<Strand> {
        self.0
            .into_iter()
            .filter(|strand| !strand.glyphs.is_empty())
            .map(|mut strand| {
                strand.line_starts.push(strand.glyphs.len());
                strand
            })
            .collect()
    }
}
