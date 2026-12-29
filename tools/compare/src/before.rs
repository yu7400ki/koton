//! The layouts of the implementation that koton replaces.

use std::sync::Arc;

use reference::layout::{
    FlowLayoutOptions, FlowLayoutResult, GlyphLayer, LayoutFont, LayoutOptions, LayoutPage,
    TextPosition, Typeface, WritingDirection, layout_document, layout_document_flow, load_font,
};

use crate::input::{Conditions, Document, EMPHASIS_MARK, Mode, Run};
use crate::snapshot::{Glyph, Glyphs, Kind, Length, Line, Measures, Page, Position, Snapshot};

pub struct Font {
    font: Arc<LayoutFont>,
    emphasis_mark: u32,
}

impl Font {
    pub fn new(data: Vec<u8>) -> Result<Self, String> {
        let font = load_font(Typeface::Mincho, data).map_err(|error| error.to_string())?;
        // The body of a page of the mark alone gives its glyph.
        let document = Document(vec![vec![Run {
            text: EMPHASIS_MARK.into(),
            ruby: String::new(),
            emphasis: false,
        }]]);
        let conditions = Conditions {
            mode: Mode::HorizontalPages,
            font_size: 10.0,
            line_height: 20.0,
            line_length: 100.0,
            depth: 100.0,
        };
        let pages = pages(&font, &document.to_json(), &conditions)?;
        let ids = pages
            .first()
            .map(|page| ids(&page.layers[0].upright_glyph_ids));
        let Some([emphasis_mark]) = ids.as_deref() else {
            return Err("the emphasis mark has no glyph".into());
        };
        Ok(Self {
            font,
            emphasis_mark: *emphasis_mark,
        })
    }

    pub fn snapshot(
        &self,
        document: &Document,
        conditions: &Conditions,
    ) -> Result<Snapshot, String> {
        let json = document.to_json();
        let one_line = conditions.with_one_line_on_a_page();
        let mut lines: Vec<Line> = pages(&self.font, &json, &one_line)?
            .iter()
            .map(|page| Line {
                start: position(document, page.start),
                counts: self.glyphs(&page.layers).each_ref().map(Vec::len),
                page: 0,
                across: [Length::new(0.0); 2],
            })
            .collect();
        let flow = flow(&self.font, &json, conditions)?;
        let mut measures = Measures {
            width: Length::new(conditions.width()),
            height: Length::new(conditions.height()),
            annotation_band: Length::new(flow.body_offset),
            line_extent: Length::new(flow.line_extent),
        };
        let pages: Vec<Page> = match conditions.mode {
            Mode::HorizontalPages | Mode::VerticalPages => pages(&self.font, &json, conditions)?
                .iter()
                .map(|page| Page {
                    start: position(document, page.start),
                    glyphs: self.glyphs(&page.layers),
                })
                .collect(),
            Mode::HorizontalSurface => {
                check_lines(document, &lines, &flow)?;
                measures.height = Length::new(flow.height);
                let glyphs = self.glyphs(&flow.layers);
                let start = lines.first().map(|line| line.start);
                start
                    .map(|start| Page { start, glyphs })
                    .into_iter()
                    .collect()
            }
        };

        let mut page = 0;
        let mut index_on_page = 0;
        for (index, line) in lines.iter_mut().enumerate() {
            if pages
                .get(page + 1)
                .is_some_and(|next| next.start == line.start)
            {
                page += 1;
                index_on_page = 0;
            }
            line.page = page;
            line.across = match conditions.mode {
                Mode::HorizontalSurface => Self::horizontal_sides(
                    conditions.font_size,
                    flow.body_offset + flow.lines[index].top,
                ),
                Mode::HorizontalPages => Self::horizontal_sides(
                    conditions.font_size,
                    flow.body_offset + index_on_page as f32 * conditions.line_height,
                ),
                Mode::VerticalPages => {
                    let half = Self::column_width(conditions.font_size) / 2.0;
                    let center = conditions.width()
                        - flow.body_offset
                        - half
                        - index_on_page as f32 * conditions.line_height;
                    [center - half, center + half]
                }
            }
            .map(Length::new);
            index_on_page += 1;
        }
        Ok(Snapshot {
            measures,
            pages,
            lines,
        })
    }

    /// Returns the size of the characters across a line.
    ///
    /// The Noto fonts have an ascender and a descender that are one em apart.
    fn column_width(font_size: f32) -> f32 {
        1000.0 * (font_size / 1000.0)
    }

    fn horizontal_sides(font_size: f32, top: f32) -> [f32; 2] {
        [top, top + Self::column_width(font_size)]
    }

    /// Divides the annotations into the ruby and the emphasis marks.
    fn glyphs(&self, layers: &[GlyphLayer]) -> Glyphs {
        let mut glyphs = Glyphs::default();
        let [body, annotation] = layers else {
            unreachable!("a page has two layers");
        };
        glyphs[Kind::Body as usize] = upright(body);
        glyphs[Kind::SidewaysBody as usize] = sideways(body);
        let is_ruby = |glyph: &Glyph| glyph.id != self.emphasis_mark;
        let (ruby, emphasis) = upright(annotation).into_iter().partition(is_ruby);
        glyphs[Kind::Ruby as usize] = ruby;
        glyphs[Kind::Emphasis as usize] = emphasis;
        let (ruby, emphasis) = sideways(annotation).into_iter().partition(is_ruby);
        glyphs[Kind::SidewaysRuby as usize] = ruby;
        glyphs[Kind::SidewaysEmphasis as usize] = emphasis;
        glyphs
    }
}

/// Checks that the lines of a surface are those of the pages with one line.
fn check_lines(document: &Document, lines: &[Line], flow: &FlowLayoutResult) -> Result<(), String> {
    let from_pages = lines.iter().map(|line| {
        let [body, sideways_body, annotations @ ..] = line.counts;
        (line.start, body + sideways_body, annotations.iter().sum())
    });
    let from_surface = flow.lines.iter().map(|line| {
        let start = position(document, line.start);
        (
            start,
            line.body_glyph_count as usize,
            line.annotation_glyph_count as usize,
        )
    });
    if from_pages.eq(from_surface) {
        Ok(())
    } else {
        Err("the lines of the surface are not those of the pages".into())
    }
}

fn pages(
    font: &Arc<LayoutFont>,
    json: &str,
    conditions: &Conditions,
) -> Result<Vec<LayoutPage>, String> {
    let options = LayoutOptions {
        page_width: conditions.width(),
        page_height: conditions.height(),
        font_size: conditions.font_size,
        line_height: conditions.line_height,
        direction: match conditions.mode {
            Mode::VerticalPages => WritingDirection::Vertical,
            _ => WritingDirection::Horizontal,
        },
    };
    let result = layout_document(Arc::clone(font), json.to_owned(), options);
    Ok(result.map_err(|error| error.to_string())?.pages)
}

fn flow(
    font: &Arc<LayoutFont>,
    json: &str,
    conditions: &Conditions,
) -> Result<FlowLayoutResult, String> {
    let options = FlowLayoutOptions {
        width: conditions.line_length,
        font_size: conditions.font_size,
        line_height: conditions.line_height,
    };
    layout_document_flow(Arc::clone(font), json.to_owned(), options)
        .map_err(|error| error.to_string())
}

fn position(document: &Document, position: TextPosition) -> Position {
    let paragraph = position.paragraph as usize;
    let mut units = position.offset as usize;
    let mut offset = 0;
    for character in document.0[paragraph]
        .iter()
        .flat_map(|run| run.text.chars())
    {
        if units == 0 {
            break;
        }
        units -= character.len_utf16();
        offset += character.len_utf8();
    }
    Position { paragraph, offset }
}

fn ids(bytes: &[u8]) -> Vec<u32> {
    let (chunks, _) = bytes.as_chunks::<2>();
    chunks
        .iter()
        .map(|&chunk| u16::from_le_bytes(chunk).into())
        .collect()
}

fn floats(bytes: &[u8]) -> Vec<f32> {
    let (chunks, _) = bytes.as_chunks::<4>();
    chunks
        .iter()
        .map(|&chunk| f32::from_le_bytes(chunk))
        .collect()
}

fn upright(layer: &GlyphLayer) -> Vec<Glyph> {
    let positions = floats(&layer.upright_glyph_positions);
    let (positions, _) = positions.as_chunks::<2>();
    ids(&layer.upright_glyph_ids)
        .into_iter()
        .zip(positions)
        .map(|(id, &[x, y])| Glyph::new(id, layer.font_size, [1.0, 0.0, 0.0, 1.0, x, y]))
        .collect()
}

fn sideways(layer: &GlyphLayer) -> Vec<Glyph> {
    let transforms = floats(&layer.rotated_glyph_xforms);
    let (transforms, _) = transforms.as_chunks::<4>();
    ids(&layer.rotated_glyph_ids)
        .into_iter()
        .zip(transforms)
        .map(|(id, &[cos, sin, x, y])| Glyph::new(id, layer.font_size, [cos, sin, -sin, cos, x, y]))
        .collect()
}
