//! Compares the layouts of the documents in `fixtures` with `fixtures/layouts.txt`.
//!
//! The implementation that koton replaces has written that file, through the
//! `--record` option of `cargo xtask compare`.

use std::fmt::Write;

use crate::fixtures::{fonts, glyph_probe, sample_document};
use koton::{Frame, Item, Layout, LayoutOptions, TextPosition, WritingMode};

fn describe(record: &mut String, heading: &str, layout: &Layout, continuous: bool) {
    let position = |TextPosition { block, offset }| format!("{block}:{offset}");
    let mut write = |line: String| writeln!(record, "{line}").expect("a string takes any text");
    write(format!("layout {heading}"));
    if continuous {
        write(format!("surface height {}", layout.page_size().height));
    }
    let lines = layout.lines().map(|line| position(line.range().start()));
    write(format!("lines {}", lines.collect::<Vec<_>>().join(" ")));
    for page in layout.pages() {
        write(format!("page {}", position(page.range().start())));
        for item in page.items() {
            let Item::Glyphs(run) = item else {
                panic!("{item:?} is not a run of glyphs");
            };
            write(format!(
                "{:?} {:?} {}",
                run.role(),
                run.orientation(),
                run.size()
            ));
            for glyph in run.glyphs() {
                let origin = glyph.origin();
                write(format!("{} {} {}", glyph.id(), origin.x, origin.y));
            }
        }
    }
}

#[test]
fn glyph_probe_layout_matches_fixture() {
    let (probe, probe_lengths) = glyph_probe();
    let sample = sample_document();
    let sample_lengths = [16.0, 24.0, 132.0, 150.0];
    let mut actual = String::new();
    for (font_name, font) in fonts() {
        for (name, document, mode, lengths) in [
            ("glyph-probe.json", &probe, "vertical", probe_lengths),
            (
                "sample-document.json",
                &sample,
                "horizontal",
                sample_lengths,
            ),
            ("sample-document.json", &sample, "vertical", sample_lengths),
            (
                "sample-document.json",
                &sample,
                "continuous",
                sample_lengths,
            ),
        ] {
            let [font_size, line_height, width, height] = lengths;
            let frame = match mode {
                "vertical" => Frame::page(WritingMode::VerticalRl, width, height),
                "horizontal" => Frame::page(WritingMode::HorizontalTb, width, height),
                _ => Frame::continuous(width),
            };
            let options = LayoutOptions::new(font_size).with_line_height(line_height);
            let layout =
                Layout::new(document, &font, &options, frame).expect("the layout succeeds");
            let heading = format!(
                "{font_name} {name} {mode} font_size={font_size} line_height={line_height} \
                 width={width} height={height}"
            );
            describe(&mut actual, &heading, &layout, mode == "continuous");
        }
    }

    let expected = include_str!("../../../../fixtures/layouts.txt");
    let mut heading = "";
    for (index, (expected, actual)) in expected.lines().zip(actual.lines()).enumerate() {
        if expected.starts_with("layout ") {
            heading = expected;
        }
        assert_eq!(actual, expected, "line {} in {heading}", index + 1);
    }
    assert_eq!(actual.lines().count(), expected.lines().count());
}
