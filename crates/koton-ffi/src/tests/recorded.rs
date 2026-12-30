//! Compares the places in a document, and those of glyphs with each setting, with `fixtures/places.json`, which the tests of
//! `koton-android` read too. With the environment variable `KOTON_RECORD`, writes the file.

use std::fmt::Write;

use koton::{Block, Document, Font, Image, Layout, Paragraph, PositionRange, Size, TextPosition};

use super::*;

const PATH: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../fixtures/places.json");

/// The points of a page along each axis.
const POINTS: usize = 8;

const FRAMES: [(&str, u32, u32); 3] = [
    ("vertical", 6, 3),
    ("horizontal", 6, 3),
    ("continuous", 6, 0),
];

fn document() -> Document {
    Document::from_iter([
        Paragraph::new()
            .text("山𠮷川")
            .ruby("川𠮷", "かわ")
            .text("か\u{3099}き、A𠮷")
            .emphasis("葛\u{e0100}城")
            .text("\r\n👨\u{200d}👩\u{200d}👧山\n\n山")
            .into(),
        Image::new(
            "",
            Some(Size {
                width: 30.0,
                height: 50.0,
            }),
        )
        .into(),
        Paragraph::new().into(),
        Block::PageBreak,
        Paragraph::from("𠮷𠮷か\u{3099}𠮷山川山").into(),
    ])
}

fn frame((kind, characters, lines): (&str, u32, u32)) -> Frame {
    match kind {
        "vertical" => Frame::grid(WritingMode::VerticalRl, characters, lines),
        "horizontal" => Frame::grid(WritingMode::HorizontalTb, characters, lines),
        _ => Frame::continuous((characters as f32 + 0.5) * FONT_SIZE),
    }
}

/// Returns each position in UTF-16 units that a caller can ask for, with the one that it stands for.
/// The last one of each block is beyond its end, and the last one of all is beyond the last block.
fn asked_positions(document: &Document) -> Vec<(FfiPosition, TextPosition)> {
    let mut positions = Vec::new();
    for (block, content) in document.blocks().iter().enumerate() {
        let text = match content {
            Block::Paragraph(paragraph) => paragraph.as_str(),
            _ => "",
        };
        let mut offsets = Vec::new();
        for (offset, character) in text.char_indices() {
            offsets.extend(std::iter::repeat_n(offset, character.len_utf16()));
        }
        offsets.extend([text.len(); 2]);
        for (units, offset) in offsets.into_iter().enumerate() {
            let asked = FfiPosition {
                block: block as u32,
                offset: units as u32,
            };
            positions.push((asked, TextPosition { block, offset }));
        }
    }
    let block = document.blocks().len();
    let asked = FfiPosition {
        block: block as u32,
        offset: 1,
    };
    positions.push((asked, TextPosition { block, offset: 1 }));
    positions
}

fn rect_text(rect: koton::Rect) -> String {
    let koton::Rect {
        left,
        top,
        right,
        bottom,
    } = rect;
    format!("{left:?}, {top:?}, {right:?}, {bottom:?}")
}

/// Returns the values of `layout` as JSON, with one array of numbers for each question.
fn layout_text(layout: &Layout) -> String {
    let document = layout.document();
    let position_text = |position| {
        let FfiPosition { block, offset } = in_utf16(document, position);
        format!("{block}, {offset}")
    };
    let range_text = |range: PositionRange| {
        let (start, end) = (position_text(range.start()), position_text(range.end()));
        format!("{start}, {end}")
    };
    let line_rect_text = |rect: koton::LineRect| {
        let places = rect_text(rect.rect);
        format!("{}, {}, {places}", rect.page, rect.line)
    };
    let positions = asked_positions(document);

    let lines = layout.lines().map(|line| {
        let (range, rect) = (range_text(line.range()), rect_text(line.rect()));
        format!("[{}, {}, {range}, {rect}]", line.page(), line.block())
    });
    let carets = positions.iter().map(|&(asked, position)| {
        let page = layout.page_of(position).expect("a page");
        let line = layout.line_of(position).expect("a line");
        let caret = line_rect_text(layout.caret(position).expect("a caret"));
        let FfiPosition { block, offset } = asked;
        format!("[{block}, {offset}, {page}, {line}, {caret}]")
    });
    let size = layout.page_size();
    let points = (0..layout.page_count()).flat_map(|page| {
        (0..POINTS * POINTS).map(move |index| {
            // The first and the last points are outside the page.
            let at = |index: usize, length| length * (index as f32 - 0.5) / (POINTS - 2) as f32;
            let x = at(index % POINTS, size.width);
            let y = at(index / POINTS, size.height);
            (page, Point { x, y })
        })
    });
    let hits = points.map(|(page, point)| {
        let hit = layout.hit_test(page, point).expect("a hit");
        format!(
            "[{page}, {:?}, {:?}, {}, {}, {}, {}]",
            point.x,
            point.y,
            position_text(hit.position),
            range_text(hit.character),
            hit.line,
            u8::from(hit.is_inside),
        )
    });
    let pairs = positions.iter().enumerate().flat_map(|(index, start)| {
        let ends = positions.iter().skip(index).step_by(7);
        ends.map(move |end| (start, end))
    });
    let rects = pairs.map(|((start, from), (end, to))| {
        let rects = layout.rects(PositionRange::new(*from, *to));
        let rects: String = rects
            .into_iter()
            .map(|rect| format!(", {}", line_rect_text(rect)))
            .collect();
        format!(
            "[{}, {}, {}, {}{rects}]",
            start.block, start.offset, end.block, end.offset
        )
    });

    let mut text = String::new();
    for (index, (name, values)) in [
        ("lines", lines.collect::<Vec<_>>()),
        ("carets", carets.collect()),
        ("hits", hits.collect()),
        ("rects", rects.collect()),
    ]
    .into_iter()
    .enumerate()
    {
        let separator = if index == 0 { "" } else { ",\n" };
        let values = values.join(",\n");
        write!(text, "{separator}\"{name}\": [\n{values}\n]").expect("a string takes the text");
    }
    text
}

fn block_text(block: &Block) -> String {
    match block {
        Block::Paragraph(paragraph) => {
            let runs: Vec<String> = paragraph
                .runs()
                .iter()
                .map(|run| {
                    let ruby = run.decoration.ruby.as_ref().map(koton::Ruby::as_str);
                    let is_emphasized = run.decoration.emphasis.is_some();
                    let text = &paragraph.as_str()[run.bytes.clone()];
                    serde_json::json!([text, ruby, is_emphasized]).to_string()
                })
                .collect();
            format!("{{ \"runs\": [{}] }}", runs.join(", "))
        }
        Block::Image(image) => {
            let size = image.size.expect("the image has a size");
            format!("{{ \"image\": [{:?}, {:?}] }}", size.width, size.height)
        }
        _ => "{ \"pageBreak\": true }".to_owned(),
    }
}

/// The text of the settings, of which each one changes the lines or the glyphs.
const SETTINGS_TEXT: &str = "山」」か」A2、川川。1かb2、";

/// Returns the first characters of the lines and the origins of the glyphs with each setting as JSON.
fn settings_text(font: &Font) -> String {
    use koton::{Decoration, LineAdjustment, TextAlignment, TextOrientation};

    let base = || LayoutOptions::new(FONT_SIZE).with_line_height(34.0);
    let cases = [
        (base(), None),
        (base().with_alignment(TextAlignment::Start), None),
        (
            base().with_line_adjustment(LineAdjustment::ShrinkFirst),
            None,
        ),
        (base().with_hanging_punctuation(false), None),
        (base(), Some(TextOrientation::Upright)),
        (base(), Some(TextOrientation::Sideways)),
    ];
    let mut results: Vec<String> = Vec::new();
    let cases = cases.map(|(options, orientation)| {
        let mut decoration = Decoration::new();
        if let Some(orientation) = orientation {
            decoration = decoration.with_orientation(orientation);
        }
        let paragraph = Paragraph::new().decorated(SETTINGS_TEXT, decoration);
        let document = Document::from_iter([paragraph.into()]);
        let frame = Frame::grid(WritingMode::VerticalRl, 7, 20);
        let layout = Layout::new(&document, font, &options, frame).expect("a layout");
        let starts = layout.lines().map(|line| {
            let start = in_utf16(&document, line.range().start());
            start.offset.to_string()
        });
        let starts: Vec<String> = starts.collect();
        let glyphs = layout.glyph_runs().flat_map(|run| {
            let is_sideways = u8::from(run.orientation() == GlyphOrientation::Sideways);
            let glyphs: Vec<String> = run
                .glyphs()
                .map(|glyph| {
                    let Point { x, y } = glyph.origin();
                    format!("[{}, {is_sideways}, {x:?}, {y:?}]", glyph.id())
                })
                .collect();
            glyphs
        });
        let glyphs: Vec<String> = glyphs.collect();
        let result = format!(
            "\"lines\": [{}],\n\"glyphs\": [\n{}\n]",
            starts.join(", "),
            glyphs.join(",\n")
        );
        assert!(
            !results.contains(&result),
            "{options:?} and {orientation:?} change nothing"
        );
        results.push(result.clone());
        let orientation = orientation.map(|orientation| format!("{orientation:?}"));
        let settings = serde_json::json!([
            format!("{:?}", options.alignment()),
            format!("{:?}", options.line_adjustment()),
            options.hanging_punctuation(),
            orientation,
        ]);
        format!("{{\n\"settings\": {settings},\n{result}\n}}")
    });
    let text = serde_json::json!(SETTINGS_TEXT);
    format!(
        "{{\n\"text\": {text},\n\"cases\": [\n{}\n]\n}}",
        cases.join(",\n")
    )
}

#[test]
fn the_places_are_the_recorded_ones() {
    let font = Font::from_data(COMPLETE, 0).expect("the font loads");
    let document = document();
    let blocks: Vec<String> = document.blocks().iter().map(block_text).collect();
    let layouts = FRAMES.map(|(kind, characters, lines)| {
        let frame = frame((kind, characters, lines));
        let layout = Layout::new(&document, &font, &OPTIONS.into(), frame).expect("a layout");
        let layout = layout_text(&layout);
        format!("{{\n\"frame\": [\"{kind}\", {characters}, {lines}],\n{layout}\n}}")
    });
    let text = format!(
        "{{\n\"blocks\": [\n{}\n],\n\"layouts\": [\n{}\n],\n\"settings\": {}\n}}\n",
        blocks.join(",\n"),
        layouts.join(",\n"),
        settings_text(&font)
    );
    if std::env::var_os("KOTON_RECORD").is_some() {
        std::fs::write(PATH, text).expect("the file is writable");
        return;
    }
    let recorded = std::fs::read_to_string(PATH).expect("the file is readable");
    let [recorded, actual] = [recorded, text]
        .map(|text| serde_json::from_str::<serde_json::Value>(&text).expect("the text is JSON"));
    assert_same("", &recorded, &actual);
}

/// Asserts that two values are equal, and names the first place where they are not.
fn assert_same(place: &str, recorded: &serde_json::Value, actual: &serde_json::Value) {
    use serde_json::Value;

    match (recorded, actual) {
        (Value::Object(recorded), Value::Object(actual)) => {
            assert!(recorded.keys().eq(actual.keys()), "the names in {place}");
            for (name, value) in recorded {
                assert_same(&format!("{place}/{name}"), value, &actual[name]);
            }
        }
        (Value::Array(recorded), Value::Array(actual)) if recorded.len() == actual.len() => {
            for (index, (recorded, actual)) in recorded.iter().zip(actual).enumerate() {
                assert_same(&format!("{place}/{index}"), recorded, actual);
            }
        }
        _ => assert_eq!(recorded, actual, "{place}"),
    }
}
