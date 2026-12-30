use super::super::*;
use super::*;
use crate::document::{Block, Decoration, Emphasis, Image, Paragraph};
use crate::drawing::Role;
use crate::options::WritingMode;
use crate::typeset::test_support::*;

const EM: f32 = TEST_FONT_SIZE;
const MODES: [WritingMode; 2] = [WritingMode::HorizontalTb, WritingMode::VerticalRl];

fn position(block: usize, offset: usize) -> TextPosition {
    TextPosition::new(block, offset)
}

/// Lays `blocks` out in lines of `characters` characters and the place of a hanging mark.
fn layout(blocks: Vec<Block>, mode: WritingMode, characters: usize) -> Layout {
    let length = EM * (characters as f32 + 0.5);
    let (width, height) = match mode {
        WritingMode::HorizontalTb => (length, EM * 40.0),
        WritingMode::VerticalRl => (EM * 40.0, length),
    };
    let options = LayoutOptions::new(EM).with_line_height(TEST_LINE_HEIGHT);
    let document = Document::from_iter(blocks);
    let frame = Frame::page(mode, width, height);
    Layout::new(&document, test_font(), &options, frame).expect("the layout succeeds")
}

fn layout_paragraph(paragraph: Paragraph, mode: WritingMode, characters: usize) -> Layout {
    layout(vec![paragraph.into()], mode, characters)
}

/// Returns the start and the end of `rect` along the lines, in ems.
fn along(rect: Rect, mode: WritingMode) -> (f32, f32) {
    let (start, end) = rect.along(mode);
    (start / EM, end / EM)
}

/// A line and the start and the end of a part of it, in ems.
type Sides = (usize, (f32, f32));

/// Returns the line and the sides along it of each rectangle of `range` of the first block.
fn sides(layout: &Layout, range: Range<usize>) -> Vec<Sides> {
    let mode = layout.frame().writing_mode();
    let range = PositionRange::new(position(0, range.start), position(0, range.end));
    layout
        .rects(range)
        .iter()
        .map(|rect| (rect.line, along(rect.rect, mode)))
        .collect()
}

fn assert_close(actual: &[Sides], expected: &[Sides], context: &str) {
    let is_close = |(a, b): (&Sides, &Sides)| {
        a.0 == b.0 && (a.1.0 - b.1.0).abs() < 1e-3 && (a.1.1 - b.1.1).abs() < 1e-3
    };
    assert!(
        actual.len() == expected.len() && actual.iter().zip(expected).all(is_close),
        "{context}: {actual:?} is not {expected:?}"
    );
}

/// Checks the box of each of `parts`, which the first block consists of. A part is on the line
/// with its number and between two coordinates in ems.
fn assert_boxes(layout: &Layout, parts: &[(&str, usize, f32, f32)]) {
    let mode = layout.frame().writing_mode();
    let mut start = 0;
    for &(part, line, from, to) in parts {
        let end = start + part.len();
        let context = format!("{part:?} at {start} {mode:?}");
        let expected = [(line, (from, to))];
        let expected = if from < to { &expected[..] } else { &[] };
        assert_close(&sides(layout, start..end), expected, &context);
        let caret = layout.caret(position(0, start)).expect("a line");
        assert_close(
            &[(caret.line, along(caret.rect, mode))],
            &[(line, (from, from))],
            &context,
        );
        start = end;
    }
}

/// Returns the position nearest to `along` ems on the first line and whether it is inside.
fn hit(layout: &Layout, along: f32, across: f32) -> (TextPosition, usize, bool) {
    let hit = layout.hit_test(0, point(layout, along, across));
    let hit = hit.expect("a page");
    (hit.position, hit.line, hit.is_inside)
}

/// Returns the point at the coordinate `along` the lines in ems, and at `across` from the side of
/// the annotations of the first line.
fn point(layout: &Layout, along: f32, across: f32) -> Point {
    match layout.frame().writing_mode() {
        WritingMode::HorizontalTb => Point {
            x: along * EM,
            y: across,
        },
        WritingMode::VerticalRl => Point {
            x: layout.page_size().width - across,
            y: along * EM,
        },
    }
}

/// The middle of the characters of the first line, from the side of its annotations.
const MIDDLE: f32 = TEST_ANNOTATION_BAND + TEST_CHARACTER_BAND / 2.0;

#[test]
fn upright_characters_have_the_size_of_their_advance_and_the_character_band() {
    for mode in MODES {
        let layout = layout_paragraph("あい漢".into(), mode, 10);
        let parts = [
            ("あ", 0, 0.0, 1.0),
            ("い", 0, 1.0, 2.0),
            ("漢", 0, 2.0, 3.0),
        ];
        assert_boxes(&layout, &parts);
        let range = PositionRange::new(position(0, 3), position(0, 6));
        let rect = layout.rects(range)[0].rect;
        let line = layout.line(0).expect("a line").rect();
        assert_eq!(rect.across(mode), line.across(mode));
        assert_eq!(
            rect.across(mode).1 - rect.across(mode).0,
            TEST_CHARACTER_BAND
        );
    }
}

#[test]
fn sideways_characters_have_boxes_like_those_of_upright_ones() {
    let layout = layout_paragraph("あWord".into(), WritingMode::VerticalRl, 10);
    let advances = horizontal_advances(&test_font(), "Word", 1.0);
    let mut start = 1.25;
    let mut parts = vec![("あ", 0, 0.0, start)];
    for (letter, advance) in ["W", "o", "r", "d"].into_iter().zip(advances) {
        parts.push((letter, 0, start, start + advance));
        start += advance;
    }
    assert_boxes(&layout, &parts);
    let range = PositionRange::new(position(0, 3), position(0, 4));
    let rect = layout.rects(range)[0].rect;
    assert_eq!(rect.right - rect.left, TEST_CHARACTER_BAND);
}

#[test]
fn spaces_beside_punctuation_belong_to_the_character_before_them() {
    for mode in MODES {
        let layout = layout_paragraph("あ「い」う、え。".into(), mode, 10);
        assert_boxes(
            &layout,
            &[
                ("あ", 0, 0.0, 1.5),
                ("「", 0, 1.5, 2.0),
                ("い", 0, 2.0, 3.0),
                ("」", 0, 3.0, 4.0),
                ("う", 0, 4.0, 5.0),
                ("、", 0, 5.0, 6.0),
                ("え", 0, 6.0, 7.0),
                ("。", 0, 7.0, 7.5),
            ],
        );
    }
}

#[test]
fn spaces_beside_long_ruby_belong_to_the_character_before_them() {
    for mode in MODES {
        let paragraph = Paragraph::new()
            .text("山")
            .ruby("川", "かわかわ")
            .text("山");
        let layout = layout_paragraph(paragraph, mode, 10);
        assert_boxes(
            &layout,
            &[
                ("山", 0, 0.0, 1.5),
                ("川", 0, 1.5, 3.0),
                ("山", 0, 3.0, 4.0),
            ],
        );
    }
}

#[test]
fn characters_side_by_side_have_one_box() {
    let layout = layout_paragraph("あ12い".into(), WritingMode::VerticalRl, 10);
    assert_boxes(
        &layout,
        &[
            ("あ", 0, 0.0, 1.0),
            ("12", 0, 1.0, 2.0),
            ("い", 0, 2.0, 3.0),
        ],
    );
    let group = [(0, (1.0, 2.0))];
    assert_close(&sides(&layout, 3..4), &group, "the first digit");
    assert_close(&sides(&layout, 4..5), &group, "the second digit");
    let caret = layout.caret(position(0, 4)).expect("a line");
    assert_eq!(caret.rect.top, EM);
    assert_eq!(hit(&layout, 1.4, MIDDLE), (position(0, 3), 0, true));
    assert_eq!(hit(&layout, 1.6, MIDDLE), (position(0, 5), 0, true));
}

#[test]
fn a_ligature_is_divided_evenly() {
    let font = test_font();
    for mode in MODES {
        let layout = layout_paragraph("ffi".into(), mode, 10);
        let run = layout.glyph_runs().next().expect("a run of glyphs");
        let texts: Vec<_> = run.glyphs().map(|glyph| glyph.text()).collect();
        assert_eq!(texts, [Some("ffi")]);
        let third = horizontal_advances(&font, "ffi", 1.0)[0] / 3.0;
        assert_boxes(
            &layout,
            &[
                ("f", 0, 0.0, third),
                ("f", 0, third, third * 2.0),
                ("i", 0, third * 2.0, third * 3.0),
            ],
        );
        // One glyph draws the two characters.
        let layout = layout_paragraph("あ――い".into(), mode, 10);
        assert_boxes(
            &layout,
            &[
                ("あ", 0, 0.0, 1.0),
                ("―", 0, 1.0, 2.0),
                ("―", 0, 2.0, 3.0),
                ("い", 0, 3.0, 4.0),
            ],
        );
    }
}

#[test]
fn a_character_that_a_decoration_divides_has_a_box_for_each_part() {
    for mode in MODES {
        let paragraph = Paragraph::new()
            .text("あか")
            .ruby("\u{3099}", "が")
            .text("い");
        let layout = layout_paragraph(paragraph, mode, 10);
        assert_boxes(
            &layout,
            &[
                ("あ", 0, 0.0, 1.0),
                ("か", 0, 1.0, 2.0),
                ("\u{3099}", 0, 2.0, 2.0),
                ("い", 0, 2.0, 3.0),
            ],
        );
        // The two parts of a flag are as wide as the glyph for missing characters.
        let paragraph = Paragraph::new().text("\u{1F1EF}").emphasis("\u{1F1F5}");
        let layout = layout_paragraph(paragraph, mode, 10);
        let parts = [("\u{1F1EF}", 0, 0.0, 1.0), ("\u{1F1F5}", 0, 1.0, 2.0)];
        assert_boxes(&layout, &parts);
    }
    // A character without a decoration has one box.
    let layout = layout_paragraph("か\u{3099}い".into(), WritingMode::HorizontalTb, 10);
    assert_boxes(&layout, &[("か\u{3099}", 0, 0.0, 1.0), ("い", 0, 1.0, 2.0)]);
    assert_eq!(sides(&layout, 3..6), sides(&layout, 0..3));
}

#[test]
fn spaces_at_a_line_end_have_no_width() {
    for mode in MODES {
        let layout = layout_paragraph("あい　　うえ　".into(), mode, 2);
        assert_boxes(
            &layout,
            &[
                ("あ", 0, 0.0, 1.0),
                ("い", 0, 1.0, 2.0),
                ("　", 0, 2.0, 2.0),
                ("　", 0, 2.0, 2.0),
                ("う", 1, 0.0, 1.0),
                ("え", 1, 1.0, 2.0),
                ("　", 1, 2.0, 2.0),
            ],
        );
        // The first of the positions with the same coordinate.
        assert_eq!(hit(&layout, 9.0, MIDDLE), (position(0, 6), 0, false));
    }
}

#[test]
fn a_line_of_spaces_has_boxes() {
    for mode in MODES {
        let layout = layout_paragraph("　　".into(), mode, 10);
        assert_boxes(&layout, &[("　", 0, 0.0, 1.0), ("　", 0, 1.0, 2.0)]);
        assert_eq!(hit(&layout, 0.9, MIDDLE), (position(0, 3), 0, true));
    }
}

#[test]
fn a_character_without_a_width_has_a_box_without_an_extent() {
    for mode in MODES {
        let layout = layout_paragraph("あ\u{200B}い".into(), mode, 10);
        assert_boxes(
            &layout,
            &[
                ("あ", 0, 0.0, 1.0),
                ("\u{200B}", 0, 1.0, 1.0),
                ("い", 0, 1.0, 2.0),
            ],
        );
        assert_eq!(hit(&layout, 1.0, MIDDLE), (position(0, 3), 0, true));

        let layout = layout_paragraph("\u{200B}".into(), mode, 10);
        assert_boxes(&layout, &[("\u{200B}", 0, 0.0, 0.0)]);
        assert_eq!(hit(&layout, 0.0, MIDDLE), (position(0, 0), 0, false));
    }
}

#[test]
fn a_hanging_mark_has_a_box_outside_the_measure() {
    for mode in MODES {
        let layout = layout_paragraph("あいう。えおか".into(), mode, 3);
        assert_boxes(
            &layout,
            &[
                ("あ", 0, 0.0, 1.0),
                ("い", 0, 1.0, 2.0),
                ("う", 0, 2.0, 3.0),
                ("。", 0, 3.0, 3.5),
                ("え", 1, 0.0, 1.0),
            ],
        );
    }
}

#[test]
fn a_range_has_one_rectangle_on_each_line() {
    for mode in MODES {
        let blocks = ["あいうえお", "", "かき"].map(|text| Paragraph::from(text).into());
        let layout = layout(blocks.into(), mode, 2);
        let rects = |start, end| -> Vec<_> {
            let rects = layout.rects(PositionRange::new(start, end));
            let sides = rects.iter().map(|rect| (rect.line, along(rect.rect, mode)));
            sides.collect()
        };
        assert_eq!(
            rects(position(0, 3), position(2, 3)),
            [
                (0, (1.0, 2.0)),
                (1, (0.0, 2.0)),
                (2, (0.0, 1.0)),
                (4, (0.0, 1.0))
            ]
        );
        // To the last character of the paragraph and of the document.
        assert_eq!(rects(position(0, 12), position(0, 15)), [(2, (0.0, 1.0))]);
        assert_eq!(
            rects(position(2, 3), layout.document().end()),
            [(4, (1.0, 2.0))]
        );
        for empty in [
            position(0, 0),
            position(0, 6),
            position(0, 15),
            position(1, 0),
        ] {
            assert_eq!(rects(empty, empty), []);
        }
        assert_eq!(rects(position(0, 15), position(2, 0)), []);
    }
}

#[test]
fn a_caret_is_between_two_characters() {
    for mode in MODES {
        let blocks = ["あいうえお", "", "かき"].map(|text| Paragraph::from(text).into());
        let layout = layout(blocks.into(), mode, 2);
        for (place, line, coordinate) in [
            (position(0, 0), 0, 0.0),
            (position(0, 3), 0, 1.0),
            // The boundary of two lines.
            (position(0, 6), 1, 0.0),
            (position(0, 15), 2, 1.0),
            (position(1, 0), 3, 0.0),
            (position(2, 6), 4, 2.0),
            // Inside a character and outside the document.
            (position(0, 5), 0, 1.0),
            (position(0, 99), 2, 1.0),
            (position(9, 0), 4, 2.0),
        ] {
            let caret = layout.caret(place).expect("a line");
            let actual = (caret.line, along(caret.rect, mode));
            assert_eq!(
                actual,
                (line, (coordinate, coordinate)),
                "{place:?} {mode:?}"
            );
            let across = layout.line(line).expect("a line").rect().across(mode);
            assert_eq!(caret.rect.across(mode), across);
        }
    }
}

#[test]
fn a_position_is_on_the_last_line_that_starts_before_it() {
    let blocks = vec![
        Block::PageBreak,
        Paragraph::from("あいうえお").into(),
        Block::PageBreak,
        Paragraph::from("か").into(),
    ];
    let mode = WritingMode::HorizontalTb;
    let layout = layout(blocks, mode, 2);
    for (place, line) in [
        (position(0, 0), 0),
        (position(1, 0), 0),
        (position(1, 5), 0),
        (position(1, 6), 1),
        (position(1, 15), 2),
        (position(2, 0), 2),
        (position(3, 0), 3),
        (position(3, 3), 3),
        (position(4, 0), 3),
    ] {
        assert_eq!(layout.line_of(place), Some(line), "{place:?}");
        let page = layout.line(line).expect("a line").page();
        assert_eq!(layout.page_of(place), Some(page), "{place:?}");
    }
    // The start of the first line before it, and the end of the line before the other break.
    let caret = |place| along(layout.caret(place).expect("a line").rect, mode).0;
    assert_eq!(caret(position(0, 0)), 0.0);
    assert_eq!(caret(position(2, 0)), 1.0);
}

#[test]
fn a_layout_without_lines_has_no_places() {
    for blocks in [Vec::new(), vec![Block::PageBreak]] {
        let layout = layout(blocks, WritingMode::VerticalRl, 2);
        let start = TextPosition::default();
        assert_eq!(layout.line_of(start), None);
        assert_eq!(layout.page_of(start), None);
        assert_eq!(layout.caret(start), None);
        assert_eq!(layout.hit_test(0, Point::default()), None);
        assert_eq!(layout.rects(PositionRange::new(start, position(1, 0))), []);
    }
}

#[test]
fn a_point_is_nearest_to_a_boundary_of_the_line_that_it_is_on() {
    for mode in MODES {
        let blocks = ["あいうえ", "", "お"].map(|text| Paragraph::from(text).into());
        let layout = layout(blocks.into(), mode, 3);
        let line = |index: usize| MIDDLE + TEST_LINE_HEIGHT * index as f32;
        for (along, across, expected) in [
            (0.4, line(0), (position(0, 0), 0, true)),
            (0.6, line(0), (position(0, 3), 0, true)),
            (-1.0, line(0), (position(0, 0), 0, false)),
            // The end of a line that the next one continues.
            (3.5, line(0), (position(0, 9), 0, false)),
            (0.6, line(1), (position(0, 12), 1, true)),
            (5.0, line(1), (position(0, 12), 1, false)),
            (0.0, line(2), (position(1, 0), 2, false)),
            // The nearest line outside the lines.
            (0.6, -50.0, (position(0, 3), 0, false)),
            (0.6, line(9), (position(2, 3), 3, false)),
        ] {
            assert_eq!(
                hit(&layout, along, across),
                expected,
                "{along} {across} {mode:?}"
            );
        }
        assert_eq!(layout.hit_test(1, Point::default()), None);
        let nowhere = Point {
            x: f32::NAN,
            y: f32::NAN,
        };
        assert!(layout.hit_test(0, nowhere).is_some());
    }
}

#[test]
fn a_point_on_an_annotation_is_on_the_line_of_its_base() {
    for mode in MODES {
        let paragraph = || Paragraph::new().ruby("山", "やま").emphasis("川");
        let options = LayoutOptions::new(EM);
        let document = Document::from_iter([paragraph().into(), paragraph().into()]);
        // The band of the second line does not reach the first one.
        let line_height = TEST_ANNOTATION_BAND + TEST_CHARACTER_BAND + 2.0;
        let layout = Layout::new(
            &document,
            test_font(),
            &options.with_line_height(line_height),
            Frame::page(mode, 200.0, 200.0),
        )
        .expect("the layout succeeds");
        for line in 0..2 {
            let ruby = line_height * line as f32 + TEST_ANNOTATION_BAND / 2.0;
            assert_eq!(hit(&layout, 0.8, ruby), (position(line, 3), line, true));
            assert_eq!(hit(&layout, 1.2, ruby), (position(line, 3), line, true));
            assert_eq!(hit(&layout, 2.2, ruby), (position(line, 6), line, false));
        }
    }
    // The characters of a line come before the annotations of the next one.
    let blocks = ["あい", "うえ"].map(|text| Paragraph::from(text).into());
    let layout = layout(blocks.into(), WritingMode::HorizontalTb, 5);
    let end = TEST_ANNOTATION_BAND + TEST_CHARACTER_BAND;
    assert_eq!(hit(&layout, 0.1, end - 1.0), (position(0, 0), 0, true));
    assert_eq!(hit(&layout, 0.1, end + 1.0), (position(1, 0), 1, true));
}

#[test]
fn a_point_on_two_lines_is_on_the_one_with_the_nearer_center() {
    let document = Document::from_iter(["あい", "うえ"].map(|text| Paragraph::from(text).into()));
    let options = LayoutOptions::new(EM).with_line_height(TEST_CHARACTER_BAND - 6.0);
    for mode in MODES {
        let frame = Frame::page(mode, 200.0, 200.0);
        let layout = Layout::new(&document, test_font(), &options, frame);
        let layout = layout.expect("the layout succeeds");
        // The characters of the lines share the 6 before this coordinate.
        let end = TEST_ANNOTATION_BAND + TEST_CHARACTER_BAND;
        for (across, line) in [
            (end - 5.0, 0),
            (end - 3.5, 0),
            (end - 2.5, 1),
            (end - 1.0, 1),
        ] {
            assert_eq!(hit(&layout, 1.1, across), (position(line, 3), line, true));
        }
    }
}

#[test]
fn a_point_on_the_annotations_of_two_lines_is_on_the_line_with_the_nearer_center() {
    let document = Document::from_iter(["あい", "うえ"].map(|text| Paragraph::from(text).into()));
    let options = LayoutOptions::new(EM).with_line_height(TEST_ANNOTATION_BAND - 6.0);
    for mode in MODES {
        let frame = Frame::page(mode, 200.0, 200.0);
        let layout = Layout::new(&document, test_font(), &options, frame);
        let layout = layout.expect("the layout succeeds");
        // The band of the second line starts at 10, and the characters of the first one at 16.
        for (across, line) in [(5.0, 0), (11.0, 0), (15.0, 0), (33.0, 1)] {
            assert_eq!(hit(&layout, 1.1, across), (position(line, 3), line, true));
        }
    }
}

/// Returns the text of each glyph and its role.
fn glyph_texts(layout: &Layout) -> Vec<(Role, Option<&str>)> {
    let mut texts = Vec::new();
    for run in layout.glyph_runs() {
        texts.extend(run.glyphs().map(|glyph| (run.role(), glyph.text())));
    }
    texts
}

#[test]
fn a_glyph_returns_the_characters_that_it_stands_for() {
    use Role::{Body, Emphasis, Ruby};
    let blocks = vec![
        Paragraph::new().text("あ").ruby("山川", "や。").into(),
        Paragraph::new()
            .ruby("海", "うみ")
            .emphasis("葛\u{E0100}")
            .into(),
    ];
    let layout_of = |blocks| layout(blocks, WritingMode::VerticalRl, 10);
    assert_eq!(
        glyph_texts(&layout_of(blocks)),
        [
            (Body, Some("あ")),
            (Body, Some("山")),
            (Body, Some("川")),
            (Body, Some("海")),
            (Body, Some("葛\u{E0100}")),
            (Ruby, Some("や")),
            (Ruby, Some("。")),
            (Ruby, Some("う")),
            (Ruby, Some("み")),
            (Emphasis, None),
        ]
    );
    // One glyph draws the first two dashes, and one more each of the others.
    assert_eq!(
        glyph_texts(&layout_of(vec![Paragraph::from("あ――――").into()])),
        [
            (Body, Some("あ")),
            (Body, Some("――")),
            (Body, Some("―")),
            (Body, Some("―")),
        ]
    );
    // Two glyphs draw one character.
    let texts = [(Body, Some("か\u{309A}")), (Body, None)];
    let layout = layout_of(vec![Paragraph::from("か\u{309A}").into()]);
    let actual = glyph_texts(&layout);
    assert!(actual == texts || actual == texts[..1], "{actual:?}");
}

#[test]
fn characters_without_a_glyph_are_reported_in_the_order_of_the_text() {
    let missing = |paragraph: Paragraph, mode| {
        let layout = layout(
            vec![Paragraph::from("あ").into(), paragraph.into()],
            mode,
            3,
        );
        let missing = layout.missing_characters().iter();
        missing
            .map(|missing| (missing.character, missing.position))
            .collect::<Vec<_>>()
    };
    for mode in MODES {
        let paragraph = Paragraph::new()
            .text("あ\u{E000}い")
            .ruby("山\u{E001}", "や\u{E002}")
            .text("a\u{E003}");
        assert_eq!(
            missing(paragraph, mode),
            [
                ('\u{E000}', position(1, 3)),
                ('\u{E002}', position(1, 9)),
                ('\u{E001}', position(1, 12)),
                ('\u{E003}', position(1, 16)),
            ]
        );
        // Ruby that is set in parts reports each occurrence.
        // Shaping puts the marks of a Hebrew letter in the reverse order.
        for (text, expected) in [
            (
                "\u{E001}a\u{E000}a\u{E001}",
                ['\u{E001}', '\u{E000}', '\u{E001}'],
            ),
            ("\u{5E9}\u{711}\u{1AB0}", ['\u{5E9}', '\u{711}', '\u{1AB0}']),
        ] {
            assert_eq!(
                missing(Paragraph::new().ruby("山", text), mode),
                expected.map(|character| (character, position(1, 0)))
            );
        }
        // The font has the letter of the grapheme, but not its mark.
        assert_eq!(
            missing("か\u{1AB0}".into(), mode),
            [('\u{1AB0}', position(1, 3))]
        );
        assert_eq!(
            missing("\u{378}\u{FE00}".into(), mode),
            [('\u{378}', position(1, 0))]
        );
        // Controls, selectors, joiners, separators, and fillers have no form of their own.
        for text in [
            "あ\u{115F}い\u{1160}\u{3164}\u{FFA0}",
            "か\u{3099}",
            "山\u{E0101}\u{FE00}",
            "あ\u{200D}い\u{200B}\u{2060}",
            "あ\tい\0\u{1}\u{7F}\u{85}",
            "あ\u{600}い\u{6DD}\u{FFF9}\u{E0001}",
            "あ\u{2028}い\u{2029}",
        ] {
            assert_eq!(missing(text.into(), mode), [], "{text:?}");
            let ruby = Paragraph::new().ruby("山", &format!("{text}\u{E000}"));
            assert_eq!(missing(ruby, mode), [('\u{E000}', position(1, 0))]);
        }
        // A visible character is missing beside an invisible one of the same grapheme.
        assert_eq!(
            missing("\u{600}\u{E000}".into(), mode),
            [('\u{E000}', position(1, 2))]
        );
        let decorated = Paragraph::new().decorated(
            "\u{E000}\u{200D}",
            Decoration::new().with_emphasis(Emphasis::Standard),
        );
        assert_eq!(missing(decorated, mode), [('\u{E000}', position(1, 0))]);
    }
}

#[test]
fn a_point_is_nearest_to_a_character_with_a_width() {
    use WritingMode::{HorizontalTb, VerticalRl};
    /// The coordinates along the line with the character there.
    type Points = &'static [(f32, Range<usize>)];
    let cases: [(&str, &[WritingMode], usize, Points); 9] = [
        // A boundary belongs to the character after it, except the one at the end of the line.
        (
            "あい",
            &MODES,
            10,
            &[
                (-1.0, 0..3),
                (0.0, 0..3),
                (0.4, 0..3),
                (0.9, 0..3),
                (1.0, 3..6),
                (2.0, 3..6),
                (5.0, 3..6),
            ],
        ),
        (
            "あ12い",
            &[VerticalRl],
            10,
            &[(1.1, 3..5), (1.9, 3..5), (2.1, 5..8)],
        ),
        (
            "あffiい",
            &[HorizontalTb],
            10,
            &[(1.3, 3..4), (1.7, 4..5), (2.1, 5..6)],
        ),
        ("あ――い", &MODES, 10, &[(1.5, 3..6), (2.5, 6..9)]),
        (
            "あいう。えおか",
            &MODES,
            3,
            &[(2.9, 6..9), (3.2, 9..12), (9.0, 9..12)],
        ),
        // The space of a mark belongs to the character before it.
        ("あ」い", &MODES, 10, &[(1.8, 3..6), (2.1, 6..9)]),
        // The spaces at the end of a line and the line end have no width.
        ("あ　\nい", &MODES, 10, &[(0.9, 0..3), (5.0, 0..3)]),
        ("\u{200B}あ", &MODES, 10, &[(-1.0, 3..6), (0.0, 3..6)]),
        ("\nあ", &MODES, 10, &[(0.0, 0..0), (3.0, 0..0)]),
    ];
    for (text, modes, characters, points) in cases {
        for &mode in modes {
            let layout = layout_paragraph(text.into(), mode, characters);
            for (along, character) in points {
                let hit = layout.hit_test(0, point(&layout, *along, MIDDLE));
                let expected =
                    PositionRange::new(position(0, character.start), position(0, character.end));
                let context = format!("{text:?} at {along} {mode:?}");
                assert_eq!(hit.expect("a page").character, expected, "{context}");
            }
        }
    }
    for mode in MODES {
        let blocks = vec![Paragraph::from("あ").into(), image(20.0, 20.0)];
        let layout = layout(blocks, mode, 10);
        let image = layout.images().next().expect("the image").rect;
        let center = Point {
            x: (image.left + image.right) / 2.0,
            y: (image.top + image.bottom) / 2.0,
        };
        let hit = layout.hit_test(0, center).expect("a page");
        assert_eq!(hit.position, position(1, 0));
        assert_eq!(
            hit.character,
            PositionRange::new(position(1, 0), position(1, 0))
        );
    }
}

fn image(width: f32, height: f32) -> Block {
    Image::new("image", Some(Size { width, height })).into()
}

#[test]
fn a_line_end_in_the_text_has_no_width() {
    for mode in MODES {
        let layout = layout_paragraph("あい\nう\r\n\nえ　\r".into(), mode, 10);
        assert_boxes(
            &layout,
            &[
                ("あ", 0, 0.0, 1.0),
                ("い", 0, 1.0, 2.0),
                ("\n", 0, 2.0, 2.0),
                ("う", 1, 0.0, 1.0),
                ("\r\n", 1, 1.0, 1.0),
                ("\n", 2, 0.0, 0.0),
                ("え", 3, 0.0, 1.0),
                ("　", 3, 1.0, 1.0),
                ("\r", 3, 1.0, 1.0),
            ],
        );
        let line = |index: usize| MIDDLE + TEST_LINE_HEIGHT * index as f32;
        // Before the line end, which belongs to the line.
        assert_eq!(hit(&layout, 5.0, line(0)), (position(0, 6), 0, false));
        assert_eq!(hit(&layout, 5.0, line(1)), (position(0, 10), 1, false));
        assert_eq!(hit(&layout, 5.0, line(2)), (position(0, 12), 2, false));
        assert_eq!(hit(&layout, 0.0, line(4)), (position(0, 20), 4, false));

        assert_eq!(layout.line_count(), 5);
        let starts: Vec<_> = layout.lines().map(|line| line.range().start()).collect();
        assert_eq!(starts, [0, 7, 12, 13, 20].map(|offset| position(0, offset)));
        // Between the two characters of a line end, and after the last one.
        assert_eq!(layout.line_of(position(0, 11)), Some(1));
        let caret = layout.caret(position(0, 20)).expect("a line");
        assert_eq!((caret.line, along(caret.rect, mode)), (4, (0.0, 0.0)));
    }
}

#[test]
fn an_image_is_a_line_without_characters() {
    for mode in MODES {
        // The length of the lines is ten characters.
        let blocks = vec![
            Paragraph::from("あ").into(),
            image(20.0, 20.0),
            Paragraph::from("い").into(),
        ];
        let layout = layout(blocks, mode, 10);
        assert_eq!(layout.line_count(), 3);
        let images: Vec<_> = layout.images().collect();
        let [image] = images[..] else {
            panic!("{images:?} is not one image");
        };
        assert_eq!(
            (&*image.image.key, image.position.block, image.line),
            ("image", 1, 1)
        );
        let line = layout.line(1).expect("the image");
        assert_eq!((line.rect(), line.block()), (image.rect, 1));
        assert_eq!(
            line.range(),
            PositionRange::new(position(1, 0), position(2, 0))
        );
        assert!(matches!(
            line.items().collect::<Vec<_>>()[..],
            [Item::Image(_)]
        ));

        // It starts at the second place and takes two.
        let across = |index: usize| layout.line(index).expect("a line").rect().across(mode);
        let distance = (across(2).0 - across(0).0).abs();
        assert_eq!(distance, TEST_LINE_HEIGHT * 3.0);

        let (start, end) = image.rect.along(mode);
        assert_eq!((start, end), (EM * 5.0 - 10.0, EM * 5.0 + 10.0));
        let caret = layout.caret(position(1, 5)).expect("a line");
        assert_eq!((caret.page, caret.line), (0, 1));
        assert_eq!(caret.rect.along(mode), (start, start));
        assert_eq!(caret.rect.across(mode), image.rect.across(mode));
        assert_eq!(layout.line_of(position(1, 0)), Some(1));
        assert_eq!(
            layout.rects(PositionRange::new(position(1, 0), position(2, 0))),
            []
        );
        let around = layout.rects(PositionRange::new(position(0, 0), position(2, 3)));
        assert_eq!(
            around.iter().map(|rect| rect.line).collect::<Vec<_>>(),
            [0, 2]
        );

        // A point on the image, beside it, and between it and the next line.
        let center = (image.rect.across(mode).0 + image.rect.across(mode).1) / 2.0;
        let center = match mode {
            WritingMode::HorizontalTb => center,
            WritingMode::VerticalRl => layout.page_size().width - center,
        };
        assert_eq!(hit(&layout, 5.5, center), (position(1, 0), 1, true));
        assert_eq!(hit(&layout, 0.0, center), (position(1, 0), 1, false));
        assert_eq!(hit(&layout, 5.0, center + 10.5), (position(1, 0), 1, false));
        // Nothing stands between the image and the characters before it, which are nearer.
        let line_end = MIDDLE + EM / 2.0;
        assert_eq!(
            hit(&layout, 1.0, line_end + 1.0),
            (position(0, 3), 0, false)
        );
    }
}

#[test]
fn a_page_break_ends_a_page_that_has_a_line() {
    let blocks = |text: &str| -> Vec<Block> {
        let block = |character| match character {
            '|' => Block::PageBreak,
            '#' => image(10.0, 10.0),
            _ => Paragraph::from("あ").into(),
        };
        text.chars().map(block).collect()
    };
    for mode in MODES {
        for (text, pages) in [
            ("a|a", &[1, 1][..]),
            ("|a", &[1]),
            ("a|", &[1]),
            ("||aa|||a||", &[2, 1]),
            ("#|#", &[1, 1]),
            ("|", &[]),
        ] {
            let layout = layout(blocks(text), mode, 10);
            let lines: Vec<_> = layout.pages().map(|page| page.lines().len()).collect();
            assert_eq!(lines, pages, "{text}");
        }
    }
    // It has no place on a continuous surface.
    let options = LayoutOptions::new(EM);
    let height = |text: &str| {
        let document = Document::from_iter(blocks(text));
        let layout = Layout::new(&document, test_font(), &options, Frame::continuous(200.0));
        let layout = layout.expect("the layout succeeds");
        assert_eq!(layout.page_count(), 1);
        layout.page_size().height
    };
    assert_eq!(height("|a||#|"), height("a#"));
}

#[test]
fn a_page_break_is_at_the_end_of_the_line_before_it() {
    for mode in MODES {
        let blocks = vec![
            Paragraph::from("あい").into(),
            Block::PageBreak,
            image(20.0, 20.0),
            Block::PageBreak,
            Paragraph::from("う").into(),
        ];
        let layout = layout(blocks, mode, 10);
        for (block, line) in [(1, 0), (3, 1)] {
            let place = position(block, 0);
            assert_eq!(layout.line_of(place), Some(line));
            let caret = layout.caret(place).expect("a line");
            assert_eq!((caret.page, caret.line), (line, line));
            let (_, end) = layout.line(line).expect("a line").rect().along(mode);
            assert_eq!(caret.rect.along(mode), (end, end));
        }
    }
}
