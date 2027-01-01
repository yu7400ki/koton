//! Compares the layouts of a few documents with `fixtures/layouts.txt`.
//!
//! With the environment variable `KOTON_RECORD`, the test writes that file instead.

use std::fmt::Write;

use koton::{Document, Frame, Item, Layout, Paragraph, Rect};
use read_fonts::ps::cff::CffFontRef;
use read_fonts::types::{GlyphId, Tag};
use read_fonts::{FontRef, TableProvider};

use crate::fixtures::serif;
use crate::support::{MODES, is_near, options};

const PATH: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../fixtures/layouts.txt");

/// Returns a paragraph of each kind that the record has, with its name.
fn paragraphs() -> [(&'static str, Paragraph); 3] {
    let prose = Paragraph::from("「")
        .ruby("星", "ほし")
        .text("は、2026年のWi-Fiのように")
        .emphasis("静か")
        .text("に光る。コーヒー」！？夜の窓辺で、OKとつぶやきながら、遠い星の光を数えた。");
    let punctuation =
        Paragraph::from("あっ、「か――き」・山ー。12か!?A―か。きか、「か」。「か」・き、");
    let rubies = Paragraph::new()
        .ruby("山川", "かきかきかか")
        .text("山か")
        .ruby("川", "かきかき")
        .text("か")
        .ruby("山川山川", "かき")
        .ruby("か", "かきか")
        .ruby("山か山", "かきかきかきか")
        .text("。山")
        .ruby_parts([("山", "かき"), ("川", "かきか")]);
    [
        ("prose", prose),
        ("punctuation", punctuation),
        ("rubies", rubies),
    ]
}

/// Returns the function that gives the CIDs of the glyphs of the font of `layout`, which stay the same
/// when the font gets more glyphs, unlike the glyph numbers.
fn glyph_cids(layout: &Layout) -> impl Fn(u32) -> u16 {
    let font = &layout.fonts()[0];
    let font = FontRef::from_index(font.data(), font.index()).expect("a font");
    let table = font.data_for_tag(Tag::new(b"CFF ")).expect("a CFF table");
    let table = CffFontRef::new_cff(table.as_bytes(), 0, None).expect("a CFF font");
    let charset = table.charset().expect("a charset");
    move |id| {
        let cid = charset.string_id(GlyphId::new(id)).expect("a CID");
        cid.to_u16()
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

fn describe(name: &str, layout: &Layout) -> String {
    let glyph_cid = glyph_cids(layout);
    let mut record = format!("layout {name}\n");
    let mut write = |line: String| writeln!(record, "{line}").expect("a string takes any text");
    let size = layout.page_size();
    write(format!("pages {} {}", size.width, size.height));
    for line in layout.lines() {
        let start = line.range().start();
        let place = format!("{}:{}", start.block, start.offset);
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
                _ => panic!("{item:?} is of another kind"),
            };
            let glyphs = run.glyphs().map(|glyph| {
                let origin = glyph.origin();
                format!("{} {} {}", glyph_cid(glyph.id()), origin.x, origin.y)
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

/// Returns whether the lines have the same words and nearly the same numbers.
fn are_alike(expected: &str, actual: &str) -> bool {
    let words = |line: &str| -> Vec<String> {
        let words = line.split([' ', ',', ':']);
        words.map(str::to_owned).collect()
    };
    let (expected, actual) = (words(expected), words(actual));
    let is_alike = |(a, b): (&String, &String)| match (a.parse(), b.parse()) {
        (Ok(a), Ok(b)) => is_near(a, b),
        _ => a == b,
    };
    expected.len() == actual.len() && expected.iter().zip(&actual).all(is_alike)
}

#[test]
fn the_layouts_are_near_the_recorded_ones() {
    let mut actual = String::new();
    for (name, paragraph) in paragraphs() {
        for mode in MODES {
            let document = Document::from_iter([paragraph.clone().into()]);
            let layout = Layout::new(&document, serif(), &options(), Frame::grid(mode, 12, 6));
            let layout = layout.expect("the document is laid out");
            actual += &describe(&format!("{name} {mode:?}"), &layout);
        }
    }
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
        assert!(
            are_alike(expected, actual),
            "line {} in {heading}: {actual} is not {expected}",
            index + 1
        );
    }
    assert_eq!(actual.lines().count(), expected.lines().count());
}
