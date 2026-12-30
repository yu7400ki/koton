//! Compares the places in a document, and those of glyphs with each setting, with `fixtures/places.json`, which the tests of
//! `koton-android` read too. With the environment variable `KOTON_RECORD`, writes the file.

use std::fmt::Write;

use koton::{Font, Layout, PositionRange, TextPosition};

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

/// Returns the name of `value` as JSON.
fn name_text(value: Option<impl std::fmt::Debug>) -> serde_json::Value {
    value.map(|value| format!("{value:?}")).into()
}

/// Returns the text of a ruby, or its parts, each with its base, as JSON.
fn ruby_text(ruby: &koton::Ruby) -> serde_json::Value {
    if ruby.parts().is_empty() {
        return ruby.as_str().into();
    }
    let parts = ruby.parts().iter();
    parts
        .map(|part| serde_json::json!([&*part.base, ruby.as_str()[part.bytes.clone()]]))
        .collect()
}

fn block_text(block: &Block) -> String {
    match block {
        Block::Paragraph(paragraph) => {
            let runs: Vec<String> = paragraph
                .runs()
                .iter()
                .map(|run| {
                    let Decoration {
                        scale,
                        ref ruby,
                        ref font,
                        emphasis,
                        underline,
                        orientation,
                        ..
                    } = run.decoration;
                    let ruby = ruby.as_ref().map(ruby_text);
                    let text = &paragraph.as_str()[run.bytes.clone()];
                    let values = serde_json::json!([
                        text,
                        ruby,
                        scale,
                        name_text(emphasis),
                        name_text(underline),
                        name_text(orientation),
                        font.as_deref(),
                    ]);
                    values.to_string()
                })
                .collect();
            let runs = runs.join(", ");
            let ParagraphFormat {
                ref font,
                scale,
                line_height_ratio,
                line_span,
                indent,
                end_indent,
                first_indent,
                rest_indent,
                alignment,
                lines_before,
                lines_after,
                ..
            } = *paragraph.format();
            let format = serde_json::json!([
                scale,
                line_height_ratio,
                line_span,
                indent,
                end_indent,
                first_indent,
                rest_indent,
                name_text(alignment),
                lines_before,
                lines_after,
                font.as_deref(),
            ]);
            let caption = name_text(paragraph.caption());
            let heading = paragraph.heading().map(|heading| {
                let title = &paragraph.as_str()[heading.bytes];
                (heading.level, title.encode_utf16().count())
            });
            let heading = serde_json::json!(heading);
            format!(
                "{{ \"runs\": [{runs}], \"heading\": {heading}, \"caption\": {caption}, \"format\": {format} }}"
            )
        }
        Block::Image(image) => {
            let size = image.size.expect("the image has a size");
            format!("{{ \"image\": [{:?}, {:?}] }}", size.width, size.height)
        }
        _ => "{ \"pageBreak\": true }".to_owned(),
    }
}

/// Returns the id, the direction, the size, the origin, and the index of the font of each glyph as JSON.
fn glyphs_text(layout: &Layout) -> String {
    let glyphs = layout.glyph_runs().flat_map(|run| {
        let is_sideways = u8::from(run.orientation() == GlyphOrientation::Sideways);
        let (size, font) = (run.size(), run.font_index());
        run.glyphs().map(move |glyph| {
            let Point { x, y } = glyph.origin();
            format!(
                "[{}, {is_sideways}, {size:?}, {x:?}, {y:?}, {font}]",
                glyph.id()
            )
        })
    });
    let glyphs: Vec<String> = glyphs.collect();
    format!("\"glyphs\": [\n{}\n]", glyphs.join(",\n"))
}

/// Returns a document with headings, captions, formats, and all decorations.
fn formatted_document() -> Document {
    let title = ParagraphFormat::new().with_scale(1.5).with_line_span(3);
    let subtitle = ParagraphFormat::new()
        .with_line_height_ratio(1.25)
        .with_end_indent(1.0)
        .with_alignment(TextAlignment::End);
    let quotation = ParagraphFormat::new()
        .with_indent(1.0)
        .with_first_indent(0.75)
        .with_rest_indent(0.5)
        .with_lines_before(1)
        .with_lines_after(2);
    let caption = ParagraphFormat::new()
        .with_scale(0.75)
        .with_alignment(TextAlignment::Center);
    let larger = Decoration::new()
        .with_scale(1.5)
        .with_ruby("かわ")
        .with_underline(Underline::Solid);
    let marked = Decoration::new().with_emphasis(Emphasis::Sesame);
    let upright = Decoration::new()
        .with_underline(Underline::Solid)
        .with_orientation(TextOrientation::Upright);
    let size = Size {
        width: 30.0,
        height: 20.0,
    };
    Document::from_iter([
        Paragraph::from("山𠮷山")
            .with_heading(1)
            .with_format(title)
            .into(),
        Paragraph::from("川")
            .with_heading(2)
            .with_format(subtitle)
            .into(),
        Paragraph::from("山𠮷")
            .with_run_in_heading(3)
            .text("川")
            .decorated("川𠮷", larger)
            .text("山")
            .decorated("山川", marked)
            .into(),
        Paragraph::new()
            .text("山川山川、")
            .decorated("12", upright)
            .text("山")
            .with_format(quotation)
            .into(),
        Paragraph::from("山")
            .with_caption(Caption::OfNext)
            .with_format(caption.clone())
            .into(),
        Image::new("", Some(size)).into(),
        Paragraph::from("川")
            .with_caption(Caption::OfPrevious)
            .with_format(caption)
            .into(),
        // The title has the last line of a page of three lines, and leaves it to be with its text.
        Paragraph::from("川山川山川山川山").into(),
        Paragraph::from("山").with_heading(2).into(),
        Paragraph::from("川").into(),
    ])
}

/// Returns the description of a set of `fixtures/fonts/minimal`, which [`fonts_of`] builds.
fn described_fonts() -> serde_json::Value {
    let set = |body: &str| serde_json::json!({ "body": body, "latin": null, "latinScale": null, "fallbacks": [], "named": [] });
    let mut capitals = set("capitals.ttf");
    capitals["latin"] = "wide-digits.ttf".into();
    capitals["latinScale"] = 0.75.into();
    let mut fonts = set("complete.ttf");
    fonts["latin"] = "latin.ttf".into();
    fonts["fallbacks"] = serde_json::json!(["no-emphasis-marks.ttf", "symbols.ttf"]);
    fonts["named"] = serde_json::json!([
        ["capitals", capitals],
        ["narrow", set("narrow-punctuation.ttf")]
    ]);
    fonts
}

fn fonts_of(description: &serde_json::Value) -> FontSet {
    let font = |name: &serde_json::Value| {
        let name = name.as_str().expect("a name");
        let path = format!(
            "{}/../../fixtures/fonts/minimal/{name}",
            env!("CARGO_MANIFEST_DIR")
        );
        let data = std::fs::read(path).expect("the font is readable");
        Font::from_data(data, 0).expect("the font loads")
    };
    let list = |name: &str| description[name].as_array().expect("a list");
    let mut fonts = FontSet::new(font(&description["body"]));
    if !description["latin"].is_null() {
        fonts = fonts.with_latin(font(&description["latin"]));
    }
    if let Some(scale) = description["latinScale"].as_f64() {
        fonts = fonts.with_latin_scale(scale as f32);
    }
    for fallback in list("fallbacks") {
        fonts = fonts.with_fallback(font(fallback));
    }
    for named in list("named") {
        let name = named[0].as_str().expect("a name");
        fonts = fonts.with_named(name, fonts_of(&named[1]));
    }
    fonts
}

/// Returns a document with a character of each font of the described set.
fn document_in_fonts() -> Document {
    let capitals = || Decoration::new().with_font("capitals");
    let word = capitals().with_ruby_parts([("山", "やま"), ("か", ""), ("川𠮷", "かわ")]);
    let line = Decoration::new()
        .with_font("narrow")
        .with_underline(Underline::Solid);
    let marked = Decoration::new().with_emphasis(Emphasis::Fisheye);
    let narrow = ParagraphFormat::new().with_font("narrow");
    Document::from_iter([
        Paragraph::from("山Aa 12海♪é").ruby("川", "海").into(),
        Paragraph::from("山")
            .decorated("山か川𠮷", word)
            .decorated("Aa1 é海", capitals())
            .decorated("、「山」", line)
            .decorated("海A", marked)
            .into(),
        Paragraph::from("「山」、A").with_format(narrow).into(),
        Paragraph::new()
            .ruby_parts([("山", "あ"), ("川", "かかかかか")])
            .into(),
    ])
}

/// Returns `document` and its lines, glyphs, and shapes in each frame as JSON.
fn laid_out_text(document: &Document, fonts: &FontSet) -> String {
    let layouts = FRAMES.map(|(kind, characters, lines)| {
        let frame = frame((kind, characters, lines));
        let layout = Layout::new(document, fonts, &OPTIONS.into(), frame).expect("a layout");
        let lines_text: Vec<String> = layout
            .lines()
            .map(|line| {
                let start = in_utf16(document, line.range().start());
                let rect = rect_text(line.rect());
                format!("[{}, {}, {}, {rect}]", line.page(), start.block, start.offset)
            })
            .collect();
        let shapes: Vec<String> = layout
            .shapes()
            .map(|shape| format!("[{}, {}]", shape.line, rect_text(shape.rect)))
            .collect();
        assert!(!shapes.is_empty(), "the document has underlines");
        format!(
            "{{\n\"frame\": [\"{kind}\", {characters}, {lines}],\n\"lines\": [\n{}\n],\n\"shapes\": [\n{}\n],\n{}\n}}",
            lines_text.join(",\n"),
            shapes.join(",\n"),
            glyphs_text(&layout)
        )
    });
    let blocks: Vec<String> = document.blocks().iter().map(block_text).collect();
    format!(
        "{{\n\"blocks\": [\n{}\n],\n\"layouts\": [\n{}\n]\n}}",
        blocks.join(",\n"),
        layouts.join(",\n")
    )
}

/// Returns the document in several fonts, and which fonts these are, as JSON.
fn fonts_text() -> String {
    let set = described_fonts();
    let text = laid_out_text(&document_in_fonts(), &fonts_of(&set));
    format!("{{\n\"set\": {set},\n\"document\": {text}\n}}")
}

/// The text of the settings, of which each one changes the lines or the glyphs.
const SETTINGS_TEXT: &str = "山」」か」A2、川川。1かb2、";

/// Returns the first characters of the lines and the origins of the glyphs with each setting as JSON.
fn settings_text(font: &Font) -> String {
    use koton::LineAdjustment;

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
        let result = format!(
            "\"lines\": [{}],\n{}",
            starts.join(", "),
            glyphs_text(&layout)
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
        "{{\n\"blocks\": [\n{}\n],\n\"layouts\": [\n{}\n],\n\"settings\": {},\n\"formats\": {},\n\"fonts\": {}\n}}\n",
        blocks.join(",\n"),
        layouts.join(",\n"),
        settings_text(&font),
        laid_out_text(&formatted_document(), &FontSet::from(&font)),
        fonts_text()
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
