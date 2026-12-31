//! Compares the places in a document, and those of glyphs with each setting, with `fixtures/places.json`, which the tests of
//! `koton-android` read too. With the environment variable `KOTON_RECORD`, writes the file.

use std::fmt::Write;

use koton::{Font, Layout, PositionRange};

use super::*;

const PATH: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../fixtures/places.json");

/// The points of a page along each axis.
const POINTS: usize = 8;

/// The direction of the text, the characters on a line, and the lines on a page.
type FrameSize = (&'static str, u32, u32);

/// A frame that can have columns, with the space between two of them.
type ColumnFrame = (FrameSize, Option<(u32, f32)>);

const FRAMES: [FrameSize; 3] = [
    ("vertical", 6, 3),
    ("horizontal", 6, 3),
    ("continuous", 6, 0),
];

/// Frames whose lines have room beside a heading.
const WIDE_FRAMES: [FrameSize; 3] = [
    ("vertical", 14, 5),
    ("horizontal", 14, 5),
    ("continuous", 14, 0),
];

/// Frames in which the columns of a table with several characters each do not fit beside each other.
const TABLE_FRAMES: [FrameSize; 3] = [
    ("vertical", 8, 5),
    ("horizontal", 8, 5),
    ("continuous", 8, 0),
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
        image(0, 30.0, 50.0).into(),
        Paragraph::new().into(),
        Block::PageBreak,
        Paragraph::from("𠮷𠮷か\u{3099}𠮷山川山").into(),
    ])
}

/// Returns the image with the key `index`.
fn image(index: usize, width: f32, height: f32) -> Image {
    Image::new(&index.to_string(), Some(Size { width, height }))
}

/// Returns a document with notes, their marks, images in text, and superscripts.
fn document_with_notes() -> Document {
    let in_text = |index| image(index, 30.0, 20.0);
    let images = Decoration::new()
        .with_ruby("かわ")
        .with_image("川", in_text(0))
        .with_image("川𠮷", in_text(1))
        .with_image("\r", in_text(2))
        .with_image("", in_text(3));
    let mut document = Document::from_iter([
        Paragraph::from("山")
            .note_mark("1", 1)
            .with_run_in_heading(2)
            .text("川")
            .note_mark("", 0)
            .note_mark("12", 0)
            .superscript("か")
            .text("山か")
            .note_mark("海", 9)
            .into(),
        Paragraph::new()
            .note_mark("3", 3)
            .decorated("山川川𠮷\r\n川", images.clone())
            .text("\n")
            .subscript("2")
            .into(),
        image(4, 30.0, 50.0).into(),
        Paragraph::from("山𠮷").image("川山", in_text(5)).into(),
    ]);
    let first = Paragraph::from("か𠮷")
        .note_mark("4", 3)
        .decorated("川𠮷山", images)
        .text("山川山");
    document.push_note(Note::from_iter([first.into(), image(6, 60.0, 30.0).into()]));
    document.push_note("川\r\n山");
    document.push_note(Note::default());
    document.push_note(Note::from_iter([
        Block::PageBreak,
        Paragraph::new().into(),
        Paragraph::from("𠮷").note_mark("5", 0).into(),
    ]));
    document.push_note("か");
    document
}

/// Returns a document with notes in two small lines within a line, which has a line with a part of a
/// note, and notes with marks, rubies, images, and the ends of lines.
fn document_with_warichu() -> Document {
    let small = Decoration::new().with_warichu();
    let ruby = small.clone().with_ruby("かわ");
    let underline = small.clone().with_underline(Underline::Solid);
    let with_image = small
        .clone()
        .with_image("川𠮷", image(0, 30.0, 20.0))
        .with_emphasis(Emphasis::Sesame);
    let script = small
        .clone()
        .with_script_position(ScriptPosition::Superscript);
    let mut document = Document::from_iter([
        Paragraph::from("山川")
            .warichu("（か川𠮷山、川か\u{3099}山川𠮷川）")
            .text("𠮷川。")
            .into(),
        Paragraph::from("山")
            .decorated("山川", underline)
            .note_mark("1", 0)
            .warichu("山")
            .note_mark("", 1)
            .decorated("川𠮷", ruby)
            .text("川")
            .into(),
        Paragraph::new()
            .decorated("か川𠮷\r\n山𠮷", with_image)
            .decorated("2", script)
            .text("山")
            .warichu("")
            .text("川")
            .into(),
    ]);
    document.push_note(Paragraph::from("川").warichu("山𠮷か"));
    document
}

/// Returns a document whose notes stand at the ends of its pages. The first one goes on for several pages,
/// and the page before the end of the document has room for more lines.
fn document_with_page_notes() -> Document {
    let underline = Decoration::new().with_underline(Underline::Solid);
    let mut document = Document::from_iter([
        Paragraph::from("山")
            .note_mark("1", 0)
            .decorated("川𠮷", underline)
            .text("山川山")
            .into(),
        Paragraph::from("か山川山川山川").note_mark("2", 1).into(),
        Block::PageBreak,
        Paragraph::from("川").note_mark("3", 3).into(),
    ]);
    document.push_note(Note::from_iter([
        Paragraph::from("山川𠮷か\u{3099}".repeat(8).as_str()).into(),
        Paragraph::from("川山").into(),
        image(0, 30.0, 15.0).into(),
    ]));
    document.push_note(Paragraph::from("川").note_mark("4", 2).text("か"));
    document.push_note("山𠮷");
    document.push_note("か川");
    document
}

/// Returns a document whose headings stand beside the lines after them: one of two lines with a note, one of
/// three lines beside a short paragraph, and one that ends below the last line of a note.
fn document_with_cut_ins() -> Document {
    let heading = |text: &str| {
        let format = ParagraphFormat::new().with_cut_in();
        Paragraph::from(text).with_heading(2).with_format(format)
    };
    let underline = Decoration::new().with_underline(Underline::Solid);
    let mut document = Document::from_iter([
        heading("山川山𠮷川山川").note_mark("1", 0).into(),
        Paragraph::from("か川")
            .decorated("山𠮷", underline)
            .ruby("川山", "かわ")
            .text("山川か\u{3099}山川山川山")
            .decorated(
                "川",
                Decoration::new().with_image("川", image(0, 30.0, 20.0)),
            )
            .text("山川山川山川山川山川")
            .into(),
        heading("山川\nか\n川𠮷").into(),
        Paragraph::from("か川").into(),
    ]);
    document.push_note(Note::from_iter([
        heading("山川").into(),
        Paragraph::from("か𠮷").into(),
    ]));
    document
}

/// Returns a document with parts at the ends of lines, which are after text, alone, before others, and
/// longer than a line, in a table, and in a note.
fn document_with_end_alignments() -> Document {
    let underline = Decoration::new().with_underline(Underline::Solid);
    let centered = ParagraphFormat::new()
        .with_alignment(TextAlignment::Center)
        .with_end_indent(1.0);
    let mut document = Document::from_iter([
        Paragraph::from("山𠮷川")
            .note_mark("1", 0)
            .align_end(1.0)
            .ruby("川山", "かわ")
            .decorated("𠮷", underline)
            .image("川", image(0, 30.0, 20.0))
            .into(),
        Paragraph::from("山川か\n")
            .align_end(0.0)
            .text("山川\r\n川")
            .align_end(4.0)
            .text("𠮷")
            .align_end(0.5)
            .text("か")
            .with_format(centered)
            .into(),
        Paragraph::from("川")
            .align_end(0.0)
            .text("山川か山川か山川か山川か山川か")
            .into(),
        Table::new()
            .row([
                Paragraph::from("山").align_end(1.0).text("𠮷川"),
                "か".into(),
            ])
            .into(),
    ]);
    let note = Paragraph::from("か𠮷").align_end(0.0).text("川");
    document.push_note(Note::from_iter([note.into()]));
    document
}

/// Returns a document with a table whose columns are in two parts with other lines in the column that names
/// the rows, one whose rows go on for several pages, one with a row that is higher than a page, one without
/// cells, and one in a note.
fn document_with_tables() -> Document {
    let underline = || Decoration::new().with_underline(Underline::Solid);
    let in_text = |index| Decoration::new().with_image("川", image(index, 30.0, 20.0));
    let mut name = Paragraph::from("山川𠮷山か\u{3099}川")
        .note_mark("1", 0)
        .text("山");
    name = name
        .decorated("川山", underline())
        .decorated("川", in_text(0));
    let marked = Paragraph::from("山")
        .ruby("川𠮷", "かわ")
        .note_mark("2", 1)
        .emphasis("山川");
    let end = ParagraphFormat::new().with_alignment(TextAlignment::End);
    let divided = Table::new()
        .header_row(["か", "山", "川", "山川"])
        .row([
            name,
            marked,
            Paragraph::from("山\r\n川\n"),
            Paragraph::from("川山川").with_format(end),
        ])
        .row([Paragraph::new(), Paragraph::from("山\"")])
        .with_header_columns(1)
        .with_alignments([TextAlignment::Start, TextAlignment::Center])
        .with_scale(1.0)
        .with_rules(TableRules::Grid);
    let mut long = Table::new().header_row(["𠮷", "か"]);
    for count in 1..=4 {
        long = long.row([&*"山".repeat(count), "川"]);
    }
    let high = Table::new()
        .row([&*"山川".repeat(12), "か𠮷か𠮷か𠮷"])
        .row(["川", "山"])
        .with_rules(TableRules::Header);
    let mut document = Document::from_iter([
        Paragraph::from("山").with_caption(Caption::OfNext).into(),
        divided.into(),
        Paragraph::from("川𠮷。").into(),
        long.into(),
        high.with_scale(1.25).into(),
        Table::new().into(),
        Paragraph::from("山").into(),
    ]);
    document.push_note("山川".repeat(12).as_str());
    let table = Table::new().row([
        Paragraph::from("山")
            .note_mark("3", 0)
            .decorated("𠮷", underline()),
        Paragraph::from("川").decorated("川", in_text(1)),
    ]);
    document.push_note(Note::from_iter([
        Paragraph::from("山").into(),
        table.with_rules(TableRules::None).into(),
    ]));
    document
}

/// Returns a document with a paragraph, an image, and a table that stand across all columns of a page, and others
/// that stand in one. Its notes have marks in the first column, across the columns, and nowhere.
fn document_for_columns() -> Document {
    let across = || ParagraphFormat::new().with_column_span();
    let underline = Decoration::new().with_underline(Underline::Solid);
    let cut_in = ParagraphFormat::new().with_cut_in();
    let name = Paragraph::from("山").note_mark("4", 0).decorated(
        "川",
        Decoration::new().with_image("川", image(3, 20.0, 30.0)),
    );
    let table = Table::new()
        .header_row([Paragraph::from("か"), name, Paragraph::from("川")])
        .row(["山", "川", "山"])
        .row(["川", "山\n川\n山", "𠮷"])
        .row(["𠮷", "山", "川"])
        .with_header_columns(1)
        .with_scale(1.0);
    let wide = Table::new()
        .row(["山川山川", "か𠮷", "川山川"])
        .with_scale(1.0)
        .with_rules(TableRules::Grid)
        .with_column_span();
    let mut document = Document::from_iter([
        Paragraph::from("山川")
            .note_mark("1", 0)
            .text("𠮷川山川、山川")
            .decorated("山川", underline)
            .text("か\u{3099}川山川山")
            .into(),
        Paragraph::from("川山川山川山𠮷")
            .note_mark("2", 1)
            .with_heading(1)
            .with_format(across())
            .into(),
        Paragraph::from("川山")
            .with_heading(2)
            .with_format(cut_in)
            .into(),
        Paragraph::from("山川𠮷山川。川山川山川山川山川か川").into(),
        image(0, 200.0, 30.0).with_column_span().into(),
        Paragraph::from("山川")
            .with_caption(Caption::OfPrevious)
            .with_format(across())
            .into(),
        table.into(),
        wide.into(),
        image(1, 30.0, 20.0).into(),
        Block::PageBreak,
        Paragraph::from("山川𠮷山川山川山川山川山").into(),
    ]);
    document.push_note(Note::from_iter([
        Paragraph::from("川山川山か𠮷")
            .decorated("山川", Decoration::new().with_underline(Underline::Solid))
            .text("山川")
            .note_mark("3", 1)
            .into(),
        image(2, 60.0, 15.0).with_column_span().into(),
    ]));
    document.push_note("山𠮷川");
    document.push_note("川");
    document
}

fn frame((kind, characters, lines): FrameSize) -> Frame {
    match kind {
        "vertical" => Frame::grid(WritingMode::VerticalRl, characters, lines),
        "horizontal" => Frame::grid(WritingMode::HorizontalTb, characters, lines),
        _ => Frame::continuous((characters as f32 + 0.5) * FONT_SIZE),
    }
}

/// Returns each position in UTF-16 units that a caller can ask for, with that of its character. The last
/// one of each block is beyond its end, the last one of the body and of each note is beyond its last
/// block, and the last one of all is beyond the last note.
fn asked_positions(document: &Document) -> Vec<(FfiPosition, TextPosition)> {
    let mut positions = Vec::new();
    let mut push = |note: Option<usize>, block: usize, units: usize, offset: usize| {
        let asked = FfiPosition {
            note: note.map(|note| note as u32),
            block: block as u32,
            offset: units as u32,
        };
        let position = TextPosition {
            note,
            block,
            offset,
        };
        positions.push((asked, position));
    };
    for note in columns(document) {
        let blocks = blocks_of(document, note);
        for (block, content) in blocks.iter().enumerate() {
            let text = text_of(content);
            let mut offsets = Vec::new();
            for (offset, character) in text.char_indices() {
                offsets.extend(std::iter::repeat_n(offset, character.len_utf16()));
            }
            offsets.extend([text.len(); 2]);
            for (units, offset) in offsets.into_iter().enumerate() {
                push(note, block, units, offset);
            }
        }
        push(note, blocks.len(), 1, 1);
    }
    if !document.notes().is_empty() {
        push(Some(document.notes().len()), 0, 1, 1);
    }
    positions
}

/// Returns `index` as JSON, or -1 for `None`.
fn index_text(index: Option<impl Into<i64>>) -> String {
    index.map_or(-1, Into::into).to_string()
}

fn text_of_position(position: FfiPosition) -> String {
    let FfiPosition {
        note,
        block,
        offset,
    } = position;
    format!("{}, {block}, {offset}", index_text(note))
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

/// Returns the values of `layout` as JSON, with one array of numbers for each question. The rectangles are those of
/// one of `share` ranges.
fn layout_text(layout: &Layout, share: usize) -> String {
    let document = layout.document();
    let position_text = |position| text_of_position(in_utf16(document, position));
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
        format!("[{}, {range}, {rect}]", line.page())
    });
    let pages = layout.pages().map(|page| {
        let start = position_text(page.start());
        format!("[{start}, {}]", range_text(page.range()))
    });
    let images = layout.images().map(|image| {
        let (position, rect) = (position_text(image.position), rect_text(image.rect));
        format!("[{}, {position}, {}, {rect}]", image.image.key, image.line)
    });
    let note_marks = layout.note_marks().map(|mark| {
        let (position, rect) = (position_text(mark.position), rect_text(mark.rect));
        let index = index_of(mark, document);
        format!("[{index}, {position}, {}, {rect}]", mark.line)
    });
    let carets = positions.iter().map(|&(asked, position)| {
        let page = layout.page_of(position).expect("a page");
        let line = layout.line_of(position).expect("a line");
        let caret = line_rect_text(layout.caret(position).expect("a caret"));
        let asked = text_of_position(asked);
        format!("[{asked}, {page}, {line}, {caret}]")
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
            "[{page}, {:?}, {:?}, {}, {}, {}, {}, {}]",
            point.x,
            point.y,
            position_text(hit.position),
            range_text(hit.character),
            hit.line,
            u8::from(hit.is_inside),
            index_text(hit.note_of_mark.map(|note| note as u32)),
        )
    });
    let pairs = positions.iter().enumerate().flat_map(|(index, start)| {
        let ends = positions.iter().skip(index).step_by(7);
        ends.map(move |end| (start, end))
    });
    let rects = pairs.step_by(share).map(|((start, from), (end, to))| {
        let rects = layout.rects(PositionRange::new(*from, *to));
        let rects: String = rects
            .into_iter()
            .map(|rect| format!(", {}", line_rect_text(rect)))
            .collect();
        let [start, end] = [start, end].map(|asked| text_of_position(*asked));
        format!("[{start}, {end}{rects}]")
    });

    let mut text = String::new();
    for (index, (name, values)) in [
        ("lines", lines.collect::<Vec<_>>()),
        ("pages", pages.collect()),
        ("images", images.collect()),
        ("noteMarks", note_marks.collect()),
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

fn image_text(image: &Image) -> serde_json::Value {
    let size = image.size.expect("the image has a size");
    serde_json::json!([&*image.key, size.width, size.height, image.spans_columns])
}

fn table_text(table: &Table) -> String {
    let rows = (0..table.row_count()).map(|row| {
        let cells = (0..table.column_count()).filter_map(|column| table.cell(row, column));
        let cells = cells.map(|cell| block_text(&Block::from(cell.paragraph.clone())));
        format!("[{}]", cells.collect::<Vec<_>>().join(",\n"))
    });
    let rows: Vec<String> = rows.collect();
    let alignments = table.alignments().iter();
    let alignments: serde_json::Value = alignments
        .map(|alignment| name_text(Some(alignment)))
        .collect();
    let values = serde_json::json!([
        table.header_rows(),
        table.header_columns(),
        alignments,
        table.scale(),
        name_text(Some(table.rules())),
        table.spans_columns(),
    ]);
    format!(
        "{{ \"rows\": [{}], \"table\": {values} }}",
        rows.join(",\n")
    )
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
                        script_position,
                        is_warichu,
                        ref images,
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
                        name_text(script_position),
                        images
                            .iter()
                            .map(|(text, image)| serde_json::json!([&**text, image_text(image)]))
                            .collect::<serde_json::Value>(),
                        is_warichu,
                    ]);
                    values.to_string()
                })
                .collect();
            let runs = runs.join(", ");
            let note_marks = paragraph.note_marks().iter().map(|mark| {
                let before = &paragraph.as_str()[..mark.offset];
                let offset = before.encode_utf16().count();
                serde_json::json!([offset, &*mark.text, mark.note])
            });
            let note_marks: serde_json::Value = note_marks.collect();
            let end_alignments = paragraph.end_alignments().iter().map(|alignment| {
                let before = &paragraph.as_str()[..alignment.offset];
                serde_json::json!([before.encode_utf16().count(), alignment.indent])
            });
            let end_alignments: Vec<serde_json::Value> = end_alignments.collect();
            let end_alignments = if end_alignments.is_empty() {
                String::new()
            } else {
                format!("\"endAlignments\": {}, ", serde_json::json!(end_alignments))
            };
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
                is_cut_in,
                spans_columns,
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
                is_cut_in,
                spans_columns,
            ]);
            let caption = name_text(paragraph.caption());
            let heading = paragraph.heading().map(|heading| {
                let title = &paragraph.as_str()[heading.bytes];
                (heading.level, title.encode_utf16().count())
            });
            let heading = serde_json::json!(heading);
            format!(
                "{{ \"runs\": [{runs}], \"noteMarks\": {note_marks}, {end_alignments}\"heading\": {heading}, \"caption\": {caption}, \"format\": {format} }}"
            )
        }
        Block::Image(image) => format!("{{ \"image\": {} }}", image_text(image)),
        Block::Table(table) => table_text(table),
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
        image(0, 30.0, 20.0).into(),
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
                format!("[{}, {}, {rect}]", line.page(), text_of_position(start))
            })
            .collect();
        format!(
            "{{\n\"frame\": [\"{kind}\", {characters}, {lines}],\n\"lines\": [\n{}\n],\n{},\n{}\n}}",
            lines_text.join(",\n"),
            shapes_text(&layout),
            glyphs_text(&layout)
        )
    });
    format!(
        "{{\n{},\n\"layouts\": [\n{}\n]\n}}",
        document_text(document),
        layouts.join(",\n")
    )
}

fn blocks_text(blocks: &[Block]) -> String {
    let blocks: Vec<String> = blocks.iter().map(block_text).collect();
    format!("[\n{}\n]", blocks.join(",\n"))
}

/// Returns the blocks and the notes of `document`, and the text from each position to the end of the
/// body or of its note, as JSON.
fn document_text(document: &Document) -> String {
    let notes = document.notes().iter();
    let notes: Vec<String> = notes.map(|note| blocks_text(note.blocks())).collect();
    let texts = asked_positions(document)
        .into_iter()
        .map(|(asked, position)| {
            let end = TextPosition {
                block: usize::MAX,
                ..position
            };
            let text = document.text(PositionRange::new(position, end));
            let text = serde_json::json!(text);
            format!("[{}, {text}]", text_of_position(asked))
        });
    let texts: Vec<String> = texts.collect();
    format!(
        "\"blocks\": {},\n\"notes\": [\n{}\n],\n\"texts\": [\n{}\n]",
        blocks_text(document.blocks()),
        notes.join(",\n"),
        texts.join(",\n")
    )
}

/// Returns the document with notes, and its layouts with the notes in each place, as JSON.
fn notes_text(font: &Font) -> String {
    let document = document_with_notes();
    let options = |placement| LayoutOptions::from(OPTIONS).with_note_placement(placement);
    let mut layouts = Vec::new();
    let mut push = |layout: Layout, kind, characters, lines, note: Option<u32>| {
        layouts.push(format!(
            "{{\n\"frame\": [\"{kind}\", {characters}, {lines}],\n\"placement\": \"{:?}\",\n\"note\": {},\n{},\n{}\n}}",
            layout.options().note_placement(),
            index_text(note),
            layout_text(&layout, 1),
            glyphs_text(&layout)
        ));
    };
    for (kind, characters, lines) in FRAMES {
        let frame = frame((kind, characters, lines));
        for placement in [
            NotePlacement::End,
            NotePlacement::AfterParagraph,
            NotePlacement::PageEnd,
            NotePlacement::Hidden,
        ] {
            let layout = Layout::new(&document, font, &options(placement), frame);
            push(layout.expect("a layout"), kind, characters, lines, None);
        }
        let layout = Layout::of_note(&document, 0, font, &options(NotePlacement::End), frame);
        push(layout.expect("a layout"), kind, characters, lines, Some(0));
    }
    format!(
        "{{\n{},\n\"layouts\": [\n{}\n]\n}}",
        document_text(&document),
        layouts.join(",\n")
    )
}

/// Returns the rectangles of the shapes, each after its line, as JSON.
fn shapes_text(layout: &Layout) -> String {
    let shapes = layout.shapes();
    let shapes: Vec<String> = shapes
        .map(|shape| format!("[{}, {}]", shape.line, rect_text(shape.rect)))
        .collect();
    assert!(!shapes.is_empty(), "the document has shapes");
    format!("\"shapes\": [\n{}\n]", shapes.join(",\n"))
}

/// Returns `document` and its layouts in `frames` with the notes at `placement` as JSON.
fn placed_text(
    document: &Document,
    font: &Font,
    frames: [FrameSize; 3],
    placement: NotePlacement,
) -> String {
    let options = LayoutOptions::from(OPTIONS).with_note_placement(placement);
    let layouts = frames.map(|(kind, characters, lines)| {
        let frame = frame((kind, characters, lines));
        let layout = Layout::new(document, font, &options, frame).expect("a layout");
        format!(
            "{{\n\"frame\": [\"{kind}\", {characters}, {lines}],\n\"placement\": \"{placement:?}\",\n{},\n{},\n{}\n}}",
            layout_text(&layout, 1),
            shapes_text(&layout),
            glyphs_text(&layout)
        )
    });
    format!(
        "{{\n{},\n\"layouts\": [\n{}\n]\n}}",
        document_text(document),
        layouts.join(",\n")
    )
}

/// What of a document is laid out.
#[derive(Clone, Copy)]
enum Part {
    Whole,
    Note(usize),
    Block(TextPosition),
}

/// Returns `document` and the layouts of its parts as JSON.
fn parts_text(
    document: &Document,
    font: &Font,
    cases: &[(ColumnFrame, NotePlacement, Part)],
) -> String {
    let layouts = cases.iter().map(|&((size, columns), placement, part)| {
        let options = LayoutOptions::from(OPTIONS).with_note_placement(placement);
        let mut frame = frame(size);
        if let Some((count, gap)) = columns {
            frame = frame.with_columns(count, gap);
        }
        let layout = match part {
            Part::Whole => Layout::new(document, font, &options, frame),
            Part::Note(note) => Layout::of_note(document, note, font, &options, frame),
            Part::Block(position) => Layout::of_block(document, position, font, &options, frame),
        };
        let layout = layout.expect("a layout");
        let repeated = layout.lines().filter(|line| line.is_repeated());
        let repeated: Vec<usize> = repeated.map(|line| line.index()).collect();
        let (note, block) = match part {
            Part::Whole => (None, String::new()),
            Part::Note(note) => (Some(note as u32), String::new()),
            Part::Block(position) => (None, text_of_position(in_utf16(document, position))),
        };
        let (kind, characters, lines) = size;
        let columns = columns.map_or(String::new(), |(count, gap)| format!(", {count}, {gap:?}"));
        let koton::Size { width, height } = layout.page_size();
        format!(
            "{{\n\"frame\": [\"{kind}\", {characters}, {lines}{columns}],\n\"pageSize\": [{width:?}, {height:?}],\n\"placement\": \"{placement:?}\",\n\"note\": {},\n\"block\": [{block}],\n\"repeated\": {repeated:?},\n{},\n{},\n{}\n}}",
            index_text(note),
            layout_text(&layout, 11),
            shapes_text(&layout),
            glyphs_text(&layout)
        )
    });
    let layouts: Vec<String> = layouts.collect();
    format!(
        "{{\n{},\n\"layouts\": [\n{}\n]\n}}",
        document_text(document),
        layouts.join(",\n")
    )
}

/// Returns the document with tables, and the layouts of the whole of it and of single tables, as JSON.
fn tables_text(font: &Font) -> String {
    let in_body = Part::Block(TextPosition::new(1, 4));
    let in_note = Part::Block(TextPosition::in_note(1, 1, 0));
    let cases = TABLE_FRAMES.into_iter().flat_map(|size| {
        let parts = [Part::Whole, in_body, in_note];
        parts.map(|part| ((size, None), NotePlacement::PageEnd, part))
    });
    let cases: Vec<_> = cases.collect();
    parts_text(&document_with_tables(), font, &cases)
}

/// Returns the document for pages with columns, and its layouts in such pages, as JSON.
fn columns_text(font: &Font) -> String {
    let vertical = (("vertical", 6, 7), Some((2, 1.0)));
    let horizontal = (("horizontal", 6, 7), Some((2, 1.0)));
    // The marks of a line have no room to hang in the space between two columns.
    let narrow = (("horizontal", 5, 5), Some((3, 0.25)));
    let table = Part::Block(TextPosition::new(6, 0));
    let cases = [
        (vertical, NotePlacement::PageEnd, Part::Whole),
        (horizontal, NotePlacement::PageEnd, Part::Whole),
        (narrow, NotePlacement::PageEnd, Part::Whole),
        (narrow, NotePlacement::Hidden, Part::Whole),
        (horizontal, NotePlacement::End, Part::Note(0)),
        (narrow, NotePlacement::End, table),
    ];
    parts_text(&document_for_columns(), font, &cases)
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
        (base(), Some(TextOrientation::Combined)),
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
    let layouts = FRAMES.map(|(kind, characters, lines)| {
        let frame = frame((kind, characters, lines));
        let layout = Layout::new(&document, &font, &OPTIONS.into(), frame).expect("a layout");
        let layout = layout_text(&layout, 1);
        format!("{{\n\"frame\": [\"{kind}\", {characters}, {lines}],\n{layout}\n}}")
    });
    let text = format!(
        "{{\n{},\n\"layouts\": [\n{}\n],\n\"settings\": {},\n\"formats\": {},\n\"fonts\": {},\n\"withNotes\": {},\n\"withWarichu\": {},\n\"withPageNotes\": {},\n\"withCutIns\": {},\n\"withTables\": {},\n\"withColumns\": {},\n\"withEndAlignments\": {}\n}}\n",
        document_text(&document),
        layouts.join(",\n"),
        settings_text(&font),
        laid_out_text(&formatted_document(), &FontSet::from(&font)),
        fonts_text(),
        notes_text(&font),
        placed_text(&document_with_warichu(), &font, FRAMES, NotePlacement::End),
        placed_text(
            &document_with_page_notes(),
            &font,
            FRAMES,
            NotePlacement::PageEnd
        ),
        placed_text(
            &document_with_cut_ins(),
            &font,
            WIDE_FRAMES,
            NotePlacement::PageEnd
        ),
        tables_text(&font),
        columns_text(&font),
        placed_text(
            &document_with_end_alignments(),
            &font,
            WIDE_FRAMES,
            NotePlacement::PageEnd
        )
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
