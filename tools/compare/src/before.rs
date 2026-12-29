//! The layouts of the implementation that koton replaces.

use std::sync::Arc;

use reference::layout::{
    FlowLayoutOptions, FlowLayoutResult, GlyphLayer, LayoutFont, LayoutOptions, LayoutPage,
    TextPosition, Typeface, WritingDirection, layout_document, layout_document_flow, load_font,
};

use crate::input::{Conditions, Document, EMPHASIS_MARK, Mode, Run};
use crate::snapshot::{Glyph, Glyphs, Kind, Length, Line, Page, Position, Snapshot, Surface};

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
        let lines: Vec<Line> = pages(&self.font, &json, &one_line)?
            .iter()
            .map(|page| Line {
                start: position(document, page.start),
                counts: self.glyphs(&page.layers).each_ref().map(Vec::len),
            })
            .collect();
        let annotation_size = Length::new(conditions.font_size / 2.0);
        let sizes = [Length::new(conditions.font_size), annotation_size];
        match conditions.mode {
            Mode::HorizontalPages | Mode::VerticalPages => {
                let pages = pages(&self.font, &json, conditions)?;
                Ok(Snapshot {
                    sizes,
                    pages: pages
                        .iter()
                        .map(|page| Page {
                            start: position(document, page.start),
                            glyphs: self.glyphs(&page.layers),
                        })
                        .collect(),
                    lines,
                    surface: None,
                })
            }
            Mode::HorizontalSurface => {
                let flow = flow(&self.font, &json, conditions)?;
                let glyphs = self.glyphs(&flow.layers);
                check_lines(document, &lines, &flow)?;
                Ok(Snapshot {
                    sizes,
                    pages: lines
                        .first()
                        .map(|line| Page {
                            start: line.start,
                            glyphs,
                        })
                        .into_iter()
                        .collect(),
                    lines,
                    surface: Some(Surface {
                        height: Length::new(flow.height),
                        annotation_band: Length::new(flow.body_offset),
                        line_extent: Length::new(flow.line_extent),
                        tops: flow
                            .lines
                            .iter()
                            .map(|line| Length::new(line.top))
                            .collect(),
                    }),
                })
            }
        }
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
        .map(|(id, &[x, y])| Glyph {
            id,
            x: Length::new(x),
            y: Length::new(y),
        })
        .collect()
}

fn sideways(layer: &GlyphLayer) -> Vec<Glyph> {
    let transforms = floats(&layer.rotated_glyph_xforms);
    let (transforms, _) = transforms.as_chunks::<4>();
    ids(&layer.rotated_glyph_ids)
        .into_iter()
        .zip(transforms)
        .map(|(id, &[_, _, x, y])| Glyph {
            id,
            x: Length::new(x),
            y: Length::new(y),
        })
        .collect()
}
