//! The boundary between `koton` and its library for Android.
//!
//! Only `koton-android` of the same version uses this crate. Its API changes without notice.

mod offsets;
mod types;

use std::sync::Arc;

use koton::{
    Document, Font, FontData, Frame, GlyphRun, Layout, LayoutOptions, Line, Metrics, Orientation,
    Point, PositionRange, ShapeKind, Variation, WritingMode,
};

use self::offsets::{Utf16Cursor, from_utf16, to_u32};
pub use self::types::*;

uniffi::setup_scaffolding!();

#[derive(Debug, uniffi::Object)]
pub struct FfiFont(Font);

#[uniffi::export]
impl FfiFont {
    /// Copies `data`. Ignores the variations of axes that the font does not have.
    #[uniffi::constructor]
    pub fn new(
        data: &[u8],
        index: u32,
        variations: Vec<FfiVariation>,
    ) -> Result<Arc<Self>, FfiError> {
        let font = Font::from_data(FontData::from(data.to_vec()), index)?;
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

    pub fn metrics(&self, options: FfiOptions) -> Result<FfiMetrics, FfiError> {
        Ok(Metrics::new(&self.0, &options.into())?.into())
    }
}

#[derive(Debug, uniffi::Object)]
pub struct FfiLayout(Layout);

#[uniffi::export]
impl FfiLayout {
    #[uniffi::constructor]
    pub fn new(
        font: Arc<FfiFont>,
        blocks: Vec<FfiBlock>,
        options: FfiOptions,
        frame: FfiFrame,
    ) -> Result<Arc<Self>, FfiError> {
        let document = types::document_of(blocks);
        let layout = Layout::new(&document, &font.0, &options.into(), frame.into())?;
        Ok(Arc::new(Self(layout)))
    }

    pub fn tables(&self) -> FfiTables {
        let layout = &self.0;
        let size = layout.page_size();
        let mut cursor = Utf16Cursor::new(layout.document());
        let page_starts = layout.pages().map(|page| page.lines().start);
        FfiTables {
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
                    start_distance: start_distance(&run, layout.frame().writing_mode()),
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
                    block: to_u32(image.block),
                    line: to_u32(image.line),
                    rect: image.rect.into(),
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
                Orientation::Upright => (x, y),
                Orientation::Sideways => (y, -x),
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
            inside: hit.inside,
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

fn ffi_line(line: Line<'_>, cursor: &mut Utf16Cursor<'_>) -> FfiLine {
    let (start, end) = (line.range().start(), line.range().end());
    let start_offset = cursor.offset(start);
    // The range of the last line of a block ends at the start of the next one.
    let end_offset = if end.block == start.block {
        cursor.offset(end)
    } else {
        cursor.end_offset()
    };
    FfiLine {
        block: to_u32(line.block()),
        start: start_offset,
        end: end_offset,
        rect: line.rect().into(),
    }
}

/// Returns the distance from the start of a character along its line to the origin of its glyph.
fn start_distance(run: &GlyphRun<'_>, mode: WritingMode) -> f32 {
    match (mode, run.orientation()) {
        (WritingMode::VerticalRl, Orientation::Upright) => {
            vertical_origin(run.font(), run.size()).unwrap_or_default()
        }
        _ => 0.0,
    }
}

/// Returns the distance from the start of a full-width character in a vertical line to the origin of
/// its glyph, which is not always the ascent of the line.
fn vertical_origin(font: &Font, size: f32) -> Option<f32> {
    let document = Document::from_plain_text("一");
    let frame = Frame::grid(WritingMode::VerticalRl, 1, 1);
    let layout = Layout::new(&document, font, &LayoutOptions::new(size), frame).ok()?;
    let glyph = layout.glyph_runs().next()?.glyphs().next()?;
    Some(glyph.origin().y - layout.line(0)?.rect().top)
}

#[cfg(test)]
mod tests;
