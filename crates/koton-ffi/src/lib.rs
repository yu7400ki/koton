//! The boundary between `koton` and its library for Android.
//!
//! Only `koton-android` of the same version uses this crate. Its API changes without notice.

mod offsets;
mod types;

use std::sync::Arc;

use koton::{
    Block, Document, Font, FontSet, GlyphOrientation, Layout, Line, Metrics, PlacedNoteMark, Point,
    PositionRange, ShapeKind, Variation,
};

use self::offsets::{Utf16Cursor, from_utf16, to_u32};
pub use self::types::*;

uniffi::setup_scaffolding!();

#[derive(Debug, uniffi::Object)]
pub struct FfiFont(Font);

#[uniffi::export]
impl FfiFont {
    /// Reads `data` in place. The caller keeps it where it is and unchanged until the last call to
    /// the font, to a set with the font, or to a layout with it has returned. Ignores the
    /// variations of axes that the font does not have.
    #[uniffi::constructor]
    pub fn new(
        data: &[u8],
        index: u32,
        variations: Vec<FfiVariation>,
    ) -> Result<Arc<Self>, FfiError> {
        // SAFETY: The caller keeps the bytes for as long as anything reads them. Releasing a font, a
        // set, or a layout does not read them.
        let data: &'static [u8] = unsafe { std::slice::from_raw_parts(data.as_ptr(), data.len()) };
        let font = Font::from_data(data, index)?;
        let axes = font.axes();
        let variations: Vec<Variation> = variations
            .into_iter()
            .filter_map(|FfiVariation { tag, value }| {
                let axis = axes.iter().find(|axis| axis.tag == tag.as_bytes())?;
                Some(Variation {
                    tag: axis.tag,
                    value,
                })
            })
            .collect();
        Ok(Arc::new(Self(font.with_variations(&variations)?)))
    }

    pub fn substitutions(&self) -> Vec<FfiSubstitution> {
        let substitutions = self.0.substitutions().iter().copied();
        substitutions.filter_map(FfiSubstitution::of).collect()
    }
}

#[derive(Debug, uniffi::Object)]
pub struct FfiFonts(FontSet);

#[uniffi::export]
impl FfiFonts {
    #[uniffi::constructor]
    pub fn new(
        body: Arc<FfiFont>,
        latin: Option<Arc<FfiFont>>,
        latin_scale: Option<f32>,
        fallbacks: Vec<Arc<FfiFont>>,
        named: Vec<FfiNamedFonts>,
    ) -> Arc<Self> {
        let mut fonts = FontSet::new(body.0.clone());
        if let Some(latin) = latin {
            fonts = fonts.with_latin(latin.0.clone());
        }
        if let Some(scale) = latin_scale {
            fonts = fonts.with_latin_scale(scale);
        }
        for fallback in fallbacks {
            fonts = fonts.with_fallback(fallback.0.clone());
        }
        for FfiNamedFonts { name, fonts: named } in named {
            fonts = fonts.with_named(&name, &named.0);
        }
        Arc::new(Self(fonts))
    }

    pub fn metrics(&self, options: FfiOptions) -> Result<FfiMetrics, FfiError> {
        let metrics = Metrics::new(&self.0, &options.into());
        let metrics = metrics.map_err(|error| FfiError::of_layout(error, &Document::new()));
        Ok(metrics?.into())
    }
}

/// The fonts of the text with the font `name`.
#[derive(Debug, uniffi::Record)]
pub struct FfiNamedFonts {
    pub name: String,
    pub fonts: Arc<FfiFonts>,
}

#[derive(Debug, uniffi::Object)]
pub struct FfiLayout(Layout);

#[uniffi::export]
impl FfiLayout {
    #[uniffi::constructor]
    pub fn new(
        document: FfiDocument,
        part: FfiPart,
        fonts: Arc<FfiFonts>,
        options: FfiOptions,
        frame: FfiFrame,
    ) -> Result<Arc<Self>, FfiError> {
        let document = Document::from(document);
        let (fonts, options, frame) = (&fonts.0, options.into(), frame.try_into()?);
        let layout = match part {
            FfiPart::Whole => Layout::new(&document, fonts, &options, frame),
            FfiPart::Note { index } => {
                Layout::of_note(&document, index as usize, fonts, &options, frame)
            }
            FfiPart::Block { position } => {
                let position = from_utf16(&document, position);
                Layout::of_block(&document, position, fonts, &options, frame)
            }
        };
        let layout = layout.map_err(|error| FfiError::of_layout(error, &document))?;
        Ok(Arc::new(Self(layout)))
    }

    pub fn lists(&self) -> FfiLists {
        let layout = &self.0;
        let size = layout.page_size();
        let mut cursor = Utf16Cursor::new(layout.document());
        let page_starts = layout.pages().map(|page| page.lines().start);
        FfiLists {
            metrics: layout.metrics().into(),
            page_width: size.width,
            page_height: size.height,
            is_blank: layout.is_blank(),
            page_starts: page_starts
                .chain([layout.line_count()])
                .map(to_u32)
                .collect(),
            lines: layout
                .lines()
                .map(|line| ffi_line(line, &mut cursor))
                .collect(),
            runs: layout
                .glyph_runs()
                .map(|run| FfiGlyphRun {
                    font_index: to_u32(run.font_index()),
                    size: run.size(),
                    role: run.role().into(),
                    orientation: run.orientation().into(),
                    glyph_count: to_u32(run.glyphs().len()),
                })
                .collect(),
            shapes: layout
                .shapes()
                .map(|shape| FfiShape {
                    is_ellipse: shape.kind == ShapeKind::Ellipse,
                    role: shape.role.into(),
                    line: to_u32(shape.line),
                    rect: shape.rect.into(),
                })
                .collect(),
            images: layout
                .images()
                .map(|image| FfiPlacedImage {
                    id: types::id_of(image.image),
                    position: cursor.position(image.position),
                    line: to_u32(image.line),
                    rect: image.rect.into(),
                })
                .collect(),
            note_marks: layout
                .note_marks()
                .map(|mark| FfiPlacedNoteMark {
                    index: to_u32(index_of(mark, layout.document())),
                    position: cursor.position(mark.position),
                    line: to_u32(mark.line),
                    rect: mark.rect.into(),
                })
                .collect(),
            missing: layout
                .missing_characters()
                .iter()
                .map(|missing| FfiMissingCharacter {
                    code_point: missing.character.into(),
                    position: cursor.position(missing.position),
                })
                .collect(),
        }
    }

    /// Writes the glyphs of `run` in native byte order: `ids` as `i32`, `positions` as pairs of `f32`,
    /// and `line_starts` as `i32`. Each buffer has exactly the size of its values.
    ///
    /// The positions of sideways glyphs are those on a canvas that is turned clockwise by 90 degrees.
    ///
    /// # Panics
    ///
    /// Panics without writing when there is no such `run` or a buffer has another size.
    pub fn copy_glyphs(
        &self,
        run: u32,
        ids: &mut [u8],
        positions: &mut [u8],
        line_starts: &mut [u8],
    ) {
        let run = self.0.glyph_runs().nth(run as usize).expect("no such run");
        let (ids, ids_rest) = ids.as_chunks_mut::<4>();
        let (positions, positions_rest) = positions.as_chunks_mut::<8>();
        let (line_starts, line_starts_rest) = line_starts.as_chunks_mut::<4>();
        let line_count = self.0.line_count();
        assert!(
            ids_rest.is_empty() && ids.len() == run.glyphs().len(),
            "`ids` has another size than the glyphs"
        );
        assert!(
            positions_rest.is_empty() && positions.len() == run.glyphs().len(),
            "`positions` has another size than the glyphs"
        );
        assert!(
            line_starts_rest.is_empty() && line_starts.len() == line_count + 1,
            "`line_starts` has another size than the lines"
        );

        for ((id, position), glyph) in ids.iter_mut().zip(positions).zip(run.glyphs()) {
            *id = glyph.id().to_ne_bytes();
            let Point { x, y } = glyph.origin();
            let (x, y) = match run.orientation() {
                GlyphOrientation::Upright => (x, y),
                GlyphOrientation::Sideways => (y, -x),
            };
            position[..4].copy_from_slice(&x.to_ne_bytes());
            position[4..].copy_from_slice(&y.to_ne_bytes());
        }
        let starts = (0..line_count).map(|line| run.glyphs_of_line(line).start);
        let starts = starts.chain([run.glyphs().len()]);
        for (bytes, start) in line_starts.iter_mut().zip(starts) {
            *bytes = to_u32(start).to_ne_bytes();
        }
    }

    pub fn hit_test(&self, page: u32, x: f32, y: f32) -> Option<FfiHit> {
        let hit = self.0.hit_test(page as usize, Point { x, y })?;
        let mut cursor = Utf16Cursor::new(self.0.document());
        Some(FfiHit {
            character_start: cursor.position(hit.character.start()),
            position: cursor.position(hit.position),
            character_end: cursor.position(hit.character.end()),
            line: to_u32(hit.line),
            is_inside: hit.is_inside,
            note_of_mark: hit.note_of_mark.map(to_u32),
        })
    }

    pub fn caret(&self, position: FfiPosition) -> Option<FfiLineRect> {
        let position = from_utf16(self.0.document(), position);
        self.0.caret(position).map(FfiLineRect::from)
    }

    pub fn rects(&self, start: FfiPosition, end: FfiPosition) -> Vec<FfiLineRect> {
        let [start, end] = [start, end].map(|position| from_utf16(self.0.document(), position));
        let rects = self.0.rects(PositionRange::new(start, end));
        rects.into_iter().map(FfiLineRect::from).collect()
    }
}

/// Returns the number of marks before `placed` in its paragraph or cell of `document`.
fn index_of(placed: PlacedNoteMark<'_>, document: &Document) -> usize {
    let position = placed.position;
    let paragraph = match document.block_at(position) {
        Some(Block::Paragraph(paragraph)) => Some(paragraph),
        Some(Block::Table(table)) => table.cell_at(position.offset).map(|cell| cell.paragraph),
        _ => None,
    };
    let marks = paragraph.expect("a mark is in a paragraph").note_marks();
    let first = marks.partition_point(|mark| mark.offset < placed.mark.offset);
    let mut at_position = marks[first..].iter();
    first
        + at_position
            .position(|mark| mark == placed.mark)
            .expect("the mark is in the paragraph")
}

fn ffi_line(line: Line<'_>, cursor: &mut Utf16Cursor<'_>) -> FfiLine {
    let range = line.range();
    let start = cursor.position(range.start());
    let repeated_to = line.is_repeated();
    let repeated_to = repeated_to.then(|| cursor.position(range.end()).offset);
    FfiLine {
        start,
        repeated_to,
        rect: line.rect().into(),
    }
}

#[cfg(test)]
mod tests;
