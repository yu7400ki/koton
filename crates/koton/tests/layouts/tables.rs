//! The places of tables. Lengths are in ems of the table unless something else is stated.

use koton::{
    Block, Caption, Decoration, Document, Frame, Layout, LayoutError, LayoutOptions, NotePlacement,
    Paragraph, ParagraphFormat, PositionRange, Rect, Role, Shape, Table, TableRules, TextAlignment,
    TextPosition, Underline, WritingMode,
};

use crate::fixtures::serif;
use crate::random::Random;
use crate::support::*;

/// The font size of a table in ems of the body, and in pixels.
const SCALE: f32 = 0.8;
const TABLE_EM: f32 = SCALE * EM;

/// The place of the first row on a page.
const START: f32 = 1.0 / SCALE;

/// The thickness of a rule.
const RULE: f32 = 0.04;

/// The height of a row of one line between two rules without that of one of them.
const ROW: f32 = 2.0;

/// The length of the lines of the body in its ems, and in those of a table.
const LENGTH: u32 = 20;
const TABLE_LENGTH: f32 = LENGTH as f32 / SCALE;

/// A line of a cell. The sides across the lines are from the start of the page.
#[derive(Debug, Clone, PartialEq)]
struct CellLine {
    page: usize,
    row: usize,
    column: usize,
    text: String,
    along: (f32, f32),
    across: (f32, f32),
    is_repeated: bool,
}

fn table_of(layout: &Layout, block: usize) -> &Table {
    match &layout.document().blocks()[block] {
        Block::Table(table) => table,
        block => panic!("{block:?} is not a table"),
    }
}

/// Returns the lines of the cells of the table that is the block of the body at `block`.
fn cells(layout: &Layout, block: usize) -> Vec<CellLine> {
    let mode = layout.frame().writing_mode();
    let table = table_of(layout, block);
    let lines = layout
        .lines()
        .filter(|line| line.block() == block && line.note().is_none());
    let lines = lines.map(|line| {
        let range = line.range();
        let cell = table.cell_at(range.start().offset).expect("a cell");
        let end = range.end().offset.min(cell.bytes.end);
        let end = if range.end().block == block {
            end
        } else {
            cell.bytes.end
        };
        let in_ems = |(start, end): (f32, f32)| (start / TABLE_EM, end / TABLE_EM);
        CellLine {
            page: line.page(),
            row: cell.row,
            column: cell.column,
            text: table.as_str()[range.start().offset..end].to_owned(),
            along: in_ems(along(line.rect(), mode)),
            across: in_ems(across(layout, line.rect())),
            is_repeated: line.is_repeated(),
        }
    });
    lines.collect()
}

fn rules(layout: &Layout) -> Vec<Shape> {
    let shapes = layout.shapes();
    shapes
        .filter(|shape| shape.role == Role::TableRule)
        .collect()
}

/// Returns the sides of `rect` across the lines from the start of the page, and along them.
fn sides(layout: &Layout, rect: Rect) -> [(f32, f32); 2] {
    let (start, end) = across(layout, rect);
    let (first, last) = along(rect, layout.frame().writing_mode());
    [
        (start / TABLE_EM, end / TABLE_EM),
        (first / TABLE_EM, last / TABLE_EM),
    ]
}

fn are_near(a: (f32, f32), b: (f32, f32)) -> bool {
    is_near(a.0, b.0) && is_near(a.1, b.1)
}

#[track_caller]
fn assert_all_near(actual: &[f32], expected: &[f32]) {
    let mut pairs = actual.iter().zip(expected);
    assert!(
        actual.len() == expected.len() && pairs.all(|(a, b)| is_near(*a, *b)),
        "{actual:?} is not {expected:?}"
    );
}

fn grid(mode: WritingMode, lines: u32) -> Frame {
    Frame::grid(mode, LENGTH, lines)
}

/// Returns the paragraphs of a row with `texts`.
fn row_of<const N: usize>(texts: [String; N]) -> [Paragraph; N] {
    texts.map(|text| Paragraph::from(&*text))
}

#[test]
fn a_table_is_in_the_middle_of_the_lines() {
    let table = Table::new().row(["山", "川川"]).row(["川川川", "山"]);
    for mode in MODES {
        let layout = lay_out([table.clone()], grid(mode, 20));
        // The columns have the lengths of their longest cells, and half an em on both sides.
        let start = (TABLE_LENGTH - 7.0) / 2.0;
        let cells = cells(&layout, 0);
        let expected = [
            (0, 0, "山", (0.5, 1.5)),
            (0, 1, "川川", (4.5, 6.5)),
            (1, 0, "川川川", (0.5, 3.5)),
            (1, 1, "山", (4.5, 5.5)),
        ];
        assert_eq!(cells.len(), expected.len());
        for (cell, (row, column, text, (first, last))) in cells.iter().zip(expected) {
            assert_eq!((cell.row, cell.column, &*cell.text), (row, column, text));
            assert!(
                are_near(cell.along, (start + first, start + last)),
                "{cell:?}"
            );
            let top = START + RULE + 0.5 + row as f32 * (ROW + RULE);
            assert!(are_near(cell.across, (top, top + 1.0)), "{cell:?}");
        }
        // The rules are as long as the table.
        let rules = rules(&layout);
        assert_eq!(rules.len(), 3);
        for (index, rule) in rules.iter().enumerate() {
            let [across, along] = sides(&layout, rule.rect);
            let top = START + index as f32 * (ROW + RULE);
            assert!(are_near(across, (top, top + RULE)), "{rule:?}");
            assert!(are_near(along, (start, start + 7.0)), "{rule:?}");
        }
    }
}

#[test]
fn the_rules_depend_on_the_table() {
    let table = |rules: TableRules| {
        Table::new()
            .row(["山", "川"])
            .row(["山", "川"])
            .header_row(["一", "二"])
            .with_rules(rules)
    };
    for mode in MODES {
        // The rules across the lines, those along them, and the starts of the rows.
        for (rules_of_table, expected, tops) in [
            (TableRules::Rows, [4, 0], [0.54, 2.58, 4.62]),
            (TableRules::Header, [3, 0], [0.54, 2.58, 4.08]),
            (TableRules::Grid, [4, 9], [0.54, 2.58, 4.62]),
            (TableRules::None, [0, 0], [0.25, 1.75, 3.25]),
        ] {
            let layout = lay_out([table(rules_of_table)], grid(mode, 20));
            let rules = rules(&layout);
            let is_between_rows = |rule: &&Shape| {
                let [across, _] = sides(&layout, rule.rect);
                is_near(across.1 - across.0, RULE)
            };
            let between_rows = rules.iter().filter(is_between_rows).count();
            assert_eq!([between_rows, rules.len() - between_rows], expected);
            let cells = cells(&layout, 0);
            let first = cells.iter().filter(|cell| cell.column == 0);
            let tops_of_cells: Vec<f32> = first.map(|cell| cell.across.0 - START).collect();
            assert_all_near(&tops_of_cells, &tops);
            // They are within the table.
            let start = (TABLE_LENGTH - 4.0) / 2.0;
            for rule in &rules {
                let [_, along] = sides(&layout, rule.rect);
                assert!(
                    along.0 >= start - 0.01 && along.1 <= start + 4.01,
                    "{along:?}"
                );
            }
        }
    }
}

#[test]
fn a_cell_has_lines() {
    let table = Table::new().row(["山\n山", "川"]).row(["川", "山\n\n川川"]);
    for mode in MODES {
        let layout = lay_out([table.clone()], grid(mode, 20));
        let cells = cells(&layout, 0);
        let expected = [
            (0, "山\n", 0.54),
            (0, "山", 1.79),
            (1, "川", 0.54),
            (0, "川", 3.83),
            (1, "山\n", 3.83),
            (1, "\n", 5.08),
            (1, "川川", 6.33),
        ];
        assert_eq!(cells.len(), expected.len(), "{cells:?}");
        for (cell, (column, text, top)) in cells.iter().zip(expected) {
            assert_eq!((cell.column, &*cell.text), (column, text));
            assert!(is_near(cell.across.0 - START, top), "{cell:?}");
        }
    }
}

#[test]
fn a_cell_has_its_format() {
    let format = ParagraphFormat::new;
    let cell = |format: ParagraphFormat| Paragraph::from("山").with_format(format);
    let row = |first: Paragraph| [first, Paragraph::from("川川川川川")];
    let table = Table::new()
        .row(row(cell(format().with_alignment(TextAlignment::Start))))
        .row(row(cell(format())))
        .row(row(cell(format().with_alignment(TextAlignment::End))))
        .row(row(cell(format().with_indent(1.0).with_first_indent(1.0))))
        // Only what is within a line has an effect.
        .row(row(cell(
            format()
                .with_lines_before(3)
                .with_lines_after(2)
                .with_line_span(5),
        )))
        .row(["川川川川川", "山"])
        .with_alignments([TextAlignment::Center]);
    for mode in MODES {
        let layout = lay_out([table.clone()], grid(mode, 20));
        let cells = cells(&layout, 0);
        let first: Vec<_> = cells.iter().filter(|cell| cell.column == 0).collect();
        let start = (TABLE_LENGTH - 12.0) / 2.0 + 0.5;
        let starts: Vec<f32> = first.iter().map(|cell| cell.along.0 - start).collect();
        assert_all_near(&starts, &[0.0, 2.0, 4.0, 3.0, 2.0, 0.0]);
        for (row, cell) in first.iter().enumerate() {
            let top = START + RULE + 0.5 + row as f32 * (ROW + RULE);
            assert!(is_near(cell.across.0, top), "{cell:?}");
        }
    }
}

#[test]
fn the_first_lines_of_a_row_have_the_same_center() {
    let large = Paragraph::new().decorated("山", scale(2.0));
    let table = Table::new().row([Paragraph::from("川\n川"), large, "川".into()]);
    for mode in MODES {
        let layout = lay_out([table.clone()], grid(mode, 20));
        let cells = cells(&layout, 0);
        let centers = cells
            .iter()
            .map(|cell| (cell.across.0 + cell.across.1) / 2.0 - START);
        let centers: Vec<f32> = centers.collect();
        assert_all_near(&centers, &[1.54, 2.79, 1.54, 1.54]);
        let last = rules(&layout)[1];
        assert!(is_near(sides(&layout, last.rect)[0].0 - START, 3.79));
    }
}

#[test]
fn annotations_have_room_in_a_row() {
    let ruby = || Paragraph::new().ruby("山", "やま");
    let underlined = Decoration::new().with_underline(Underline::Solid);
    let underlined = Paragraph::new().decorated("山", underlined);
    for rules_of_table in [TableRules::Rows, TableRules::None] {
        let table = Table::new()
            .row([ruby(), "川\n川".into()])
            .row([underlined.clone(), ruby()])
            .row([ruby().text("\n").ruby("川", "かわ"), "川".into()])
            .with_rules(rules_of_table);
        for mode in MODES {
            let layout = lay_out([table.clone()], grid(mode, 30));
            let bodies = layout.lines().map(|line| across(&layout, line.rect()));
            let bodies: Vec<_> = bodies.collect();
            let mut annotations = 0;
            for run in layout.glyph_runs().filter(|run| run.role() == Role::Ruby) {
                for glyph in run.glyphs() {
                    let origin = glyph.origin();
                    // The ink is within half an em of the origin in the test font.
                    let place = match mode {
                        WritingMode::HorizontalTb => origin.y,
                        WritingMode::VerticalRl => layout.page_size().width - origin.x,
                    };
                    let is_apart = |&(start, end): &(f32, f32)| {
                        place <= start + 0.1 * EM || place >= end - 0.1 * EM
                    };
                    assert!(bodies.iter().all(is_apart), "{place} {bodies:?}");
                    annotations += 1;
                }
            }
            assert!(annotations > 0);
            for (index, rule) in rules(&layout).iter().enumerate() {
                let (start, end) = across(&layout, rule.rect);
                let is_apart = |body: &(f32, f32)| end <= body.0 || body.1 <= start;
                assert!(bodies.iter().all(is_apart), "{index} {bodies:?}");
            }
        }
    }
}

/// Returns the starts of the lines of the cells in the column at `column` across the lines, from the start
/// of the table.
fn tops(layout: &Layout, block: usize, column: usize) -> Vec<f32> {
    let cells = cells(layout, block);
    let cells = cells.iter().filter(|cell| cell.column == column);
    cells.map(|cell| cell.across.0 - START).collect()
}

#[test]
fn the_space_in_a_cell_depends_on_its_annotations_and_its_line_height() {
    let ruby = || Paragraph::new().ruby("山", "やま");
    let with_height = |ratio: f32| {
        let format = ParagraphFormat::new().with_line_height_ratio(ratio);
        Paragraph::from("山\n山").with_format(format)
    };
    for mode in MODES {
        let top_of = |cell: Paragraph| {
            let table = Table::new().row([cell]).with_rules(TableRules::None);
            tops(&lay_out([table], grid(mode, 20)), 0, 0)
        };
        assert_all_near(&top_of("山\n山".into()), &[0.25, 1.5]);
        assert_all_near(&top_of(ruby().text("\n").ruby("山", "やま")), &[0.5, 2.0]);
        assert_all_near(&top_of(with_height(2.0)), &[0.25, 2.25]);
        assert_all_near(&top_of(with_height(1.0)), &[0.25, 1.25]);
        // The annotations have room between two rows without a rule.
        let table = Table::new().row(["山"]).row([ruby()]);
        let layout = lay_out([table.with_rules(TableRules::None)], grid(mode, 20));
        assert_all_near(&tops(&layout, 0, 0), &[0.25, 2.0]);
    }
}

#[test]
fn a_column_has_room_for_the_indents_of_its_cells() {
    let with_format =
        |text: &str, format: ParagraphFormat| Paragraph::from(text).with_format(format);
    let format = ParagraphFormat::new;
    for mode in MODES {
        for (cell, length) in [
            (with_format("川川川", format().with_first_indent(2.0)), 5.0),
            (
                with_format("山\n川川川", format().with_rest_indent(2.0)),
                5.0,
            ),
            (
                with_format("川川川", format().with_indent(1.0).with_end_indent(1.0)),
                5.0,
            ),
        ] {
            let line_count = 1 + cell.as_str().matches('\n').count();
            let layout = lay_out([Table::new().row([cell])], grid(mode, 20));
            assert_eq!(layout.line_count(), line_count);
            let [_, (start, end)] = sides(&layout, rules(&layout)[0].rect);
            assert!(is_near(end - start, length + 1.0), "{length} {start} {end}");
        }
        // A word is whole with its indent in a column without room for all characters.
        let word = "international";
        for format in [
            format().with_first_indent(4.0),
            format().with_rest_indent(4.0),
        ] {
            let text = format!("{word} {word} {word} {word} {word}");
            let row = [
                with_format(&text, format),
                Paragraph::from(&*"川".repeat(200)),
            ];
            let layout = lay_out([Table::new().row(row)], grid(mode, 40));
            let cells = cells(&layout, 0);
            let lines = cells.iter().filter(|cell| cell.column == 0);
            for line in lines {
                assert!(line.text.trim_end().ends_with(word), "{line:?}");
            }
        }
    }
}

#[test]
fn a_table_has_space_from_the_text_beside_it() {
    let caption = |text: &str, place: Caption, format: ParagraphFormat| {
        Block::from(
            Paragraph::from(text)
                .with_format(format)
                .with_caption(place),
        )
    };
    let format = ParagraphFormat::new;
    let after = Paragraph::from("山").with_format(format().with_lines_after(1));
    let table = || Block::from(Table::new().row(["山"]));
    for mode in MODES {
        let tops = |options: &LayoutOptions, blocks: Vec<Block>| {
            let document = Document::from_iter(blocks);
            let layout = Layout::new(&document, serif(), options, grid(mode, 40));
            let layout = layout.expect("a layout");
            let line_height = options.line_height();
            let rule = across(&layout, rules(&layout)[0].rect).0 / EM;
            let last = layout.lines().last().expect("a line");
            let last = (across(&layout, last.rect()).0 - EM) / line_height;
            (rule, last)
        };
        // The space of the body is between them, and the empty lines of the paragraphs.
        let (rule, _) = tops(&options(), vec![body().into(), table()]);
        assert!(is_near(rule, 2.7), "{rule}");
        let (rule, _) = tops(&options(), vec![after.clone().into(), table()]);
        assert!(is_near(rule, 2.7 + LINE_HEIGHT), "{rule}");
        // The table and its caption have the extent 0.7 + 1.0 + 1.6 + 0.032 + 1.0 + 0.8.
        let first = caption("表", Caption::OfNext, format());
        let (rule, _) = tops(&options(), vec![body().into(), first, table()]);
        let first = caption("表", Caption::OfNext, format().with_lines_before(1));
        let (with_space, _) = tops(&options(), vec![body().into(), first, table()]);
        assert!(
            is_near(with_space - rule, LINE_HEIGHT),
            "{rule} {with_space}"
        );
        // The caption keeps its distance from the table.
        let first = caption("表", Caption::OfNext, format().with_lines_before(1));
        let layout = lay_out([body().into(), first, table()], grid(mode, 40));
        let end_of_caption = across(&layout, layout.line(1).expect("a line").rect()).1;
        let rule = across(&layout, rules(&layout)[0].rect).0;
        assert!(is_near((rule - end_of_caption) / EM, 1.0));

        let last = |format: ParagraphFormat| {
            let last = caption("注", Caption::OfPrevious, format);
            tops(&options(), vec![table(), last, body().into()]).1
        };
        let without_space = last(format());
        assert!(is_near(
            last(format().with_lines_after(1)),
            without_space + 1.0
        ));

        // The line after the table is on the first place that has the space of the body before it.
        let options = options().with_line_height(2.75 * EM);
        let (_, last) = tops(&options, vec![table(), body().into()]);
        assert!(is_near(last, 2.0), "{last}");
    }
}

#[test]
fn a_table_in_a_note_is_in_the_middle_of_its_lines() {
    let options = options().with_note_indent(5.0);
    let mut document = Document::from_iter([Paragraph::from("山").note_mark("1", 0).into()]);
    let text = "川".repeat(60);
    let table = Block::from(Table::new().row([&*text]));
    document.push_note(koton::Note::from_iter([table]));
    for mode in MODES {
        let layout = Layout::new(&document, serif(), &options, grid(mode, 40)).expect("a layout");
        let (start, end) = along(rules(&layout)[0].rect, mode);
        let (start, end) = (start / EM, end / EM);
        assert!(
            start >= 4.99 && end <= LENGTH as f32 + 0.01,
            "{start} {end}"
        );
        assert!(is_near(start - 5.0, LENGTH as f32 - end), "{start} {end}");
    }
}

#[test]
fn the_characters_of_a_repeated_column_are_missing_once() {
    let row = |name: &str| row_of([name; 8].map(|text| text.repeat(4)));
    let table = Table::new().row(row("\u{E001}")).with_header_columns(1);
    let layout = lay_out([table], grid(MODES[0], 20));
    assert!(layout.lines().any(|line| line.is_repeated()));
    assert_eq!(layout.missing_characters().len(), 32);
}

#[test]
fn a_part_of_a_row_ends_with_its_lines() {
    let underlined = Decoration::new().with_underline(Underline::Solid);
    let underlined = Paragraph::new().decorated(&("山\n".repeat(79) + "山"), underlined);
    let table = Table::new().row([&*("山\n".repeat(79) + "山")]);
    for mode in MODES {
        let mut has_less_than_space = false;
        for lines in 4..20 {
            let frame = grid(mode, lines);
            let extent = page_extent(&lay_out([body()], frame)) / TABLE_EM;
            // A rule and half an em are before the lines, which have a quarter em between them.
            let room = extent - START - RULE - 0.5 + 0.25;
            let count = ((room + 0.001) / 1.25).floor();
            has_less_than_space |= room - count * 1.25 < 0.5;
            let layout = lay_out([table.clone()], frame);
            let page = layout.page(0).expect("a page");
            assert_eq!(page.lines().len(), count as usize, "{lines}");

            let layout = lay_out([Table::new().row([underlined.clone()])], frame);
            for shape in layout.shapes() {
                let [(_, end), _] = sides(&layout, shape.rect);
                assert!(end <= extent + 0.01, "{lines} {shape:?}");
            }
        }
        assert!(has_less_than_space);
    }
}

#[test]
fn a_cell_with_a_ruby_at_its_end_has_one_line() {
    let word = |text: &str, base: &str, ruby: &str| Paragraph::from(text).ruby(base, ruby);
    let table = Table::new()
        .header_row(["語", "意味"])
        .row([word("山の", "湖", "みずうみ"), "川".into()])
        .row([word("春の", "暁", "あかつき"), "川".into()]);
    for mode in MODES {
        let layout = lay_out([table.clone()], grid(mode, 20));
        let counts = layout.lines().filter(|line| line.block() == 0).count();
        assert_eq!(counts, 6, "{mode:?}");
    }
}

#[test]
fn a_table_with_room_for_its_cells_does_not_divide_their_lines() {
    let mut random = Random::new(76);
    let mut count = 0;
    for _ in 0..600 {
        let options = random.options();
        let document = random.document_with_warichu(options.font_size());
        let paragraphs = document.blocks().iter().filter_map(|block| match block {
            Block::Paragraph(paragraph) => Some(paragraph.clone()),
            _ => None,
        });
        let alignments = [
            TextAlignment::Start,
            TextAlignment::Justify,
            TextAlignment::Center,
            TextAlignment::End,
        ];
        for paragraph in paragraphs {
            let mut format = ParagraphFormat::new().with_alignment(*random.pick(&alignments));
            if random.one_in(2) {
                format = format.with_scale(0.5 + 1.5 * random.fraction());
            }
            let table = Table::new().row([paragraph.with_format(format)]);
            let table = table.with_scale(*random.pick(&[0.8, 1.0, 1.37]));
            let document = Document::from_iter([Block::from(table)]);
            for mode in MODES {
                let frame = Frame::grid(mode, 4000, 40);
                let layout = Layout::new(&document, serif(), &options, frame).expect("a layout");
                let text = table_of(&layout, 0).as_str();
                let line_ends = text.replace("\r\n", "\n").matches(['\r', '\n']).count();
                assert_eq!(layout.line_count(), 1 + line_ends, "{document:?}");
                count += 1;
            }
        }
    }
    assert!(count > 1000, "{count}");
}

#[test]
fn columns_are_smaller_in_a_line_without_room() {
    // The second column has what the least lengths leave, and a quarter em is around the characters.
    let table = Table::new().row(row_of(["山".repeat(6), "川".repeat(60)]));
    for mode in MODES {
        let layout = lay_out([table.clone()], grid(mode, 20));
        let cells = cells(&layout, 0);
        assert_eq!(cells[0].text, "山".repeat(6));
        let [first, second] = [cells[0].along, cells[1].along];
        assert_all_near(&[first.0, second.0], &[0.25 + 0.0, 6.75]);
        assert_eq!(cells[1].text, "川".repeat(18));
        assert_eq!(cells.len(), 5);
    }
    // Digits and words are whole.
    let table = Table::new().row(row_of([
        "山".repeat(60),
        "1234567890".to_owned(),
        "川".repeat(60),
        "international".to_owned(),
    ]));
    for mode in MODES {
        let layout = lay_out([table.clone()], grid(mode, 20));
        let cells = cells(&layout, 0);
        for text in ["1234567890", "international"] {
            assert!(cells.iter().any(|cell| cell.text == text), "{cells:?}");
        }
    }
}

#[test]
fn the_order_of_the_columns_does_not_change_their_widths() {
    let mut random = Random::new(81);
    let mut count = 0;
    for _ in 0..500 {
        let columns = 2 + random.below(3);
        let texts: Vec<Vec<String>> = (0..3)
            .map(|_| {
                let cells = (0..columns).map(|_| {
                    let greatest = 1 + random.below(40);
                    "山".repeat(1 + random.below(greatest))
                });
                cells.collect()
            })
            .collect();
        let mut order: Vec<usize> = (0..columns).collect();
        for index in 1..columns {
            order.swap(index, random.below(index + 1));
        }
        let widths = |order: &[usize]| {
            let table = texts.iter().fold(Table::new(), |table, row| {
                table.row(order.iter().map(|&column| &*row[column]))
            });
            let layout = lay_out([table.with_rules(TableRules::Grid)], grid(MODES[0], 40));
            let sides = rules(&layout)
                .into_iter()
                .map(|rule| sides(&layout, rule.rect));
            let between_columns: Vec<f32> = sides
                .filter(|[_, along]| is_near(along.1 - along.0, RULE))
                .map(|[_, along]| along.0)
                .take(columns + 1)
                .collect();
            let widths = between_columns.windows(2).map(|pair| pair[1] - pair[0]);
            let is_whole = cells(&layout, 0).iter().all(|cell| !cell.is_repeated);
            (is_whole && rules(&layout).len() == 4 + 3 * (columns + 1)).then(|| widths.collect())
        };
        let same: Vec<usize> = (0..columns).collect();
        let (Some(first), Some(second)) = (widths(&same), widths(&order)) else {
            continue;
        };
        let first: Vec<f32> = first;
        let second: Vec<f32> = second;
        for (place, &column) in order.iter().enumerate() {
            // The outer rules are within the table.
            let difference = (second[place] - first[column]).abs();
            assert!(
                difference < RULE / 2.0 + 0.01,
                "{first:?} {second:?} {order:?}"
            );
        }
        count += 1;
    }
    assert!(count > 200, "{count}");
}

#[test]
fn a_table_is_divided_between_columns() {
    let names = ["名", "一", "二", "三", "四", "五", "六", "七"];
    let table = Table::new()
        .header_row(names)
        .row(row_of(names.map(|name| name.repeat(4))))
        .with_header_columns(1);
    for mode in MODES {
        let layout = lay_out([table.clone().into(), Block::from(body())], grid(mode, 20));
        let cells = cells(&layout, 0);
        let names_of = |tops: &dyn Fn(f32) -> bool| {
            let cells = cells
                .iter()
                .filter(|cell| cell.row == 0 && tops(cell.across.0));
            cells
                .map(|cell| (&*cell.text, cell.is_repeated))
                .collect::<Vec<_>>()
        };
        let first = |top: f32| top < 5.0;
        let second = |top: f32| top >= 5.0;
        // 5 columns of 4 characters fit, and the first one is there again.
        assert_eq!(
            names_of(&first),
            [
                ("名", false),
                ("一", false),
                ("二", false),
                ("三", false),
                ("四", false)
            ]
        );
        assert_eq!(
            names_of(&second),
            [("名", true), ("五", false), ("六", false), ("七", false)]
        );
        // Every line of the body is on its places.
        let last = layout.lines().last().expect("a line");
        let place = (across(&layout, last.rect()).0 / EM - 1.0) / LINE_HEIGHT;
        assert!(is_near(place, place.round()), "{place}");
    }
}

/// Returns a table with `rows` rows of one line after one that names the columns.
fn long_table(rows: usize) -> Table {
    let table = Table::new().header_row(["名", "値"]);
    (0..rows).fold(table, |table, row| {
        table.row([&*format!("{row}"), "川川川"])
    })
}

#[test]
fn a_table_that_a_page_holds_is_on_one_page() {
    for mode in MODES {
        // 11 lines hold a table of 7 rows, but not after 5 of them.
        let blocks = [text_of_lines(5), Block::from(long_table(6)), body().into()];
        let layout = lay_out(blocks, grid(mode, 11));
        let cells = cells(&layout, 1);
        assert!(cells.iter().all(|cell| cell.page == 1), "{cells:?}");
        assert!(cells.iter().all(|cell| !cell.is_repeated));
        assert!(is_near(cells[0].across.0, START + 0.54));
    }
}

/// Returns a paragraph of the body with `count` lines.
fn text_of_lines(count: usize) -> Block {
    Paragraph::from(&*"川".repeat(count * LENGTH as usize)).into()
}

#[test]
fn the_rows_that_name_the_columns_are_on_every_page() {
    for mode in MODES {
        let blocks = [text_of_lines(3), Block::from(long_table(30)), body().into()];
        let layout = lay_out(blocks, grid(mode, 11));
        let cells = cells(&layout, 1);
        let mut next_row = 1;
        for page in 0..layout.page_count() {
            let of_page: Vec<_> = cells.iter().filter(|cell| cell.page == page).collect();
            let names: Vec<_> = of_page.iter().filter(|cell| cell.row == 0).collect();
            assert_eq!(names.len(), 2);
            assert!(names.iter().all(|cell| cell.is_repeated == (page > 0)));
            // They are the first ones, and the rows go on after them.
            assert_eq!(of_page[0].row, 0);
            for cell in &of_page[2..] {
                assert_eq!(cell.row, next_row + (cell.row - next_row));
                assert!(cell.row == next_row || cell.row == next_row + 1 || cell.column == 1);
                if cell.column == 1 {
                    assert_eq!(cell.row, next_row);
                    next_row += 1;
                }
            }
            if page > 0 {
                assert!(is_near(of_page[0].across.0, START + 0.54), "{of_page:?}");
            }
        }
        assert_eq!(next_row, 31);
        // A page starts with a rule and ends without one, but the table ends with one.
        let rules = rules(&layout);
        assert_eq!(rules.len(), 31 + layout.page_count());
    }
}

#[test]
fn rows_that_name_the_columns_are_once_when_they_are_too_high() {
    let table = (0..20).fold(
        Table::new().header_row(["一\n二\n三\n四\n五\n六", "値"]),
        |table, _| table.row(["川", "川"]),
    );
    for mode in MODES {
        let layout = lay_out([table.clone()], grid(mode, 8));
        assert!(layout.page_count() > 1);
        assert!(cells(&layout, 0).iter().all(|cell| !cell.is_repeated));
    }
}

#[test]
fn columns_that_name_the_rows_are_once_when_they_are_too_high() {
    let table = |count: usize| {
        let name = vec!["川"; count].join("\n");
        // The columns do not fit beside each other.
        let others = std::iter::repeat_n("山川森林".to_owned(), 12);
        let row: Vec<String> = std::iter::once(name).chain(others).collect();
        let names = vec!["名"; row.len()];
        let table = Table::new().with_header_columns(1);
        table.row(names).row(row.iter().map(|text| &**text))
    };
    // A row can take a half of a page, which has room for 11.875 ems of the table.
    let room = 11.875;
    let extent = |count: usize| 2.0 * RULE + 1.0 + count as f32 + 0.25 * (count - 1) as f32;
    let count = (1..)
        .take_while(|&count| extent(count) <= room / 2.0)
        .count();
    for mode in MODES {
        for (count, is_repeated) in [(count, true), (count + 1, false)] {
            let layout = lay_out([table(count)], grid(mode, 6));
            assert!(is_near(page_extent(&layout) / TABLE_EM - START, room));
            let cells = cells(&layout, 0);
            assert_eq!(cells.iter().any(|cell| cell.is_repeated), is_repeated);
            assert!(cells.iter().any(|cell| cell.column == 12));
        }
    }
    // A continuous surface has room for any row.
    let layout = lay_out([table(count + 1)], Frame::continuous(LENGTH as f32 * EM));
    assert!(cells(&layout, 0).iter().any(|cell| cell.is_repeated));
}

#[test]
fn a_row_that_is_higher_than_a_page_is_divided() {
    let line_ends = |count: usize, text: &str| vec![text; count].join("\n");
    let table = Table::new()
        .header_row(["名", "値"])
        .row(["一", "二"])
        .row(row_of([line_ends(40, "山"), line_ends(5, "川")]))
        .row(["三", "四"]);
    for mode in MODES {
        let layout = lay_out([table.clone()], grid(mode, 11));
        let cells = cells(&layout, 0);
        let of_row = |row: usize, column: usize| {
            let cells = cells.iter();
            let cells = cells
                .filter(|cell| (cell.row, cell.column, cell.is_repeated) == (row, column, false));
            cells.cloned().collect::<Vec<_>>()
        };
        // The row starts after the one before it.
        assert_eq!(of_row(1, 0)[0].page, 0);
        let lines = of_row(2, 0);
        assert_eq!(lines.len(), 40);
        assert_eq!(lines[0].page, 0);
        assert!(lines.is_sorted_by_key(|line| line.page));
        assert!(layout.page_count() > 2);
        let short = of_row(2, 1);
        assert_eq!(short.len(), 5);
        assert!(is_near(short[0].across.0, lines[0].across.0));
        let extent = page_extent(&layout) / TABLE_EM;
        assert!(cells.iter().all(|cell| cell.across.1 <= extent + 0.01));
        // Only the rows of the whole table are between rules.
        let rules_of_pages = 4 + 1 + 2 * (layout.page_count() - 1);
        assert_eq!(rules(&layout).len(), rules_of_pages);
        let last = of_row(3, 0);
        assert_eq!(last[0].page, layout.page_count() - 1);
    }
}

#[test]
fn a_page_without_room_for_a_line_has_one_of_each_cell() {
    let table = Table::new().row(["山\n山\n山", "川\n川"]);
    for mode in MODES {
        let layout = lay_out([table.clone()], grid(mode, 1));
        let places: Vec<_> = cells(&layout, 0)
            .iter()
            .map(|cell| (cell.page, cell.column))
            .collect();
        assert_eq!(places, [(0, 0), (0, 1), (1, 0), (1, 1), (2, 0)]);
    }
    // The rows that name the columns take a part of the room.
    let large = |size: f32| {
        let paragraph = Paragraph::new().decorated("山", scale(size));
        paragraph.text("\n").decorated("山", scale(size))
    };
    let table = Table::new()
        .header_row(["一\n一\n一", "二"])
        .row([large(5.0), large(5.5)]);
    for mode in MODES {
        let layout = lay_out([table.clone()], grid(mode, 5));
        let cells = cells(&layout, 0);
        let large = cells.iter().filter(|cell| cell.row == 1);
        let places: Vec<_> = large.map(|cell| (cell.page, cell.column)).collect();
        assert_eq!(places, [(1, 0), (1, 1), (2, 0), (2, 1)]);
    }
}

#[test]
fn captions_are_on_the_page_of_the_table() {
    let caption =
        |text: &str, place: Caption| Block::from(Paragraph::from(text).with_caption(place));
    for mode in MODES {
        // A line of the body, the caption, and the table fill the page.
        for (rows, page) in [(6, 0), (7, 1)] {
            let blocks = [
                Block::from(body()),
                caption("表", Caption::OfNext),
                long_table(rows).into(),
                caption("注", Caption::OfPrevious),
            ];
            let layout = lay_out(blocks, grid(mode, 11));
            let pages: Vec<usize> = layout.lines().map(|line| line.page()).collect();
            assert!(
                pages[1..].iter().all(|&of_line| of_line == page),
                "{rows} {pages:?}"
            );
            let places = layout.lines().map(|line| across(&layout, line.rect()));
            let places: Vec<_> = places.collect();
            let last = places.len() - 1;
            // A caption has room for its annotations.
            let rules = rules(&layout);
            let first_rule = across(&layout, rules[0].rect).0;
            let last_rule = across(&layout, rules[rules.len() - 1].rect).1;
            assert!(
                is_near((first_rule - places[1].1) / EM, 1.0),
                "{first_rule} {places:?}"
            );
            assert!(
                is_near((places[last].0 - last_rule) / EM, 1.0),
                "{last_rule} {places:?}"
            );
        }
        // The captions of a divided table are with its first rows and its last ones.
        let blocks = [
            caption("表", Caption::OfNext),
            long_table(30).into(),
            caption("注", Caption::OfPrevious),
        ];
        let layout = lay_out(blocks, grid(mode, 11));
        let first = layout.line(0).expect("a line");
        let last = layout.lines().last().expect("a line");
        assert_eq!((first.block(), first.page()), (0, 0));
        let cells = cells(&layout, 1);
        assert_eq!(cells[0].page, 0);
        let last_cell = cells.last().expect("a cell");
        assert_eq!((last.block(), last.page()), (2, last_cell.page));
    }
}

#[test]
fn a_table_without_cells_has_no_lines() {
    let empty = || Block::from(Table::new().row([""; 0]));
    for mode in MODES {
        let layout = lay_out([body().into(), empty(), body().into()], grid(mode, 9));
        let plain = lay_out([body(), body()], grid(mode, 9));
        let rects = |layout: &Layout| layout.lines().map(|line| line.rect()).collect::<Vec<_>>();
        assert_eq!(rects(&layout), rects(&plain));
        assert_eq!(layout.line_of(TextPosition::new(1, 0)), Some(0));
        // A caption is a paragraph without a table.
        let caption = Paragraph::from("表").with_caption(Caption::OfNext);
        let layout = lay_out([body().into(), caption.into(), empty()], grid(mode, 9));
        assert_eq!(rects(&layout), rects(&plain));
        let layout = lay_out([empty()], grid(mode, 9));
        let nothing = Layout::new(&Document::new(), serif(), &options(), grid(mode, 9));
        let nothing = nothing.expect("a layout");
        assert_eq!(layout.line_count(), nothing.line_count());
        assert_eq!(layout.page_count(), nothing.page_count());
    }
}

fn at(offset: usize) -> TextPosition {
    TextPosition::new(0, offset)
}

#[test]
fn positions_are_in_the_cells() {
    let table = Table::new()
        .header_row(["名前", "値"])
        .row(["", "川川"])
        .row(["山", ""]);
    let text = table.as_str().to_owned();
    assert_eq!(text, "名前\t値\n\t川川\n山\t");
    for mode in MODES {
        let layout = lay_out([table.clone()], grid(mode, 20));
        let ranges: Vec<_> = layout.lines().map(|line| line.range()).collect();
        let starts: Vec<usize> = ranges.iter().map(|range| range.start().offset).collect();
        assert_eq!(starts, [0, 7, 11, 12, 19, 23]);
        for (index, range) in ranges.iter().enumerate() {
            assert_eq!(layout.line_of(range.start()), Some(index));
            let end = ranges
                .get(index + 1)
                .map_or(at(text.len()), |next| next.start());
            assert_eq!(range.end(), end);
        }
        for (offset, character) in text.char_indices() {
            let range = PositionRange::new(at(offset), at(offset + character.len_utf8()));
            let rects = layout.rects(range);
            if matches!(character, '\t' | '\n') {
                assert_eq!(rects, [], "{offset}");
                // The caret is after the last character of the cell.
                let caret = layout.caret(at(offset)).expect("a caret");
                let line = layout.line(caret.line).expect("a line");
                let end = along(line.rect(), mode).1;
                assert!(is_near(along(caret.rect, mode).0, end), "{offset}");
                assert_eq!(layout.line_of(at(offset)), Some(line.index()), "{offset}");
            } else {
                let [rect] = rects[..] else {
                    panic!("{rects:?}");
                };
                let hit = layout.hit_test(0, center(rect.rect)).expect("a hit");
                assert_eq!((hit.character, hit.is_inside), (range, true));
            }
        }
        assert_eq!(
            layout
                .rects(PositionRange::new(at(0), at(text.len())))
                .len(),
            4
        );
        assert_eq!(
            layout.page(0).expect("a page").range(),
            PositionRange::new(at(0), at(text.len()))
        );
    }
}

fn center(rect: Rect) -> koton::Point {
    koton::Point {
        x: (rect.left + rect.right) / 2.0,
        y: (rect.top + rect.bottom) / 2.0,
    }
}

/// Returns the text from the start of the line at `along` the lines and `across` them, which are ems of the
/// table from the start of the page at `page`.
fn text_at(layout: &Layout, page: usize, along: f32, across: f32) -> &str {
    let (along, across) = (along * TABLE_EM, across * TABLE_EM);
    let point = match layout.frame().writing_mode() {
        WritingMode::HorizontalTb => koton::Point {
            x: along,
            y: across,
        },
        WritingMode::VerticalRl => koton::Point {
            x: layout.page_size().width - across,
            y: along,
        },
    };
    let hit = layout.hit_test(page, point).expect("a hit");
    let line = layout.line(hit.line).expect("a line");
    &table_of(layout, line.block()).as_str()[line.range().start().offset..]
}

#[test]
fn a_point_finds_the_line_of_its_cell() {
    let table = Table::new()
        .row(["山", "川"])
        .row(["一\n二", "三"])
        .row(["四", "五\n六"]);
    for mode in MODES {
        let layout = lay_out([table.clone()], grid(mode, 20));
        let line_at = |along: f32, across: f32| {
            let text = text_at(&layout, 0, along, START + across);
            text.chars().next()
        };
        // The rows have the extents 2.04, 3.29, and 3.33. Each starts with its rule.
        for (across, first, last) in [
            (-9.0, '山', '川'),
            (0.0, '山', '川'),
            (1.0, '山', '川'),
            (2.0, '山', '川'),
            (2.06, '一', '三'),
            (3.0, '一', '三'),
            (4.3, '二', '三'),
            (5.3, '二', '三'),
            (5.4, '四', '五'),
            (6.4, '四', '五'),
            (7.6, '四', '六'),
            (8.6, '四', '六'),
            (30.0, '四', '六'),
        ] {
            // The table has the length 4, and its columns meet in the middle of the line.
            for along in [-1.0, 0.0, TABLE_LENGTH / 2.0 - 0.1] {
                assert_eq!(line_at(along, across), Some(first), "{along} {across}");
            }
            for along in [TABLE_LENGTH / 2.0 + 0.1, TABLE_LENGTH, 99.0] {
                assert_eq!(line_at(along, across), Some(last), "{along} {across}");
            }
        }
    }
}

#[test]
fn a_point_near_the_middle_of_a_line_finds_it() {
    let table = Table::new()
        .row(["山", "川"])
        .row(["一", &*("二\n".repeat(20) + "二")])
        .row(["三", "四\n五"]);
    let text = |count: usize| Block::from(Paragraph::from(&*vec!["森"; count].join("\n")));
    let document = Document::from_iter([text(9), table.into(), text(2)]);
    for mode in MODES {
        // Notes at the ends of the pages let the table stand in parts.
        let placements = [NotePlacement::End, NotePlacement::PageEnd];
        for (count, placement) in (1..4).flat_map(|count| placements.map(|place| (count, place))) {
            let frame = grid(mode, 8).with_columns(count, 1.0);
            let options = options().with_note_placement(placement);
            let layout = Layout::new(&document, serif(), &options, frame).expect("a layout");
            for line in layout.lines() {
                for shift in [-0.2 * EM, 0.0, 0.2 * EM] {
                    let point = center(line.rect());
                    let point = match mode {
                        WritingMode::HorizontalTb => koton::Point {
                            y: point.y + shift,
                            ..point
                        },
                        WritingMode::VerticalRl => koton::Point {
                            x: point.x + shift,
                            ..point
                        },
                    };
                    let hit = layout.hit_test(line.page(), point).expect("a hit");
                    assert_eq!(hit.line, line.index(), "{mode:?} {count} {shift}");
                }
            }
        }
    }
}

#[test]
fn a_point_in_the_annotation_band_after_a_table_finds_the_line_of_the_band() {
    let table = Table::new().row(["山"]);
    let document = Document::from_iter([Block::from(table), Paragraph::from("川").into()]);
    for mode in MODES {
        let layout = Layout::new(&document, serif(), &options(), grid(mode, 20)).expect("a layout");
        let line = layout.line(1).expect("a line");
        let point = center(line.rect());
        let point = match mode {
            WritingMode::HorizontalTb => koton::Point {
                y: point.y - 1.4 * EM,
                ..point
            },
            WritingMode::VerticalRl => koton::Point {
                x: point.x + 1.4 * EM,
                ..point
            },
        };
        assert_eq!(
            layout.hit_test(0, point).expect("a hit").line,
            1,
            "{mode:?}"
        );
    }
}

#[test]
fn a_point_in_an_empty_cell_finds_the_nearest_one_with_text() {
    let mut document = Document::new();
    let table = Table::new()
        .row(["", "山", "", "", "川"])
        .row(["", "", "", "", ""])
        .row([
            Paragraph::new().note_mark("1", 0),
            "一".into(),
            "二".into(),
            "三".into(),
            "四".into(),
        ]);
    document.push(table);
    document.push_note("五");
    for mode in MODES {
        let frame = grid(mode, 20);
        let layout = Layout::new(&document, serif(), &options(), frame).expect("a layout");
        let cells = cells(&layout, 0);
        let offset_at = |column: usize, row: usize| {
            let [_, last_row] = [&cells[..5], &cells[10..]];
            // Every column has the length of the character in it with its spaces.
            let along = (last_row[1].along.0 - 0.5) + 2.0 * column as f32 - 1.0;
            let text = text_at(&layout, 0, along, START + 1.0 + 2.04 * row as f32);
            table_of(&layout, 0).as_str().len() - text.len()
        };
        let table = table_of(&layout, 0);
        let start_of =
            |row: usize, column: usize| table.cell(row, column).expect("a cell").bytes.start;
        // Two cells that are equally far give the first one.
        for (column, found) in [(0, 1), (1, 1), (2, 1), (3, 4), (4, 4)] {
            assert_eq!(offset_at(column, 0), start_of(0, found), "{column}");
        }
        for column in 0..5 {
            assert_eq!(offset_at(column, 1), start_of(1, column), "{column}");
            assert_eq!(offset_at(column, 2), start_of(2, column), "{column}");
        }
    }
}

#[test]
fn a_point_finds_the_cell_in_the_parts_of_a_row() {
    let table = Table::new().row(["山", &*("川\n".repeat(30) + "川")]);
    for mode in MODES {
        let layout = lay_out([table.clone()], grid(mode, 8));
        assert!(layout.page_count() > 2);
        // The first page has the whole first cell, and the others have only lines of the second one.
        for across in [1.0, 4.0, 8.0, 15.0] {
            assert!(text_at(&layout, 0, 0.0, START + across).starts_with('山'));
            assert!(text_at(&layout, 1, 0.0, START + across).starts_with('川'));
            let last = text_at(&layout, 0, TABLE_LENGTH, START + across);
            assert!(last.starts_with('川'));
        }
        let size = layout.page_size();
        let corners = [(0.0, size.height), (size.width, size.height)];
        for page in layout.pages() {
            for (x, y) in corners {
                let hit = layout.hit_test(page.index(), koton::Point { x, y });
                assert!(page.lines().contains(&hit.expect("a hit").line), "{mode:?}");
            }
        }
    }
}

#[test]
fn a_page_with_only_repeated_lines_starts_with_a_line_beside_it() {
    let table = |names: &[usize], row: &[usize]| {
        let cells = |counts: &[usize]| {
            let cells = counts.iter().map(|&count| vec!["山"; count].join("\n"));
            cells.collect::<Vec<_>>()
        };
        let table = Table::new().with_header_columns(1).with_scale(1.0);
        table
            .header_row(cells(names).iter().map(|cell| &**cell))
            .row(cells(row).iter().map(|cell| &**cell))
    };
    // The last column is beside the first one again. The row that names it takes more than a half of the page,
    // so that a line of the first column is alone on the next one.
    let last = table(&[3, 1, 4], &[3, 3, 2]);
    for mode in MODES {
        for is_followed in [false, true] {
            let mut document = Document::from_iter([Block::from(last.clone())]);
            if is_followed {
                document.push(Block::PageBreak);
                document.push(Paragraph::from("川"));
            }
            let layout = Layout::new(&document, serif(), &options(), Frame::grid(mode, 4, 6));
            let layout = layout.expect("a layout");
            let is_repeated = |line: usize| layout.line(line).expect("a line").is_repeated();
            let pages = layout.pages().filter(|page| page.lines().all(is_repeated));
            let pages: Vec<_> = pages.collect();
            assert_eq!(pages.len(), 1);
            let page = pages[0];
            assert_eq!(page.index() + 1 == layout.page_count(), !is_followed);
            let mut lines = layout.lines().filter(|line| !line.is_repeated());
            let line = if is_followed {
                lines.find(|line| line.page() > page.index())
            } else {
                lines.last()
            };
            let line = line.expect("a line");
            assert_eq!(page.start(), line.range().start());
            assert_eq!(layout.page_of(page.start()), Some(line.page()));
            assert!(layout.pages().map(|page| page.start()).is_sorted());
        }
    }
}

#[test]
fn the_rules_of_a_divided_row_end_after_its_underlines() {
    let text = "川\n".repeat(30) + "川";
    let cell =
        Paragraph::new().decorated(&text, Decoration::new().with_underline(Underline::Solid));
    let table = Table::new().with_rules(TableRules::Grid).row([cell]);
    let layout = lay_out([table], grid(WritingMode::HorizontalTb, 8));
    assert!(layout.page_count() > 2);
    for page in layout.pages() {
        let end = |role: Role| {
            let of_role = layout.shapes().filter(|shape| shape.role == role);
            let of_role = of_role.filter(|shape| page.lines().contains(&shape.line));
            of_role.map(|shape| shape.rect.bottom).fold(0.0, f32::max)
        };
        assert!(end(Role::Underline) <= end(Role::TableRule) + 0.001);
    }
}

#[test]
fn a_point_finds_the_part_of_a_row_in_its_column() {
    let caption = Paragraph::from("森").with_caption(Caption::OfNext);
    let table = Table::new().row(["山", &*("川\n".repeat(19) + "川")]);
    let document = Document::from_iter([Block::from(caption), table.into()]);
    for placement in [NotePlacement::End, NotePlacement::PageEnd] {
        let options = options().with_note_placement(placement);
        // Vertical columns are filled one after another.
        let frame = grid(WritingMode::VerticalRl, 8).with_columns(2, 1.0);
        let layout = Layout::new(&document, serif(), &options, frame).expect("a layout");
        assert_eq!(layout.page_count(), 1);
        for line in layout.lines() {
            let point = center(line.rect());
            assert_eq!(layout.hit_test(0, point).expect("a hit").line, line.index());
        }
        // The first cell has no line in the second column.
        let of_table = || layout.lines().filter(|line| line.block() == 1);
        let last = of_table().last().expect("a line");
        let (start, end) = along(last.rect(), WritingMode::VerticalRl);
        assert!(start > LENGTH as f32 * EM);
        let across = center(last.rect()).x;
        let point = koton::Point {
            x: across,
            y: start - 3.0 * EM,
        };
        assert_eq!(layout.hit_test(0, point).expect("a hit").line, last.index());
        assert!(end > start);
    }
}

#[test]
fn repeated_cells_have_the_positions_of_the_first_ones() {
    for mode in MODES {
        let layout = lay_out([long_table(30)], grid(mode, 11));
        let page = layout.page(1).expect("a page");
        let first = layout.line(page.lines().start).expect("a line");
        assert!(first.is_repeated());
        assert_eq!(first.range(), PositionRange::new(at(0), at(4)));
        assert_eq!(layout.line_of(first.range().start()), Some(0));
        let hit = layout.hit_test(1, center(first.rect())).expect("a hit");
        assert_eq!(hit.character, PositionRange::new(at(0), at(3)));
        assert_eq!(hit.line, first.index());
        // The page starts with a row that is there for the first time.
        let start = page.start();
        assert_eq!(layout.page_of(start), Some(1));
        assert_eq!(page.range().start(), start);
        let previous = layout.page(0).expect("a page");
        assert_eq!(previous.range().end(), start);
        for rect in layout.rects(page.range()) {
            assert!(!layout.line(rect.line).expect("a line").is_repeated());
        }
        assert!(
            layout
                .rects(PositionRange::new(at(0), at(3)))
                .iter()
                .all(|rect| rect.page == 0)
        );
        let texts = first.items().count();
        assert!(texts > 0);
    }
}

#[test]
fn a_repeated_line_has_its_own_range() {
    let long = "一二三四".repeat(8);
    let table = Table::new()
        .row([&*long, "山", "川", "山", "川", "山", "川"])
        .with_header_columns(1);
    for mode in MODES {
        // The columns are in two tables.
        let layout = lay_out([table.clone()], Frame::grid(mode, 9, 30));
        let ranges = |is_repeated: bool| {
            let lines = layout
                .lines()
                .filter(|line| line.is_repeated() == is_repeated);
            let lines = lines.filter(|line| line.range().start().offset < long.len());
            lines.map(|line| line.range()).collect::<Vec<_>>()
        };
        assert!(ranges(true).len() > 2);
        for ranges in [ranges(false), ranges(true)] {
            assert_eq!(ranges[0].start(), at(0));
            for pair in ranges.windows(2) {
                assert_eq!(pair[0].end(), pair[1].start());
            }
            assert_eq!(ranges[ranges.len() - 1].end(), at(long.len() + 1));
        }
    }
}

#[test]
fn a_note_without_a_line_or_a_mark_is_at_the_last_line() {
    let mut document = Document::from_iter([Block::from(long_table(30))]);
    document.push_note("山川");
    for (mode, count) in [
        (WritingMode::HorizontalTb, 1),
        (WritingMode::HorizontalTb, 2),
        (WritingMode::VerticalRl, 1),
        (WritingMode::VerticalRl, 2),
    ] {
        let options = options().with_note_placement(NotePlacement::Hidden);
        let frame = grid(mode, 10).with_columns(count, 1.0);
        let layout = Layout::new(&document, serif(), &options, frame).expect("a layout");
        assert!(layout.lines().any(|line| line.is_repeated()));
        let position = TextPosition::in_note(0, 0, 3);
        let last = layout.lines().last().expect("a line");
        assert_eq!(layout.line_of(position), Some(last.index()));
        assert_eq!(layout.page_of(position), Some(last.page()));
        let caret = layout.caret(position).expect("a caret");
        assert_eq!((caret.page, caret.line), (last.page(), last.index()));
    }
}

#[test]
fn the_notes_of_a_table_are_after_it() {
    let marked = |text: &str, note: usize| Paragraph::from(text).note_mark("1", note);
    let table = Table::new()
        .header_row([marked("名", 1), "値".into()])
        .row([marked("山", 0), marked("川", 1)]);
    let mut document = Document::from_iter([table.into(), Block::from(body())]);
    document.push_note(Paragraph::from("一"));
    document.push_note(Paragraph::from("二"));
    let options = options().with_note_placement(NotePlacement::AfterParagraph);
    for mode in MODES {
        let layout = Layout::new(&document, serif(), &options, grid(mode, 20)).expect("a layout");
        let order: Vec<_> = layout
            .lines()
            .map(|line| (line.note(), line.block()))
            .collect();
        assert_eq!(
            order,
            [
                (None, 0),
                (None, 0),
                (None, 0),
                (None, 0),
                (Some(1), 0),
                (Some(0), 0),
                (None, 1)
            ]
        );
        let marks: Vec<_> = layout
            .note_marks()
            .map(|mark| (mark.position, mark.line))
            .collect();
        assert_eq!(marks, [(at(3), 0), (at(11), 2), (at(15), 3)]);
    }
}

#[test]
fn the_notes_of_the_rows_of_a_page_are_at_its_end() {
    let marked = |text: &str, note: usize| Paragraph::from(text).note_mark("1", note);
    let options = options().with_note_placement(NotePlacement::PageEnd);
    // A page has room for 15 rows, but not for their notes as well.
    for (mode, count) in MODES.into_iter().flat_map(|mode| [(mode, 15), (mode, 30)]) {
        let table = (1..count).fold(
            Table::new().header_row([marked("名", 0), "値".into()]),
            |table, row| table.row([marked("山", row), "川".into()]),
        );
        let mut document = Document::from_iter([table.into()]);
        for _ in 0..count {
            document.push_note(Paragraph::from("一"));
        }
        let layout = Layout::new(&document, serif(), &options, grid(mode, 20)).expect("a layout");
        assert!(layout.page_count() > 1);
        let mut next = 0;
        for page in layout.pages() {
            let lines = || page.lines().filter_map(|line| layout.line(line));
            let of_rows = lines().filter(|line| line.note().is_none() && !line.is_repeated());
            let rows = of_rows.count() / 2;
            let notes: Vec<_> = lines().filter_map(|line| line.note()).collect();
            assert_eq!(notes, (next..next + rows).collect::<Vec<_>>());
            next += rows;
        }
        assert_eq!(next, count);
    }
}

#[test]
fn the_values_of_a_table_are_checked() {
    let error = |table: Table| {
        let document = Document::from_iter([body().into(), Block::from(table)]);
        let layout = Layout::new(&document, serif(), &options(), grid(MODES[0], 9));
        layout.expect_err("the value is wrong")
    };
    for value in [0.0, -1.0, f32::INFINITY] {
        assert_eq!(
            error(Table::new().row(["山"]).with_scale(value)),
            LayoutError::InvalidDocument {
                position: TextPosition::new(1, 0),
                name: "scale",
                value,
            }
        );
    }
    let wrong = Paragraph::from("山").decorated("川", scale(-1.0));
    assert_eq!(
        error(Table::new().row(["山".into(), wrong])),
        LayoutError::InvalidDocument {
            position: TextPosition::new(1, 7),
            name: "scale",
            value: -1.0,
        }
    );
}

#[test]
fn missing_characters_have_their_places_in_the_text() {
    let table = Table::new()
        .row(["山\u{E001}", "川"])
        .row(["川", "\u{E002}"]);
    let layout = lay_out([table], grid(MODES[0], 20));
    let missing: Vec<_> = layout
        .missing_characters()
        .iter()
        .map(|missing| (missing.character, missing.position))
        .collect();
    assert_eq!(missing, [('\u{E001}', at(3)), ('\u{E002}', at(15))]);
}

#[test]
fn a_continuous_surface_ends_with_a_table() {
    let frame = Frame::continuous(LENGTH as f32 * EM);
    let layout = lay_out([long_table(50)], frame);
    assert_eq!(layout.page_count(), 1);
    let last = rules(&layout).last().copied().expect("a rule");
    assert!(is_near(
        layout.page_size().height / EM,
        last.rect.bottom / EM
    ));
    assert_eq!(rules(&layout).len(), 52);
}

#[test]
fn a_table_is_not_longer_than_the_lines() {
    let mut random = Random::new(85);
    let mut whole = 0;
    for _ in 0..400 {
        let columns = 1 + random.below(8);
        let rows = 1 + random.below(3);
        let table = (0..rows).fold(Table::new(), |table, _| {
            let cells = (0..columns).map(|_| {
                let greatest = 1 + random.below(30);
                "山".repeat(1 + random.below(greatest))
            });
            let cells: Vec<String> = cells.collect();
            table.row(cells.iter().map(|cell| &**cell))
        });
        let length = 2 + random.below(40) as u32;
        let layout = lay_out([table], Frame::grid(MODES[random.below(2)], length, 300));
        let line_length = length as f32 / SCALE;
        let rules = rules(&layout);
        for rule in &rules {
            let [_, (start, end)] = sides(&layout, rule.rect);
            assert!(start >= -0.01 && end <= line_length + 0.01, "{start} {end}");
            // It is in the middle.
            assert!(is_near(start, line_length - end), "{start} {end}");
        }
        for cell in cells(&layout, 0) {
            let [_, (start, end)] = sides(&layout, rules[0].rect);
            assert!(
                cell.along.0 >= start.min(0.0) && cell.along.1 <= line_length,
                "{cell:?} {end}"
            );
            // A cell that is on more than one line has 4 characters or more on the first of them.
            let count = cell
                .text
                .chars()
                .filter(|character| *character == '山')
                .count();
            whole += usize::from(count >= 4);
        }
    }
    assert!(whole > 100);
}

/// Checks that the lines and the rules of a page do not overlap, and that they are on the page.
fn assert_apart(layout: &Layout, tolerance: f32) {
    let mode = layout.frame().writing_mode();
    let size = layout.page_size();
    let line_length = match mode {
        WritingMode::HorizontalTb => size.width,
        WritingMode::VerticalRl => size.height,
    };
    for page in layout.pages() {
        let lines: Vec<_> = page.lines().filter_map(|line| layout.line(line)).collect();
        let rects: Vec<_> = lines.iter().map(|line| line.rect()).collect();
        let blocks = |line: &koton::Line<'_>| {
            let document = layout.document();
            line.note()
                .map_or(document.blocks(), |note| document.notes()[note].blocks())
        };
        let is_in_table =
            |line: &koton::Line<'_>| matches!(blocks(line)[line.block()], Block::Table(_));
        // A page has one line of each cell at least.
        let new_lines = || lines.iter().filter(|line| !line.is_repeated());
        let cells = new_lines().filter_map(|line| {
            let position = line.range().start();
            match &blocks(line)[line.block()] {
                Block::Table(table) => table.cell_at(position.offset),
                _ => None,
            }
        });
        let cells: Vec<_> = cells.map(|cell| (cell.row, cell.column)).collect();
        let is_least = cells.len() == new_lines().count()
            && cells.windows(2).all(|pair| {
                let [first, second] = pair else {
                    return true;
                };
                first.0 == second.0 && first.1 < second.1
            });
        for (index, line) in lines.iter().enumerate() {
            if !is_in_table(line) {
                continue;
            }
            let rect = rects[index];
            for (other_index, other) in rects.iter().enumerate() {
                if other_index == index {
                    continue;
                }
                let is_apart = other.right <= rect.left + tolerance
                    || rect.right <= other.left + tolerance
                    || other.bottom <= rect.top + tolerance
                    || rect.bottom <= other.top + tolerance;
                assert!(is_apart, "{mode:?} {rect:?} {other:?} {:?}", line.range());
            }
            let (start, end) = across(layout, rect);
            let is_on_page = start >= -tolerance && end <= page_extent(layout) + tolerance;
            assert!(is_on_page || is_least, "{rect:?} {size:?} {cells:?}");
        }
        for rule in rules(layout)
            .iter()
            .filter(|rule| page.lines().contains(&rule.line))
        {
            for rect in &rects {
                // A character that is as long as its line leaves the room of its column.
                let length = |rect: Rect| along(rect, mode).1 - along(rect, mode).0;
                if length(*rect) > line_length / 2.0 {
                    continue;
                }
                let is_apart = rule.rect.right <= rect.left + tolerance
                    || rect.right <= rule.rect.left + tolerance
                    || rule.rect.bottom <= rect.top + tolerance
                    || rect.bottom <= rule.rect.top + tolerance;
                assert!(is_apart, "{:?} {rect:?}", rule.rect);
            }
        }
    }
}

#[test]
fn random_tables_have_all_lines_once_and_apart() {
    let mut random = Random::new(82);
    let mut repeated = 0;
    for _ in 0..600 {
        let options = random.options();
        let mut blocks: Vec<Block> = random.paragraphs().into_iter().map(Block::from).collect();
        let place = random.below(blocks.len() + 1);
        let table = random.table();
        let length = table.as_str().len();
        let cell_count = table.row_count() * table.column_count();
        blocks.insert(place, table.into());
        let document = Document::from_iter(blocks);
        for frame in random.frames(options.font_size()) {
            let layout = Layout::new(&document, serif(), &options, frame).expect("a layout");
            assert_apart(&layout, 0.02 * options.font_size());
            repeated += layout.lines().filter(|line| line.is_repeated()).count();
            let lines = layout
                .lines()
                .filter(|line| line.block() == place && !line.is_repeated());
            let mut ranges: Vec<_> = lines.map(|line| line.range()).collect();
            ranges.sort_by_key(|range| range.start());
            assert!(ranges.len() >= cell_count);
            if cell_count == 0 {
                continue;
            }
            assert_eq!(ranges[0].start(), TextPosition::new(place, 0));
            for pair in ranges.windows(2) {
                assert_eq!(pair[0].end(), pair[1].start());
            }
            let end = ranges[ranges.len() - 1].end();
            assert!(end.block > place || end.offset == length);
        }
    }
    assert!(repeated > 1000, "{repeated}");
}

#[test]
fn the_body_after_a_random_table_is_in_its_places() {
    let mut random = Random::new(83);
    for _ in 0..300 {
        let blocks = [
            Block::from(random.japanese_paragraph()),
            random.table().into(),
            random.japanese_paragraph().into(),
        ];
        for mode in MODES {
            let frame = Frame::grid(
                mode,
                6 + random.below(30) as u32,
                1 + random.below(20) as u32,
            );
            let layout = lay_out(blocks.clone(), frame);
            for line in layout.lines().filter(|line| line.block() != 1) {
                let place = (across(&layout, line.rect()).0 / EM - 1.0) / LINE_HEIGHT;
                assert!((place - place.round()).abs() < 0.001, "{place}");
            }
        }
    }
}

#[test]
fn the_cells_of_a_row_are_on_one_page_unless_it_is_too_high() {
    let mut random = Random::new(84);
    let mut divided = 0;
    for _ in 0..400 {
        let rows = 1 + random.below(20);
        let header_rows = random.below(2);
        let table = (0..rows + header_rows).fold(Table::new(), |table, row| {
            let cells: Vec<Paragraph> = (0..2)
                .map(|_| {
                    let greatest = if random.one_in(8) { 60 } else { 4 };
                    Paragraph::from(&*vec!["山"; 1 + random.below(greatest)].join("\n"))
                })
                .collect();
            if row < header_rows {
                table.header_row(cells)
            } else {
                table.row(cells)
            }
        });
        let height = |row: usize| {
            let lines = (0..2).filter_map(|column| table.cell(row, column));
            let lines = lines.map(|cell| cell.paragraph.as_str().split('\n').count());
            // The characters, the space between them, and that beside the rules with one of them.
            let lines = lines.max().unwrap_or(0) as f32;
            1.25 * lines - 0.25 + 1.0 + RULE
        };
        let count = 3 + random.below(20) as u32;
        let layout = lay_out([table.clone()], grid(MODES[random.below(2)], count));
        let extent = (page_extent(&layout) - layout.metrics().annotation_band) / TABLE_EM;
        let header: f32 = (0..header_rows).map(height).sum();
        let is_repeated = header + RULE <= extent / 2.0;
        let cells = cells(&layout, 0);
        for row in header_rows..rows + header_rows {
            let lines: Vec<_> = cells.iter().filter(|cell| cell.row == row).collect();
            let pages = lines[0].page..=lines[lines.len() - 1].page;
            let is_divided = lines.iter().any(|line| line.page != lines[0].page);
            let before = if is_repeated { header } else { 0.0 };
            let missing = before + height(row) - extent;
            // The first row without a rule before it, and what is near the limit.
            if row == header_rows && !is_repeated || missing.abs() < 2.0 * RULE {
                continue;
            }
            let is_too_high = missing > 0.0;
            assert_eq!(
                is_divided,
                is_too_high,
                "{row} {pages:?} {extent} {}",
                height(row)
            );
            divided += usize::from(is_divided);
        }
    }
    assert!(divided > 50, "{divided}");
}

/// Checks that the lines of the body and of each note have all of their text once, and that the positions in
/// them are on these lines.
fn assert_positions(layout: &Layout) {
    let is_only_mark = |line: &koton::Line<'_>| {
        let mut marks = layout.note_marks();
        line.range().is_empty() && marks.any(|mark| mark.line == line.index())
    };
    let new_lines = layout.lines().filter(|line| !line.is_repeated());
    let mut ranges: Vec<_> = new_lines
        .map(|line| {
            let range = line.range();
            if !is_only_mark(&line) {
                assert_eq!(layout.line_of(range.start()), Some(line.index()));
                assert_eq!(layout.page_of(range.start()), Some(line.page()));
                let caret = layout.caret(range.start()).expect("a caret");
                assert_eq!(caret.line, line.index());
            }
            for rect in layout.rects(range) {
                assert_eq!(rect.line, line.index());
            }
            range
        })
        .collect();
    ranges.sort_by_key(|range| (range.start().note, range.start(), range.end()));
    for pair in ranges.windows(2) {
        let (end, start) = (pair[0].end(), pair[1].start());
        assert!(end == start || end.note != start.note, "{end:?} {start:?}");
    }
    for line in layout.lines().filter(|line| line.is_repeated()) {
        let first = layout.line_of(line.range().start()).expect("a line");
        assert!(first < line.index());
        let first = layout.line(first).expect("a line");
        assert!(!first.is_repeated());
        assert_eq!(first.range().start().block, line.range().start().block);
    }
    for page in layout.pages() {
        let range = page.range();
        assert!(range.start() <= range.end());
        for line in page.lines().filter_map(|line| layout.line(line)) {
            if line.note().is_none() && !line.is_repeated() {
                assert!(range.start() <= line.range().start() && line.range().end() <= range.end());
            }
        }
    }
}

#[test]
fn the_positions_of_a_document_with_tables_are_valid() {
    let mut random = Random::new(86);
    for _ in 0..100 {
        let options = random.options();
        let document = random.document_with_tables(options.font_size());
        for frame in random.frames(options.font_size()) {
            for placement in [
                NotePlacement::End,
                NotePlacement::AfterParagraph,
                NotePlacement::PageEnd,
                NotePlacement::Hidden,
            ] {
                let options = options.clone().with_note_placement(placement);
                let layout = Layout::new(&document, serif(), &options, frame).expect("a layout");
                assert_positions(&layout);
                for (note, content) in document.notes().iter().enumerate() {
                    let has_lines = content.blocks().iter().any(|block| match block {
                        Block::Table(table) => table.cell(0, 0).is_some(),
                        Block::PageBreak => false,
                        _ => true,
                    });
                    let is_shown = layout.lines().any(|line| line.note() == Some(note));
                    assert_eq!(is_shown, has_lines && placement != NotePlacement::Hidden);
                }
            }
        }
    }
}
