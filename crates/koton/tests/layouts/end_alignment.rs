//! The parts of a paragraph at the ends of its lines. Lengths are in ems.

use std::ops::Range;

use koton::{
    Block, Decoration, Document, EndAlignment, Frame, Image, Layout, LayoutError, LayoutOptions,
    LineRect, NotePlacement, Paragraph, ParagraphFormat, Point, PositionRange, Table,
    TextAlignment, TextPosition, Underline, WritingMode,
};

use crate::fixtures::{fonts, serif};
use crate::random::{Random, with_decorations};
use crate::support::{MODES, across, along, is_near};

fn at(offset: usize) -> TextPosition {
    TextPosition::new(0, offset)
}

fn options() -> LayoutOptions {
    LayoutOptions::new(1.0).with_line_height(2.0)
}

fn lines_in(mode: WritingMode, blocks: impl IntoIterator<Item = Block>, length: u32) -> Layout {
    let document = Document::from_iter(blocks);
    let frame = Frame::grid(mode, length, 9);
    Layout::new(&document, serif(), &options(), frame).expect("the document is laid out")
}

fn rounded(value: f32) -> f32 {
    (value * 1000.0).round() / 1000.0
}

/// The line of a rectangle and its sides along the line.
type Place = (usize, f32, f32);

/// A part of the text and its places.
type PartPlaces<'a> = (&'a str, &'a [Place]);

/// Returns the glyphs of `layout` and their places.
fn glyphs(layout: &Layout) -> Vec<(u32, Point)> {
    let mut glyphs = Vec::new();
    for run in layout.glyph_runs() {
        glyphs.extend(run.glyphs().map(|glyph| (glyph.id(), glyph.origin())));
    }
    glyphs
}

/// Returns the line and the sides along it of each rectangle of `range` in the first block.
fn places_of(layout: &Layout, range: Range<usize>) -> Vec<Place> {
    let rects = layout.rects(PositionRange::new(at(range.start), at(range.end)));
    let mode = layout.frame().writing_mode();
    let place = |rect: &koton::LineRect| {
        let (start, end) = along(rect.rect, mode);
        (rect.line, rounded(start), rounded(end))
    };
    rects.iter().map(place).collect()
}

/// Returns the places of the first `part` in the text of the first block.
fn places(layout: &Layout, part: &str) -> Vec<Place> {
    let Block::Paragraph(paragraph) = &layout.document().blocks()[0] else {
        panic!("a paragraph");
    };
    let start = paragraph.as_str().find(part).expect("the text is there");
    places_of(layout, start..start + part.len())
}

/// Checks the places of the parts of `paragraph` in lines of 10 ems.
#[track_caller]
fn assert_places(paragraph: &Paragraph, expected: &[PartPlaces<'_>]) {
    for mode in MODES {
        let layout = lines_in(mode, [paragraph.clone().into()], 10);
        for (part, expected) in expected {
            assert_eq!(places(&layout, part), *expected, "{part} {mode:?}");
        }
    }
}

fn with_part(text: &str, part: &str, indent: f32) -> Paragraph {
    Paragraph::from(text).align_end(indent).text(part)
}

#[test]
fn a_part_that_fits_ends_the_line_of_the_text_before_it() {
    let assert_part = |text: &str, part: &str, indent: f32, expected: &[Place]| {
        assert_places(&with_part(text, part, indent), &[(part, expected)]);
    };
    assert_places(
        &with_part("あいう", "山川", 0.0),
        &[("あいう", &[(0, 0.0, 3.0)]), ("山川", &[(0, 8.0, 10.0)])],
    );
    assert_part("あいう", "山川", 1.5, &[(0, 6.5, 8.5)]);
    // One em is between the two at least.
    assert_part("あいうえおかき", "山川", 0.0, &[(0, 8.0, 10.0)]);
    assert_part("あいうえおかきく", "山川", 0.0, &[(1, 8.0, 10.0)]);
    assert_part("あいうえおかき", "山川", 0.5, &[(1, 7.5, 9.5)]);
    // The blank half after a full stop is not a part of the text.
    assert_part("あいうえおか。", "山川", 0.5, &[(0, 7.5, 9.5)]);
    assert_part("あいうえおかき。", "山川", 0.5, &[(1, 7.5, 9.5)]);
    // The last of several lines has the part.
    assert_part("あいうえおかきくけこさ", "山川", 0.0, &[(1, 8.0, 10.0)]);
}

#[test]
fn a_part_without_text_before_it_has_the_line() {
    assert_places(&with_part("", "山川", 1.0), &[("山川", &[(0, 7.0, 9.0)])]);
    assert_places(
        &with_part("あ\n", "山川", 1.0).text("\nい"),
        &[("山川", &[(1, 7.0, 9.0)]), ("い", &[(2, 0.0, 1.0)])],
    );
}

#[test]
fn a_part_that_is_longer_than_a_line_has_lines_of_its_own() {
    let part = "山川山川山川山川山川";
    assert_places(
        &with_part("あい", part, 2.0),
        &[
            ("あい", &[(0, 0.0, 2.0)]),
            (part, &[(1, 0.0, 8.0), (2, 6.0, 8.0)]),
        ],
    );
    // A line has one character at least.
    let layout = lines_in(MODES[0], [with_part("あ", "山川", 1000.0).into()], 10);
    assert_eq!(places(&layout, "山川"), [(1, 0.0, 1.0), (2, 0.0, 1.0)]);
    let layout = lines_in(MODES[0], [with_part("あ", "山川", f32::MAX).into()], 10);
    assert_eq!(layout.line_count(), 3);
}

#[test]
fn a_part_ends_at_the_next_part_or_line_end() {
    let paragraph = with_part("あ", "山", 5.0).align_end(0.0).text("川\nい");
    assert_places(
        &paragraph,
        &[
            ("山", &[(0, 4.0, 5.0)]),
            ("川", &[(0, 9.0, 10.0)]),
            ("い", &[(1, 0.0, 1.0)]),
        ],
    );
    // The second part needs one em after the first one.
    let paragraph = with_part("あ", "山", 1.5).align_end(0.0).text("川");
    assert_places(
        &paragraph,
        &[("山", &[(0, 7.5, 8.5)]), ("川", &[(1, 9.0, 10.0)])],
    );
}

/// A paragraph that takes the place of several lines has the same margins with a part on a line of its own as
/// with text that goes on there.
#[test]
fn a_part_on_its_own_line_continues_the_line_before_it() {
    let mut line_ends_differ = false;
    for span in 1..6 {
        for scale in [0.8, 1.25, 1.5, 2.0] {
            let format = ParagraphFormat::new()
                .with_scale(scale)
                .with_line_span(span);
            let start_of_next = |heading: Paragraph| {
                let blocks = [
                    heading.with_format(format.clone()).into(),
                    Paragraph::from("山").into(),
                ];
                let layout = lines_in(MODES[0], blocks, 10);
                assert_eq!(layout.line_count(), 3);
                layout.line(2).expect("a line").rect().top
            };
            let text = "あ".repeat((10.0 / scale) as usize);
            let part = start_of_next(with_part(&text, "川", 0.0));
            assert_eq!(part, start_of_next(Paragraph::from(&*format!("{text}川"))));
            let after_line_end = start_of_next(Paragraph::from(&*format!("{text}\n川")));
            line_ends_differ |= part != after_line_end;
        }
    }
    assert!(line_ends_differ);
}

#[test]
fn an_empty_part_changes_nothing() {
    // The first line has no room for a part.
    let text = "あいうえおかきくけこ";
    let plain = Paragraph::from(text).text("\nえお");
    let layout = lines_in(MODES[0], [plain.clone().into()], 10);
    let empty = [
        Paragraph::from(text).align_end(1.0).text("\nえお"),
        Paragraph::from(&*format!("{text}\nえお")).align_end(1.0),
        Paragraph::from(&*format!("{text}\nえお"))
            .align_end(1.0)
            .text(""),
    ];
    for paragraph in empty {
        assert_eq!(paragraph.as_str(), plain.as_str());
        assert_eq!(paragraph.end_alignments().len(), 1);
        let other = lines_in(MODES[0], [paragraph.into()], 10);
        assert_eq!((other.line_count(), layout.line_count()), (2, 2));
        assert_eq!(glyphs(&other), glyphs(&layout));
    }
    // Of two parts at the same place, the first one is empty.
    let paragraph = Paragraph::from("あ").align_end(0.0).align_end(5.0);
    assert_places(&paragraph.text("山"), &[("山", &[(0, 4.0, 5.0)])]);
    let paragraph = Paragraph::from(text).align_end(5.0).align_end(1.0);
    assert_places(&paragraph.text("山"), &[("山", &[(1, 8.0, 9.0)])]);
}

#[test]
fn a_place_within_a_line_end_is_after_it() {
    let paragraph = Paragraph::from("あ\r").align_end(1.0).text("\n山");
    assert_places(&paragraph, &[("山", &[(1, 8.0, 9.0)])]);
}

#[test]
fn the_places_of_the_parts_are_those_of_the_calls() {
    let paragraph = with_part("山a", "川", 1.0).align_end(0.0).text("い");
    let [first, second] = paragraph.end_alignments() else {
        panic!("two places");
    };
    let values = |alignment: &EndAlignment| (alignment.offset, alignment.indent);
    assert_eq!((values(first), values(second)), ((4, 1.0), (7, 0.0)));
    assert_eq!(paragraph.as_str(), "山a川い");
}

#[test]
fn a_part_is_before_the_end_indent_of_the_paragraph() {
    let format = ParagraphFormat::new()
        .with_indent(1.0)
        .with_end_indent(2.0)
        .with_first_indent(1.0);
    let paragraph = with_part("あい", "山", 0.5).with_format(format);
    assert_places(
        &paragraph,
        &[("あい", &[(0, 2.0, 4.0)]), ("山", &[(0, 6.5, 7.5)])],
    );
    // The indent of a part is in ems of the body.
    let format = ParagraphFormat::new().with_scale(2.0);
    let paragraph = with_part("あ", "山", 1.0).with_format(format);
    assert_places(&paragraph, &[("山", &[(0, 7.0, 9.0)])]);
    // The space between the two is one em of the paragraph.
    let format = ParagraphFormat::new().with_scale(2.0);
    let paragraph = with_part("あいう", "山", 0.5).with_format(format);
    assert_places(&paragraph, &[("山", &[(1, 7.5, 9.5)])]);
}

#[test]
fn the_text_before_a_part_starts_the_line_in_any_alignment() {
    for (alignment, before) in [(TextAlignment::Center, 0.5), (TextAlignment::End, 1.0)] {
        let format = ParagraphFormat::new().with_alignment(alignment);
        let place = |paragraph: Paragraph, expected: &[PartPlaces<'_>]| {
            assert_places(&paragraph.with_format(format.clone()), expected);
        };
        place(
            with_part("あい", "山", 0.0),
            &[("あい", &[(0, 0.0, 2.0)]), ("山", &[(0, 9.0, 10.0)])],
        );
        // Text without a part on its line is where it is without one.
        let start = 1.0 * before;
        place(
            with_part("あいうえおかきくけ", "山", 0.0),
            &[
                ("あいうえおかきくけ", &[(0, start, start + 9.0)]),
                ("山", &[(1, 9.0, 10.0)]),
            ],
        );
        let start = 8.0 * before;
        place(
            with_part("いろ\nあい", "山", 0.0),
            &[
                ("いろ", &[(0, start, start + 2.0)]),
                ("あい", &[(1, 0.0, 2.0)]),
                ("山", &[(1, 9.0, 10.0)]),
            ],
        );
    }
}

#[test]
fn a_ruby_of_the_text_or_the_part_keeps_the_space_between_them() {
    let text = |ruby: &str| Paragraph::from("あいうえおか").ruby("字", ruby);
    let layout = |paragraph: Paragraph| lines_in(MODES[0], [paragraph.into()], 10);
    let line_of_part = |paragraph: Paragraph| {
        let layout = layout(paragraph.align_end(0.0).text("山川"));
        places(&layout, "山川")[0].0
    };
    assert_eq!(line_of_part(text("じじ")), 0);
    // The ruby ends a quarter of an em after its base.
    assert_eq!(line_of_part(text("じじじ")), 1);
    assert_eq!(line_of_part(text("じじじじじ")), 1);
    // That ruby takes nothing of the space after the next part.
    let paragraph = Paragraph::from("あ").ruby("字", "じじじ").align_end(2.0);
    let layout_of_both = layout(paragraph.text("山").align_end(0.0).text("川"));
    assert_eq!(places(&layout_of_both, "川"), [(0, 9.0, 10.0)]);
    let line_of_ruby = |ruby: &str| {
        let paragraph = Paragraph::from("あいうえおかきく").align_end(0.0);
        let layout = layout(paragraph.ruby("字", ruby));
        places(&layout, "字")[0].0
    };
    assert_eq!(line_of_ruby("じ"), 0);
    assert_eq!(line_of_ruby("じじじじじ"), 1);
}

#[test]
fn no_rule_joins_the_two_sides_of_a_place() {
    // Neither a full stop nor a small letter keeps the character before it on its line.
    assert_places(
        &with_part("あいうえおかきくけこ", "。ょ", 0.0),
        &[
            ("あいうえおかきくけこ", &[(0, 0.0, 10.0)]),
            ("。ょ", &[(1, 8.0, 10.0)]),
        ],
    );
    // A word goes on after it, and an underline ends at it.
    let underline = Decoration::new().with_underline(Underline::Solid);
    let paragraph = Paragraph::new()
        .decorated("あい", underline.clone())
        .align_end(0.0)
        .decorated("山川", underline);
    for mode in MODES {
        let layout = lines_in(mode, [paragraph.clone().into()], 10);
        let lines = layout.shapes();
        let lines: Vec<_> = lines.map(|shape| along(shape.rect, mode)).collect();
        let is_line = |line: (f32, f32), expected: (f32, f32)| {
            is_near(line.0, expected.0) && is_near(line.1, expected.1)
        };
        assert_eq!(lines.len(), 2, "{lines:?}");
        assert!(is_line(lines[0], (0.0, 2.0)) && is_line(lines[1], (8.0, 10.0)));
    }
}

#[test]
fn a_mark_at_the_place_belongs_to_the_text_before_it() {
    let mark_places = |paragraph: Paragraph| {
        let layout = lines_in(MODES[0], [paragraph.into()], 10);
        let marks = layout.note_marks();
        marks
            .map(|mark| (rounded(mark.rect.left), rounded(mark.rect.right)))
            .collect::<Vec<_>>()
    };
    let [(start, _)] = mark_places(
        Paragraph::from("あ")
            .note_mark("1", 0)
            .align_end(0.0)
            .text("山"),
    )[..] else {
        panic!("a mark");
    };
    assert!(is_near(start, 1.0), "{start}");
    // A mark at the same place that was added after the call.
    let [(start, _)] = mark_places(
        Paragraph::from("あ")
            .align_end(0.0)
            .note_mark("1", 0)
            .text("山"),
    )[..] else {
        panic!("a mark");
    };
    assert!(is_near(start, 1.0), "{start}");
    // Without text before it, the mark is in the part.
    let [(start, end)] =
        mark_places(Paragraph::new().align_end(0.0).note_mark("1", 0).text("山"))[..]
    else {
        panic!("a mark");
    };
    assert!(start > 7.0 && is_near(end, 9.0), "{start} {end}");
    let [(_, end)] = mark_places(with_part("あ", "山", 0.0).note_mark("1", 0))[..] else {
        panic!("a mark");
    };
    assert!(is_near(end, 10.0), "{end}");
}

#[test]
fn images_and_notes_within_the_line_are_in_a_part() {
    let image = || Image::new("sign", None);
    let paragraph = Paragraph::new()
        .image("印", image())
        .align_end(0.0)
        .text("山")
        .image("判", image());
    for mode in MODES {
        let layout = lines_in(mode, [paragraph.clone().into()], 10);
        let images: Vec<_> = layout
            .images()
            .map(|image| along(image.rect, mode))
            .collect();
        assert_eq!(images, [(0.0, 1.0), (9.0, 10.0)]);
    }
    let paragraph = Paragraph::from("あ").warichu("いろはに").align_end(0.0);
    let paragraph = paragraph.text("山").warichu("ほへとち").text("川");
    assert_places(
        &paragraph,
        &[
            ("いろ", &[(0, 1.25, 2.45)]),
            ("はに", &[(0, 1.25, 2.45)]),
            ("山", &[(0, 6.3, 7.55)]),
            ("ほへ", &[(0, 7.55, 9.0)]),
            ("とち", &[(0, 7.55, 9.0)]),
            ("川", &[(0, 9.0, 10.0)]),
        ],
    );
}

/// An image can be in the place of several characters.
#[test]
fn a_part_after_an_image_starts_after_its_text() {
    let paragraph = Paragraph::new().image("印章", Image::new("sign", None));
    let paragraph = paragraph.align_end(0.0).text("山川");
    assert_places(&paragraph, &[("山", &[(0, 8.0, 9.0)])]);
}

#[test]
fn a_part_has_the_room_of_the_line_that_it_is_on() {
    let first_is_longer = ParagraphFormat::new().with_rest_indent(5.0);
    let first_is_shorter = ParagraphFormat::new().with_first_indent(5.0);
    for alignment in [
        TextAlignment::Start,
        TextAlignment::Center,
        TextAlignment::End,
    ] {
        for (format, before, line) in [
            (&first_is_longer, "い", 0),
            (&first_is_shorter, "あああああい", 1),
        ] {
            let format = format.clone().with_alignment(alignment);
            let paragraph = with_part(before, "山川川川川川", 0.0).with_format(format);
            let places = [("い", &[(line, 0.0, 1.0)][..]), ("山", &[(line, 4.0, 5.0)])];
            assert_places(&paragraph, &places);
        }
    }
}

/// A note that goes on in the next line does not end the text before the part.
#[test]
fn only_the_last_line_before_a_part_is_at_the_start_of_its_place() {
    for alignment in [TextAlignment::Center, TextAlignment::End] {
        let format = ParagraphFormat::new()
            .with_scale(1.5)
            .with_alignment(alignment);
        let text = Paragraph::new()
            .warichu(&"い".repeat(30))
            .with_format(format);
        for mode in MODES {
            let layout = |text: Paragraph| lines_in(mode, [text.into()], 10);
            let (alone, whole) = (
                layout(text.clone()),
                layout(text.clone().align_end(0.0).text("山")),
            );
            assert_eq!([alone.line_count(), whole.line_count()], [2, 2]);
            assert_eq!(glyphs_of_lines(&whole)[0], glyphs_of_lines(&alone)[0]);
            assert_ne!(glyphs_of_lines(&whole)[1], glyphs_of_lines(&alone)[1]);
        }
    }
}

/// Indents whose sum is not finite leave one character on a line.
#[test]
fn parts_have_the_longest_indents() {
    let format = ParagraphFormat::new().with_end_indent(f32::MAX);
    let paragraph = with_part("あ", "山川", f32::MAX).with_format(format);
    for mode in MODES {
        let layout = lines_in(mode, [paragraph.clone().into()], 10);
        assert_eq!(layout.line_count(), 3);
        assert!(
            glyphs_of_lines(&layout)
                .iter()
                .flatten()
                .all(|(_, place)| place.is_finite())
        );
    }
}

/// The space before a part belongs to no character.
#[test]
fn the_space_before_a_part_is_in_no_box() {
    let paragraph = with_part("あい", "山川", 0.0);
    for mode in MODES {
        let layout = lines_in(mode, [paragraph.clone().into()], 10);
        assert_eq!(places_of(&layout, 0..12), [(0, 0.0, 2.0), (0, 8.0, 10.0)]);
        assert_eq!(places_of(&layout, 3..9), [(0, 1.0, 2.0), (0, 8.0, 9.0)]);
        let line = layout.line(0).expect("a line").rect();
        let middle = {
            let (start, end) = across(&layout, line);
            (start + end) / 2.0
        };
        let point = |along: f32| match mode {
            WritingMode::HorizontalTb => Point {
                x: along,
                y: middle,
            },
            WritingMode::VerticalRl => Point {
                x: layout.page_size().width - middle,
                y: along,
            },
        };
        let hit = |along: f32| {
            let hit = layout.hit_test(0, point(along)).expect("a character");
            (hit.character.start().offset, hit.is_inside)
        };
        for (along, expected) in [
            (0.5, (0, true)),
            (1.9, (3, true)),
            (2.5, (3, false)),
            (7.5, (6, false)),
            (8.1, (6, true)),
            (9.9, (9, true)),
        ] {
            assert_eq!(hit(along), expected, "{along} {mode:?}");
        }
        let caret = |offset: usize| {
            let caret = layout.caret(at(offset)).expect("a caret");
            rounded(along(caret.rect, mode).0)
        };
        assert_eq!([0, 3, 6, 9, 12].map(caret), [0.0, 1.0, 8.0, 9.0, 10.0]);
    }
}

#[test]
fn a_part_in_a_table_has_room_in_its_column() {
    // The cells have 9 and 3 ems.
    let part = with_part("あいう", "山川", 3.0);
    let table = Table::new().row([part.clone(), "字字字".into()]);
    for mode in MODES {
        let layout = lines_in(mode, [table.clone().into()], 40);
        assert_eq!(layout.line_count(), 2);
        let line = |index: usize| {
            let line = layout.line(index).expect("a line");
            along(line.rect(), mode)
        };
        let em = table.scale();
        let (start, end) = line(0);
        // The indent is in ems of the text of the table.
        assert!(is_near(end - start, 6.0 * em), "{start} {end}");
        assert!(line(1).0 > end + 3.0 * em, "{:?}", line(1));
    }
}

#[test]
fn a_column_is_as_long_as_a_line_with_its_parts() {
    let small = ParagraphFormat::new().with_scale(0.5);
    let end = ParagraphFormat::new().with_alignment(TextAlignment::End);
    let rest = ParagraphFormat::new().with_rest_indent(1.0);
    for (cell, part, expected) in [
        (with_part("あい", "山川", 3.0), "山", 3.0),
        // The indent is in ems of the table, and the space between the texts in those of the cell.
        (with_part("あい", "山川", 3.0).with_format(small), "山", 2.0),
        (with_part("あい", "山川", 3.0).with_format(end), "山", 3.0),
        // The place of the second part does not need more length.
        (
            with_part("あ", "山", 5.0).align_end(0.0).text("川"),
            "山",
            2.0,
        ),
        (
            with_part("あ", "山", 5.0).align_end(0.0).text("川"),
            "川",
            7.0,
        ),
        // This one has a line of its own.
        (
            with_part("あいうえ", "山", 0.0)
                .align_end(0.0)
                .text("川川川"),
            "山",
            5.0,
        ),
        (with_part("い\nあ", "山", 0.0).text("\nう"), "山", 2.0),
        (
            with_part("あ", "山", 0.0).text("\nう").with_format(rest),
            "山",
            2.0,
        ),
    ] {
        let table = Table::new().row([cell.clone(), "字".into()]);
        for mode in MODES {
            let layout = lines_in(mode, [table.clone().into()], 60);
            let start_of = |text: &str| {
                let offset = cell.as_str().find(text).expect("the text is there");
                let caret = layout.caret(at(offset)).expect("a caret");
                (caret.line, along(caret.rect, mode).0 / table.scale())
            };
            let ((line, start), (line_of_part, start_of_part)) = (start_of("あ"), start_of(part));
            assert_eq!(line, line_of_part, "{cell:?}");
            assert!(
                is_near(start_of_part - start, expected),
                "{cell:?} {start_of_part} {start}"
            );
        }
    }
}

#[test]
fn a_narrow_column_has_room_for_a_word_in_a_part() {
    let word = "HAaH0123";
    let table = Table::new().row([with_part("あ", word, 3.0), "山".repeat(60).as_str().into()]);
    for mode in MODES {
        let layout = lines_in(mode, [table.clone().into()], 16);
        let start = "あ".len();
        let lines: Vec<_> = (start..start + word.len())
            .map(|offset| layout.line_of(at(offset)))
            .collect();
        assert!(lines.iter().all(|line| *line == lines[0]), "{lines:?}");
    }
}

#[test]
fn a_part_is_at_the_end_of_its_column() {
    let paragraph = with_part("あい", "山", 0.0);
    for mode in MODES {
        let document = Document::from_iter([paragraph.clone().into()]);
        let frame = Frame::grid(mode, 10, 9).with_columns(2, 2.0);
        let layout = Layout::new(&document, serif(), &options(), frame).expect("a layout");
        assert_eq!(places(&layout, "山"), [(0, 9.0, 10.0)]);
    }
}

#[test]
fn a_heading_with_lines_beside_it_has_no_part() {
    let format = ParagraphFormat::new().with_cut_in();
    let heading = |paragraph: Paragraph| {
        let heading: Block = paragraph.with_heading(3).with_format(format.clone()).into();
        let text = Paragraph::from("あいうえおかきくけこ").into();
        let beside = glyphs(&lines_in(MODES[0], [heading.clone(), text], 20));
        (beside, glyphs(&lines_in(MODES[0], [heading], 20)))
    };
    let plain = heading(Paragraph::from("山").text("川"));
    assert_eq!(heading(with_part("山", "川", 1.0)), plain);
}

#[test]
fn a_part_beside_a_heading_is_at_the_end_of_the_line() {
    let format = ParagraphFormat::new().with_cut_in();
    let blocks = || {
        [
            with_part("あい", "山", 1.0).into(),
            Paragraph::from("見出")
                .with_heading(3)
                .with_format(format.clone())
                .into(),
            with_part("うえ", "川", 1.0).into(),
        ]
    };
    for mode in MODES {
        let layout = lines_in(mode, blocks(), 20);
        let last = layout.lines().last().expect("a line");
        let (_, end) = along(last.rect(), mode);
        assert!(is_near(end, 19.0), "{end}");
        assert_eq!(places(&layout, "山"), [(0, 18.0, 19.0)]);
    }
}

#[test]
fn an_indent_that_is_not_a_length_is_an_error() {
    for indent in [-0.1, f32::NAN, f32::INFINITY] {
        let paragraph = Paragraph::from("あ").align_end(0.0).text("い");
        let paragraph = paragraph.align_end(indent);
        let document = Document::from_iter([Paragraph::from("山").into(), paragraph.into()]);
        let frame = Frame::grid(MODES[0], 10, 10);
        let error = Layout::new(&document, serif(), &options(), frame).expect_err("an error");
        let LayoutError::InvalidDocument {
            position,
            name,
            value,
            ..
        } = error
        else {
            panic!("{error:?}");
        };
        assert_eq!((position, name), (TextPosition::new(1, 6), "indent"));
        assert!(value == indent || value.is_nan() && indent.is_nan());
    }
}

/// Returns the glyphs of each line with their places along it, in the order of their ids.
fn glyphs_of_lines(layout: &Layout) -> Vec<Vec<(u32, f32)>> {
    let mode = layout.frame().writing_mode();
    let place = |point: Point| match mode {
        WritingMode::HorizontalTb => point.x,
        WritingMode::VerticalRl => point.y,
    };
    let glyphs = layout.lines().map(|line| {
        let runs = line.items().filter_map(|item| match item {
            koton::Item::Glyphs(run) => Some(run),
            _ => None,
        });
        let mut glyphs = Vec::new();
        for run in runs {
            let run = run.glyphs();
            glyphs.extend(run.map(|glyph| (glyph.id(), place(glyph.origin()))));
        }
        glyphs.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.total_cmp(&b.1)));
        glyphs
    });
    glyphs.collect()
}

fn joined(first: &Paragraph, indent: f32, second: &Paragraph) -> Paragraph {
    let joined = with_decorations(first, Paragraph::decorated).align_end(indent);
    second.runs().iter().fold(joined, |joined, run| {
        let text = &second.as_str()[run.bytes.clone()];
        joined.decorated(text, run.decoration.clone())
    })
}

/// Everything on the line of a part is where it is without the text before it.
#[test]
fn all_that_a_line_has_is_in_its_place() {
    let line = || Decoration::new().with_underline(Underline::Solid);
    let image = || Image::new("sign", None);
    let note = |text: &str| Decoration::new().with_warichu().with_ruby(text);
    let before = Paragraph::from("か")
        .decorated("いろはにほ", note("").with_scale(1.5))
        .note_mark("1", 0)
        .image("印", image())
        .decorated("川", line());
    // Marks are as large as their lines, so both texts make them equally large.
    let part = Paragraph::new()
        .decorated("山", Decoration::new().with_scale(1.8))
        .decorated("い", note("か"))
        .decorated("ろは", note(""))
        .note_mark("2", 1)
        .decorated("に", note(""))
        .note_mark("3", 2)
        .decorated("ほ", note(""))
        .image("判", image())
        .note_mark("4", 3)
        .emphasis("山")
        .ruby("川", "かわ")
        .decorated("川", line());
    let whole = {
        let marks = part.note_marks().iter();
        let mut marks = marks
            .map(|mark| (mark.offset, &*mark.text, mark.note))
            .peekable();
        let start = before.as_str().len();
        let mut whole = before.clone().align_end(1.0);
        for run in part.runs() {
            let text = &part.as_str()[run.bytes.clone()];
            whole = whole.decorated(text, run.decoration.clone());
            let end = whole.as_str().len() - start;
            while let Some((_, text, note)) = marks.next_if(|mark| mark.0 <= end) {
                whole = whole.note_mark(text, note);
            }
        }
        whole
    };
    let start = before.as_str().len();
    let end = ParagraphFormat::new()
        .with_alignment(TextAlignment::End)
        .with_end_indent(1.0);
    for mode in MODES {
        let layout = |paragraph: Paragraph| lines_in(mode, [paragraph.into()], 40);
        let whole = layout(whole.clone());
        let [before, part] = [before.clone(), part.clone().with_format(end.clone())].map(layout);
        assert_eq!(whole.line_count(), 1);
        let items = |layout: &Layout| {
            let shapes = layout.shapes().map(|shape| shape.rect);
            let images = layout.images().map(|image| image.rect);
            let marks = layout.note_marks().map(|mark| mark.rect);
            [
                shapes.collect(),
                images.collect(),
                marks.collect::<Vec<_>>(),
            ]
        };
        for (kind, rects) in items(&whole).into_iter().enumerate() {
            let expected = [&items(&before)[kind][..], &items(&part)[kind][..]].concat();
            assert_eq!(rects.len(), expected.len());
            for (rect, other) in rects.into_iter().zip(expected) {
                let sides = |rect: koton::Rect| [rect.left, rect.top, rect.right, rect.bottom];
                let pairs = sides(rect).into_iter().zip(sides(other));
                assert!(
                    pairs.into_iter().all(|(a, b)| is_near(a, b)),
                    "{rect:?} {other:?}"
                );
            }
        }
        let rect = part.line(0).expect("a line").rect();
        let place = |from: f32, to: f32, step: u8| from + (to - from) * f32::from(step) / 97.0;
        for (step, other) in (1..97).flat_map(|step| [10, 30, 70, 90].map(|other| (step, other))) {
            let point = match mode {
                WritingMode::HorizontalTb => Point {
                    x: place(rect.left, rect.right, step),
                    y: place(rect.top, rect.bottom, other),
                },
                WritingMode::VerticalRl => Point {
                    x: place(rect.left, rect.right, other),
                    y: place(rect.top, rect.bottom, step),
                },
            };
            let hit = whole.hit_test(0, point).expect("a character");
            let alone = part.hit_test(0, point).expect("a character");
            let range = |range: PositionRange| (range.start().offset, range.end().offset);
            let (first, last) = range(alone.character);
            assert_eq!(
                range(hit.character),
                (first + start, last + start),
                "{point:?}"
            );
            assert_eq!(
                hit.position.offset,
                alone.position.offset + start,
                "{point:?}"
            );
            assert_eq!(hit.note_of_mark, alone.note_of_mark, "{point:?}");
            assert_eq!(hit.is_inside, alone.is_inside, "{point:?}");
        }
    }
}

#[test]
fn a_line_has_the_room_that_its_part_needs() {
    let large = |text: Paragraph| text.decorated("川", Decoration::new().with_scale(4.0));
    let place_of_next = |paragraph: Paragraph| {
        let blocks = [paragraph.into(), Paragraph::from("い").into()];
        let layout = lines_in(MODES[0], blocks, 10);
        assert_eq!(layout.line_count(), 2);
        layout.line(1).expect("a line").rect().top
    };
    let expected = place_of_next(large(Paragraph::from("あ")));
    assert!(expected > place_of_next(Paragraph::from("あ")));
    assert_eq!(
        place_of_next(large(Paragraph::from("あ").align_end(0.0))),
        expected
    );
}

/// A heading is on the page of the first line with text after it.
#[test]
fn a_line_with_only_a_part_has_text() {
    let blocks = [
        Paragraph::from("あ").into(),
        Paragraph::from("見出").with_heading(1).into(),
        with_part("　", "山", 0.0).into(),
        Paragraph::from("い").into(),
    ];
    let document = Document::from_iter(blocks);
    for mode in MODES {
        let frame = Frame::grid(mode, 10, 3);
        let layout = Layout::new(&document, serif(), &options(), frame).expect("a layout");
        let pages: Vec<_> = layout.lines().map(|line| line.page()).collect();
        assert_eq!(pages, [0, 0, 0, 1]);
    }
}

/// Checks that the characters of `alone`, a layout of one paragraph, have the same boxes and carets in
/// `layout` after `offset` and `lines`.
fn assert_same_places(layout: &Layout, offset: usize, alone: &Layout, lines: usize, context: &str) {
    let Block::Paragraph(paragraph) = &alone.document().blocks()[0] else {
        panic!("a paragraph");
    };
    let mode = layout.frame().writing_mode();
    let is_same = |rect: LineRect, other: LineRect| {
        let (rect_sides, other_sides) = (along(rect.rect, mode), along(other.rect, mode));
        rect.line == other.line + lines
            && (rect_sides.0 - other_sides.0).abs() < 0.01
            && (rect_sides.1 - other_sides.1).abs() < 0.01
    };
    // The first and the last characters of the text, and some of the others.
    let count = paragraph.as_str().chars().count();
    let characters = paragraph.as_str().char_indices().enumerate();
    let characters =
        characters.filter(|(index, _)| *index < 5 || index + 5 >= count || index % 7 == 0);
    for (_, (start, character)) in characters {
        let end = start + character.len_utf8();
        let rects = layout.rects(PositionRange::new(at(offset + start), at(offset + end)));
        let others = alone.rects(PositionRange::new(at(start), at(end)));
        assert_eq!(rects.len(), others.len(), "{start} {character:?} {context}");
        for (rect, other) in rects.into_iter().zip(others) {
            assert!(is_same(rect, other), "{rect:?} {other:?} {start} {context}");
        }
        let caret = layout.caret(at(offset + start)).expect("a caret");
        let other = alone.caret(at(start)).expect("a caret");
        assert!(
            is_same(caret, other),
            "{caret:?} {other:?} {start} {context}"
        );
    }
}

/// The text before a part has the lines of a paragraph of its own, and the part those of a paragraph
/// whose lines end at the same place.
#[test]
fn a_part_and_the_text_before_it_are_like_two_paragraphs() {
    let mut random = Random::new(91);
    let mut counts = [0, 0];
    for index in 0..800 {
        let paragraphs = random.paragraphs();
        let [text, part, ..] = &paragraphs[..] else {
            continue;
        };
        if text.as_str().is_empty() || part.as_str().is_empty() {
            continue;
        }
        let alignment = *random.pick(&[
            TextAlignment::Justify,
            TextAlignment::Start,
            TextAlignment::Center,
            TextAlignment::End,
        ]);
        let format = ParagraphFormat::new()
            .with_scale(*random.pick(&[1.0, 1.0, 0.8, 1.5]))
            .with_alignment(alignment)
            .with_indent(random.below(3) as f32)
            .with_end_indent(random.below(3) as f32)
            .with_first_indent(random.below(3) as f32);
        let indent = *random.pick(&[0.0, 0.5, 3.0]);
        let part_format = |is_first: bool| {
            let format = format.clone().with_alignment(TextAlignment::End);
            let end_indent = format.end_indent + indent;
            let first_indent = if is_first { format.first_indent } else { 0.0 };
            format
                .with_end_indent(end_indent)
                .with_first_indent(first_indent)
        };
        let mode = *random.pick(&MODES);
        let length = 8 + random.below(60) as u32;
        let layout_of = |paragraph: Paragraph| lines_in(mode, [paragraph.into()], length);
        let line_glyphs =
            |paragraph: Paragraph| glyphs_of_lines(&lines_in(mode, [paragraph.into()], length));
        let whole = joined(text, indent, part).with_format(format.clone());
        let layout = layout_of(whole.clone());
        let lines = line_glyphs(whole);
        let before = line_glyphs(text.clone().with_format(format.clone()));
        let last = before.len() - 1;
        let is_together = |lines: &[Vec<(u32, f32)>]| lines.len() == before.len();
        let context = format!("{index} {mode:?} {length} {indent} {format:?} {text:?} {part:?}");
        let is_same = |line: &[(u32, f32)], other: &[(u32, f32)]| {
            line.len() == other.len()
                && line
                    .iter()
                    .zip(other)
                    .all(|(a, b)| a.0 == b.0 && (a.1 - b.1).abs() < 0.01)
        };
        for (line, other) in lines.iter().zip(&before[..last]) {
            assert!(is_same(line, other), "{context}");
        }
        // The boxes and the carets of the characters are those of the two paragraphs as well.
        let is_start = matches!(alignment, TextAlignment::Justify | TextAlignment::Start);
        if is_start || !is_together(&lines) {
            let before = layout_of(text.clone().with_format(format.clone()));
            assert_same_places(&layout, 0, &before, 0, &context);
        }
        let is_first = is_together(&lines) && last == 0;
        let alone = layout_of(part.clone().with_format(part_format(is_first)));
        let line = if is_together(&lines) { last } else { last + 1 };
        assert_same_places(&layout, text.as_str().len(), &alone, line, &context);
        if is_together(&lines) {
            let part = line_glyphs(part.clone().with_format(part_format(last == 0)));
            let start_format = format.clone().with_alignment(TextAlignment::Start);
            let at_start = match alignment {
                TextAlignment::Center | TextAlignment::End => {
                    line_glyphs(text.clone().with_format(start_format))
                }
                _ => before.clone(),
            };
            assert_eq!(part.len(), 1, "{context}");
            let mut expected = at_start[at_start.len() - 1].clone();
            expected.extend(&part[0]);
            expected.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.total_cmp(&b.1)));
            if at_start.len() == before.len() {
                assert!(is_same(&lines[last], &expected), "{context}");
            }
        } else {
            let part = line_glyphs(part.clone().with_format(part_format(false)));
            assert!(is_same(&lines[last], &before[last]), "{context}");
            assert_eq!(lines.len(), before.len() + part.len(), "{context}");
            for (line, other) in lines[last + 1..].iter().zip(&part) {
                assert!(is_same(line, other), "{context}");
            }
        }
        counts[usize::from(is_together(&lines))] += 1;
    }
    let [apart, together] = counts;
    assert!(apart > 80 && together > 80, "{apart} {together}");
}

/// Returns the places after `start` in its paragraph or cell from which the text is at the end of a line.
fn parts_after(document: &Document, start: TextPosition) -> Vec<TextPosition> {
    let blocks = start
        .note
        .map_or(document.blocks(), |note| document.notes()[note].blocks());
    let (first, paragraph) = match &blocks[start.block] {
        Block::Paragraph(paragraph) => (0, paragraph),
        Block::Table(table) => {
            let cell = table.cell_at(start.offset).expect("a cell");
            (cell.bytes.start, cell.paragraph)
        }
        _ => return Vec::new(),
    };
    let parts = paragraph.end_alignments();
    let has_text = |(index, part): &(usize, &EndAlignment)| {
        let next = parts.get(index + 1).map(|next| next.offset);
        let text = &paragraph.as_str()[part.offset..];
        next != Some(part.offset) && !text.is_empty() && !text.starts_with(['\r', '\n'])
    };
    let parts = parts.iter().enumerate().filter(has_text);
    let offsets = parts.map(|(_, part)| first + part.offset);
    let places = offsets.map(|offset| match start.note {
        Some(note) => TextPosition::in_note(note, start.block, offset),
        None => TextPosition::new(start.block, offset),
    });
    places.filter(|place| *place > start).collect()
}

/// Every line has the text after the one before it, and the boxes on it are in the order of the text with
/// one em between the text and a part.
#[test]
fn random_documents_with_parts_have_all_their_text() {
    let mut random = Random::new(92);
    let mut part_count = 0;
    for index in 0..240 {
        let options = random.options();
        let font_size = options.font_size();
        let document = match index % 4 {
            0 => random.document_with_notes(font_size),
            1 => random.document_with_scripts(font_size),
            2 => random.document_with_warichu(font_size),
            _ => random.document_with_tables(font_size),
        };
        let document = random.document_with_parts(&document);
        let placement = *random.pick(&[NotePlacement::End, NotePlacement::PageEnd]);
        let options = options.with_note_placement(placement);
        let (_, font) = &fonts()[random.below(2)];
        for frame in random.frames(font_size) {
            let layout = Layout::new(&document, font, &options, frame).expect("a layout");
            let mode = frame.writing_mode();
            let lines = layout.lines().filter(|line| !line.is_repeated());
            let mut ranges: Vec<_> = lines.map(|line| line.range()).collect();
            ranges.sort_by_key(|range| range.start());
            for pair in ranges.windows(2) {
                if pair[0].start().note == pair[1].start().note {
                    assert_eq!(pair[0].end(), pair[1].start());
                }
            }
            for line in layout.lines().filter(|line| !line.is_repeated()) {
                let range = line.range();
                let (start, end) = along(line.rect(), mode);
                assert!(start <= end + 0.01 * font_size);
                for place in parts_after(&document, range.start()) {
                    if place >= range.end() {
                        continue;
                    }
                    let caret = layout.caret(place).expect("a caret");
                    assert_eq!(caret.line, line.index());
                    let rects = layout.rects(PositionRange::new(range.start(), place));
                    let before = rects
                        .iter()
                        .filter(|rect| rect.line == line.index())
                        .map(|rect| along(rect.rect, mode).1)
                        .fold(start, f32::max);
                    let gap = along(caret.rect, mode).0 - before;
                    assert!(gap > 0.0, "{index} {gap} {frame:?} {range:?}");
                    part_count += 1;
                }
            }
        }
    }
    assert!(part_count > 200, "{part_count}");
}
