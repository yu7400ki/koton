//! The glyphs of a layout, which are together when they are drawn alike.

use std::collections::HashMap;
use std::ops::Range;

use crate::drawing::{GlyphOrientation, PlacedGlyph, Role};
use crate::typeset::{GlyphPlacement, LineGlyph};

/// The glyphs of a layout with one font, size, role, and orientation.
#[derive(Debug)]
pub(crate) struct Strand {
    pub(crate) font_index: usize,
    pub(crate) size: f32,
    pub(crate) role: Role,
    pub(crate) orientation: GlyphOrientation,
    pub(crate) glyphs: Vec<PlacedGlyph>,
    /// The lines that have glyphs of the strand.
    lines: Vec<StrandLine>,
}

#[derive(Debug, Clone, Copy)]
struct StrandLine {
    line: u32,
    first_glyph: u32,
}

impl Strand {
    /// Returns the glyphs of `lines`.
    pub(crate) fn glyphs_of_lines(&self, lines: Range<usize>) -> Range<usize> {
        let first_from = |line: usize| {
            let index = self
                .lines
                .partition_point(|strand_line| (strand_line.line as usize) < line);
            self.lines
                .get(index)
                .map_or(self.glyphs.len(), |line| line.first_glyph as usize)
        };
        first_from(lines.start)..first_from(lines.end)
    }

    /// Returns the line of the glyph at `index`.
    pub(crate) fn line_of_glyph(&self, index: usize) -> usize {
        let following = self
            .lines
            .partition_point(|line| line.first_glyph as usize <= index);
        self.lines[following - 1].line as usize
    }
}

/// The strands of a layout in the order of [`Layout::glyph_runs`], and those of each line.
///
/// [`Layout::glyph_runs`]: super::Layout::glyph_runs
#[derive(Debug)]
pub(super) struct Strands {
    strands: Vec<Strand>,
    /// The indexes of the strands of the lines, one line after another.
    of_lines: Vec<u32>,
    /// The first index of each line in `of_lines`, and the number of them at the end.
    line_starts: Vec<u32>,
}

impl Strands {
    pub(super) fn all(&self) -> &[Strand] {
        &self.strands
    }

    /// Returns the strands with a glyph in one of `lines`.
    pub(super) fn of_lines(&self, lines: Range<usize>) -> impl Iterator<Item = &Strand> {
        let [start, end] = [lines.start, lines.end].map(|line| self.line_starts[line] as usize);
        let of_each_line = &self.of_lines[start..end];
        // A page has a few of many strands, and a continuous surface has all of a few.
        let indexes = if of_each_line.len() < self.strands.len() {
            let mut indexes = of_each_line.to_vec();
            indexes.sort_unstable();
            indexes.dedup();
            indexes
        } else {
            let has_glyphs = |&index: &u32| {
                let strand = &self.strands[index as usize];
                !strand.glyphs_of_lines(lines.clone()).is_empty()
            };
            let all = 0..self.strands.len() as u32;
            all.filter(has_glyphs).collect()
        };
        let strands = indexes.into_iter();
        strands.map(|index| &self.strands[index as usize])
    }
}

/// Collects the glyphs of the lines of a layout.
#[derive(Default)]
pub(super) struct StrandsBuilder {
    strands: Vec<Strand>,
    /// The index of the strand with each font, size, role, and orientation.
    indexes: HashMap<(usize, u32, Role, GlyphOrientation), usize>,
    /// The strand of the last glyph.
    last: usize,
    of_lines: Vec<u32>,
    line_starts: Vec<u32>,
    glyph_count: usize,
}

impl StrandsBuilder {
    /// Returns the index of the strand for glyphs like `glyph` with this orientation.
    fn strand(&mut self, glyph: &LineGlyph, orientation: GlyphOrientation) -> usize {
        let &LineGlyph {
            font, size, role, ..
        } = glyph;
        let is_wanted = |strand: &Strand| {
            strand.role == role
                && strand.orientation == orientation
                && strand.size == size
                && strand.font_index == font
        };
        if !self.strands.get(self.last).is_some_and(is_wanted) {
            let key = (font, size.to_bits(), role, orientation);
            self.last = *self.indexes.entry(key).or_insert_with(|| {
                self.strands.push(Strand {
                    font_index: font,
                    size,
                    role,
                    orientation,
                    glyphs: Vec::new(),
                    lines: Vec::new(),
                });
                self.strands.len() - 1
            });
        }
        self.last
    }

    /// Adds a line with `glyphs`, which are relative to `origin`. The text of its paragraph starts at
    /// `text_start` of that of its block, and the text of its annotations at `annotation_start` of
    /// that of all annotations.
    pub(super) fn push_line(
        &mut self,
        origin: (f32, f32),
        glyphs: &[LineGlyph],
        text_start: usize,
        annotation_start: usize,
    ) {
        let line = self.line_starts.len() as u32;
        self.line_starts.push(self.of_lines.len() as u32);
        let (origin_x, origin_y) = origin;
        for glyph in glyphs {
            let (orientation, x, y) = match glyph.placement {
                GlyphPlacement::Upright { x, y } => (GlyphOrientation::Upright, x, y),
                GlyphPlacement::Sideways { x, y } => (GlyphOrientation::Sideways, x, y),
            };
            let text_start = match glyph.role {
                Role::Ruby | Role::NoteMark => annotation_start,
                Role::Body => text_start,
                Role::Emphasis | Role::Underline | Role::NoteSeparator | Role::TableRule => 0,
            };
            let index = self.strand(glyph, orientation);
            let strand = &mut self.strands[index];
            if strand.lines.last().is_none_or(|last| last.line != line) {
                strand.lines.push(StrandLine {
                    line,
                    first_glyph: strand.glyphs.len() as u32,
                });
                self.of_lines.push(index as u32);
            }
            strand.glyphs.push(PlacedGlyph {
                glyph_id: glyph.glyph_id,
                x: origin_x + x,
                y: origin_y + y,
                text_start: (text_start + glyph.text.start) as u32,
                text_end: (text_start + glyph.text.end) as u32,
            });
        }
        self.glyph_count += glyphs.len();
    }

    pub(super) fn glyph_count(&self) -> usize {
        self.glyph_count
    }

    pub(super) fn finish(mut self) -> Strands {
        self.line_starts.push(self.of_lines.len() as u32);
        let mut strands: Vec<(usize, Strand)> = self.strands.into_iter().enumerate().collect();
        let rank = |strand: &Strand| {
            let kind = (strand.role as u8, strand.orientation as u8);
            (kind, strand.font_index)
        };
        strands.sort_by(|(_, a), (_, b)| {
            let by_size = || b.size.total_cmp(&a.size);
            rank(a).cmp(&rank(b)).then_with(by_size)
        });
        let mut places = vec![0; strands.len()];
        for (place, &(index, _)) in strands.iter().enumerate() {
            places[index] = place as u32;
        }
        for index in &mut self.of_lines {
            *index = places[*index as usize];
        }
        Strands {
            strands: strands.into_iter().map(|(_, strand)| strand).collect(),
            of_lines: self.of_lines,
            line_starts: self.line_starts,
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::document::{Decoration, Document, Paragraph, ParagraphFormat};
    use crate::drawing::{GlyphRun, Item};
    use crate::font_set::FontSet;
    use crate::layout::Layout;
    use crate::options::{Frame, LayoutOptions, WritingMode};
    use crate::typeset::test_support::test_font;

    const PARAGRAPH_COUNT: usize = 60;

    /// Returns a document whose paragraphs have a size and a font of their own.
    fn varied_layout(frame: Frame) -> Layout {
        let mut fonts = FontSet::new(test_font());
        let mut document = Document::new();
        for index in 0..PARAGRAPH_COUNT {
            let name = format!("font {index}");
            fonts = fonts.with_named(&name, test_font());
            let format = ParagraphFormat::new().with_scale(1.0 + index as f32 / 100.0);
            let named = Decoration::new().with_font(&name).with_ruby("かわ");
            let paragraph = Paragraph::from("山")
                .decorated("川", named)
                .text("Wi-Fiの山川山川");
            document.push(paragraph.with_format(format));
        }
        Layout::new(&document, fonts, &LayoutOptions::new(16.0), frame).expect("a layout")
    }

    #[test]
    fn many_styles_take_no_more_entries_than_glyphs() {
        let layout = varied_layout(Frame::grid(WritingMode::VerticalRl, 12, 10));
        let strands = &layout.0.strands;
        assert!(strands.all().len() > 3 * PARAGRAPH_COUNT);
        let entry_count: usize = strands.all().iter().map(|strand| strand.lines.len()).sum();
        let glyph_count: usize = strands.all().iter().map(|strand| strand.glyphs.len()).sum();
        assert_eq!(entry_count, strands.of_lines.len());
        assert!(entry_count <= glyph_count);
    }

    #[test]
    fn a_page_has_the_runs_with_glyphs_on_it_in_their_order() {
        let vertical = Frame::grid(WritingMode::VerticalRl, 12, 10);
        for frame in [vertical, Frame::continuous(200.0)] {
            let layout = varied_layout(frame);
            for page in layout.pages() {
                let runs = page.items().filter_map(|item| match item {
                    Item::Glyphs(run) => Some(run),
                    _ => None,
                });
                let glyphs = |run: &GlyphRun<'_>| -> Vec<_> {
                    run.glyphs()
                        .map(|glyph| (glyph.id(), glyph.origin()))
                        .collect()
                };
                let of_page: Vec<_> = runs
                    .map(|run| (run.font_index(), run.size(), glyphs(&run)))
                    .collect();
                let all = layout.glyph_runs().map(|run| {
                    let lines = page.lines().flat_map(|line| run.glyphs_of_line(line));
                    let of_run = glyphs(&run);
                    let of_lines: Vec<_> = lines.map(|index| of_run[index]).collect();
                    (run.font_index(), run.size(), of_lines)
                });
                let expected: Vec<_> = all.filter(|(_, _, glyphs)| !glyphs.is_empty()).collect();
                assert_eq!(of_page, expected);
            }
        }
    }
}
