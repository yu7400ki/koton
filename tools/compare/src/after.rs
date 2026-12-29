//! The layouts of koton.

use koton::{
    Decoration, Emphasis, Frame, Item, Layout, LayoutOptions, Orientation, Paragraph, Rect, Role,
    WritingMode,
};

use crate::input::{Conditions, Document, Mode};
use crate::snapshot::{Glyph, Glyphs, Kind, Length, Line, Measures, Page, Position, Snapshot};

pub struct Font(koton::Font);

impl Font {
    pub fn new(data: Vec<u8>) -> Result<Self, String> {
        let font = koton::Font::from_data(data, 0).map_err(|error| error.to_string())?;
        Ok(Self(font))
    }

    pub fn snapshot(
        &self,
        document: &Document,
        conditions: &Conditions,
    ) -> Result<Snapshot, String> {
        let options =
            LayoutOptions::new(conditions.font_size).with_line_height(conditions.line_height);
        let frame = match conditions.mode {
            Mode::HorizontalPages => Frame::page(
                WritingMode::HorizontalTb,
                conditions.width(),
                conditions.height(),
            ),
            Mode::VerticalPages => Frame::page(
                WritingMode::VerticalRl,
                conditions.width(),
                conditions.height(),
            ),
            Mode::HorizontalSurface => Frame::continuous(conditions.line_length),
        };
        let layout = Layout::new(&to_koton(document), &self.0, &options, frame)
            .map_err(|error| error.to_string())?;
        check_views(&layout)?;
        let metrics = layout.metrics();
        Ok(Snapshot {
            measures: Measures {
                width: Length::new(layout.page_size().width),
                height: Length::new(layout.page_size().height),
                annotation_band: Length::new(metrics.annotation_band),
                line_extent: Length::new(metrics.annotation_band + metrics.column_width),
            },
            pages: layout
                .pages()
                .map(|page| Page {
                    start: position(page.range().start()),
                    glyphs: glyphs(page.items()),
                })
                .collect(),
            lines: layout
                .lines()
                .map(|line| Line {
                    start: position(line.range().start()),
                    counts: glyphs(line.items()).each_ref().map(Vec::len),
                    page: line.page(),
                    across: across(conditions.mode, line.rect()),
                })
                .collect(),
        })
    }
}

fn to_koton(document: &Document) -> koton::Document {
    let paragraphs = document.0.iter().map(|runs| {
        runs.iter().fold(Paragraph::new(), |paragraph, run| {
            let mut decoration = Decoration::new();
            if !run.ruby.is_empty() {
                decoration = decoration.with_ruby(&run.ruby);
            }
            if run.emphasis {
                decoration = decoration.with_emphasis(Emphasis::Sesame);
            }
            paragraph.decorated(&run.text, decoration)
        })
    });
    paragraphs.map(koton::Block::from).collect()
}

/// Returns the sides of `rect` across the lines.
fn across(mode: Mode, rect: Rect) -> [Length; 2] {
    let sides = match mode {
        Mode::VerticalPages => [rect.left, rect.right],
        Mode::HorizontalPages | Mode::HorizontalSurface => [rect.top, rect.bottom],
    };
    sides.map(Length::new)
}

/// Checks that the runs of the layout and those of its lines have the glyphs of its pages.
fn check_views(layout: &Layout) -> Result<(), String> {
    let of_layout = glyphs(layout.glyph_runs().map(Item::Glyphs));
    let of_pages = glyphs(layout.pages().flat_map(|page| page.items()));
    let of_lines = glyphs(layout.lines().flat_map(|line| line.items()));
    if of_layout != of_pages || of_layout != of_lines {
        return Err("the glyphs of the layout, the pages, and the lines are not the same".into());
    }
    let vertical = layout.frame().writing_mode() == WritingMode::VerticalRl;
    for line in layout.lines() {
        let rect = line.rect();
        let (start, end) = if vertical {
            (rect.top, rect.bottom)
        } else {
            (rect.left, rect.right)
        };
        if start != 0.0 || !end.is_finite() || end < 0.0 {
            return Err(format!("the line has the rectangle {rect:?}"));
        }
    }
    Ok(())
}

fn position(position: koton::TextPosition) -> Position {
    Position {
        paragraph: position.block,
        offset: position.offset,
    }
}

fn glyphs<'a>(items: impl Iterator<Item = Item<'a>>) -> Glyphs {
    let mut glyphs = Glyphs::default();
    for item in items {
        let Item::Glyphs(run) = item else {
            unreachable!("the documents have no image, and the fonts have every glyph");
        };
        let kind = match (run.role(), run.orientation()) {
            (Role::Body, Orientation::Upright) => Kind::Body,
            (Role::Body, Orientation::Sideways) => Kind::SidewaysBody,
            (Role::Ruby, Orientation::Upright) => Kind::Ruby,
            (Role::Ruby, Orientation::Sideways) => Kind::SidewaysRuby,
            (Role::Emphasis, Orientation::Upright) => Kind::Emphasis,
            (Role::Emphasis, Orientation::Sideways) => Kind::SidewaysEmphasis,
            _ => unreachable!("the role is new"),
        };
        glyphs[kind as usize].extend(run.glyphs().map(|glyph| {
            let transform = glyph.transform();
            let origin = glyph.origin();
            assert_eq!(transform[4..], [origin.x, origin.y]);
            Glyph::new(glyph.id(), run.size(), transform)
        }));
    }
    glyphs
}
