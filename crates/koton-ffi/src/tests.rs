mod recorded;

use std::panic::{AssertUnwindSafe, catch_unwind};

use koton::{
    Block, Caption, Decoration, Emphasis, Frame, Image, LayoutOptions, Note, NotePlacement,
    Paragraph, ParagraphFormat, Role, ScriptPosition, Size, Table, TableRules, TextAlignment,
    TextOrientation, TextPosition, Underline, WritingMode,
};

use super::*;

const SERIF: &[u8] = include_bytes!("../../../fixtures/fonts/KotonTestSerif-Regular.otf");
const COMPLETE: &[u8] = include_bytes!("../../../fixtures/fonts/minimal/complete.ttf");
const NO_DASH: &[u8] = include_bytes!("../../../fixtures/fonts/minimal/no-dash.ttf");
const NO_MARKS: &[u8] = include_bytes!("../../../fixtures/fonts/minimal/no-emphasis-marks.ttf");
const LATIN: &[u8] = include_bytes!("../../../fixtures/fonts/minimal/latin.ttf");
const SYMBOLS: &[u8] = include_bytes!("../../../fixtures/fonts/minimal/symbols.ttf");
const CAPITALS: &[u8] = include_bytes!("../../../fixtures/fonts/minimal/capitals.ttf");
const VARIABLE: &[u8] = include_bytes!("../../../fixtures/fonts/minimal/variable.ttf");

const FONT_SIZE: f32 = 20.0;

const OPTIONS: FfiOptions = FfiOptions {
    font_size: FONT_SIZE,
    line_height: 34.0,
    alignment: FfiAlignment::Justify,
    line_adjustment: FfiLineAdjustment::LeastChange,
    hanging_punctuation: true,
    note_placement: FfiNotePlacement::End,
    note_scale: 0.75,
    note_indent: 1.5,
};

const FRAMES: [FfiFrame; 7] = [
    FfiFrame::Page {
        mode: FfiWritingMode::VerticalRl,
        width: 150.0,
        height: 210.0,
        columns: 1,
        column_gap: 0.0,
    },
    FfiFrame::Page {
        mode: FfiWritingMode::HorizontalTb,
        width: 210.0,
        height: 150.0,
        columns: 1,
        column_gap: 0.0,
    },
    FfiFrame::Grid {
        mode: FfiWritingMode::VerticalRl,
        characters: 7,
        lines: 3,
        columns: 1,
        column_gap: 0.0,
    },
    FfiFrame::Grid {
        mode: FfiWritingMode::HorizontalTb,
        characters: 7,
        lines: 3,
        columns: 1,
        column_gap: 0.0,
    },
    FfiFrame::Page {
        mode: FfiWritingMode::HorizontalTb,
        width: 330.0,
        height: 150.0,
        columns: 2,
        column_gap: 1.5,
    },
    FfiFrame::Grid {
        mode: FfiWritingMode::VerticalRl,
        characters: 5,
        lines: 4,
        columns: 3,
        column_gap: 0.25,
    },
    FfiFrame::Continuous { line_length: 170.0 },
];

fn font(data: &[u8]) -> Arc<FfiFont> {
    FfiFont::new(data, 0, Vec::new()).expect("the font loads")
}

/// Returns the set of only the font of `data`.
fn only(data: &[u8]) -> Arc<FfiFonts> {
    FfiFonts::new(font(data), None, None, Vec::new(), Vec::new())
}

/// Returns a set with the font of `data` as its body and one font in each other place, as it is on
/// both sides.
fn font_sets(data: &[u8]) -> (Arc<FfiFonts>, FontSet) {
    let named = |name: &str, fonts| FfiNamedFonts {
        name: name.to_owned(),
        fonts,
    };
    let capitals = FfiFonts::new(
        font(CAPITALS),
        Some(font(SYMBOLS)),
        Some(0.9),
        vec![font(COMPLETE)],
        Vec::new(),
    );
    let fonts = FfiFonts::new(
        font(data),
        Some(font(LATIN)),
        Some(1.1),
        vec![font(SYMBOLS), font(NO_MARKS)],
        vec![named("symbols", only(SYMBOLS)), named("capitals", capitals)],
    );
    let of = |data: &[u8]| Font::from_data(data.to_vec(), 0).expect("the font loads");
    let capitals = FontSet::new(of(CAPITALS))
        .with_latin(of(SYMBOLS))
        .with_latin_scale(0.9)
        .with_fallback(of(COMPLETE));
    let expected = FontSet::new(of(data))
        .with_latin(of(LATIN))
        .with_latin_scale(1.1)
        .with_fallback(of(SYMBOLS))
        .with_fallback(of(NO_MARKS))
        .with_named("symbols", of(SYMBOLS))
        .with_named("capitals", capitals);
    (fonts, expected)
}

/// Lays out a document of `blocks` without notes.
fn layout_of(
    blocks: Vec<FfiBlock>,
    fonts: &Arc<FfiFonts>,
    options: FfiOptions,
    frame: FfiFrame,
) -> Result<Arc<FfiLayout>, FfiError> {
    let notes = Vec::new();
    let document = FfiDocument { blocks, notes };
    FfiLayout::new(document, FfiPart::Whole, Arc::clone(fonts), options, frame)
}

fn ruby_part(base: &str, ruby: &str) -> FfiRubyPart {
    FfiRubyPart {
        base: base.to_owned(),
        ruby: ruby.to_owned(),
    }
}

fn run(text: &str, ruby: Option<&str>, emphasis: Option<FfiEmphasis>) -> FfiRun {
    FfiRun {
        text: text.to_owned(),
        font: None,
        scale: 1.0,
        script_position: None,
        is_warichu: false,
        ruby: ruby.map(|ruby| ruby_part("", ruby)).into_iter().collect(),
        emphasis,
        underline: None,
        orientation: None,
        images: Vec::new(),
    }
}

fn note_mark(offset: u32, text: &str, note: u32) -> FfiNoteMark {
    let text = text.to_owned();
    FfiNoteMark { offset, text, note }
}

fn end_alignment(offset: u32, indent: f32) -> FfiEndAlignment {
    FfiEndAlignment { offset, indent }
}

const FORMAT: FfiParagraphFormat = FfiParagraphFormat {
    font: None,
    scale: 1.0,
    line_height_ratio: None,
    line_span: None,
    indent: 0.0,
    end_indent: 0.0,
    first_indent: 0.0,
    rest_indent: 0.0,
    alignment: None,
    is_cut_in: false,
    spans_columns: false,
    lines_before: 0,
    lines_after: 0,
};

fn paragraph(runs: Vec<FfiRun>) -> FfiParagraph {
    FfiParagraph {
        runs,
        note_marks: Vec::new(),
        end_alignments: Vec::new(),
        heading: None,
        caption: None,
        format: FORMAT,
    }
}

fn block(paragraph: FfiParagraph) -> FfiBlock {
    FfiBlock::Paragraph { paragraph }
}

fn image(id: u32, width: Option<f32>, height: Option<f32>) -> FfiBlock {
    let image = FfiImage {
        id,
        width,
        height,
        spans_columns: id == 7,
    };
    FfiBlock::Image { image }
}

/// Returns a document with every kind of block and decoration, as it is on both sides.
fn documents() -> (FfiDocument, Document) {
    let replacement = |text: &str, id| FfiReplacement {
        text: text.to_owned(),
        image: FfiImage {
            id,
            width: Some(30.0),
            height: Some(15.0),
            spans_columns: true,
        },
    };
    let standard = Some(FfiEmphasis::Standard);
    let blocks = vec![
        block(paragraph(vec![
            run("「𠮷野", None, None),
            run("星𠮷", Some("ほし𠮷"), None),
            run("か\u{3099}――12月のWi-Fi", None, None),
            run("静か", None, standard),
            run("灯", Some("ひ"), standard),
            run("。\r\n\n改行、\u{2028}行", None, None),
        ])),
        image(7, Some(40.0), Some(60.0)),
        image(5, Some(40.0), None),
        block(paragraph(Vec::new())),
        FfiBlock::PageBreak,
        block(paragraph(vec![run("𠮷\u{e0100}の後の文。", None, None)])),
        block(FfiParagraph {
            heading: Some(FfiHeading { level: 2, end: 3 }),
            format: FfiParagraphFormat {
                font: Some("capitals".to_owned()),
                scale: 1.4,
                line_height_ratio: Some(1.5),
                line_span: Some(3),
                indent: 0.125,
                end_indent: 0.25,
                first_indent: 0.375,
                rest_indent: 0.5,
                alignment: Some(FfiAlignment::Center),
                is_cut_in: true,
                spans_columns: true,
                lines_before: 1,
                lines_after: 2,
            },
            ..paragraph(vec![run("山𠮷", None, None)])
        }),
        block(FfiParagraph {
            heading: Some(FfiHeading { level: 3, end: 3 }),
            ..paragraph(vec![
                run("山𠮷", None, None),
                FfiRun {
                    scale: 1.2,
                    emphasis: Some(FfiEmphasis::BlackCircle),
                    underline: Some(FfiUnderline::Solid),
                    orientation: Some(FfiTextOrientation::Upright),
                    ..run("川ab", Some("かわ"), None)
                },
                FfiRun {
                    font: Some("symbols".to_owned()),
                    ruby: vec![
                        ruby_part("山", "やま"),
                        ruby_part("り", ""),
                        ruby_part("川", "がわ"),
                    ],
                    ..run("山り川", None, None)
                },
            ])
        }),
        block(FfiParagraph {
            caption: Some(FfiCaption::OfNext),
            ..paragraph(vec![run("前", None, None)])
        }),
        image(9, Some(40.0), Some(20.0)),
        block(FfiParagraph {
            caption: Some(FfiCaption::OfPrevious),
            ..paragraph(vec![run("後", None, None)])
        }),
        block(FfiParagraph {
            note_marks: vec![
                note_mark(0, "", 1),
                note_mark(2, "1", 0),
                note_mark(2, "2", 1),
                note_mark(5, "*", 9),
                note_mark(11, "123", 1),
            ],
            end_alignments: vec![
                end_alignment(2, 0.0),
                end_alignment(4, 1.5),
                end_alignment(11, 3.0),
            ],
            ..paragraph(vec![
                run("𠮷野川山", None, None),
                FfiRun {
                    script_position: Some(FfiScriptPosition::Superscript),
                    ..run("12", None, None)
                },
                FfiRun {
                    images: vec![replacement("川", 1), replacement("川𠮷", 2)],
                    ..run("川川𠮷", Some("かわ"), None)
                },
                run("。", None, None),
            ])
        }),
        block(FfiParagraph {
            note_marks: vec![note_mark(4, "1", 0)],
            ..paragraph(vec![
                run("山", None, None),
                FfiRun {
                    is_warichu: true,
                    ..run("（𠮷", None, None)
                },
                FfiRun {
                    is_warichu: true,
                    ..run("川", None, None)
                },
                FfiRun {
                    is_warichu: true,
                    ..run("野山𠮷の川）", Some("かわ"), None)
                },
                run("。", None, None),
            ])
        }),
        FfiBlock::Table {
            table: FfiTable {
                header_rows: vec![cells(&["名𠮷", "数"])],
                rows: vec![
                    vec![
                        FfiParagraph {
                            note_marks: vec![note_mark(2, "1", 0), note_mark(2, "2", 1)],
                            ..paragraph(vec![run("𠮷野川山", None, None)])
                        },
                        paragraph(vec![run("山川り。".repeat(9).as_str(), None, None)]),
                        FfiParagraph {
                            format: FfiParagraphFormat {
                                indent: 0.5,
                                ..FORMAT
                            },
                            ..paragraph(vec![
                                run("山\n", None, None),
                                FfiRun {
                                    images: vec![replacement("川", 4)],
                                    ..run("川𠮷", Some("かわ"), None)
                                },
                            ])
                        },
                    ],
                    cells(&["", "𠮷"]),
                    Vec::new(),
                    cells(&["𠮷\n野", "12"]),
                ],
                header_columns: 1,
                alignments: vec![FfiAlignment::Center, FfiAlignment::End],
                scale: 0.75,
                rules: FfiTableRules::Grid,
                spans_columns: true,
            },
        },
    ];
    let notes = vec![
        vec![
            block(FfiParagraph {
                note_marks: vec![note_mark(3, "2", 1)],
                ..paragraph(vec![run("𠮷野の星𠮷", None, None)])
            }),
            image(3, Some(40.0), Some(20.0)),
        ],
        vec![block(paragraph(vec![
            run("H", None, None),
            FfiRun {
                script_position: Some(FfiScriptPosition::Subscript),
                ..run("2", None, None)
            },
            run("O𠮷。", None, None),
        ]))],
        vec![FfiBlock::Table {
            table: FfiTable {
                header_rows: Vec::new(),
                rows: vec![cells(&["𠮷", "川"])],
                header_columns: 0,
                alignments: Vec::new(),
                scale: 1.0,
                rules: FfiTableRules::None,
                spans_columns: false,
            },
        }],
        Vec::new(),
    ];
    let both = Decoration::new()
        .with_ruby("ひ")
        .with_emphasis(Emphasis::Standard);
    let all = Decoration::new()
        .with_scale(1.2)
        .with_ruby("かわ")
        .with_emphasis(Emphasis::BlackCircle)
        .with_underline(Underline::Solid)
        .with_orientation(TextOrientation::Upright);
    let parts = Decoration::new().with_font("symbols").with_ruby_parts([
        ("山", "やま"),
        ("り", ""),
        ("川", "がわ"),
    ]);
    let format = ParagraphFormat::new()
        .with_font("capitals")
        .with_scale(1.4)
        .with_line_height_ratio(1.5)
        .with_line_span(3)
        .with_indent(0.125)
        .with_end_indent(0.25)
        .with_first_indent(0.375)
        .with_rest_indent(0.5)
        .with_alignment(TextAlignment::Center)
        .with_lines_before(1)
        .with_lines_after(2)
        .with_cut_in()
        .with_column_span();
    let size = |width, height| Some(Size { width, height });
    let image = |key| Image::new(key, size(30.0, 15.0)).with_column_span();
    let images = Decoration::new()
        .with_ruby("かわ")
        .with_image("川", image("1"))
        .with_image("川𠮷", image("2"));
    let mut document = Document::from_iter([
        Paragraph::new()
            .text("「𠮷野")
            .ruby("星𠮷", "ほし𠮷")
            .text("か\u{3099}――12月のWi-Fi")
            .emphasis("静か")
            .decorated("灯", both)
            .text("。\r\n\n改行、\u{2028}行")
            .into(),
        Image::new("7", size(40.0, 60.0)).with_column_span().into(),
        Image::new("5", None).into(),
        Paragraph::new().into(),
        Block::PageBreak,
        Paragraph::from("𠮷\u{e0100}の後の文。").into(),
        Paragraph::from("山𠮷")
            .with_run_in_heading(2)
            .with_format(format)
            .into(),
        Paragraph::from("山𠮷")
            .with_run_in_heading(3)
            .decorated("川ab", all)
            .decorated("山り川", parts)
            .into(),
        Paragraph::from("前").with_caption(Caption::OfNext).into(),
        Image::new("9", size(40.0, 20.0)).into(),
        Paragraph::from("後")
            .with_caption(Caption::OfPrevious)
            .into(),
        Paragraph::new()
            .note_mark("", 1)
            .text("𠮷")
            .note_mark("1", 0)
            .note_mark("2", 1)
            .align_end(0.0)
            .text("野川")
            .align_end(1.5)
            .text("山")
            .note_mark("*", 9)
            .superscript("12")
            .decorated("川川𠮷", images)
            .note_mark("123", 1)
            .align_end(3.0)
            .text("。")
            .into(),
        Paragraph::from("山")
            .warichu("（𠮷")
            .note_mark("1", 0)
            .warichu("川")
            .decorated(
                "野山𠮷の川）",
                Decoration::new().with_warichu().with_ruby("かわ"),
            )
            .text("。")
            .into(),
        Table::new()
            .header_row(["名𠮷", "数"])
            .row([
                Paragraph::from("𠮷")
                    .note_mark("1", 0)
                    .note_mark("2", 1)
                    .text("野川山"),
                Paragraph::from("山川り。".repeat(9).as_str()),
                Paragraph::from("山\n")
                    .decorated(
                        "川𠮷",
                        Decoration::new()
                            .with_ruby("かわ")
                            .with_image("川", image("4")),
                    )
                    .with_format(ParagraphFormat::new().with_indent(0.5)),
            ])
            .row(["", "𠮷", ""])
            .row(["", "", ""])
            .row(["𠮷\n野", "12", ""])
            .with_header_columns(1)
            .with_alignments([TextAlignment::Center, TextAlignment::End])
            .with_scale(0.75)
            .with_rules(TableRules::Grid)
            .with_column_span()
            .into(),
    ]);
    let paragraph = Paragraph::from("𠮷野").note_mark("2", 1).text("の星𠮷");
    document.push_note(Note::from_iter([
        paragraph.into(),
        Image::new("3", size(40.0, 20.0)).into(),
    ]));
    document.push_note(Paragraph::from("H").subscript("2").text("O𠮷。"));
    let table = Table::new().row(["𠮷", "川"]).with_scale(1.0);
    document.push_note(Note::from_iter([table.with_rules(TableRules::None).into()]));
    document.push_note(Note::default());
    (FfiDocument { blocks, notes }, document)
}

/// Returns a cell with each of `texts`.
fn cells(texts: &[&str]) -> Vec<FfiParagraph> {
    let cells = texts.iter();
    cells
        .map(|text| paragraph(vec![run(text, None, None)]))
        .collect()
}

/// Returns the layouts of the document, of its notes, and of single blocks in each frame, with those of
/// `koton`.
fn layouts(data: &[u8]) -> Vec<(Arc<FfiLayout>, Layout)> {
    let (fonts, of_koton) = font_sets(data);
    let placements = [
        FfiNotePlacement::End,
        FfiNotePlacement::AfterParagraph,
        FfiNotePlacement::PageEnd,
        FfiNotePlacement::Hidden,
    ];
    let whole = placements.map(|placement| (FfiPart::Whole, placement));
    let notes = [0, 1].map(|index| (FfiPart::Note { index }, FfiNotePlacement::End));
    let block = |note, block, offset| FfiPart::Block {
        position: FfiPosition {
            note,
            block,
            offset,
        },
    };
    let blocks = [block(None, 13, 9), block(Some(2), 0, 0), block(None, 0, 3)];
    let blocks = blocks.map(|part| (part, FfiNotePlacement::End));
    let parts = whole.into_iter().chain(notes).chain(blocks);
    let layouts = parts.flat_map(|(part, note_placement)| {
        let options = FfiOptions {
            note_placement,
            ..OPTIONS
        };
        let (fonts, of_koton) = (&fonts, &of_koton);
        FRAMES.into_iter().map(move |frame| {
            let (ffi_document, document) = documents();
            let options_of_koton = options.clone().into();
            let frame_of_koton = Frame::try_from(frame.clone()).expect("a frame");
            let expected = match part {
                FfiPart::Whole => {
                    Layout::new(&document, of_koton, &options_of_koton, frame_of_koton)
                }
                FfiPart::Note { index } => Layout::of_note(
                    &document,
                    index as usize,
                    of_koton,
                    &options_of_koton,
                    frame_of_koton,
                ),
                FfiPart::Block { position } => Layout::of_block(
                    &document,
                    from_utf16(&document, position),
                    of_koton,
                    &options_of_koton,
                    frame_of_koton,
                ),
            };
            let fonts = Arc::clone(fonts);
            let layout = FfiLayout::new(ffi_document, part, fonts, options.clone(), frame);
            (layout.expect("a layout"), expected.expect("a layout"))
        })
    });
    layouts.collect()
}

/// Returns the blocks of the body or of a note.
fn blocks_of(document: &Document, note: Option<usize>) -> &[Block] {
    match note {
        Some(note) => document.notes()[note].blocks(),
        None => document.blocks(),
    }
}

/// Returns `None` for the body and the index of each note.
fn columns(document: &Document) -> impl Iterator<Item = Option<usize>> {
    std::iter::once(None).chain((0..document.notes().len()).map(Some))
}

/// Returns the text of `block`, which is empty for one that cannot have any.
fn text_of(block: &Block) -> &str {
    match block {
        Block::Paragraph(paragraph) => paragraph.as_str(),
        Block::Table(table) => table.as_str(),
        _ => "",
    }
}

/// Returns `position` in UTF-16 units, counted from the start of the block.
fn in_utf16(document: &Document, position: TextPosition) -> FfiPosition {
    let text = text_of(&blocks_of(document, position.note)[position.block]);
    let units = text[..position.offset].encode_utf16().count();
    FfiPosition {
        note: position.note.map(|note| note as u32),
        block: position.block as u32,
        offset: units as u32,
    }
}

/// Returns every position of `document`.
fn positions(document: &Document) -> Vec<TextPosition> {
    let blocks = columns(document).flat_map(|note| {
        let blocks = blocks_of(document, note).iter().enumerate();
        blocks.map(move |(block, content)| (note, block, content))
    });
    let positions = blocks.flat_map(|(note, block, content)| {
        let text = text_of(content);
        (0..=text.len())
            .filter(|&offset| text.is_char_boundary(offset))
            .map(move |offset| TextPosition {
                note,
                block,
                offset,
            })
    });
    positions.collect()
}

struct Buffers {
    ids: Vec<u8>,
    positions: Vec<u8>,
    line_starts: Vec<u8>,
}

impl Buffers {
    fn new(lists: &FfiLists, run: usize) -> Self {
        let glyph_count = lists.runs[run].glyph_count as usize;
        Self {
            ids: vec![0xaa; 4 * glyph_count],
            positions: vec![0xaa; 8 * glyph_count],
            line_starts: vec![0xaa; 4 * (lists.lines.len() + 1)],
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
fn a_document_has_the_values_of_the_caller() {
    let (document, expected) = documents();
    assert_eq!(Document::from(document), expected);
}

#[test]
fn a_mark_and_a_part_are_at_their_offsets_or_the_nearest_ends_of_decorated_runs() {
    let runs = || {
        vec![
            run("山𠮷", None, None),
            run("川𠮷", Some("かわ"), None),
            run("山", None, None),
        ]
    };
    for (offsets, expected) in [
        (vec![0, 1, 3], vec![0, 3, 7]),
        // In a surrogate pair.
        (vec![2, 2, 3], vec![3, 3, 7]),
        // In a decorated run.
        (vec![3, 4, 6], vec![7, 14, 14]),
        // At the end and after it.
        (vec![7, 8, u32::MAX], vec![17, 17, 17]),
        // Not in the order of their offsets.
        (vec![3, 1], vec![3, 7]),
    ] {
        let marks = offsets.iter().map(|&offset| note_mark(offset, "1", 0));
        let alignments = offsets.iter().map(|&offset| end_alignment(offset, 1.0));
        let actual = Paragraph::from(FfiParagraph {
            note_marks: marks.collect(),
            end_alignments: alignments.collect(),
            ..paragraph(runs())
        });
        let marks = actual.note_marks().iter().map(|mark| mark.offset);
        assert_eq!(marks.collect::<Vec<_>>(), expected, "{offsets:?}");
        let alignments = actual.end_alignments().iter();
        let alignments = alignments.map(|alignment| alignment.offset);
        assert_eq!(alignments.collect::<Vec<_>>(), expected, "{offsets:?}");
        let without_marks = Paragraph::from(paragraph(runs()));
        assert_eq!(actual.runs(), without_marks.runs());
    }
}

#[test]
fn a_title_ends_at_the_last_run_that_it_has_room_for() {
    let runs = || vec![run("山", None, None), run("川𠮷", None, None)];
    for (end, title) in [
        (0, None),
        (1, Some("山")),
        (3, Some("山")),
        (4, Some("山川𠮷")),
    ] {
        let paragraph = Paragraph::from(FfiParagraph {
            heading: Some(FfiHeading { level: 1, end }),
            ..paragraph(runs())
        });
        let heading = paragraph.heading().map(|heading| heading.bytes);
        assert_eq!(heading.map(|bytes| &paragraph.as_str()[bytes]), title);
    }
}

#[test]
fn the_lists_have_the_values_of_the_layout() {
    let [mut shapes, mut inner_marks, mut repeated_lines, mut rules] = [0; 4];
    for data in [SERIF, COMPLETE, NO_DASH, NO_MARKS] {
        for (layout, expected) in layouts(data) {
            let document = expected.document();
            let lists = layout.lists();
            assert_eq!(lists.metrics, expected.metrics().into());
            let size = expected.page_size();
            assert_eq!(
                (lists.page_width, lists.page_height),
                (size.width, size.height)
            );
            assert!(!lists.is_blank);

            let mut page_starts: Vec<u32> = expected
                .pages()
                .map(|page| page.lines().start as u32)
                .collect();
            page_starts.push(expected.line_count() as u32);
            assert_eq!(lists.page_starts, page_starts);

            assert_eq!(lists.lines.len(), expected.line_count());
            for (line, expected) in lists.lines.iter().zip(expected.lines()) {
                let start = in_utf16(document, expected.range().start());
                let end = in_utf16(document, expected.range().end());
                assert_eq!(line.start, start);
                let repeated_to = expected.is_repeated().then_some(end.offset);
                assert_eq!(line.repeated_to, repeated_to);
                repeated_lines += usize::from(expected.is_repeated());
                assert_eq!(line.rect, expected.rect().into());
            }

            assert_eq!(lists.runs.len(), expected.glyph_runs().len());
            for (run, expected) in lists.runs.iter().zip(expected.glyph_runs()) {
                assert_eq!(run.font_index as usize, expected.font_index());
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
            let actual_shapes = lists.shapes.iter();
            let actual_shapes: Vec<(bool, FfiRole, u32, FfiRect)> = actual_shapes
                .map(|shape| (shape.is_ellipse, shape.role, shape.line, shape.rect))
                .collect();
            assert_eq!(actual_shapes, expected_shapes);
            shapes += expected_shapes.len();
            let is_rule = |shape: &&FfiShape| shape.role == FfiRole::TableRule;
            rules += lists.shapes.iter().filter(is_rule).count();

            let images = lists.images.iter();
            let images: Vec<_> = images
                .map(|image| (image.id, image.position, image.line, image.rect))
                .collect();
            let expected_images: Vec<_> = expected
                .images()
                .map(|image| {
                    let id = image.image.key.parse::<u32>().expect("an id");
                    let position = in_utf16(document, image.position);
                    (id, position, image.line as u32, image.rect.into())
                })
                .collect();
            assert_eq!(images, expected_images);

            let marks = lists.note_marks.iter();
            let marks: Vec<_> = marks
                .map(|mark| {
                    let FfiPosition { note, block, .. } = mark.position;
                    let blocks = blocks_of(document, note.map(|note| note as usize));
                    let position = from_utf16(document, mark.position);
                    let paragraph = match &blocks[block as usize] {
                        Block::Paragraph(paragraph) => paragraph,
                        Block::Table(table) => {
                            table.cell_at(position.offset).expect("a cell").paragraph
                        }
                        block => panic!("{mark:?} is in {block:?}"),
                    };
                    let of_document = &paragraph.note_marks()[mark.index as usize];
                    (of_document, mark.position, mark.line, mark.rect)
                })
                .collect();
            let expected_marks: Vec<_> = expected
                .note_marks()
                .map(|mark| {
                    let position = in_utf16(document, mark.position);
                    (mark.mark, position, mark.line as u32, mark.rect.into())
                })
                .collect();
            assert_eq!(marks, expected_marks);
            inner_marks += lists
                .note_marks
                .iter()
                .filter(|mark| mark.index > 0)
                .count();

            let missing = lists.missing.iter();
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
    assert!(inner_marks > 0, "no paragraph has several marks");
    assert!(repeated_lines > 0, "no line is repeated");
    assert!(rules > 0, "no table has rules");
}

#[test]
fn the_glyphs_are_those_of_the_layout() {
    let mut turned = 0;
    for (layout, expected) in layouts(SERIF) {
        let lists = layout.lists();
        for (index, run) in expected.glyph_runs().enumerate() {
            let mut buffers = Buffers::new(&lists, index);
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
    let lists = layout.lists();
    let run_count = lists.runs.len() as u32;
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
        let mut buffers = Buffers::new(&lists, 0);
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
    let mut hits_of_marks = 0;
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
                    is_inside: hit.is_inside,
                    note_of_mark: hit.note_of_mark.map(|note| note as u32),
                });
                hits_of_marks +=
                    usize::from(hit.as_ref().is_some_and(|hit| hit.note_of_mark.is_some()));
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
    assert!(hits_of_marks > 0, "no point is on a mark");
}

#[test]
fn a_position_outside_the_document_stands_for_the_nearest_one() {
    let (layout, expected) = layouts(SERIF).swap_remove(0);
    let end = expected.document().end();
    let last = end.block as u32;
    let end_of_note = TextPosition::in_note(1, 0, usize::MAX);
    for (note, block, offset, nearest) in [
        (None, last, u32::MAX, end),
        (None, last + 1, 0, end),
        (None, u32::MAX, u32::MAX, end),
        (Some(4), 0, 0, end),
        (Some(u32::MAX), 0, 0, end),
        (Some(1), 0, u32::MAX, end_of_note),
        (Some(1), 1, 0, end_of_note),
    ] {
        let caret = layout.caret(FfiPosition {
            note,
            block,
            offset,
        });
        assert_eq!(caret, expected.caret(nearest).map(FfiLineRect::from));
    }
}

#[test]
fn a_surrogate_pair_beside_a_decoration_is_one_character() {
    let fonts = only(COMPLETE);
    for frame in FRAMES {
        let runs = vec![
            run("川𠮷", Some("かわ"), None),
            run("𠮷", None, Some(FfiEmphasis::Standard)),
            run("山", None, None),
        ];
        let blocks = vec![block(paragraph(runs))];
        let layout = layout_of(blocks, &fonts, OPTIONS, frame);
        let layout = layout.expect("a layout");
        let at = |offset| FfiPosition {
            note: None,
            block: 0,
            offset,
        };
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

#[test]
fn a_layout_without_characters_is_blank() {
    let fonts = only(SERIF);
    let layout = |blocks| layout_of(blocks, &fonts, OPTIONS, FRAMES[0].clone());
    let empty = layout(Vec::new()).expect("a layout").lists();
    assert!(empty.is_blank);
    assert_eq!(empty.page_starts, [0]);
    assert!(empty.lines.is_empty() && empty.runs.is_empty());

    let line = layout(vec![block(paragraph(Vec::new()))]).expect("a layout");
    let lists = line.lists();
    assert!(lists.is_blank);
    assert_eq!(lists.page_starts, [0, 1]);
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
    assert!(matches!(error, Err(FfiError::InvalidOption { .. })));
}

#[test]
fn a_font_reads_the_data_in_place() {
    let first = font(VARIABLE);
    let variations = vec![FfiVariation {
        tag: "wght".to_owned(),
        value: 650.0,
    }];
    let second = FfiFont::new(VARIABLE, 0, variations).expect("a font");
    assert_eq!(first.0.data().as_ptr(), VARIABLE.as_ptr());
    assert_eq!(second.0.data().as_ptr(), VARIABLE.as_ptr());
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
    let fonts = only(SERIF);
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
        let error = fonts.metrics(options()).expect_err("an invalid length");
        assert!(matches!(error, FfiError::InvalidOption { .. }));
        let error = layout_of(Vec::new(), &fonts, options(), FRAMES[0].clone());
        assert_eq!(
            error.expect_err("an invalid length"),
            fonts.metrics(options()).unwrap_err()
        );
    }
    let mode = FfiWritingMode::VerticalRl;
    for frame in [
        FfiFrame::Page {
            mode,
            width: 0.0,
            height: 1.0,
            columns: 1,
            column_gap: 0.0,
        },
        FfiFrame::Grid {
            mode,
            characters: 0,
            lines: 1,
            columns: 1,
            column_gap: 0.0,
        },
        FfiFrame::Page {
            mode,
            width: 100.0,
            height: 100.0,
            columns: 0,
            column_gap: 0.0,
        },
        FfiFrame::Grid {
            mode,
            characters: 1,
            lines: 1,
            columns: 2,
            column_gap: -1.0,
        },
        FfiFrame::Continuous {
            line_length: f32::NAN,
        },
    ] {
        let error = layout_of(Vec::new(), &fonts, OPTIONS, frame);
        assert!(matches!(error, Err(FfiError::InvalidOption { .. })));
    }
    for scale in [0.0, f32::MAX] {
        let fonts = FfiFonts::new(font(SERIF), None, Some(scale), Vec::new(), Vec::new());
        let error = layout_of(Vec::new(), &fonts, OPTIONS, FRAMES[0].clone());
        assert!(matches!(error, Err(FfiError::InvalidOption { .. })));
    }
    let error = FfiError::of_layout(koton::LayoutError::TooLarge, &Document::new());
    assert_eq!(error, FfiError::TooLarge);
    assert_eq!(error.to_string(), koton::LayoutError::TooLarge.to_string());
}

#[test]
fn the_frames_have_their_columns() {
    let mode = WritingMode::VerticalRl;
    let expected = [
        Frame::page(mode, 150.0, 210.0).with_columns(1, 0.0),
        Frame::page(WritingMode::HorizontalTb, 330.0, 150.0).with_columns(2, 1.5),
        Frame::grid(mode, 5, 4).with_columns(3, 0.25),
        Frame::continuous(170.0),
    ];
    let actual = [0, 4, 5, 6].map(|index| Frame::try_from(FRAMES[index].clone()));
    assert_eq!(actual, expected.map(Ok));
}

#[test]
fn an_error_of_an_option_has_its_name_in_kotlin() {
    let options = FfiOptions {
        note_scale: 0.0,
        ..OPTIONS
    };
    let result = layout_of(Vec::new(), &only(SERIF), options, FRAMES[0].clone());
    let detail = "`noteScale` cannot be 0".to_owned();
    assert_eq!(
        result.expect_err("an invalid value"),
        FfiError::InvalidOption { detail }
    );
}

#[test]
fn an_error_of_a_small_line_height_has_both_lengths() {
    let options = |line_height| FfiOptions {
        line_height,
        ..OPTIONS
    };
    let detail = "`lineHeight` 1.7 is less than `fontSize` 20; it is a distance in pixels and not a \
                  multiple of `fontSize`";
    let error = FfiError::InvalidOption {
        detail: detail.to_owned(),
    };
    let fonts = only(SERIF);
    let result = layout_of(Vec::new(), &fonts, options(1.7), FRAMES[0].clone());
    assert_eq!(result.expect_err("an invalid value"), error);
    assert_eq!(fonts.metrics(options(1.7)).unwrap_err(), error);
    assert!(fonts.metrics(options(FONT_SIZE)).is_ok());
}

#[test]
fn an_error_of_an_image_has_its_length_and_position() {
    let layout = |blocks| layout_of(blocks, &only(SERIF), OPTIONS, FRAMES[0].clone());
    let in_text = |width, height| {
        let replaced = FfiRun {
            images: vec![FfiReplacement {
                text: "川".to_owned(),
                image: FfiImage {
                    id: 0,
                    width,
                    height,
                    spans_columns: false,
                },
            }],
            ..run("山川", None, None)
        };
        block(paragraph(vec![run("𠮷", None, None), replaced]))
    };
    for value in [0.0, -1.0, f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
        for (width, height, name) in [
            (Some(value), Some(1.0), "width"),
            (Some(value), None, "width"),
            (Some(1.0), Some(value), "height"),
            (None, Some(value), "height"),
            (Some(value), Some(value), "width"),
        ] {
            for (block, offset) in [(image(0, width, height), 0), (in_text(width, height), 3)] {
                let error = FfiError::InvalidDocument {
                    detail: format!("`{name}` cannot be {value}"),
                    position: FfiPosition {
                        note: None,
                        block: 1,
                        offset,
                    },
                };
                let result = layout(vec![FfiBlock::PageBreak, block]);
                assert_eq!(result.expect_err("an invalid value"), error);
            }
        }
    }
    for (width, height) in [(None, None), (Some(1.0), None), (None, Some(1.0))] {
        for block in [image(0, width, height), in_text(width, height)] {
            assert!(layout(vec![block]).is_ok());
        }
    }
}

#[test]
fn an_error_of_a_count_has_its_value() {
    let grid = |characters, lines, columns| FfiFrame::Grid {
        mode: FfiWritingMode::VerticalRl,
        characters,
        lines,
        columns,
        column_gap: 0.0,
    };
    let page = FfiFrame::Page {
        mode: FfiWritingMode::VerticalRl,
        width: 100.0,
        height: 100.0,
        columns: i32::MIN,
        column_gap: 0.0,
    };
    for (frame, detail) in [
        (grid(-1, 1, 1), "`characters` cannot be -1"),
        (grid(0, 1, 1), "`characters` cannot be 0"),
        (grid(1, -2, 1), "`lines` cannot be -2"),
        (grid(1, 1, -3), "`count` cannot be -3"),
        (grid(1, 1, 0), "`count` cannot be 0"),
        (page, "`count` cannot be -2147483648"),
    ] {
        let detail = detail.to_owned();
        let result = layout_of(Vec::new(), &only(SERIF), OPTIONS, frame);
        assert_eq!(
            result.expect_err("an invalid value"),
            FfiError::InvalidOption { detail }
        );
    }
}

#[test]
fn an_error_of_the_document_has_the_position_of_its_value() {
    let fonts = only(SERIF);
    let layout = |note: Option<u32>, paragraph| {
        let mut document = FfiDocument::default();
        let mut blocks = vec![FfiBlock::PageBreak, block(paragraph)];
        if note.is_some() {
            document.notes = vec![Vec::new(), std::mem::take(&mut blocks)];
        }
        document.blocks = blocks;
        let frame = FRAMES[0].clone();
        FfiLayout::new(document, FfiPart::Whole, Arc::clone(&fonts), OPTIONS, frame)
    };
    let zero = FfiRun {
        scale: 0.0,
        ..run("川", None, None)
    };
    let format = FfiParagraphFormat {
        first_indent: -1.0,
        ..FORMAT
    };
    for (paragraph, offset, detail) in [
        (
            paragraph(vec![run("𠮷野", None, None), zero]),
            3,
            "`scale` cannot be 0",
        ),
        (
            FfiParagraph {
                format,
                ..paragraph(Vec::new())
            },
            0,
            "`firstIndent` cannot be -1",
        ),
    ] {
        for note in [None, Some(1)] {
            let error = FfiError::InvalidDocument {
                detail: detail.to_owned(),
                position: FfiPosition {
                    note,
                    block: 1,
                    offset,
                },
            };
            let result = layout(note, paragraph.clone());
            assert_eq!(result.expect_err("an invalid value"), error);
        }
    }

    let unknown = FfiRun {
        font: Some("gothic".to_owned()),
        ..run("川", None, None)
    };
    let error = FfiError::UnknownFontName {
        detail: "the fonts have no `gothic`".to_owned(),
        position: FfiPosition {
            note: None,
            block: 1,
            offset: 3,
        },
    };
    let paragraph = paragraph(vec![run("𠮷野", None, None), unknown]);
    let result = layout(None, paragraph);
    assert_eq!(result.expect_err("an unknown name"), error);
}

#[test]
fn an_error_of_a_table_has_the_position_of_the_cell() {
    let zero = FfiRun {
        scale: 0.0,
        ..run("川", None, None)
    };
    let rows = |last| vec![cells(&["野", "𠮷"]), vec![last]];
    for (scale, rows, offset) in [
        (0.0, rows(paragraph(Vec::new())), 0),
        (1.0, rows(paragraph(vec![run("𠮷", None, None), zero])), 11),
    ] {
        let table = FfiTable {
            header_rows: vec![cells(&["𠮷"])],
            rows,
            header_columns: 0,
            alignments: Vec::new(),
            scale,
            rules: FfiTableRules::Rows,
            spans_columns: false,
        };
        let blocks = vec![FfiBlock::PageBreak, FfiBlock::Table { table }];
        let error = FfiError::InvalidDocument {
            detail: "`scale` cannot be 0".to_owned(),
            position: FfiPosition {
                note: None,
                block: 1,
                offset,
            },
        };
        let result = layout_of(blocks, &only(SERIF), OPTIONS, FRAMES[0].clone());
        assert_eq!(result.expect_err("an invalid value"), error);
    }
}

#[test]
fn a_set_has_its_fonts_in_their_places() {
    let (fonts, expected) = font_sets(SERIF);
    let fonts_of = |fonts: &FontSet| -> Vec<Vec<u8>> {
        let options = OPTIONS.into();
        let layout = Layout::new(
            &Document::new(),
            fonts,
            &options,
            Frame::page(WritingMode::VerticalRl, 150.0, 210.0),
        );
        let layout = layout.expect("a layout");
        layout
            .fonts()
            .iter()
            .map(|font| font.data().to_vec())
            .collect()
    };
    let places = [
        SERIF, LATIN, SYMBOLS, NO_MARKS, SYMBOLS, CAPITALS, SYMBOLS, COMPLETE,
    ];
    assert!(fonts_of(&fonts.0) == places);
    assert!(fonts_of(&expected) == places);
}

#[test]
fn the_metrics_and_substitutions_are_those_of_the_font() {
    let serif = font(SERIF);
    let metrics = Metrics::new(&serif.0, &OPTIONS.into()).expect("the lengths are valid");
    assert_eq!(only(SERIF).metrics(OPTIONS), Ok(metrics.into()));
    assert_eq!(serif.substitutions(), []);
    assert_eq!(
        font(NO_MARKS).substitutions(),
        [FfiSubstitution::EmphasisMark]
    );
}

#[test]
fn the_values_have_the_names_of_those_of_koton() {
    use koton::{LineAdjustment, Substitution};

    fn assert_same_name(of_koton: impl std::fmt::Debug, of_ffi: impl std::fmt::Debug) {
        assert_eq!(format!("{of_koton:?}"), format!("{of_ffi:?}"));
    }

    for mode in [FfiWritingMode::HorizontalTb, FfiWritingMode::VerticalRl] {
        assert_same_name(WritingMode::from(mode), mode);
    }
    for alignment in [
        FfiAlignment::Justify,
        FfiAlignment::Start,
        FfiAlignment::Center,
        FfiAlignment::End,
    ] {
        assert_same_name(TextAlignment::from(alignment), alignment);
    }
    for adjustment in [
        FfiLineAdjustment::LeastChange,
        FfiLineAdjustment::ShrinkFirst,
    ] {
        assert_same_name(LineAdjustment::from(adjustment), adjustment);
    }
    for placement in [
        FfiNotePlacement::End,
        FfiNotePlacement::AfterParagraph,
        FfiNotePlacement::PageEnd,
        FfiNotePlacement::Hidden,
    ] {
        assert_same_name(NotePlacement::from(placement), placement);
    }
    for position in [FfiScriptPosition::Superscript, FfiScriptPosition::Subscript] {
        assert_same_name(ScriptPosition::from(position), position);
    }
    for orientation in [
        FfiTextOrientation::Upright,
        FfiTextOrientation::Sideways,
        FfiTextOrientation::Combined,
    ] {
        assert_same_name(TextOrientation::from(orientation), orientation);
    }
    for emphasis in [
        FfiEmphasis::Standard,
        FfiEmphasis::Sesame,
        FfiEmphasis::WhiteSesame,
        FfiEmphasis::Bullet,
        FfiEmphasis::WhiteBullet,
        FfiEmphasis::BlackCircle,
        FfiEmphasis::WhiteCircle,
        FfiEmphasis::Bullseye,
        FfiEmphasis::Fisheye,
        FfiEmphasis::BlackTriangle,
        FfiEmphasis::WhiteTriangle,
    ] {
        assert_same_name(Emphasis::from(emphasis), emphasis);
    }
    assert_same_name(Underline::from(FfiUnderline::Solid), FfiUnderline::Solid);
    for rules in [
        FfiTableRules::Rows,
        FfiTableRules::Header,
        FfiTableRules::Grid,
        FfiTableRules::None,
    ] {
        assert_same_name(TableRules::from(rules), rules);
    }
    for caption in [FfiCaption::OfPrevious, FfiCaption::OfNext] {
        assert_same_name(Caption::from(caption), caption);
    }
    for role in [
        Role::Body,
        Role::Ruby,
        Role::Emphasis,
        Role::Underline,
        Role::NoteMark,
        Role::NoteSeparator,
        Role::TableRule,
    ] {
        assert_same_name(role, FfiRole::from(role));
    }
    for orientation in [GlyphOrientation::Upright, GlyphOrientation::Sideways] {
        assert_same_name(orientation, FfiGlyphOrientation::from(orientation));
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
