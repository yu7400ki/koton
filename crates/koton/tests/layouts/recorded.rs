//! Compares the layouts of the documents in `fixtures` with `fixtures/layouts.txt`.
//!
//! With the environment variable `KOTON_RECORD`, the test writes that file instead.

use std::fmt::Write;

use koton::{Item, Layout, Rect, TextPosition};
use read_fonts::ps::cff::CffFontRef;
use read_fonts::types::{GlyphId, Tag};
use read_fonts::{FontRef, TableProvider};

use crate::fixtures::{Case, cases};

const PATH: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../fixtures/layouts.txt");

/// Returns the function that names the glyphs of the font of `layout`.
///
/// The names are the CIDs, or those of the `post` table of a font without CIDs. They stay the
/// same when the fonts get more glyphs, unlike the glyph numbers.
fn glyph_names(layout: &Layout) -> impl Fn(u32) -> String {
    let font = &layout.fonts()[0];
    let font = FontRef::from_index(font.data(), font.index()).expect("a font");
    let charset = font.data_for_tag(Tag::new(b"CFF ")).map(|table| {
        let table = CffFontRef::new_cff(table.as_bytes(), 0, None).expect("a CFF font");
        table.charset().expect("a charset")
    });
    move |id| match &charset {
        Some(charset) => {
            let cid = charset.string_id(GlyphId::new(id)).expect("a CID");
            cid.to_u16().to_string()
        }
        None => {
            let id = u16::try_from(id).expect("a glyph of 16 bits");
            let name = font.post().expect("a post table").glyph_name(id.into());
            name.expect("a name").to_owned()
        }
    }
}

fn describe_rect(rect: Rect) -> String {
    let Rect {
        left,
        top,
        right,
        bottom,
    } = rect;
    format!("{left} {top} {right} {bottom}")
}

fn describe(case: &Case) -> String {
    let layout = case.layout();
    let glyph_name = glyph_names(&layout);
    let mut record = format!("layout {}\n", case.name);
    let mut write = |line: String| writeln!(record, "{line}").expect("a string takes any text");
    let size = layout.page_size();
    write(format!("pages {} {}", size.width, size.height));
    for line in layout.lines() {
        let TextPosition {
            note,
            block,
            offset,
        } = line.range().start();
        let place = match note {
            Some(note) => format!("note {note} {block}:{offset}"),
            None => format!("{block}:{offset}"),
        };
        let (page, rect) = (line.page(), describe_rect(line.rect()));
        write(format!("line {place} page {page} rect {rect}"));
        for item in line.items() {
            let run = match item {
                Item::Glyphs(run) => run,
                Item::Shape(shape) => {
                    let rect = describe_rect(shape.rect);
                    write(format!("{:?} {:?} {rect}", shape.role, shape.kind));
                    continue;
                }
                Item::Image(image) => {
                    let rect = describe_rect(image.rect);
                    write(format!("Image {} {rect}", image.image.key));
                    continue;
                }
                _ => panic!("{item:?} is of another kind"),
            };
            let glyphs = run.glyphs().map(|glyph| {
                let origin = glyph.origin();
                format!("{} {} {}", glyph_name(glyph.id()), origin.x, origin.y)
            });
            write(format!(
                "{:?} {:?} {}: {}",
                run.role(),
                run.orientation(),
                run.size(),
                glyphs.collect::<Vec<_>>().join(", ")
            ));
        }
    }
    record
}

#[test]
fn glyph_probe_layout_matches_fixture() {
    let actual: String = cases().iter().map(describe).collect();
    if std::env::var_os("KOTON_RECORD").is_some() {
        std::fs::write(PATH, actual).expect("the record is writable");
        return;
    }
    let expected = std::fs::read_to_string(PATH).expect("the record is readable");
    let mut heading = "";
    for (index, (expected, actual)) in expected.lines().zip(actual.lines()).enumerate() {
        if expected.starts_with("layout ") {
            heading = expected;
        }
        assert_eq!(actual, expected, "line {} in {heading}", index + 1);
    }
    assert_eq!(actual.lines().count(), expected.lines().count());
}
