//! The columns of the pages and the blocks across all of them.

use koton::{
    Block, Caption, Document, Frame, Image, Layout, LayoutError, LayoutOptions, Line,
    NotePlacement, Paragraph, ParagraphFormat, Point, Role, Size, Table, TextPosition, WritingMode,
};

use crate::fixtures::serif;
use crate::random::Random;
use crate::support::*;

/// The space between two columns in ems.
const GAP: f32 = 2.0;

fn columns(mode: WritingMode, characters: u32, lines: u32, count: u32) -> Frame {
    Frame::grid(mode, characters, lines).with_columns(count, GAP)
}

fn lay_out_with(options: &LayoutOptions, document: &Document, frame: Frame) -> Layout {
    Layout::new(document, serif(), options, frame).expect("the document is laid out")
}

fn page_end() -> LayoutOptions {
    options().with_note_placement(NotePlacement::PageEnd)
}

fn lines(count: usize) -> Paragraph {
    Paragraph::from(&*"山".repeat(4 * count))
}

/// Returns a paragraph of `count` lines across two columns of four characters.
fn span(count: usize) -> Paragraph {
    let format = ParagraphFormat::new().with_column_span();
    Paragraph::from(&*"川".repeat(10 * count)).with_format(format)
}

fn image(width: f32, height: f32) -> Image {
    let size = Size {
        width: width * EM,
        height: height * EM,
    };
    Image::new("image", Some(size))
}

/// The page of a line, its distance from the start of the page along it in ems, and the place of its start
/// among those of the page.
type Place = (usize, f32, f32);

fn place_of(layout: &Layout, line: Line<'_>) -> Place {
    let start = along(line.rect(), layout.frame().writing_mode()).0;
    let distance = across(layout, line.rect()).0 - layout.metrics().annotation_band;
    let round = |value: f32| (value * 100.0).round() / 100.0;
    (
        line.page(),
        round(start / EM),
        round(distance / EM / LINE_HEIGHT),
    )
}

fn places(layout: &Layout) -> Vec<Place> {
    layout.lines().map(|line| place_of(layout, line)).collect()
}

/// Returns the places of `count` lines of the body in a column that starts `start` ems from that of the page.
fn column(page: usize, start: f32, first: usize, count: usize) -> Vec<Place> {
    let places = first..first + count;
    places.map(|place| (page, start, place as f32)).collect()
}

fn document(blocks: impl IntoIterator<Item = Block>) -> Document {
    Document::from_iter(blocks)
}

/// What [`model`] places.
#[derive(Debug, Clone, Copy)]
enum Text {
    Lines(usize),
    Span(usize),
    Break,
}

/// Places lines of the body on pages of `per_page` places with `count` columns by the steps of the rules.
/// Returns the page, the column, or `None` across all of them, and the place of each line.
fn model(
    texts: &[Text],
    mode: WritingMode,
    per_page: usize,
    count: usize,
) -> Vec<(usize, Option<usize>, usize)> {
    let mut placed = Vec::new();
    // The place after the last span, and the number of lines after it.
    let (mut page, mut top, mut waiting) = (0, 0, 0_usize);
    let mut flush = |page: usize, top: usize, waiting: usize, is_even: bool| {
        let length = if is_even {
            waiting.div_ceil(count)
        } else {
            per_page - top
        };
        (0..waiting).for_each(|line| {
            placed.push((page, Some(line / length), top + line % length));
        });
        length
    };
    let is_horizontal = mode == WritingMode::HorizontalTb;
    let mut spans = Vec::new();
    for &text in texts {
        match text {
            Text::Lines(lines) => {
                for _ in 0..lines {
                    if waiting == (per_page - top) * count {
                        flush(page, top, waiting, false);
                        (page, top, waiting) = (page + 1, 0, 0);
                    }
                    waiting += 1;
                }
            }
            Text::Span(lines) => {
                let end = top + waiting.div_ceil(count);
                if end > 0 && end + lines > per_page {
                    flush(page, top, waiting, is_horizontal);
                    (page, top) = (page + 1, 0);
                } else {
                    top += flush(page, top, waiting, true);
                }
                waiting = 0;
                for _ in 0..lines {
                    if top == per_page {
                        (page, top) = (page + 1, 0);
                    }
                    spans.push((page, None, top));
                    top += 1;
                }
            }
            Text::Break => {
                flush(page, top, waiting, is_horizontal);
                if waiting > 0 || top > 0 {
                    page += 1;
                }
                (top, waiting) = (0, 0);
            }
        }
    }
    flush(page, top, waiting, is_horizontal);
    placed.extend(spans);
    // Every column is after the spans before it.
    placed.sort_by_key(|&(page, column, place)| match column {
        None => (page, place, None, 0),
        Some(column) => (page, place, Some(column), 0),
    });
    placed
}

#[test]
fn the_places_of_the_lines_follow_the_steps_of_the_rules() {
    let mut random = Random::new(71);
    let mut counts = [0; 3];
    for _ in 0..1500 {
        let texts: Vec<Text> = (0..1 + random.below(8))
            .map(|_| match random.below(6) {
                0 => Text::Break,
                1 | 2 => Text::Span(1 + random.below(3)),
                _ => Text::Lines(1 + random.below(12)),
            })
            .collect();
        let (count, per_page) = (2 + random.below(3), 1 + random.below(6));
        let characters = 4;
        let of_page = count * characters + (count - 1) * GAP as usize;
        let blocks = texts.iter().map(|text| match *text {
            Text::Lines(count) => lines(count).into(),
            Text::Span(count) => {
                let format = ParagraphFormat::new().with_column_span();
                let text = "川".repeat(of_page * count);
                Paragraph::from(&*text).with_format(format).into()
            }
            Text::Break => Block::PageBreak,
        });
        let document = document(blocks);
        for mode in MODES {
            let frame = columns(mode, characters as u32, per_page as u32, count as u32);
            let layout = lay_out_with(&options(), &document, frame);
            let mut actual: Vec<(usize, Option<usize>, usize)> = layout
                .lines()
                .map(|line| {
                    let is_span = matches!(document.blocks()[line.block()], Block::Paragraph(ref paragraph)
                        if paragraph.format().spans_columns);
                    let (page, start, place) = place_of(&layout, line);
                    let column = start / (characters as f32 + GAP);
                    assert_eq!(column.fract(), 0.0);
                    (page, (!is_span).then_some(column as usize), place as usize)
                })
                .collect();
            actual.sort_by_key(|&(page, column, place)| (page, place, column));
            let expected = model(&texts, mode, per_page, count);
            assert_eq!(actual, expected, "{mode:?} {per_page} {count} {texts:?}");
            // The lines are in the order of the text.
            let starts = layout.lines().map(|line| line.range().start());
            assert!(starts.is_sorted());
            counts[0] += layout.page_count();
            counts[1] += usize::from(texts.iter().any(|text| matches!(text, Text::Span(_))));
        }
        counts[2] += 1;
    }
    assert!(counts.iter().all(|&count| count > 1000), "{counts:?}");
}

#[test]
fn a_line_is_as_long_as_its_column() {
    for mode in MODES {
        for (length, count, gap, expected) in [
            // The first column has the characters that fit in it.
            (20.0, 2, 2.0, vec![(0.0, 9), (11.0, 9)]),
            (20.5, 2, 1.0, vec![(0.0, 9), (10.75, 9)]),
            (20.0, 3, 1.0, vec![(0.0, 6), (7.0, 6), (14.0, 6)]),
            (20.0, 1, 1.0, vec![(0.0, 20)]),
            // A column has a character at least.
            (5.0, 4, 1.0, vec![(0.0, 1), (2.0, 1), (4.0, 1)]),
            (
                5.0,
                100,
                0.0,
                vec![(0.0, 1), (1.0, 1), (2.0, 1), (3.0, 1), (4.0, 1)],
            ),
            (1.5, u32::MAX, 0.0, vec![(0.0, 1)]),
            (5.0, 3, 10.0, vec![(0.0, 5)]),
        ] {
            let page = |along: f32, across: f32| match mode {
                WritingMode::HorizontalTb => Frame::page(mode, along * EM, across * EM),
                WritingMode::VerticalRl => Frame::page(mode, across * EM, along * EM),
            };
            // Two lines of the body have room.
            let frame = page(length, 2.0 * LINE_HEIGHT + 1.0).with_columns(count, gap);
            let options = options().with_hanging_punctuation(false);
            let document = document([Paragraph::from(&*"山".repeat(200)).into()]);
            let layout = lay_out_with(&options, &document, frame);
            let per_page = layout.page(0).expect("a page").lines().len() / expected.len();
            let actual: Vec<_> = (0..expected.len())
                .map(|column| {
                    let line = layout.line(column * per_page).expect("a line");
                    (
                        place_of(&layout, line).1,
                        line.range().end().offset / 3 - line.range().start().offset / 3,
                    )
                })
                .collect();
            assert_eq!(actual, expected, "{mode:?} {length} {count} {gap}");
        }
    }
}

#[test]
fn marks_hang_into_the_space_between_columns_when_it_has_room() {
    for mode in MODES {
        for (gap, characters, hanging) in [(0.5, 4, 0.5), (1.0, 4, 0.5), (0.4, 4, 0.0)] {
            let frame = Frame::grid(mode, characters, 3).with_columns(2, gap);
            let document = document([Paragraph::from(&*"山川森林、山川森".repeat(8)).into()]);
            let layout = lay_out_with(&options(), &document, frame);
            let size = layout.page_size();
            let length = match mode {
                WritingMode::HorizontalTb => size.width,
                WritingMode::VerticalRl => size.height,
            };
            assert!(is_near(length / EM, 8.0 + gap + hanging), "{length}");
            let first = layout.line(0).expect("a line").range();
            let hangs = first.end().offset == 5 * 3;
            assert_eq!(hangs, hanging > 0.0);
        }
    }
}

#[test]
fn the_values_of_the_columns_are_checked() {
    let document = document([lines(1).into()]);
    let result = |count: u32, gap: f32| {
        let frame = Frame::grid(WritingMode::HorizontalTb, 4, 4).with_columns(count, gap);
        Layout::new(&document, serif(), &options(), frame).map(|_| ())
    };
    let invalid = |name, value| Err(LayoutError::InvalidOption { name, value });
    assert_eq!(result(1, 0.0), Ok(()));
    assert_eq!(result(0, 1.0), invalid("count", 0.0));
    assert_eq!(result(2, -1.0), invalid("gap", -1.0));
    assert_eq!(result(2, f32::INFINITY), invalid("gap", f32::INFINITY));
    let continuous = Frame::continuous(100.0);
    assert_eq!(continuous.with_columns(0, -1.0), continuous);
}

/// Returns the lines of a layout and everything that it draws.
fn drawn(layout: &Layout) -> [Vec<String>; 4] {
    let lines = layout.lines();
    let lines = lines.map(|line| format!("{} {:?} {:?}", line.page(), line.range(), line.rect()));
    let runs = layout.glyph_runs().map(|run| {
        let glyphs = run.glyphs().map(|glyph| (glyph.id(), glyph.origin()));
        let glyphs: Vec<_> = glyphs.collect();
        format!("{:?} {} {glyphs:?}", run.role(), run.size())
    });
    let shapes = layout.shapes().map(|shape| format!("{shape:?}"));
    let images = layout.images();
    let images = images.map(|image| format!("{} {:?}", image.line, image.rect));
    [
        lines.collect(),
        runs.collect(),
        shapes.collect(),
        images.collect(),
    ]
}

#[test]
fn one_column_is_a_page_without_columns() {
    let mut random = Random::new(72);
    for index in 0..100 {
        let plain = random.document_with_tables(EM);
        let with_spans = random.with_column_spans(&plain, 2);
        let options = random.options().with_note_placement(match index % 3 {
            0 => NotePlacement::PageEnd,
            1 => NotePlacement::End,
            _ => NotePlacement::AfterParagraph,
        });
        for frame in random.frames(EM) {
            let expected = drawn(&lay_out_with(&options, &plain, frame));
            let one = lay_out_with(&options, &plain, frame.with_columns(1, 3.0));
            assert_eq!(drawn(&one), expected, "{plain:?}");
            let one = lay_out_with(&options, &with_spans, frame.with_columns(1, 3.0));
            assert_eq!(drawn(&one), expected, "{plain:?}");
        }
    }
}

/// Returns whether the block of `line`, or the figure that it belongs to, stands across all columns.
fn is_span(document: &Document, line: Line<'_>) -> bool {
    let blocks = match line.note() {
        None => document.blocks(),
        Some(note) => document.notes()[note].blocks(),
    };
    let figure = figure_of(blocks, line.block());
    let mut of_figure = blocks[figure.unwrap_or(line.block()..line.block() + 1)].iter();
    of_figure.any(|block| match block {
        Block::Paragraph(paragraph) => {
            paragraph.format().spans_columns && figure_of(blocks, line.block()).is_none()
        }
        Block::Image(image) => image.spans_columns,
        Block::Table(table) => table.spans_columns(),
        _ => false,
    })
}

#[test]
fn every_line_is_once_in_the_order_of_the_text() {
    let mut random = Random::new(73);
    let mut counts = [0; 2];
    for index in 0..400 {
        let document = random.document_with_tables(EM);
        let document = random.with_column_spans(&document, 4);
        let options = random.options().with_note_placement(match index % 3 {
            0 | 1 => NotePlacement::PageEnd,
            _ => NotePlacement::AfterParagraph,
        });
        for frame in random.frames(options.font_size()).into_iter().take(2) {
            let (count, gap) = (2 + random.below(3), 0.5 * random.below(6) as f32);
            let frame = frame.with_columns(count as u32, gap);
            let mode = frame.writing_mode();
            let layout = lay_out_with(&options, &document, frame);
            assert!(layout.lines().map(|line| line.page()).is_sorted());

            let mut ends = vec![None; document.notes().len() + 1];
            let mut in_order: Vec<_> = layout.lines().filter(|line| !line.is_repeated()).collect();
            in_order.sort_by_key(|line| line.range().start());
            for line in in_order {
                let range = line.range();
                let end = ends[line.note().map_or(0, |note| note + 1)].replace(range.end());
                assert!(end.is_none_or(|end| end == range.start()), "{document:?}");
            }
            assert!(ends[0].is_none_or(|end| end == document.end()));

            for line in layout.lines() {
                let is_note_of_page = index % 3 < 2 && line.note().is_some();
                let start = along(line.rect(), mode).0;
                if !is_note_of_page && is_span(&document, line) {
                    counts[0] += 1;
                }
                counts[1] += usize::from(start > 0.0);
            }
        }
    }
    assert!(counts.iter().all(|&count| count > 500), "{counts:?}");
}

#[test]
fn a_column_is_like_a_page() {
    let mut random = Random::new(75);
    let mut notes = 0;
    for index in 0..300 {
        let with_breaks = random.document_with_tables(EM);
        let blocks = with_breaks.blocks().iter();
        let blocks = blocks.filter(|block| !matches!(block, Block::PageBreak));
        let mut document = document(blocks.cloned());
        for note in with_breaks.notes() {
            document.push_note(note.clone());
        }
        let options = random.options().with_note_placement(match index % 3 {
            0 | 1 => NotePlacement::PageEnd,
            _ => NotePlacement::End,
        });
        let (characters, per_page) = (1 + random.below(20), 1 + random.below(20));
        let (count, gap) = (2 + random.below(3), 0.5 + random.below(3) as f32);
        // Vertical columns are filled one after another.
        let mode = WritingMode::VerticalRl;
        let frame = Frame::grid(mode, characters as u32, per_page as u32);
        let pages = lay_out_with(&options, &document, frame);
        let columns = lay_out_with(&options, &document, frame.with_columns(count as u32, gap));
        let distance = (characters as f32 + gap) * options.font_size();
        let shifted = |page: usize, rect: koton::Rect| {
            let start = (page % count) as f32 * distance;
            let round = |value: f32| (value * 10.0).round() as i32;
            let rect = [rect.left, rect.top + start, rect.right, rect.bottom + start];
            (page / count, rect.map(round))
        };
        assert_eq!(pages.line_count(), columns.line_count(), "{document:?}");
        for (of_page, of_column) in pages.lines().zip(columns.lines()) {
            assert_eq!(of_page.range(), of_column.range());
            let expected = shifted(of_page.page(), of_page.rect());
            let actual = shifted(of_column.page() * count, of_column.rect());
            let is_near = expected
                .1
                .iter()
                .zip(actual.1)
                .all(|(a, b)| a.abs_diff(b) <= 1);
            assert!(is_near && expected.0 == actual.0, "{expected:?} {actual:?}");
            notes += usize::from(of_page.note().is_some());
        }
        assert_eq!(pages.shapes().len(), columns.shapes().len());
        for (of_page, of_column) in pages.shapes().zip(columns.shapes()) {
            let page = pages.line(of_page.line).expect("a line").page();
            let expected = shifted(page, of_page.rect).1;
            let actual = shifted(0, of_column.rect).1;
            assert_eq!(
                (of_page.role, of_page.line),
                (of_column.role, of_column.line)
            );
            assert!(expected.iter().zip(actual).all(|(a, b)| a.abs_diff(b) <= 1));
        }
        for (of_page, of_column) in pages.images().zip(columns.images()) {
            let page = pages.line(of_page.line).expect("a line").page();
            let expected = shifted(page, of_page.rect).1;
            let actual = shifted(0, of_column.rect).1;
            assert!(expected.iter().zip(actual).all(|(a, b)| a.abs_diff(b) <= 1));
        }
    }
    assert!(notes > 500, "{notes}");
}

#[test]
fn the_pages_have_the_same_lines_with_columns_of_any_length() {
    let mut random = Random::new(74);
    for _ in 0..400 {
        let mut blocks: Vec<Block> = Vec::new();
        for _ in 0..1 + random.below(5) {
            let paragraph = random.japanese_paragraph();
            let paragraph = match random.below(6) {
                0 => paragraph.with_heading(1),
                1 => paragraph.with_format(ParagraphFormat::new().with_column_span()),
                _ => paragraph,
            };
            blocks.push(paragraph.into());
            if random.one_in(4) {
                blocks.push(Block::PageBreak);
            }
        }
        let document = document(blocks);
        let (characters, per_page) = (3 + random.below(8), 1 + random.below(10));
        let count = 2 + random.below(3);
        // Columns with the same length and those that are filled one after another.
        let pages = MODES.map(|mode| {
            let frame = columns(mode, characters as u32, per_page as u32, count as u32);
            let layout = lay_out_with(&options(), &document, frame);
            let lines = layout.lines().map(|line| (line.page(), line.range()));
            lines.collect::<Vec<_>>()
        });
        assert_eq!(
            pages[0], pages[1],
            "{characters} {per_page} {count} {document:?}"
        );
    }
}

#[test]
fn a_page_break_leaves_the_rest_of_the_columns_empty() {
    let document = document([lines(3).into(), Block::PageBreak, lines(1).into()]);
    for (mode, expected) in [
        (
            WritingMode::HorizontalTb,
            [column(0, 0.0, 0, 2), column(0, 6.0, 0, 1)],
        ),
        (WritingMode::VerticalRl, [column(0, 0.0, 0, 3), vec![]]),
    ] {
        let layout = lay_out_with(&options(), &document, columns(mode, 4, 4, 2));
        let expected = [expected.concat(), column(1, 0.0, 0, 1)].concat();
        assert_eq!(places(&layout), expected);
    }
}

#[test]
fn a_heading_at_the_end_of_a_column_is_in_the_next_one() {
    let heading = Paragraph::from("川").with_heading(1);
    let document = document([lines(3).into(), heading.into(), lines(4).into()]);
    for mode in MODES {
        let layout = lay_out_with(&options(), &document, columns(mode, 4, 4, 2));
        let expected = [
            column(0, 0.0, 0, 3),
            column(0, 6.0, 0, 4),
            column(1, 0.0, 0, 1),
        ];
        assert_eq!(places(&layout), expected.concat(), "{mode:?}");
    }
}

#[test]
fn a_heading_across_the_columns_is_on_a_page_with_what_follows_it() {
    let heading = || span(1).with_heading(1);
    for mode in MODES {
        // One place is left after the span.
        let blocks =
            |count: usize| document([lines(2 * count).into(), heading().into(), lines(5).into()]);
        let layout = lay_out_with(&options(), &blocks(2), columns(mode, 4, 4, 2));
        let after = places(&layout).split_off(4);
        let expected = [column(0, 0.0, 2, 2), column(0, 6.0, 3, 1)];
        assert_eq!(after[..3], expected.concat());
        assert!(after[3..].iter().all(|line| line.0 == 1), "{after:?}");
        let layout = lay_out_with(&options(), &blocks(3), columns(mode, 4, 4, 2));
        let after = places(&layout).split_off(6);
        assert_eq!(after[..2], column(1, 0.0, 0, 2));

        // A heading in a column is on the page of the span after it.
        let in_column = Paragraph::from("川").with_heading(1);
        let blocks = |count: usize| {
            document([
                lines(count).into(),
                in_column.clone().into(),
                span(1).into(),
            ])
        };
        let layout = lay_out_with(&options(), &blocks(5), columns(mode, 4, 4, 2));
        assert_eq!(places(&layout).split_off(6), column(0, 0.0, 3, 1));
        let layout = lay_out_with(&options(), &blocks(7), columns(mode, 4, 4, 2));
        assert_eq!(places(&layout).split_off(7), column(1, 0.0, 0, 2));

        // No page holds the heading and the span.
        let blocks = [lines(2).into(), in_column.into(), span(5).into()];
        let layout = lay_out_with(&options(), &document(blocks), columns(mode, 4, 4, 2));
        let pages: Vec<_> = layout.lines().map(|line| line.page()).collect();
        assert_eq!(pages, [0, 0, 0, 1, 1, 1, 1, 2]);
    }
}

#[test]
fn a_heading_over_a_number_of_lines_is_in_the_column_of_the_image_after_it() {
    let format = ParagraphFormat::new().with_line_span(2);
    let heading = Paragraph::from("山").with_heading(1).with_format(format);
    let document = document([heading.into(), image(1.0, 1.0).into(), lines(1).into()]);
    let layout = lay_out_with(
        &options(),
        &document,
        columns(WritingMode::HorizontalTb, 4, 8, 2),
    );
    let starts: Vec<_> = places(&layout).iter().map(|place| place.1).collect();
    assert_eq!(starts[0], 0.0);
    assert_eq!(starts[2], 6.0);
    let image = layout.images().next().expect("an image").rect;
    assert!(image.right < 4.0 * EM && image.top > EM, "{image:?}");
}

#[test]
fn a_heading_that_is_taller_than_a_column_is_not_beside_the_text() {
    let format = ParagraphFormat::new;
    for (line_count, is_beside) in [(2, true), (4, false)] {
        let text = ["山"; 4][..line_count].join("\n");
        let blocks = |format| {
            let heading = Paragraph::from(&*text).with_heading(3).with_format(format);
            document([heading.into(), Paragraph::from(&*"川".repeat(100)).into()])
        };
        for mode in MODES {
            let lines = |format| {
                let frame = columns(mode, 20, 3, 2);
                let layout = lay_out_with(&options(), &blocks(format), frame);
                let [lines, ..] = drawn(&layout);
                lines
            };
            let is_plain = lines(format().with_cut_in()) == lines(format());
            assert_eq!(is_plain, !is_beside, "{mode:?} {line_count}");
        }
    }
}

#[test]
fn a_block_across_the_columns_is_not_beside_a_heading() {
    let heading = Paragraph::from("山川森林")
        .with_heading(3)
        .with_format(ParagraphFormat::new().with_cut_in());
    let text = Paragraph::from("山川森");
    let document = document([heading.into(), text.into(), span(1).into()]);
    for mode in MODES {
        let layout = lay_out_with(&options(), &document, columns(mode, 20, 8, 2));
        let [heading, text, span] = &places(&layout)[..] else {
            panic!("three lines");
        };
        assert!(heading.1 < 1.0 && text.1 > 4.0 && text.2 < 2.0, "{text:?}");
        assert_eq!((span.0, span.1), (0, 0.0));
        assert!(span.2 >= 2.0, "{span:?}");
    }
}

#[test]
fn an_image_is_in_the_middle_of_its_places_before_one_across_the_columns() {
    let mut across_columns = image(3.0, 3.0);
    across_columns.spans_columns = true;
    let after = [Block::from(across_columns), span(1).into()];
    for mode in MODES {
        let images = after.clone().map(|after| {
            // The last line of the first column is after the image in the second one.
            let document = document([lines(5).into(), image(2.3, 2.3).into(), after]);
            let layout = lay_out_with(&options(), &document, columns(mode, 4, 8, 2));
            layout.images().next().expect("an image").rect
        });
        assert_eq!(images[0], images[1], "{mode:?}");
    }
}

#[test]
fn a_page_can_have_any_number_of_columns() {
    let blocks = [span(1), lines(1)].map(Block::from);
    let blocks = blocks
        .into_iter()
        .chain([image(1.0, 12.0).into(), span(1).into()]);
    let place = |count: u32| {
        let frame = columns(WritingMode::HorizontalTb, 4, 20, count);
        places(&lay_out_with(&options(), &document(blocks.clone()), frame))
    };
    assert_eq!(place(1_000_000_000), place(3));
}

#[test]
fn an_image_is_as_long_as_its_column_or_the_page() {
    let caption = Paragraph::from("川").with_caption(Caption::OfPrevious);
    for (image, start, length) in [
        (image(20.0, 1.0), 6.0, 4.0),
        (image(20.0, 1.0).with_column_span(), 0.0, 10.0),
    ] {
        let is_span = image.spans_columns;
        let document = document([lines(4).into(), image.into(), caption.clone().into()]);
        let frame = columns(WritingMode::HorizontalTb, 4, 4, 2);
        let layout = lay_out_with(&options(), &document, frame);
        let [image, caption] = [4, 5].map(|line| layout.line(line).expect("a line").rect());
        assert!(is_near(image.left / EM, start), "{image:?}");
        assert!(
            is_near((image.right - image.left) / EM, length),
            "{image:?}"
        );
        assert!(caption.top > image.bottom);
        assert_eq!(is_near(caption.left / EM, 0.0), is_span);
    }
}

#[test]
fn an_image_keeps_its_size_in_a_short_column() {
    // The image takes three places.
    let image = image(2.0, 4.0);
    let document = document([image.into(), lines(1).into()]);
    let frame = columns(WritingMode::HorizontalTb, 4, 10, 2);
    let layout = lay_out_with(&options(), &document, frame);
    let rect = layout.images().next().expect("an image").rect;
    assert!(is_near((rect.bottom - rect.top) / EM, 4.0));
    // The line is not after the image, because the columns are only as long as it.
    assert_eq!(places(&layout)[1], (0, 6.0, 0.0));
}

#[test]
fn the_captions_that_leave_an_image_are_in_other_columns() {
    let caption = |caption, scale: f32| {
        let format = ParagraphFormat::new().with_scale(scale);
        let paragraph = Paragraph::from("川").with_caption(caption);
        Block::from(paragraph.with_format(format))
    };
    // The first caption has no room beside the image, and the last one would have some.
    let blocks = [
        caption(Caption::OfNext, 3.0),
        caption(Caption::OfNext, 1.0),
        image(2.0, 7.0).into(),
        caption(Caption::OfPrevious, 0.5),
    ];
    let document = document(blocks);
    for mode in MODES {
        let layout = lay_out_with(&page_end(), &document, columns(mode, 4, 5, 3));
        let columns: Vec<_> = layout
            .lines()
            .map(|line| (place_of(&layout, line).1 / 6.0).floor())
            .collect();
        assert_eq!(columns, [0.0, 1.0, 1.0, 2.0], "{mode:?}");
    }
}

#[test]
fn a_table_across_the_columns_is_not_divided_at_the_end_of_a_page() {
    let mut table = Table::new();
    for _ in 0..3 {
        table = table.row(["山川", "森"]);
    }
    for (table, page) in [(table.clone(), 0), (table.with_column_span(), 1)] {
        let document = document([lines(5).into(), table.into(), lines(1).into()]);
        let frame = columns(WritingMode::HorizontalTb, 4, 5, 2);
        let layout = lay_out_with(&options(), &document, frame);
        assert_eq!(layout.line(5).expect("a cell").page(), page);
        if page == 1 {
            let last = layout.lines().last().expect("a line");
            assert_eq!(place_of(&layout, last).1, 0.0);
        }
    }
}

fn marked(text: &str, notes: &[usize]) -> Paragraph {
    let paragraph = Paragraph::from(text);
    notes
        .iter()
        .fold(paragraph, |paragraph, &note| paragraph.note_mark("", note))
}

fn with_notes(blocks: impl IntoIterator<Item = Block>, count: usize) -> Document {
    let mut document = document(blocks);
    for _ in 0..count {
        document.push_note(koton::Note::from(Paragraph::from("林")));
    }
    document
}

/// Returns the note of each line with its page and the start of its column.
fn columns_of_lines(layout: &Layout) -> Vec<(Option<usize>, usize, f32)> {
    let lines = layout.lines();
    let columns = lines.map(|line| {
        let (page, start, _) = place_of(layout, line);
        (line.note(), page, start)
    });
    columns.collect()
}

#[test]
fn notes_are_at_the_end_of_the_column_of_their_mark() {
    let blocks = [
        marked("山", &[0]).into(),
        lines(2).into(),
        marked("山", &[1]).into(),
        lines(4).into(),
    ];
    let document = with_notes(blocks, 2);
    for mode in MODES {
        let layout = lay_out_with(&page_end(), &document, columns(mode, 4, 5, 2));
        let body = |start| (None, 0, start);
        let expected = [
            vec![body(0.0); 3],
            vec![(Some(0), 0, 0.0)],
            vec![body(6.0); 3],
            vec![(Some(1), 0, 6.0)],
            vec![(None, 1, 0.0), (None, 1, 0.0)],
        ];
        let mut expected = expected.concat();
        if mode == WritingMode::HorizontalTb {
            expected[9].2 = 6.0;
        }
        assert_eq!(columns_of_lines(&layout), expected, "{mode:?}");
        let separators = layout
            .shapes()
            .filter(|shape| shape.role == Role::NoteSeparator);
        let sides: Vec<_> = separators
            .map(|shape| along(shape.rect, mode))
            .map(|(start, end)| (start / EM, (end - start) / EM))
            .collect();
        assert!(
            is_near(sides[0].0, 0.0) && is_near(sides[1].0, 6.0),
            "{sides:?}"
        );
        assert!(sides.iter().all(|&(_, length)| is_near(length, 4.0 / 3.0)));
        // Both notes end where the last line of the page would.
        let ends = [3, 7].map(|line| across(&layout, layout.line(line).expect("a note").rect()).1);
        let end = layout.metrics().annotation_band + (4.0 * LINE_HEIGHT + 1.0) * EM;
        assert!(
            ends.iter().all(|&note| (note - end).abs() < 0.02 * EM),
            "{ends:?} {end}"
        );
    }
}

/// Returns a document with `blocks` and a note, which has a line and then images of the lengths `images`
/// across the lines of `mode`.
fn with_images_in_note<const N: usize>(
    mode: WritingMode,
    blocks: [Block; N],
    images: &[f32],
) -> Document {
    let mut document = document(blocks);
    let images = images.iter().map(|&length| match mode {
        WritingMode::HorizontalTb => image(1.0, length).into(),
        WritingMode::VerticalRl => image(length, 1.0).into(),
    });
    let line = Block::from(Paragraph::from("林"));
    document.push_note(koton::Note::from_iter([line].into_iter().chain(images)));
    document
}

#[test]
fn no_line_of_the_body_follows_a_note_that_goes_on() {
    // The first column has room for another line, but not for the image.
    let blocks = [marked("山", &[0]).into(), lines(1).into()];
    for mode in MODES {
        let document = with_images_in_note(mode, blocks.clone(), &[5.0]);
        let layout = lay_out_with(&page_end(), &document, columns(mode, 4, 5, 2));
        let lines = columns_of_lines(&layout).into_iter();
        let lines: Vec<_> = lines
            .map(|(note, page, start)| (note, page, (start / 6.0).floor()))
            .collect();
        let expected = [
            (None, 0, 0.0),
            (Some(0), 0, 0.0),
            (None, 0, 1.0),
            (Some(0), 0, 1.0),
        ];
        assert_eq!(lines, expected, "{mode:?}");
    }
}

#[test]
fn a_note_that_goes_on_after_a_span_is_at_the_end_of_its_page() {
    let blocks = [
        lines(5).into(),
        marked("山", &[0]).into(),
        span(1).into(),
        lines(1).into(),
    ];
    for mode in MODES {
        let document = with_images_in_note(mode, blocks.clone(), &[5.0]);
        let layout = lay_out_with(&page_end(), &document, columns(mode, 4, 5, 2));
        let columns = columns_of_lines(&layout);
        assert_eq!(columns[6], (Some(0), 0, 6.0), "{mode:?}");
        assert!(columns[7..].iter().all(|line| line.1 == 1));
        let end = across(&layout, layout.line(6).expect("a note").rect()).1;
        let end_of_page = layout.metrics().annotation_band + (4.0 * LINE_HEIGHT + 1.0) * EM;
        assert!((end - end_of_page).abs() < 0.02 * EM, "{end} {end_of_page}");
    }
}

#[test]
fn the_notes_before_a_span_end_before_it() {
    // The page has more places in the first case than the columns need when they end together. In the
    // second one, every column has a part of the note.
    for (count, line_count, per_page, images, expected) in [
        (2, 2, 7, &[4.9][..], &[0][..]),
        (3, 0, 6, &[4.9, 1.0], &[1, 2]),
    ] {
        let blocks = [
            marked("山山山山", &[0])
                .text(&"山".repeat(4 * line_count))
                .into(),
            span(1).into(),
        ];
        for mode in MODES {
            let document = with_images_in_note(mode, blocks.clone(), images);
            let frame = columns(mode, 4, per_page, count);
            let layout = lay_out_with(&page_end(), &document, frame);
            assert_eq!(layout.page_count(), 1);
            let last = layout.lines().last().expect("a line");
            assert!(last.note().is_none());
            let start = across(&layout, last.rect()).0;
            let columns = layout.images().map(|image| {
                let (first, end) = across(&layout, image.rect);
                assert!(first >= layout.metrics().annotation_band);
                assert!(end <= start, "{mode:?} {count} {end} {start}");
                (along(image.rect, mode).0 / (6.0 * EM)) as u32
            });
            let columns: Vec<_> = columns.collect();
            assert_eq!(columns, expected, "{mode:?}");
        }
    }
}

#[test]
fn a_note_goes_on_in_the_next_column_before_a_span() {
    // The columns need the whole page, and the image has no room below the lines.
    let blocks = [lines(2).into(), marked("山", &[0]).into(), span(1).into()];
    for mode in MODES {
        let document = with_images_in_note(mode, blocks.clone(), &[4.9]);
        let layout = lay_out_with(&page_end(), &document, columns(mode, 4, 5, 2));
        let pages: Vec<_> = layout
            .lines()
            .map(|line| (line.note(), line.page()))
            .collect();
        let body = (None, 0);
        let expected = [body, body, body, (Some(0), 0), (Some(0), 0), (None, 1)];
        assert_eq!(pages, expected, "{mode:?}");
    }
}

#[test]
fn the_columns_after_the_empty_lines_that_follow_a_span_start_together() {
    let span = marked("川", &[0, 1]).with_format(ParagraphFormat::new().with_column_span());
    let document = with_notes([span.into()], 2);
    let options = options().with_note_scale(1.0).with_note_indent(0.0);
    for mode in MODES {
        // The page has a line, an empty one, and one of the notes.
        let layout = lay_out_with(&options, &document, columns(mode, 8, 3, 2));
        let expected = [
            column(0, 0.0, 0, 1),
            column(0, 0.0, 2, 1),
            column(0, 10.0, 2, 1),
        ];
        assert_eq!(places(&layout), expected.concat(), "{mode:?}");
    }
}

#[test]
fn the_columns_after_the_space_before_the_block_that_follows_a_span_start_together() {
    let before = |count: u32| ParagraphFormat::new().with_lines_before(count);
    // A line has 20 characters, so that text can stand beside a heading.
    let lines = |count: usize| lines(5 * count);
    let line = |format| Paragraph::from("川").with_format(format);
    let blocks = |count: u32| -> [Vec<Block>; 5] {
        let caption = || line(before(count)).with_caption(Caption::OfNext).into();
        let table = Table::new().row(["川"]);
        [
            vec![lines(6).with_format(before(count)).into()],
            vec![line(before(count)).with_heading(1).into(), lines(5).into()],
            vec![
                line(before(count).with_cut_in()).with_heading(1).into(),
                lines(9).into(),
            ],
            vec![caption(), image(4.0, 2.0).into(), lines(4).into()],
            vec![caption(), table.into(), lines(4).into()],
        ]
    };
    for mode in MODES {
        for count in 1..3 {
            for (with_space, without) in blocks(count).into_iter().zip(blocks(0)) {
                let layout = |after: u32, blocks: Vec<Block>| {
                    let mut format = ParagraphFormat::new().with_column_span();
                    format.lines_after = after;
                    let span = marked(&"川".repeat(42), &[0]).with_format(format);
                    let before = [lines(3).into(), span.into()];
                    // The space before a later paragraph is only in its column, and the last line ends the
                    // columns before the page does.
                    let format = ParagraphFormat::new().with_lines_before(1);
                    let after = [lines(2).with_format(format).into(), self::span(4).into()];
                    let blocks = before.into_iter().chain(blocks).chain(after);
                    let document = with_notes(blocks, 1);
                    lay_out_with(&page_end(), &document, columns(mode, 20, 14, 2))
                };
                let actual = layout(0, with_space);
                assert_eq!(actual.page_count(), 1);
                assert_eq!(
                    drawn(&actual),
                    drawn(&layout(count, without)),
                    "{mode:?} {count}"
                );
            }
        }
    }
}

#[test]
fn the_columns_after_an_image_or_a_table_start_together_after_the_space_before_a_heading() {
    let picture = image(8.0, 3.0).with_column_span();
    let table = Table::new().row(["川", "川"]).with_column_span();
    for mode in MODES {
        for block in [Block::from(picture.clone()), Block::from(table.clone())] {
            // Returns the first place of the text in each column.
            let starts = |count: u32| {
                let format = ParagraphFormat::new().with_lines_before(count);
                let heading = Paragraph::from("山").with_heading(1).with_format(format);
                let document = document([
                    block.clone(),
                    heading.into(),
                    lines(5).into(),
                    span(1).into(),
                ]);
                let layout = lay_out_with(&options(), &document, columns(mode, 4, 16, 2));
                assert_eq!(layout.page_count(), 1);
                let text = layout.lines().filter(|line| matches!(line.block(), 1 | 2));
                let places: Vec<_> = text.map(|line| place_of(&layout, line)).collect();
                [0.0, 6.0].map(|start| {
                    let mut places = places.iter().filter(|place| place.1 == start);
                    places.next().expect("a line in the column").2
                })
            };
            let without = starts(0);
            assert!(is_near(without[0], without[1]), "{without:?}");
            for count in 1..4 {
                let with_space = starts(count);
                let expected = without[0] + count as f32;
                assert!(
                    is_near(with_space[0], expected),
                    "{with_space:?} {without:?}"
                );
                assert!(
                    is_near(with_space[1], expected),
                    "{with_space:?} {without:?}"
                );
            }
        }
    }
}

#[test]
fn the_space_before_a_block_goes_with_it_to_the_page_after_a_span() {
    let format = ParagraphFormat::new().with_lines_before(2);
    for mode in MODES {
        let document = document([span(3).into(), lines(1).with_format(format.clone()).into()]);
        let layout = lay_out_with(&options(), &document, columns(mode, 4, 5, 2));
        let expected = [column(0, 0.0, 0, 3), column(1, 0.0, 2, 1)];
        assert_eq!(places(&layout), expected.concat(), "{mode:?}");
    }
}

#[test]
fn columns_of_small_characters_end_together() {
    for mode in MODES {
        for count in [6, 16] {
            // A line has 8 characters of a half of the size.
            let small = scaled(&"山".repeat(8 * count), 0.5);
            let document = document([small.into(), span(1).into()]);
            let layout = lay_out_with(&options(), &document, columns(mode, 4, 20, 2));
            let places = places(&layout);
            let starts: Vec<_> = places[..count].iter().map(|&(_, start, _)| start).collect();
            let expected = [vec![0.0; count / 2], vec![6.0; count / 2]].concat();
            assert_eq!(starts, expected, "{mode:?}");
        }
    }
}

#[test]
fn no_part_of_the_notes_of_a_column_is_across_the_others() {
    for mode in MODES {
        let lines = [false, true].map(|spans_columns| {
            let mut document = document([marked("山", &[0]).into()]);
            let mut format = ParagraphFormat::new();
            format.spans_columns = spans_columns;
            let mut image = image(8.0, 8.0);
            image.spans_columns = spans_columns;
            let note = Paragraph::from(&*"林".repeat(9)).with_format(format);
            document.push_note(koton::Note::from_iter([Block::from(note), image.into()]));
            drawn(&lay_out_with(
                &page_end(),
                &document,
                columns(mode, 4, 8, 2),
            ))
        });
        assert_eq!(lines[0], lines[1], "{mode:?}");
        assert!(lines[0][0].len() > 3);
    }
}

#[test]
fn the_notes_of_a_span_are_in_the_first_column_after_it() {
    let blocks = |count: usize| {
        [
            lines(2).into(),
            marked("川", &[0])
                .with_format(ParagraphFormat::new().with_column_span())
                .into(),
            lines(count).into(),
        ]
    };
    for mode in MODES {
        let layout = lay_out_with(
            &page_end(),
            &with_notes(blocks(3), 1),
            columns(mode, 4, 6, 2),
        );
        let columns_of_lines = columns_of_lines(&layout);
        let note = columns_of_lines.iter().position(|line| line.0 == Some(0));
        let note = note.expect("the note");
        assert_eq!(columns_of_lines[note], (Some(0), 0, 0.0));
        assert!(note > 3, "{columns_of_lines:?}");

        // No column has room after the span.
        let layout = lay_out_with(
            &page_end(),
            &with_notes(blocks(1), 1),
            columns(mode, 4, 2, 2),
        );
        let expected = [
            (None, 0, 0.0),
            (None, 0, 6.0),
            (None, 0, 0.0),
            (None, 1, 6.0),
            (Some(0), 1, 0.0),
        ];
        let mut actual = self::columns_of_lines(&layout);
        actual.sort_by_key(|&(note, page, _)| (page, note));
        assert_eq!(actual, expected, "{mode:?}");
    }
}

#[test]
fn a_point_finds_the_line_of_its_column() {
    let document = document([lines(4).into()]);
    let layout = lay_out_with(
        &options(),
        &document,
        columns(WritingMode::HorizontalTb, 4, 4, 2),
    );
    let first = layout.line(0).expect("a line").rect();
    let y = (first.top + first.bottom) / 2.0;
    // The middle of the space between the columns is 5 ems from the start.
    for (x, line) in [(-3.0, 0), (0.0, 0), (4.9, 0), (5.1, 2), (30.0, 2)] {
        let point = Point { x: x * EM, y };
        let hit = layout.hit_test(0, point).expect("a hit");
        assert_eq!(hit.line, line, "{x}");
    }
    for line in layout.lines() {
        let caret = layout.caret(line.range().start()).expect("a caret");
        assert_eq!(caret.line, line.index());
        let rects = layout.rects(line.range());
        assert_eq!(rects.len(), 1);
        assert_eq!(rects[0].rect, line.rect());
    }
    assert_eq!(layout.line_of(TextPosition::new(0, 8 * 3)), Some(2));
}

#[test]
fn a_point_in_the_empty_part_of_a_column_finds_its_last_line() {
    for mode in MODES {
        // The first columns have the lines 0 to 2 and 3 to 4, a block is across them, and the last ones
        // have the lines 6 to 8 and 9 to 10. Below them, a page of vertical text has more places.
        let blocks = [lines(5), span(1), lines(5)];
        let document = document(blocks.map(Block::from));
        let layout = lay_out_with(&options(), &document, columns(mode, 4, 7, 2));
        let line_at = |along: f32, place: f32| {
            let across = EM + (place * LINE_HEIGHT + 0.5) * EM;
            let point = match mode {
                WritingMode::HorizontalTb => Point {
                    x: along * EM,
                    y: across,
                },
                WritingMode::VerticalRl => Point {
                    x: layout.page_size().width - across,
                    y: along * EM,
                },
            };
            layout.hit_test(0, point).expect("a hit").line
        };
        let hits = |along: f32| {
            let places = (0..7).chain([20]);
            places
                .map(|place| line_at(along, place as f32))
                .collect::<Vec<_>>()
        };
        assert_eq!(hits(1.0), [0, 1, 2, 5, 6, 7, 8, 8], "{mode:?}");
        assert_eq!(hits(4.9), [0, 1, 2, 5, 6, 7, 8, 8]);
        assert_eq!(hits(5.1), [3, 4, 4, 5, 9, 10, 10, 10]);
        assert_eq!(hits(99.0), [3, 4, 4, 5, 9, 10, 10, 10]);
        // At the end of the last line of the first column, and in the annotation band of the block.
        assert_eq!(line_at(9.0, 2.25), 4);
        assert_eq!(line_at(9.0, 2.4), 5);
    }
}

#[test]
fn the_first_line_after_a_span_is_in_a_column_with_all_of_its_notes_but_the_last() {
    let note = |lines: usize| {
        let text = vec!["林"; lines].join("\n");
        koton::Note::from(Paragraph::from(text.as_str()))
    };
    let place_of_line = |first: Paragraph, marks: &[usize], notes: &[usize], frame: Frame| {
        let mut document = document([first.into(), marked("山", marks).into()]);
        for &lines in notes {
            document.push_note(note(lines));
        }
        let layout = lay_out_with(&page_end(), &document, frame);
        let mut body = layout.lines().filter(|line| line.note().is_none());
        place_of(&layout, body.nth(1).expect("the line after the first one"))
    };
    for mode in MODES {
        for per_page in 4..7 {
            let frame = columns(mode, 4, per_page, 2);
            // The columns after the span have no room for the line with its first note. The first line of
            // the next page is there with as much of the note as fits.
            let place = place_of_line(span(1), &[0, 1], &[5, 1], frame);
            assert_eq!(place, (1, 0.0, 0.0), "{mode:?} {per_page}");
            // A column at the start of the page is like a page.
            let place = place_of_line("川".into(), &[0, 1], &[5, 1], frame);
            assert_eq!(place, (0, 6.0, 0.0), "{mode:?} {per_page}");
        }
        // The note of the span leaves no room in the first column.
        let marked_span = marked("川", &[0]).with_format(ParagraphFormat::new().with_column_span());
        let frame = columns(mode, 4, 5, 2);
        let place = place_of_line(marked_span, &[1, 2], &[4, 2, 1], frame);
        assert_eq!(place, (0, 6.0, 1.0), "{mode:?}");
    }
}
