mod recorded;

use std::panic::{AssertUnwindSafe, catch_unwind};

use koton::{Block, Decoration, Emphasis, Image, Paragraph, Role, Size, TextPosition};

use super::*;

const SERIF: &[u8] = include_bytes!("../../../fixtures/fonts/KotonTestSerif-Regular.otf");
const COMPLETE: &[u8] = include_bytes!("../../../fixtures/fonts/minimal/complete.ttf");
const NO_DASH: &[u8] = include_bytes!("../../../fixtures/fonts/minimal/no-dash.ttf");
const NO_MARKS: &[u8] = include_bytes!("../../../fixtures/fonts/minimal/no-emphasis-marks.ttf");
const NO_ORIGINS: &[u8] = include_bytes!("../../../fixtures/fonts/minimal/no-origins.otf");
const TALL_LINE: &[u8] = include_bytes!("../../../fixtures/fonts/minimal/tall-line.ttf");
const VARIABLE: &[u8] = include_bytes!("../../../fixtures/fonts/minimal/variable.ttf");

const FONT_SIZE: f32 = 20.0;

const OPTIONS: FfiOptions = FfiOptions {
    font_size: FONT_SIZE,
    line_height: 34.0,
    alignment: FfiAlignment::Justify,
    adjustment: FfiAdjustment::LeastChange,
    hanging_punctuation: true,
};

const FRAMES: [FfiFrame; 5] = [
    FfiFrame::Page {
        mode: FfiWritingMode::VerticalRl,
        width: 150.0,
        height: 210.0,
    },
    FfiFrame::Page {
        mode: FfiWritingMode::HorizontalTb,
        width: 210.0,
        height: 150.0,
    },
    FfiFrame::Grid {
        mode: FfiWritingMode::VerticalRl,
        characters: 7,
        lines: 3,
    },
    FfiFrame::Grid {
        mode: FfiWritingMode::HorizontalTb,
        characters: 7,
        lines: 3,
    },
    FfiFrame::Continuous { line_length: 170.0 },
];

fn font(data: &[u8]) -> Arc<FfiFont> {
    FfiFont::new(data, 0, Vec::new()).expect("the font loads")
}

fn run(text: &str, ruby: Option<&str>, emphasis: Option<FfiEmphasis>) -> FfiRun {
    FfiRun {
        text: text.to_owned(),
        ruby: ruby.map(str::to_owned),
        emphasis,
        orientation: None,
    }
}

/// Returns a document with every kind of block and decoration, as it is on both sides.
fn documents() -> (Vec<FfiBlock>, Document) {
    let standard = Some(FfiEmphasis::Standard);
    let blocks = vec![
        FfiBlock::Paragraph {
            runs: vec![
                run("「𠮷野", None, None),
                run("星𠮷", Some("ほし𠮷"), None),
                run("か\u{3099}――12月のWi-Fi", None, None),
                run("静か", None, standard),
                run("灯", Some("ひ"), standard),
                run("。\r\n\n改行、\u{2028}行", None, None),
            ],
        },
        FfiBlock::Image {
            width: Some(40.0),
            height: Some(60.0),
        },
        FfiBlock::Image {
            width: Some(40.0),
            height: None,
        },
        FfiBlock::Paragraph { runs: Vec::new() },
        FfiBlock::PageBreak,
        FfiBlock::Paragraph {
            runs: vec![run("𠮷\u{e0100}の後の文。", None, None)],
        },
    ];
    let both = Decoration::new()
        .with_ruby("ひ")
        .with_emphasis(Emphasis::Standard);
    let size = Size {
        width: 40.0,
        height: 60.0,
    };
    let document = Document::from_iter([
        Paragraph::new()
            .text("「𠮷野")
            .ruby("星𠮷", "ほし𠮷")
            .text("か\u{3099}――12月のWi-Fi")
            .emphasis("静か")
            .decorated("灯", both)
            .text("。\r\n\n改行、\u{2028}行")
            .into(),
        Image::new("", Some(size)).into(),
        Image::new("", None).into(),
        Paragraph::new().into(),
        Block::PageBreak,
        Paragraph::from("𠮷\u{e0100}の後の文。").into(),
    ]);
    (blocks, document)
}

/// Returns the layouts of the document in each frame, with that of `koton`.
fn layouts(data: &[u8]) -> Vec<(Arc<FfiLayout>, Layout)> {
    let font = font(data);
    let layouts = FRAMES.into_iter().map(|frame| {
        let (blocks, document) = documents();
        let expected = Layout::new(
            &document,
            &font.0,
            &OPTIONS.into(),
            Frame::from(frame.clone()),
        );
        let layout = FfiLayout::new(Arc::clone(&font), blocks, OPTIONS, frame);
        (layout.expect("a layout"), expected.expect("a layout"))
    });
    layouts.collect()
}

/// Returns `position` in UTF-16 units, counted from the start of the block.
fn in_utf16(document: &Document, position: TextPosition) -> FfiPosition {
    let units = match &document.blocks()[position.block] {
        Block::Paragraph(paragraph) => paragraph.as_str()[..position.offset].encode_utf16().count(),
        _ => 0,
    };
    FfiPosition {
        block: position.block as u32,
        offset: units as u32,
    }
}

/// Returns every position of `document`.
fn positions(document: &Document) -> Vec<TextPosition> {
    let blocks = document.blocks().iter().enumerate();
    let positions = blocks.flat_map(|(block, content)| {
        let text = match content {
            Block::Paragraph(paragraph) => paragraph.as_str(),
            _ => "",
        };
        (0..=text.len())
            .filter(|&offset| text.is_char_boundary(offset))
            .map(move |offset| TextPosition { block, offset })
    });
    positions.collect()
}

struct Buffers {
    ids: Vec<u8>,
    positions: Vec<u8>,
    line_starts: Vec<u8>,
}

impl Buffers {
    fn new(tables: &FfiTables, run: usize) -> Self {
        let glyph_count = tables.runs[run].glyph_count as usize;
        Self {
            ids: vec![0xaa; 4 * glyph_count],
            positions: vec![0xaa; 8 * glyph_count],
            line_starts: vec![0xaa; 4 * (tables.lines.len() + 1)],
        }
    }

    fn copy(&mut self, layout: &FfiLayout, run: u32) {
        layout.copy_glyphs(
            run,
            &mut self.ids,
            &mut self.positions,
            &mut self.line_starts,
        );
    }
}

fn integers(bytes: &[u8]) -> Vec<i32> {
    let (values, rest) = bytes.as_chunks();
    assert!(rest.is_empty());
    values.iter().copied().map(i32::from_ne_bytes).collect()
}

fn floats(bytes: &[u8]) -> Vec<f32> {
    let bits = integers(bytes).into_iter();
    bits.map(|bits| f32::from_bits(bits.cast_unsigned()))
        .collect()
}

#[test]
fn the_tables_have_the_values_of_the_layout() {
    let mut shapes = 0;
    for data in [SERIF, COMPLETE, NO_DASH, NO_MARKS] {
        for (layout, expected) in layouts(data) {
            let document = expected.document();
            let tables = layout.tables();
            assert_eq!(tables.metrics, expected.metrics().into());
            let size = expected.page_size();
            assert_eq!(
                (tables.page_width, tables.page_height),
                (size.width, size.height)
            );
            assert!(!tables.is_blank);

            let mut page_starts: Vec<u32> = expected
                .pages()
                .map(|page| page.lines().start as u32)
                .collect();
            page_starts.push(expected.line_count() as u32);
            assert_eq!(tables.page_starts, page_starts);

            assert_eq!(tables.lines.len(), expected.line_count());
            for (line, expected) in tables.lines.iter().zip(expected.lines()) {
                let start = in_utf16(document, expected.range().start());
                assert_eq!((line.block, line.start), (start.block, start.offset));
                assert_eq!(line.rect, expected.rect().into());
            }

            assert_eq!(tables.runs.len(), expected.glyph_runs().len());
            for (run, expected) in tables.runs.iter().zip(expected.glyph_runs()) {
                assert_eq!(run.font_index, 0);
                assert_eq!(run.size, expected.size());
                assert_eq!(run.role, expected.role().into());
                assert_eq!(run.orientation, expected.orientation().into());
                assert_eq!(run.glyph_count as usize, expected.glyphs().len());
            }

            let expected_shapes: Vec<_> = expected
                .shapes()
                .map(|shape| {
                    let is_ellipse = shape.kind == ShapeKind::Ellipse;
                    let role = shape.role.into();
                    (is_ellipse, role, shape.line as u32, shape.rect.into())
                })
                .collect();
            let actual_shapes = tables.shapes.iter();
            let actual_shapes: Vec<(bool, FfiRole, u32, FfiRect)> = actual_shapes
                .map(|shape| (shape.is_ellipse, shape.role, shape.line, shape.rect))
                .collect();
            assert_eq!(actual_shapes, expected_shapes);
            shapes += expected_shapes.len();

            let images = tables.images.iter();
            let images: Vec<_> = images
                .map(|image| (image.block, image.line, image.rect))
                .collect();
            let expected_images: Vec<_> = expected
                .images()
                .map(|image| (image.block as u32, image.line as u32, image.rect.into()))
                .collect();
            assert_eq!(images.len(), 2);
            assert_eq!(images, expected_images);

            let missing = tables.missing.iter();
            let missing: Vec<_> = missing
                .map(|missing| (missing.code_point, missing.position))
                .collect();
            let expected_missing: Vec<_> = expected
                .missing_characters()
                .iter()
                .map(|missing| {
                    let position = in_utf16(document, missing.position);
                    (u32::from(missing.character), position)
                })
                .collect();
            assert_eq!(missing, expected_missing);
        }
    }
    assert!(shapes > 0, "no font needs a shape");
}

#[test]
fn the_glyphs_are_those_of_the_layout() {
    let mut turned = 0;
    for (layout, expected) in layouts(SERIF) {
        let tables = layout.tables();
        for (index, run) in expected.glyph_runs().enumerate() {
            let mut buffers = Buffers::new(&tables, index);
            buffers.copy(&layout, index as u32);

            let ids: Vec<i32> = run.glyphs().map(|glyph| glyph.id() as i32).collect();
            assert_eq!(integers(&buffers.ids), ids);

            let positions = floats(&buffers.positions);
            for (glyph, position) in run.glyphs().zip(positions.chunks(2)) {
                let [a, b, c, d, e, f] = glyph.transform();
                // The outline is turned about the origin of the page after it is moved.
                let (x, y) = (position[0], position[1]);
                assert_eq!((a * x + c * y, b * x + d * y), (e, f));
                turned += usize::from(b != 0.0);
            }

            let line_starts = integers(&buffers.line_starts);
            assert_eq!(line_starts[expected.line_count()] as usize, ids.len());
            for line in 0..expected.line_count() {
                let glyphs = line_starts[line] as usize..line_starts[line + 1] as usize;
                assert_eq!(glyphs.len(), run.glyphs_of_line(line).len());
                if !glyphs.is_empty() {
                    assert_eq!(glyphs, run.glyphs_of_line(line));
                }
            }
        }
    }
    assert!(turned > 0, "no glyph is sideways");
}

#[test]
fn buffers_of_other_sizes_are_not_written() {
    let (layout, _) = layouts(SERIF).swap_remove(0);
    let tables = layout.tables();
    let run_count = tables.runs.len() as u32;
    type Change = fn(&mut Buffers);
    let changes: [(u32, Change); 10] = [
        (run_count, |_| {}),
        (u32::MAX, |_| {}),
        (0, |buffers| buffers.ids.clear()),
        (0, |buffers| buffers.ids.push(0xaa)),
        (0, |buffers| buffers.ids.extend([0xaa; 4])),
        (0, |buffers| buffers.positions.extend([0xaa; 8])),
        (0, |buffers| {
            buffers.positions.pop();
        }),
        (0, |buffers| buffers.line_starts.extend([0xaa; 4])),
        (0, |buffers| buffers.line_starts.push(0xaa)),
        (0, |buffers| {
            buffers.line_starts.truncate(4);
        }),
    ];
    for (index, (run, change)) in changes.into_iter().enumerate() {
        let mut buffers = Buffers::new(&tables, 0);
        change(&mut buffers);
        let result = catch_unwind(AssertUnwindSafe(|| buffers.copy(&layout, run)));
        assert!(result.is_err(), "change {index} is accepted");
        let Buffers {
            ids,
            positions,
            line_starts,
        } = buffers;
        let mut bytes = ids.iter().chain(&positions).chain(&line_starts);
        assert!(bytes.all(|&byte| byte == 0xaa), "change {index} is written");
    }
}

#[test]
fn places_are_those_of_the_layout() {
    for (layout, expected) in layouts(SERIF) {
        let document = expected.document();
        let size = expected.page_size();
        for page in 0..=expected.page_count() {
            for step in 0..100 {
                let x = size.width * (step % 10) as f32 / 9.0;
                let y = size.height * (step / 10) as f32 / 9.0;
                let hit = expected.hit_test(page, Point { x, y });
                let hit = hit.map(|hit| FfiHit {
                    position: in_utf16(document, hit.position),
                    character_start: in_utf16(document, hit.character.start()),
                    character_end: in_utf16(document, hit.character.end()),
                    line: hit.line as u32,
                    inside: hit.inside,
                });
                assert_eq!(layout.hit_test(page as u32, x, y), hit);
            }
        }

        let positions = positions(document);
        for (index, &position) in positions.iter().enumerate() {
            let start = in_utf16(document, position);
            let caret = expected.caret(position).map(FfiLineRect::from);
            assert_eq!(layout.caret(start), caret);
            for &other in positions.iter().skip(index).step_by(7) {
                let rects = expected.rects(PositionRange::new(position, other));
                let rects: Vec<_> = rects.into_iter().map(FfiLineRect::from).collect();
                let end = in_utf16(document, other);
                assert_eq!(layout.rects(start, end), rects);
                assert_eq!(layout.rects(end, start), rects);
            }
        }
    }
}

#[test]
fn a_position_outside_the_document_stands_for_the_nearest_one() {
    let (layout, expected) = layouts(SERIF).swap_remove(0);
    let end = expected.caret(expected.document().end());
    for (block, offset) in [(5, u32::MAX), (6, 0), (u32::MAX, u32::MAX)] {
        let caret = layout.caret(FfiPosition { block, offset });
        assert_eq!(caret, end.map(FfiLineRect::from));
    }
}

#[test]
fn a_surrogate_pair_beside_a_decoration_is_one_character() {
    let font = font(COMPLETE);
    for frame in FRAMES {
        let runs = vec![
            run("川𠮷", Some("かわ"), None),
            run("𠮷", None, Some(FfiEmphasis::Standard)),
            run("山", None, None),
        ];
        let blocks = vec![FfiBlock::Paragraph { runs }];
        let layout = FfiLayout::new(Arc::clone(&font), blocks, OPTIONS, frame);
        let layout = layout.expect("a layout");
        let at = |offset| FfiPosition { block: 0, offset };
        for (inside, start) in [(2, 1), (4, 3)] {
            assert_eq!(layout.caret(at(inside)), layout.caret(at(start)));
        }
        for step in 0..100 {
            let distance = step as f32;
            let hit = layout.hit_test(0, distance, distance).expect("a hit");
            for position in [hit.position, hit.character_start, hit.character_end] {
                assert!([0, 1, 3, 5, 6].contains(&position.offset), "{position:?}");
            }
        }
    }
}

/// The first line starts with characters of one em.
#[test]
fn a_character_starts_before_the_origin_of_its_glyph() {
    for (data, has_the_ascent) in [
        (SERIF, true),
        (COMPLETE, true),
        (NO_ORIGINS, true),
        (TALL_LINE, false),
    ] {
        let font = font(data);
        for frame in FRAMES {
            let runs = vec![run("一山", None, None)];
            let blocks = vec![FfiBlock::Paragraph { runs }];
            let layout = FfiLayout::new(Arc::clone(&font), blocks, OPTIONS, frame.clone());
            let layout = layout.expect("a layout");
            let tables = layout.tables();
            let mut buffers = Buffers::new(&tables, 0);
            buffers.copy(&layout, 0);
            let positions = floats(&buffers.positions);
            let along = match Frame::from(frame).writing_mode() {
                WritingMode::HorizontalTb => 0,
                WritingMode::VerticalRl => 1,
            };
            let distance = tables.runs[0].start_distance;
            assert_eq!(positions[along], distance);
            assert_eq!(positions[2 + along], FONT_SIZE + distance);
            if along == 0 {
                assert_eq!(distance, 0.0);
            } else {
                let is_ascent = (distance - tables.metrics.column_ascent).abs() < 1e-3;
                assert_eq!(is_ascent, has_the_ascent);
            }
        }
    }
}

#[test]
fn a_sideways_character_starts_at_the_origin_of_its_glyph() {
    let (layout, _) = layouts(SERIF).swap_remove(0);
    let runs = layout.tables().runs;
    let sideways = runs
        .iter()
        .find(|run| run.orientation == FfiOrientation::Sideways);
    let sideways = sideways.expect("a sideways run");
    assert_eq!(sideways.role, FfiRole::from(Role::Body));
    assert_eq!(sideways.start_distance, 0.0);
}

#[test]
fn a_layout_without_characters_is_blank() {
    let font = font(SERIF);
    let layout = |blocks| FfiLayout::new(Arc::clone(&font), blocks, OPTIONS, FRAMES[0].clone());
    let empty = layout(Vec::new()).expect("a layout").tables();
    assert!(empty.is_blank);
    assert_eq!(empty.page_starts, [0]);
    assert!(empty.lines.is_empty() && empty.runs.is_empty());

    let runs = Vec::new();
    let line = layout(vec![FfiBlock::Paragraph { runs }]).expect("a layout");
    let tables = line.tables();
    assert!(tables.is_blank);
    assert_eq!(tables.page_starts, [0, 1]);
}

#[test]
fn a_font_ignores_the_variations_of_other_axes() {
    let variation = |tag: &str, value| FfiVariation {
        tag: tag.to_owned(),
        value,
    };
    let variations = vec![
        variation("wdth", f32::NAN),
        variation("wght", 650.0),
        variation("weight", 900.0),
    ];
    let font = FfiFont::new(VARIABLE, 0, variations).expect("a font");
    let [weight] = font.0.variations() else {
        panic!("{:?} has not one variation", font.0);
    };
    assert_eq!((weight.tag, weight.value), (*b"wght", 650.0));

    let error = FfiFont::new(VARIABLE, 0, vec![variation("wght", f32::NAN)]);
    assert!(matches!(error, Err(FfiError::InvalidOptions { .. })));
}

#[test]
fn the_errors_of_the_font_have_their_kinds() {
    let error = FfiFont::new(b"not a font", 0, Vec::new()).expect_err("not a font");
    assert!(matches!(error, FfiError::FontUnreadable { .. }));
    let error = FfiFont::new(COMPLETE, 1, Vec::new()).expect_err("one font");
    assert!(matches!(error, FfiError::FontUnreadable { .. }));

    let mut data = COMPLETE.to_vec();
    let table = data.windows(4).position(|tag| tag == b"cmap");
    let table = table.expect("the font has the table");
    data[table..table + 4].copy_from_slice(b"none");
    let error = FfiFont::new(&data, 0, Vec::new()).expect_err("a table is missing");
    assert!(matches!(error, FfiError::FontUnsupported { .. }));
    assert_eq!(error.to_string(), "the font has no readable `cmap` table");
}

#[test]
fn the_errors_of_the_layout_have_their_kinds() {
    let font = font(SERIF);
    for (font_size, line_height) in [
        (0.0, 34.0),
        (-1.0, 34.0),
        (f32::NAN, 34.0),
        (20.0, f32::INFINITY),
    ] {
        let options = || FfiOptions {
            font_size,
            line_height,
            ..OPTIONS
        };
        let error = font.metrics(options()).expect_err("an invalid length");
        assert!(matches!(error, FfiError::InvalidOptions { .. }));
        let error = FfiLayout::new(Arc::clone(&font), Vec::new(), options(), FRAMES[0].clone());
        assert_eq!(
            error.expect_err("an invalid length"),
            font.metrics(options()).unwrap_err()
        );
    }
    let mode = FfiWritingMode::VerticalRl;
    for frame in [
        FfiFrame::Page {
            mode,
            width: 0.0,
            height: 1.0,
        },
        FfiFrame::Grid {
            mode,
            characters: 0,
            lines: 1,
        },
        FfiFrame::Continuous {
            line_length: f32::NAN,
        },
    ] {
        let error = FfiLayout::new(Arc::clone(&font), Vec::new(), OPTIONS, frame);
        assert!(matches!(error, Err(FfiError::InvalidOptions { .. })));
    }
    let error = FfiError::from(koton::LayoutError::TooLarge);
    assert_eq!(error, FfiError::TooLarge);
    assert_eq!(error.to_string(), koton::LayoutError::TooLarge.to_string());
}

#[test]
fn the_metrics_and_substitutions_are_those_of_the_font() {
    let serif = font(SERIF);
    let metrics = Metrics::new(&serif.0, &OPTIONS.into()).expect("the lengths are valid");
    assert_eq!(serif.metrics(OPTIONS), Ok(metrics.into()));
    assert_eq!(serif.substitutions(), []);
    assert_eq!(
        font(NO_MARKS).substitutions(),
        [FfiSubstitution::EmphasisMark]
    );
}

#[test]
fn the_values_have_the_names_of_those_of_koton() {
    use koton::{LineAdjustment, Substitution, TextAlignment, TextOrientation};

    fn assert_same_name(of_koton: impl std::fmt::Debug, of_ffi: impl std::fmt::Debug) {
        assert_eq!(format!("{of_koton:?}"), format!("{of_ffi:?}"));
    }

    for mode in [FfiWritingMode::HorizontalTb, FfiWritingMode::VerticalRl] {
        assert_same_name(WritingMode::from(mode), mode);
    }
    for alignment in [FfiAlignment::Justify, FfiAlignment::Start] {
        assert_same_name(TextAlignment::from(alignment), alignment);
    }
    for adjustment in [FfiAdjustment::LeastChange, FfiAdjustment::ShrinkFirst] {
        assert_same_name(LineAdjustment::from(adjustment), adjustment);
    }
    for orientation in [FfiTextOrientation::Upright, FfiTextOrientation::Sideways] {
        assert_same_name(TextOrientation::from(orientation), orientation);
    }
    assert_same_name(Emphasis::from(FfiEmphasis::Standard), FfiEmphasis::Standard);
    for role in [Role::Body, Role::Ruby, Role::Emphasis] {
        assert_same_name(role, FfiRole::from(role));
    }
    for orientation in [Orientation::Upright, Orientation::Sideways] {
        assert_same_name(orientation, FfiOrientation::from(orientation));
    }
    for substitution in [
        Substitution::EmphasisMark,
        Substitution::Dash,
        Substitution::LongDash,
        Substitution::VerticalForms,
        Substitution::VerticalMetrics,
        Substitution::LineMetrics,
        Substitution::UprightGroups,
        Substitution::PunctuationWidth,
    ] {
        let converted = FfiSubstitution::of(substitution).expect("the value has a counterpart");
        assert_same_name(substitution, converted);
    }
}
