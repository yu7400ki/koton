//! Notes in two small lines within a line. Lengths are in ems.

use koton::{
    Block, Decoration, Document, Emphasis, Frame, Image, Layout, LayoutOptions, Paragraph,
    ParagraphFormat, Point, PositionRange, Rect, Role, ScriptPosition, Size, TextAlignment,
    TextPosition, Underline, WritingMode,
};

use crate::fixtures::serif;
use crate::random::Random;
use crate::support::*;

use WritingMode::{HorizontalTb, VerticalRl};

/// The size of the characters of a note.
const SMALL: f32 = 0.6;

fn at(offset: usize) -> TextPosition {
    TextPosition::new(0, offset)
}

/// Lays `paragraph` out in lines of `length` characters.
fn lines_of(paragraph: Paragraph, mode: WritingMode, length: u32) -> Layout {
    lay_out([paragraph], Frame::grid(mode, length, 20))
}

/// The box of a character. The sides across the line are from the center of the first line.
#[derive(Debug, Clone, PartialEq)]
struct Placed {
    character: char,
    line: usize,
    along: (f32, f32),
    across: (f32, f32),
}

/// Returns the boxes of the characters of the first paragraph that have one.
fn placed(layout: &Layout) -> Vec<Placed> {
    let mode = layout.frame().writing_mode();
    let Some(Block::Paragraph(paragraph)) = layout.document().blocks().first() else {
        panic!("a paragraph is expected");
    };
    let metrics = layout.metrics();
    let center = metrics.annotation_band + metrics.character_band / 2.0;
    let characters = paragraph.as_str().char_indices();
    let boxes = characters.filter_map(|(start, character)| {
        let range = PositionRange::new(at(start), at(start + character.len_utf8()));
        let rect = *layout.rects(range).first()?;
        let (start, end) = along(rect.rect, mode);
        let (first, last) = across(layout, rect.rect);
        Some(Placed {
            character,
            line: rect.line,
            along: (start / EM, end / EM),
            across: ((first - center) / EM, (last - center) / EM),
        })
    });
    boxes.collect()
}

/// Returns the characters of each row of the notes and of each part of a line between them, with the
/// lines.
fn parts(layout: &Layout) -> Vec<(usize, String)> {
    let mut parts: Vec<(usize, (f32, f32), String)> = Vec::new();
    for placed in placed(layout) {
        match parts.last_mut() {
            Some((line, across, text)) if (*line, *across) == (placed.line, placed.across) => {
                text.push(placed.character);
            }
            _ => parts.push((placed.line, placed.across, placed.character.to_string())),
        }
    }
    let parts = parts.into_iter();
    parts.map(|(line, _, text)| (line, text)).collect()
}

fn assert_parts(layout: &Layout, expected: &[(usize, &str)]) {
    let parts = parts(layout);
    let actual: Vec<_> = parts.iter().map(|(line, text)| (*line, &**text)).collect();
    assert_eq!(actual, expected, "{:?}", layout.frame());
}

fn assert_near(actual: &[f32], expected: &[f32]) {
    assert!(
        actual.len() == expected.len() && actual.iter().zip(expected).all(|(&a, &b)| is_near(a, b)),
        "{actual:?} is not {expected:?}"
    );
}

fn center(rect: Rect) -> Point {
    Point {
        x: (rect.left + rect.right) / 2.0,
        y: (rect.top + rect.bottom) / 2.0,
    }
}

/// Returns the start of the box of the first `character` along the line.
fn start_of(layout: &Layout, character: char) -> f32 {
    let boxes = placed(layout);
    let found = boxes.iter().find(|placed| placed.character == character);
    found.expect("the character is laid out").along.0
}

#[test]
fn the_spaces_between_two_rows_have_no_length() {
    for mode in MODES {
        // Each row has the length of 1.8 characters of the line.
        let paragraph = Paragraph::new().warichu(&format!("山山山{}川川川", "　".repeat(20)));
        let layout = lines_of(paragraph, mode, 2);
        assert_eq!(layout.line_count(), 1);
        assert_near(
            &[start_of(&layout, '山'), start_of(&layout, '川')],
            &[0.0, 0.0],
        );
    }
}

#[test]
fn a_note_has_two_rows_in_the_middle_of_the_line() {
    for mode in MODES {
        let paragraph = Paragraph::from("屋号").warichu("（店や家を表す呼び名）");
        let layout = lines_of(paragraph.text("が残る"), mode, 20);
        assert_parts(
            &layout,
            &[
                (0, "屋号（"),
                (0, "店や家を表"),
                (0, "す呼び名"),
                (0, "）が残る"),
            ],
        );
        let boxes = placed(&layout);
        let at = |character| {
            let mut boxes = boxes.iter();
            let found = boxes.find(|placed| placed.character == character);
            found.expect("a box").clone()
        };
        let row = 5.0 * SMALL;
        for (character, start, end) in [
            ('屋', 0.0, 1.0),
            ('号', 1.0, 2.0),
            ('（', 2.0, 2.0 + SMALL),
            ('店', 2.0 + SMALL, 2.0 + 2.0 * SMALL),
            ('す', 2.0 + SMALL, 2.0 + 2.0 * SMALL),
            ('）', 2.0 + SMALL + row, 2.0 + 2.0 * SMALL + row),
            ('が', 2.0 + 2.0 * SMALL + row, 3.0 + 2.0 * SMALL + row),
        ] {
            let (from, to) = at(character).along;
            assert_near(&[from, to], &[start, end]);
        }
        let sides = |character| <[f32; 2]>::from(at(character).across);
        assert_near(&sides('店'), &[-SMALL, 0.0]);
        assert_near(&sides('す'), &[0.0, SMALL]);
        assert_near(&sides('号'), &[-SMALL, SMALL]);
        // The brackets are twice as large as the characters.
        let sizes = |text: &str| -> Vec<f32> {
            let runs = layout.glyph_runs();
            let sizes = runs.filter(|run| {
                let mut glyphs = run.glyphs();
                glyphs.any(|glyph| glyph.text().is_some_and(|glyph| text.contains(glyph)))
            });
            sizes.map(|run| run.size() / EM).collect()
        };
        assert_near(&sizes("（"), &[2.0 * SMALL]);
        assert_near(&sizes("店"), &[SMALL]);
        assert_near(&sizes("屋"), &[1.0]);
    }
}

#[test]
fn the_glyphs_are_in_the_boxes_of_the_rows() {
    // The characters of a note are placed like those of a line of their size.
    for mode in MODES {
        let origins = |layout: &Layout, text: &str| -> Vec<(f32, f32)> {
            let runs = layout.glyph_runs();
            let glyphs = runs.flat_map(|run| run.glyphs().collect::<Vec<_>>());
            let glyphs = glyphs.filter(|glyph| glyph.text() == Some(text));
            let origins = glyphs.map(|glyph| (glyph.origin().x / EM, glyph.origin().y / EM));
            origins.collect()
        };
        let layout = lines_of(Paragraph::from("山").warichu("川森"), mode, 9);
        let small = scaled("川", SMALL).with_format(
            ParagraphFormat::new()
                .with_scale(SMALL)
                .with_line_height_ratio(LINE_HEIGHT / SMALL),
        );
        let alone = lay_out([small], Frame::grid(mode, 9, 20));
        let center = |layout: &Layout| {
            let metrics = layout.metrics();
            let band = metrics.annotation_band + metrics.character_band / 2.0;
            band / EM
        };
        let line = alone.line(0).expect("a line").rect();
        let (first, last) = across(&alone, line);
        let shift = center(&layout) - (first + last) / 2.0 / EM;
        let width = |layout: &Layout| layout.page_size().width / EM;
        let (x, y) = origins(&alone, "川")[0];
        let expected = |start: f32, distance: f32| match mode {
            HorizontalTb => (x + start, y + shift + distance),
            VerticalRl => (
                x - width(&alone) + width(&layout) - shift - distance,
                y + start,
            ),
        };
        let start = 1.25;
        for (text, distance) in [("川", -SMALL / 2.0), ("森", SMALL / 2.0)] {
            let (x, y) = origins(&layout, text)[0];
            let expected = expected(start, distance);
            assert_near(&[x, y], &[expected.0, expected.1]);
        }
    }
}

#[test]
fn a_bracket_has_the_space_of_the_characters_beside_it() {
    for mode in MODES {
        // Before the opening bracket. The spaces belong to the marks beside it.
        for (before, space) in [
            ("山", 0.0),
            ("」", 0.5),
            ("、", 0.5),
            ("。", 0.5),
            ("・", 0.25),
        ] {
            let layout = lines_of(Paragraph::from(before).warichu("（甲乙）"), mode, 20);
            let boxes = placed(&layout);
            let width = match before {
                "山" => 1.0,
                _ => 0.5,
            };
            let expected = width + space;
            let actual = boxes[1].along.0;
            assert!(is_near(actual, expected), "{before}: {actual} {expected}");
        }
        // After the closing bracket.
        for (after, space) in [("山", 0.0), ("（", 0.5), ("・", 0.25), ("、", 0.0)] {
            let note = Paragraph::from("山").warichu("（甲乙）");
            let layout = lines_of(note.text(after).text("川"), mode, 20);
            let boxes = placed(&layout);
            let glyph_start = boxes[4].along.1;
            let expected = 1.0 + 3.0 * SMALL + space;
            assert!(
                is_near(glyph_start, expected),
                "{after}: {glyph_start} {expected}"
            );
        }
    }
    // The space beside a letter is a quarter of the letter.
    for scale in [1.0, 1.5] {
        let letter = Decoration::new().with_scale(scale);
        let first = Paragraph::new().decorated("a", letter.clone());
        let note = first.clone().warichu("（甲乙）");
        let layout = lines_of(note.decorated("a", letter), HorizontalTb, 20);
        let alone = lines_of(first.text("a"), HorizontalTb, 20);
        let width = placed(&alone)[0].along.1;
        let boxes = placed(&layout);
        let end = boxes[1].along.0 + 3.0 * SMALL;
        assert_near(
            &[boxes[1].along.0 - width, boxes[5].along.0 - end],
            &[0.25 * scale; 2],
        );
    }
}

#[test]
fn a_closing_bracket_has_the_space_of_the_mark_before_it() {
    for mode in MODES {
        // Both rows have the length `row` without the space before the bracket.
        for (first, last, row, space) in [
            ("、", "、", 2.5, 0.5),
            ("、", "。", 2.5, 0.5),
            ("」", "」", 2.5, 0.0),
            // The mark can be at the end of either row.
            ("、", "」", 2.5, 0.5),
            ("・", "・", 2.75, 0.25),
        ] {
            let text = format!("（甲乙{first}丙丁{last}）");
            let layout = lines_of(Paragraph::from("山").warichu(&text), mode, 20);
            let last_row = parts(&layout).swap_remove(2).1;
            assert_eq!(last_row, format!("丙丁{last}"));
            let expected = 1.0 + SMALL + SMALL * (row + space);
            let actual = start_of(&layout, '）');
            assert!(is_near(actual, expected), "{last}: {actual} {expected}");
        }

        // A space at the end of the row does not separate the mark from the bracket.
        let paragraph = Paragraph::from("山").warichu("（甲乙、 丙丁」）");
        let layout = lines_of(paragraph, mode, 20);
        assert_near(&[start_of(&layout, '）')], &[1.0 + 3.0 * SMALL + SMALL]);
    }
}

#[test]
fn a_mark_at_the_end_of_a_note_without_brackets_adds_no_space_to_its_row() {
    for mode in MODES {
        let paragraph = Paragraph::from("山").warichu("甲乙、丙丁。").text("川");
        let layout = lines_of(paragraph, mode, 20);
        assert_parts(
            &layout,
            &[(0, "山"), (0, "甲乙、"), (0, "丙丁。"), (0, "川")],
        );
        assert_near(
            &[start_of(&layout, '川')],
            &[1.0 + 0.25 + 2.5 * SMALL + 0.25],
        );
    }
}

#[test]
fn a_note_without_brackets_is_a_quarter_em_away() {
    for mode in MODES {
        let paragraph = Paragraph::from("山").warichu("甲乙").text("川");
        let boxes = placed(&lines_of(paragraph, mode, 20));
        assert_near(
            &[boxes[1].along.0, boxes[2].along.0, boxes[3].along.0],
            &[1.25, 1.25, 1.5 + SMALL],
        );
        // There is no space at the start and the end of a line.
        let paragraph = Paragraph::new().warichu("甲乙");
        let layout = lines_of(paragraph, mode, 20);
        let boxes = placed(&layout);
        assert_near(&[boxes[0].along.0, boxes[1].along.1], &[0.0, SMALL]);
        // The mark before the note has a greater space.
        let paragraph = Paragraph::from("」").warichu("甲乙").text("（");
        let boxes = placed(&lines_of(paragraph, mode, 20));
        assert_near(&[boxes[1].along.0], &[1.0]);
    }
    // It is a part of the font size of the body beside letters as well.
    let letter = Decoration::new().with_scale(1.5);
    let paragraph = Paragraph::new().decorated("a", letter.clone());
    let paragraph = paragraph.warichu("甲乙").decorated("a", letter);
    let boxes = placed(&lines_of(paragraph, HorizontalTb, 20));
    assert_near(&[boxes[3].along.0 - boxes[1].along.0], &[SMALL + 0.25]);
}

#[test]
fn only_a_pair_around_the_whole_note_encloses_both_rows() {
    let is_enclosed = |text: &str| {
        let layout = lines_of(Paragraph::from("山").warichu(text), HorizontalTb, 20);
        let runs = layout.glyph_runs();
        let sizes: Vec<f32> = runs.map(|run| run.size() / EM).collect();
        sizes.iter().any(|&size| is_near(size, 2.0 * SMALL))
    };
    for text in [
        "（甲乙）",
        "〔甲乙〕",
        "［甲乙］",
        "(甲乙)",
        "[甲乙]",
        "（甲（乙）丙）",
        "（）",
    ] {
        assert!(is_enclosed(text), "{text}");
    }
    for text in [
        "甲乙",
        "「甲乙」",
        "（甲乙",
        "甲乙）",
        "（甲乙］",
        "（甲）と（乙）",
        "（甲）（乙）",
        "（",
        "",
    ] {
        assert!(!is_enclosed(text), "{text}");
    }
}

#[test]
fn an_empty_note_changes_nothing() {
    for mode in MODES {
        let layout = lines_of(Paragraph::from("山a").warichu("").text("川"), mode, 9);
        let without = lines_of(Paragraph::from("山a").text("川"), mode, 9);
        assert_eq!(placed(&layout), placed(&without));
    }
}

#[test]
fn the_first_row_is_the_shortest_one_that_is_not_shorter_than_the_second() {
    for (note, first, second) in [
        ("甲", "甲", ""),
        ("甲乙", "甲", "乙"),
        ("甲乙丙", "甲乙", "丙"),
        ("甲乙丙丁戊", "甲乙丙", "丁戊"),
        // A row does not start with a comma or end with an opening bracket.
        ("甲乙、丙丁", "甲乙、", "丙丁"),
        // A bracket is half as wide as the others here.
        ("甲乙（丙）", "甲乙", "（丙）"),
        ("甲乙丙（丁）", "甲乙丙", "（丁）"),
        // A word is not divided.
        ("甲word", "甲word", ""),
        ("wordword甲", "wordword", "甲"),
    ] {
        for mode in MODES {
            let layout = lines_of(Paragraph::from("山").warichu(note), mode, 20);
            let mut expected = vec![(0, "山"), (0, first)];
            expected.extend((!second.is_empty()).then_some((0, second)));
            assert_parts(&layout, &expected);
        }
    }
}

#[test]
fn a_row_does_not_end_in_a_number() {
    for (note, first, second) in [
        ("1868年", "1868", "年"),
        ("１８６８年", "１８６８", "年"),
        ("明治元年は1868年", "明治元年は", "1868年"),
        // The full stop cannot start a row.
        ("1868。乙", "1868。", "乙"),
        // A number of kanji can be divided.
        ("一八六八年", "一八六", "八年"),
        // No other break is after the middle of the note.
        ("1868", "18", "68"),
        ("約1868", "約18", "68"),
    ] {
        for (opening, closing) in [("", ""), ("（", "）")] {
            let note = format!("{opening}{note}{closing}");
            let layout = lines_of(Paragraph::from("山").warichu(&note), VerticalRl, 20);
            let start = format!("山{opening}");
            let mut expected = vec![(0, start.as_str()), (0, first), (0, second)];
            expected.extend((!closing.is_empty()).then_some((0, closing)));
            assert_parts(&layout, &expected);
        }
    }
}

#[test]
fn a_row_ends_in_a_number_when_the_line_has_no_room_for_all_of_it() {
    let lines = |note: &str, after: &str, length: u32| {
        lines_of(
            Paragraph::from("山").warichu(note).text(after),
            VerticalRl,
            length,
        )
    };
    assert_parts(
        &lines("（1868年）", "川森", 5),
        &[(0, "山（"), (0, "1868"), (0, "年"), (0, "）"), (1, "川森")],
    );
    assert_parts(
        &lines("（1868年）", "川森", 4),
        &[(0, "山（"), (0, "186"), (0, "8年"), (0, "）"), (1, "川森")],
    );
    // The mark after the note has no room beside the longer row.
    assert_parts(
        &lines("（1868年）", "？川森", 5),
        &[
            (0, "山（"),
            (0, "186"),
            (0, "8年"),
            (0, "）？"),
            (1, "川森"),
        ],
    );
}

#[test]
fn a_note_that_moves_to_the_next_line_keeps_its_number() {
    let lines = |note: &str, after: &str| {
        let paragraph = Paragraph::from("山川森林").warichu(note).text(after);
        lines_of(paragraph, VerticalRl, 5)
    };
    let layout = lines("（1868年）", "川");
    assert_parts(
        &layout,
        &[
            (0, "山川森林"),
            (1, "（"),
            (1, "1868"),
            (1, "年"),
            (1, "）川"),
        ],
    );
    assert_near(&[start_of(&layout, '）')], &[5.0 * SMALL]);
    // The next line has no room for all of the number either.
    assert_parts(
        &lines("（１１８６８年）", "？？川"),
        &[
            (0, "山川森林"),
            (1, "（"),
            (1, "１１８"),
            (1, "６８年"),
            (1, "）？？"),
            (2, "川"),
        ],
    );
}

#[test]
fn the_parts_of_a_divided_note_keep_their_numbers() {
    // The part before the last character.
    let paragraph = Paragraph::from("山").warichu("（1868年乙丙）");
    assert_parts(
        &lines_of(paragraph.text("川森"), VerticalRl, 4),
        &[
            (0, "山（"),
            (0, "1868"),
            (0, "年乙"),
            (1, "丙"),
            (1, "）川森"),
        ],
    );
    // The first row has no room for all of the number.
    let paragraph = Paragraph::from("山").warichu("（甲1868年乙丙）");
    assert_parts(
        &lines_of(paragraph.text("川森"), VerticalRl, 4),
        &[
            (0, "山（"),
            (0, "甲186"),
            (0, "8年乙"),
            (1, "丙"),
            (1, "）川森"),
        ],
    );
    // The rest.
    let paragraph = Paragraph::from("山").warichu("（一二三四五六七八1868年）");
    assert_parts(
        &lines_of(paragraph.text("川森"), VerticalRl, 4),
        &[
            (0, "山（"),
            (0, "一二三四"),
            (0, "五六七八"),
            (1, "1868"),
            (1, "年"),
            (1, "）川"),
            (2, "森"),
        ],
    );
}

#[test]
fn a_note_that_does_not_fit_is_divided_between_lines() {
    for mode in MODES {
        // Each row of the first line has room for four characters.
        let paragraph = Paragraph::from("山川").warichu("（一二三四五六七八九）");
        let layout = lines_of(paragraph.text("森"), mode, 5);
        assert_parts(
            &layout,
            &[
                (0, "山川（"),
                (0, "一二三四"),
                (0, "五六七八"),
                (1, "九"),
                (1, "）森"),
            ],
        );
        let boxes = placed(&layout);
        // The rows end where the line does.
        for index in [6, 10] {
            assert!(is_near(boxes[index].along.1, 5.0), "{:?}", boxes[index]);
        }
        assert_near(&[boxes[11].along.0], &[0.0]);

        // The rest is divided again.
        let paragraph = Paragraph::from("山").warichu("一二三四五六七八九十甲乙丙丁戊");
        let layout = lines_of(paragraph, mode, 3);
        assert_parts(
            &layout,
            &[
                (0, "山"),
                (0, "一二"),
                (0, "三四"),
                (1, "五六七八九"),
                (1, "十甲乙丙丁"),
                (2, "戊"),
            ],
        );
    }
}

#[test]
fn a_line_that_a_note_goes_on_from_keeps_its_natural_spaces() {
    for mode in MODES {
        // The comma keeps its half em.
        let paragraph = Paragraph::from("山、川").warichu("（一二三四五六七八九十甲乙）");
        let boxes = placed(&lines_of(paragraph, mode, 5));
        assert_near(&[boxes[2].along.0, boxes[2].along.1], &[2.0, 3.0]);
        assert_near(&[boxes[3].along.1], &[3.0 + SMALL]);
        assert_eq!(boxes.iter().filter(|placed| placed.line == 0).count(), 8);
    }
}

#[test]
fn only_the_end_of_a_note_moves_with_what_follows_it() {
    for mode in MODES {
        // The bracket has no room after the note, which fits.
        let paragraph = Paragraph::from("山川").warichu("（一二三四）");
        let layout = lines_of(paragraph.text("森"), mode, 4);
        assert_parts(
            &layout,
            &[
                (0, "山川（"),
                (0, "一二"),
                (0, "三"),
                (1, "四"),
                (1, "）森"),
            ],
        );
        // The full stop cannot start a row.
        let paragraph = Paragraph::from("山川").warichu("（一二三。）");
        let layout = lines_of(paragraph.text("森"), mode, 4);
        assert_parts(
            &layout,
            &[
                (0, "山川（"),
                (0, "一"),
                (0, "二"),
                (1, "三。"),
                (1, "）森"),
            ],
        );
    }
}

#[test]
fn a_note_ends_a_line_where_both_rows_have_room() {
    // Only the last character would leave a first row that is too long.
    let paragraph = Paragraph::from("自動で正").warichu("（理由は、右の「列の」節に記述）");
    let layout = lines_of(paragraph.text("立させる。"), VerticalRl, 5);
    assert_parts(
        &layout,
        &[
            (0, "自動で正"),
            (1, "（"),
            (1, "理由は、右の"),
            (1, "「列の」節に"),
            (2, "記"),
            (2, "述"),
            (2, "）立させ"),
            (3, "る。"),
        ],
    );
    let paragraph = Paragraph::from("熟語ルビは、熟語ルビの");
    let paragraph = paragraph.warichu("（使用「する」フォントの選択）");
    let layout = lines_of(paragraph.text("規則で"), VerticalRl, 8);
    assert_parts(
        &layout,
        &[
            (0, "熟語ルビは、熟語"),
            (1, "ルビの（"),
            (1, "使用「する」"),
            (1, "フォントの"),
            (2, "選"),
            (2, "択"),
            (2, "）規則で"),
        ],
    );
}

#[test]
fn a_line_ends_before_a_note_without_room_for_both_rows() {
    for mode in MODES {
        let paragraph = Paragraph::from("山川森").warichu("（一二三四五六）");
        let layout = lines_of(paragraph.text("林"), mode, 4);
        assert_parts(
            &layout,
            &[
                (0, "山川森"),
                (1, "（"),
                (1, "一二三"),
                (1, "四五六"),
                (1, "）林"),
            ],
        );
        // A row of a single character is not enough.
        let paragraph = Paragraph::from("山川").warichu("（一）").text("森林");
        let layout = lines_of(paragraph, mode, 3);
        assert_parts(
            &layout,
            &[(0, "山川"), (1, "（"), (1, "一"), (1, "）森"), (2, "林")],
        );
    }
}

#[test]
fn a_line_without_room_has_the_least_part_of_a_note() {
    for mode in MODES {
        let paragraph = Paragraph::new().warichu("一二三四五");
        let format = ParagraphFormat::new().with_scale(4.0);
        let layout = lay_out(
            [paragraph.with_format(format)],
            Frame::page(mode, EM, 40.0 * EM),
        );
        let layout = match mode {
            HorizontalTb => layout,
            VerticalRl => {
                let paragraph = Paragraph::new().warichu("一二三四五");
                let format = ParagraphFormat::new().with_scale(4.0);
                lay_out(
                    [paragraph.with_format(format)],
                    Frame::page(mode, 40.0 * EM, EM),
                )
            }
        };
        assert_parts(
            &layout,
            &[(0, "一"), (0, "二"), (1, "三"), (1, "四"), (2, "五")],
        );
    }
}

#[test]
fn a_line_without_room_for_a_character_has_the_least_part_of_a_note() {
    // The letters are a conjunct, which is one character.
    let long = "\u{915}\u{94D}\u{937}\u{94D}\u{937}\u{94D}\u{937}";
    for mode in MODES {
        let paragraph = Paragraph::from("山").warichu(&long.repeat(3));
        let layout = lines_of(paragraph, mode, 2);
        let starts = layout.lines().map(|line| line.range().start().offset);
        let starts: Vec<_> = starts.collect();
        assert_eq!(starts, [0, "山".len(), "山".len() + 2 * long.len()]);
        assert_parts(&layout, &[(0, "山"), (1, long), (1, long), (2, long)]);
    }
}

#[test]
fn lines_with_a_part_of_a_note_have_its_length() {
    for mode in MODES {
        let paragraph = |alignment| {
            let format = ParagraphFormat::new().with_alignment(alignment);
            Paragraph::from("山川")
                .warichu("一二三四五六七八九")
                .with_format(format)
        };
        // The rows of four characters leave a part of the five ems.
        let extent = 2.0 + 0.25 + 4.0 * SMALL;
        for (alignment, start) in [
            (TextAlignment::Start, 0.0),
            (TextAlignment::Center, (5.0 - extent) / 2.0),
            (TextAlignment::End, 5.0 - extent),
        ] {
            let layout = lines_of(paragraph(alignment), mode, 5);
            let (first, last) = along(layout.line(0).expect("a line").rect(), mode);
            assert_near(&[first / EM, last / EM], &[start, start + extent]);
        }
    }
}

#[test]
fn a_mark_does_not_hang_from_a_row() {
    for mode in MODES {
        // The rows have room for four characters, and the comma would hang from a line.
        let paragraph = Paragraph::from("山").warichu("（一二三四、五六七八九十甲乙）");
        let layout = lines_of(paragraph, mode, 4);
        assert_eq!(parts(&layout)[1], (0, "一二三".to_owned()));
        let boxes = placed(&layout);
        for placed in boxes.iter().filter(|placed| placed.line == 0) {
            assert!(placed.along.1 < 4.01, "{placed:?}");
        }
    }
}

#[test]
fn annotations_between_the_rows_have_a_space() {
    let gap = |layout: &Layout| {
        let boxes = placed(layout);
        let of = |character| {
            let mut boxes = boxes.iter();
            boxes.find(|placed| placed.character == character).cloned()
        };
        let (first, second) = (of('甲').expect("a box"), of('乙').expect("a box"));
        // The rows are in the middle of the line together.
        assert_near(&[first.across.0 + second.across.1], &[0.0]);
        second.across.0 - first.across.1
    };
    let small = Decoration::new().with_warichu();
    let of = |mode, first: Decoration, second: Decoration| {
        let paragraph = Paragraph::from("山").decorated("甲", first);
        gap(&lines_of(paragraph.decorated("乙", second), mode, 9))
    };
    for mode in MODES {
        let of = |first: &Decoration, second: &Decoration| of(mode, first.clone(), second.clone());
        assert_near(&[of(&small, &small)], &[0.0]);
        let ruby = small.clone().with_ruby("か");
        assert_near(&[of(&small, &ruby)], &[SMALL / 2.0]);
        assert_near(&[of(&ruby, &small)], &[0.0]);
        let emphasis = small.clone().with_emphasis(Emphasis::Standard);
        assert!(of(&small, &emphasis) > 0.0);
        assert_near(&[of(&emphasis, &small)], &[0.0]);
        // The line is at the other side in horizontal lines.
        let underline = small.clone().with_underline(Underline::Solid);
        let is_after = mode == HorizontalTb;
        assert_eq!(of(&underline, &small) > 0.01, is_after);
        assert_eq!(of(&small, &underline) > 0.01, !is_after);
    }
}

#[test]
fn a_note_can_end_the_line_with_a_line_end() {
    for mode in MODES {
        let paragraph = Paragraph::from("山").warichu("（甲乙\n丙丁戊）").text("川");
        assert_parts(
            &lines_of(paragraph, mode, 9),
            &[
                (0, "山（"),
                (0, "甲"),
                (0, "乙"),
                (1, "丙丁"),
                (1, "戊"),
                (1, "）川"),
            ],
        );
    }
}

#[test]
fn a_heading_shares_a_page_with_a_note() {
    for mode in MODES {
        let layout = lay_out(
            [
                Paragraph::from("山"),
                Paragraph::from("見出").with_heading(1),
                Paragraph::new().warichu("甲乙丙丁"),
                Paragraph::from("川").with_format(ParagraphFormat::new().with_line_span(2)),
            ],
            Frame::grid(mode, 8, 4),
        );
        let pages: Vec<_> = layout.lines().map(|line| line.page()).collect();
        assert_eq!(pages, [0, 0, 0, 1]);
    }
}

#[test]
fn neighboring_runs_are_one_note() {
    for mode in MODES {
        let small = || Decoration::new().with_warichu();
        let of_runs = Paragraph::from("山")
            .decorated("（甲", small())
            .decorated("乙丙", small())
            .decorated("丁）", small());
        let of_one = Paragraph::from("山").warichu("（甲乙丙丁）");
        let boxes = |paragraph: Paragraph| placed(&lines_of(paragraph.text("川"), mode, 9));
        assert_eq!(boxes(of_runs), boxes(of_one));
    }
}

#[test]
fn a_note_does_not_move_the_next_line_when_the_space_has_room() {
    for mode in MODES {
        let paragraph = |note: &str| Paragraph::from("山").warichu(note).text("\n川");
        let starts = |note: &str| -> Vec<f32> {
            let layout = lines_of(paragraph(note), mode, 9);
            let centers = layout.lines().map(|line| {
                let (first, last) = across(&layout, line.rect());
                (first + last) / 2.0 / EM
            });
            centers.collect()
        };
        assert_near(&starts("（甲乙）"), &starts(""));
    }
}

#[test]
fn images_and_marks_can_be_in_a_note() {
    let size = Size {
        width: 1.0,
        height: 1.0,
    };
    for mode in MODES {
        let image = Decoration::new()
            .with_warichu()
            .with_image("乙", Image::new("image", Some(size)));
        let paragraph = Paragraph::from("山")
            .warichu("（甲")
            .note_mark("1", 0)
            .decorated("乙", image)
            .warichu("）")
            .text("川");
        let document = Document::from_iter([paragraph.into()]);
        let mut document = document;
        document.push_note(koton::Note::from_iter([Paragraph::from("注").into()]));
        let layout = Layout::new(&document, serif(), &options(), Frame::grid(mode, 20, 9));
        let layout = layout.expect("a layout");
        let images: Vec<_> = layout.images().collect();
        assert_eq!(images.len(), 1);
        let (start, end) = along(images[0].rect, mode);
        assert_near(&[(end - start) / EM], &[SMALL]);
        let (first, last) = across(&layout, images[0].rect);
        assert_near(&[(last - first) / EM], &[SMALL]);
        // The mark is beside the character before it, in the first row.
        let marks = layout.note_marks();
        let mark = marks.into_iter().next().expect("a mark");
        let hit = layout.hit_test(0, center(mark.rect)).expect("a hit");
        assert_eq!(hit.note_of_mark, Some(0));
        let (first, last) = across(&layout, mark.rect);
        let line = across(&layout, layout.line(0).expect("a line").rect());
        assert!(is_near(first, line.0) && last < line.1 - 0.3 * EM);
    }
}

#[test]
fn images_and_marks_can_be_beside_a_note() {
    let size = Size {
        width: 2.0,
        height: 2.0,
    };
    for mode in MODES {
        let image = Decoration::new().with_image("川", Image::new("image", Some(size)));
        let note = || Decoration::new().with_warichu();
        let paragraph = Paragraph::from("山")
            .note_mark("1", 0)
            .decorated("甲乙丙", note())
            .note_mark("2", 1)
            .decorated("丁", note())
            .note_mark("3", 2)
            .text("森")
            .decorated("川", image);
        let layout = lines_of(paragraph, mode, 20);
        let marks: Vec<_> = layout.note_marks().collect();
        let notes: Vec<_> = marks.iter().map(|mark| mark.mark.note).collect();
        assert_eq!(notes, [0, 1, 2]);
        // The mark before the note is across the whole line, and the one in it across a row.
        let extents = [&marks[0], &marks[1]].map(|mark| {
            let (first, last) = across(&layout, mark.rect);
            (last - first) / EM
        });
        assert_near(&extents, &[2.0 * SMALL, SMALL]);

        // The last mark follows the note, and the image the character after it.
        let images: Vec<_> = layout.images().collect();
        assert_eq!(images.len(), 1);
        assert_eq!(images[0].position, at("山甲乙丙丁森".len()));
        let mut placed = placed(&layout).into_iter();
        let last = placed.find(|placed| placed.character == '森');
        let last = last.expect("a character").along;
        let mark = along(marks[2].rect, mode);
        let image = along(images[0].rect, mode);
        assert_near(&[mark.1 / EM + 0.25], &[last.0]);
        assert_near(&[image.0 / EM, image.1 / EM], &[last.1, last.1 + 1.0]);
    }
}

#[test]
fn a_bracket_has_no_ruby_and_is_no_script() {
    let note = || Decoration::new().with_warichu();
    for mode in MODES {
        let layout_with = |decoration: Decoration| {
            let paragraph = Paragraph::from("山").decorated("（", decoration.clone());
            let paragraph = paragraph.warichu("甲乙").decorated("）", decoration);
            placed(&lines_of(paragraph.text("川"), mode, 20))
        };
        let plain = layout_with(note());
        assert_eq!(layout_with(note().with_ruby("かかかかか")), plain);
        let script = note().with_script_position(ScriptPosition::Superscript);
        assert_eq!(layout_with(script), plain);
    }
}

#[test]
fn the_characters_of_a_note_keep_their_parts_of_a_ruby() {
    let note = || Decoration::new().with_warichu();
    for mode in MODES {
        let origins = |paragraph: Paragraph| {
            let layout = lines_of(paragraph.text("川"), mode, 20);
            let runs = layout.glyph_runs().filter(|run| run.role() == Role::Ruby);
            let origins = runs.flat_map(|run| {
                let glyphs = run.glyphs();
                glyphs.map(|glyph| glyph.origin()).collect::<Vec<_>>()
            });
            origins.collect::<Vec<_>>()
        };
        let parts = [
            ("（", ""),
            ("甲", "か"),
            ("乙", ""),
            ("丙", "きく"),
            ("）", ""),
        ];
        let whole =
            origins(Paragraph::new().decorated("（甲乙丙）", note().with_ruby_parts(parts)));
        let parts = [("甲", "か"), ("乙", ""), ("丙", "きく")];
        let paragraph = Paragraph::new().warichu("（");
        let paragraph = paragraph.decorated("甲乙丙", note().with_ruby_parts(parts));
        assert_eq!(whole.len(), 3);
        assert_eq!(whole, origins(paragraph.warichu("）")));
    }
}

#[test]
fn a_note_without_brackets_follows_the_rules_for_the_ends_of_lines() {
    for mode in MODES {
        let starts = |paragraph: Paragraph| {
            let layout = lines_of(paragraph, mode, 4);
            let starts = layout.lines().map(|line| line.range().start().offset);
            starts.collect::<Vec<_>>()
        };
        let with_start = |note: &str| starts(Paragraph::from("山山山山").warichu(note).text("川"));
        assert_eq!(with_start("甲乙丙丁")[1], "山山山山".len());
        assert_eq!(with_start("、乙丙丁")[1], "山山山".len());
        let with_end = |note: &str| starts(Paragraph::from("山山").warichu(note).text("川川"));
        assert_eq!(with_end("甲乙丙丁")[1], "山山甲乙丙丁".len());
        assert_ne!(with_end("甲乙丙（")[1], "山山甲乙丙（".len());
    }
}

#[test]
fn a_note_has_the_texts_of_its_annotations_and_its_missing_characters() {
    let note = || Decoration::new().with_warichu();
    for mode in MODES {
        let paragraph = Paragraph::from("山")
            .ruby("川", "か")
            .decorated("山\u{E001}", note())
            .decorated("川", note().with_ruby("かき"))
            .text("\u{E002}")
            .decorated("山", note().with_ruby("き"));
        let layout = lines_of(paragraph, mode, 20);
        let runs = layout.glyph_runs().filter(|run| run.role() == Role::Ruby);
        let texts = runs.flat_map(|run| {
            let texts = run.glyphs().map(|glyph| glyph.text());
            texts
                .map(|text| text.unwrap_or_default().to_owned())
                .collect::<Vec<_>>()
        });
        assert_eq!(texts.collect::<String>(), "かかきき");
        let missing = layout.missing_characters().iter();
        let missing: Vec<_> = missing
            .map(|missing| (missing.character, missing.position))
            .collect();
        let expected = [
            ('\u{E001}', at("山川山".len())),
            ('\u{E002}', at("山川山\u{E001}川".len())),
        ];
        assert_eq!(missing, expected);
    }
}

#[test]
fn a_point_finds_the_character_of_the_nearest_row() {
    for mode in MODES {
        let paragraph = Paragraph::from("山").warichu("（一二三四五）").text("川");
        let layout = lines_of(paragraph, mode, 9);
        for (offset, character) in "山（一二三四五）川".char_indices() {
            let range = PositionRange::new(at(offset), at(offset + character.len_utf8()));
            let rect = layout.rects(range)[0].rect;
            let hit = layout.hit_test(0, center(rect)).expect("a hit");
            assert_eq!(hit.character, range, "{character}");
            assert!(hit.is_inside, "{character}");
        }
        // After the end of the short row, its last character is the nearest one.
        let of = |character: char| {
            let start = "山（一二三四五）川".find(character).expect("a character");
            PositionRange::new(at(start), at(start + character.len_utf8()))
        };
        let (long, short) = (
            layout.rects(of('三'))[0].rect,
            layout.rects(of('五'))[0].rect,
        );
        let (long, short) = (center(long), center(short));
        let point = match mode {
            HorizontalTb => Point { x: long.x, ..short },
            VerticalRl => Point { y: long.y, ..short },
        };
        let hit = layout.hit_test(0, point).expect("a hit");
        assert_eq!(hit.character, of('五'));
        assert_eq!(hit.position, of('五').end());
        assert!(!hit.is_inside);
    }
}

/// The space between two characters belongs to the first one, as it does elsewhere on a line.
#[test]
fn the_space_after_a_note_belongs_to_its_last_character() {
    let rects = |note: &str, mode: WritingMode| {
        let paragraph = Paragraph::from("山").warichu(note).text("川");
        let text = paragraph.as_str().to_owned();
        let layout = lines_of(paragraph, mode, 9);
        let rects = layout.rects(PositionRange::new(at(0), at(text.len())));
        let rects = rects.iter().map(|rect| along(rect.rect, mode));
        rects.map(|(start, end)| (start / EM, end / EM)).collect()
    };
    let assert_rects = |note: &str, [first, second]: [f32; 2], next: f32| {
        for mode in MODES {
            let rects: Vec<(f32, f32)> = rects(note, mode);
            let [before, rows @ .., after] = &rects[..] else {
                panic!("{rects:?}");
            };
            let ends: Vec<f32> = rows.iter().map(|row| row.1).collect();
            assert_near(&ends, &[first, second]);
            assert!(rows.iter().all(|row| is_near(row.0, before.1)), "{rects:?}");
            assert_near(&[after.0], &[next]);
        }
    };
    let start = 1.0 + SMALL;
    let [two, three] = [2.0, 3.0].map(|count| start + count * SMALL);
    // A bracket is after the space of a full stop.
    assert_rects("（一二。三四）", [three, two], three);
    assert_rects("（一二三四。）", [three, two], three);
    assert_rects("（一二三四五。）", [three, three], three);
    // A quarter of an em is around a note without brackets.
    let start = 1.25;
    let end = start + 2.0 * SMALL;
    assert_rects("一二三四", [end + 0.25; 2], end + 0.25);
    assert_rects("一二三", [end + 0.25, start + SMALL], end + 0.25);
}

#[test]
fn a_caret_has_the_height_of_its_row() {
    for mode in MODES {
        let text = "山（一二三）川";
        let paragraph = Paragraph::from("山").warichu("（一二三）").text("川");
        let layout = lines_of(paragraph, mode, 9);
        for (offset, character) in text.char_indices() {
            let range = PositionRange::new(at(offset), at(offset + character.len_utf8()));
            let rect = layout.rects(range)[0].rect;
            let caret = layout.caret(at(offset)).expect("a caret").rect;
            let sides = across(&layout, caret);
            assert_eq!(sides, across(&layout, rect), "{character}");
            let (start, end) = along(caret, mode);
            assert_eq!((start, end), (along(rect, mode).0, start), "{character}");
        }
    }
}

#[test]
fn a_selection_has_a_rectangle_for_each_row() {
    for mode in MODES {
        let paragraph = Paragraph::from("山").warichu("（一二三四）").text("川");
        let layout = lines_of(paragraph, mode, 9);
        let text = "山（一二三四）川";
        let range = |first: char, last: char| {
            let start = text.find(first).expect("a character");
            let end = text.find(last).expect("a character") + last.len_utf8();
            PositionRange::new(at(start), at(end))
        };
        assert_eq!(layout.rects(range('山', '川')).len(), 4);
        assert_eq!(layout.rects(range('二', '三')).len(), 2);
        assert_eq!(layout.rects(range('一', '二')).len(), 1);
        let document = layout.document();
        assert_eq!(document.text(range('山', '川')), text);
    }
}

#[test]
fn a_note_can_fill_a_first_line_that_is_longer_than_the_others() {
    let format = ParagraphFormat::new().with_rest_indent(4.0);
    for mode in MODES {
        // Rows of 14 characters.
        let paragraph = Paragraph::new().warichu(&"甲".repeat(28));
        let paragraph = paragraph.text("川").with_format(format.clone());
        let layout = lines_of(paragraph, mode, 9);
        let row = "甲".repeat(14);
        assert_parts(&layout, &[(0, &row), (0, &row), (1, "川")]);
    }
}

#[test]
fn a_heading_does_not_stay_with_an_empty_note() {
    for mode in MODES {
        let layout = lay_out(
            [
                Paragraph::from("山"),
                Paragraph::from("見出").with_heading(1),
                Paragraph::new().warichu("　　"),
                Paragraph::from("川").with_format(ParagraphFormat::new().with_line_span(2)),
            ],
            Frame::grid(mode, 8, 4),
        );
        let pages: Vec<_> = layout.lines().map(|line| line.page()).collect();
        assert_eq!(pages, [0, 1, 1, 1]);
    }
}

#[test]
fn a_dash_ends_with_a_heading_that_has_a_note() {
    for mode in MODES {
        let drawn = |heading: Paragraph| {
            let paragraph = heading.text("――").with_run_in_heading(1).text("――川");
            let layout = lines_of(paragraph, mode, 20);
            let dashes = layout.glyph_runs().flat_map(|run| {
                let glyphs = run.glyphs();
                let dashes = glyphs.filter(|glyph| glyph.text().is_some_and(|c| c.contains('―')));
                let mode = layout.frame().writing_mode();
                dashes
                    .map(|glyph| {
                        (glyph.id(), {
                            let origin = glyph.origin();
                            match mode {
                                HorizontalTb => origin.x,
                                VerticalRl => origin.y,
                            }
                        })
                    })
                    .collect::<Vec<_>>()
            });
            let dashes: Vec<_> = dashes.collect();
            let shapes = layout.shapes().len();
            let start = dashes.first().map_or(0.0, |dash| dash.1);
            let places = dashes
                .iter()
                .map(|&(id, place)| (id, ((place - start) / EM * 100.0).round()));
            (places.collect::<Vec<_>>(), shapes)
        };
        let with_note = drawn(Paragraph::from("山").warichu("（甲乙丙）"));
        assert_eq!(with_note, drawn(Paragraph::from("山")));
        assert_ne!(with_note, (Vec::new(), 0));
    }
}

#[test]
fn lines_without_room_between_them_make_room_for_a_note() {
    let options = LayoutOptions::new(EM).with_line_height(EM);
    let small = Decoration::new().with_warichu();
    let annotated = small.clone().with_ruby("か");
    for mode in MODES {
        let layout_of = |blocks: Vec<Block>| {
            let document = Document::from_iter(blocks);
            let layout = Layout::new(&document, serif(), &options, Frame::grid(mode, 9, 9));
            layout.expect("a layout")
        };
        let note =
            |decoration: &Decoration| Paragraph::from("山").decorated("甲乙", decoration.clone());
        let distances = |paragraph: Paragraph| {
            let layout = layout_of(vec![body().into(), paragraph.into(), body().into()]);
            let centers = layout.lines().map(|line| {
                let (first, last) = across(&layout, line.rect());
                (first + last) / 2.0 / EM
            });
            let centers: Vec<f32> = centers.collect();
            [centers[1] - centers[0], centers[2] - centers[1]]
        };
        // The line takes the places that the rows need.
        assert_near(&distances(note(&small)), &[2.0, 2.0]);

        // The places of a line with more annotations than fit between two lines.
        let span = ParagraphFormat::new().with_line_span(1);
        let annotated = annotated.clone().with_emphasis(Emphasis::Standard);
        let next = |decoration: &Decoration| {
            let first = Paragraph::from("山").decorated("甲", decoration.clone());
            let first = first
                .decorated("乙", small.clone())
                .with_format(span.clone());
            let layout = layout_of(vec![first.into(), body().into()]);
            let band = layout.metrics().annotation_band;
            (across(&layout, layout.line(1).expect("a line").rect()).0 - band) / EM
        };
        assert_near(&[next(&small), next(&annotated)], &[2.0, 3.0]);
    }

    let underlined = small.with_underline(Underline::Solid);
    let paragraph = Paragraph::from("山").decorated("甲乙", underlined);
    let size = Size {
        width: EM,
        height: 77.5,
    };
    // The places after the line have room for the image, but not without the underline.
    let image = Image::new("image", Some(size));
    let document = Document::from_iter([paragraph.into(), image.into()]);
    let frame = Frame::grid(HorizontalTb, 9, 9);
    let layout = Layout::new(&document, serif(), &options, frame).expect("a layout");
    let image = layout.images().next().expect("an image").rect;
    let lines = layout.shapes().map(|shape| shape.rect.bottom);
    let last = lines.fold(0.0, f32::max);
    assert!(last > 0.0 && last <= image.top + 0.01, "{last} {image:?}");
}

#[test]
fn a_mark_in_a_row_is_not_in_the_other_one() {
    for mode in MODES {
        for text in ["1", ""] {
            let paragraph = Paragraph::from("山").warichu("甲乙丙丁").note_mark(text, 0);
            let layout = lines_of(paragraph.warichu("戊").text("川"), mode, 9);
            assert_parts(&layout, &[(0, "山"), (0, "甲乙丙"), (0, "丁戊"), (0, "川")]);
            let marks: Vec<_> = layout.note_marks().collect();
            assert_eq!(marks.len(), 1);
            let row = across(
                &layout,
                layout.rects(PositionRange::new(at(12), at(15)))[0].rect,
            );
            assert_eq!(across(&layout, marks[0].rect), row);
            if text.is_empty() {
                continue;
            }
            let on_mark = center(marks[0].rect);
            let distance = row.1 - row.0;
            let above = match mode {
                HorizontalTb => Point {
                    y: on_mark.y - distance,
                    ..on_mark
                },
                VerticalRl => Point {
                    x: on_mark.x + distance,
                    ..on_mark
                },
            };
            let note_at = |point| layout.hit_test(0, point).expect("a hit").note_of_mark;
            assert_eq!([note_at(on_mark), note_at(above)], [Some(0), None]);
        }
    }
}

#[test]
fn a_caret_at_an_end_of_a_line_is_in_the_row_there() {
    for mode in MODES {
        let layout = lines_of(Paragraph::new().warichu("甲乙丙"), mode, 9);
        let sides = |caret: Rect| {
            let (first, last) = across(&layout, caret);
            let line = across(&layout, layout.line(0).expect("a line").rect());
            let center = (line.0 + line.1) / 2.0;
            [first, last].map(|side| (side - center) / EM)
        };
        let first = layout.caret(at(0)).expect("a caret").rect;
        assert_near(&sides(first), &[-SMALL, 0.0]);
        let last = layout.caret(at("甲乙丙".len())).expect("a caret").rect;
        assert_near(&sides(last), &[0.0, SMALL]);
        assert_near(&[along(last, mode).0 / EM], &[SMALL]);

        // The position in a note without text is at its mark.
        let paragraph = Paragraph::from("山").warichu("甲乙丙丁").note_mark("1", 0);
        let mut document = Document::from_iter([paragraph.warichu("戊").into()]);
        document.push_note(koton::Note::default());
        let layout = Layout::new(&document, serif(), &options(), Frame::grid(mode, 9, 9));
        let layout = layout.expect("a layout");
        let caret = layout
            .caret(TextPosition::in_note(0, 0, 0))
            .expect("a caret");
        let mark = layout.note_marks().next().expect("a mark").rect;
        assert_eq!(across(&layout, caret.rect), across(&layout, mark));
    }
}

#[test]
fn random_notes_keep_all_characters_in_their_rows() {
    let mut random = Random::new(71);
    let (mut rows, mut divided) = (0, 0);
    for _ in 0..400 {
        let options = random.options();
        let document = random.document_with_warichu(options.font_size());
        for frame in random.frames(options.font_size()) {
            let layout = Layout::new(&document, serif(), &options, frame).expect("a layout");
            let counts = assert_rows(&layout, &options);
            rows += counts.0;
            divided += counts.1;
        }
    }
    assert!(rows > 3000 && divided > 500, "{rows} {divided}");
}

/// Checks the places of the characters of notes. Returns the number of the lines with a second row, and
/// of the notes that are on more than one line.
fn assert_rows(layout: &Layout, options: &LayoutOptions) -> (usize, usize) {
    let mode = layout.frame().writing_mode();
    let tolerance = 0.01 * options.font_size();
    for line in layout.lines() {
        // A selection of the line has no gap along it.
        let rects = layout.rects(line.range());
        let mut sides: Vec<_> = rects.iter().map(|rect| along(rect.rect, mode)).collect();
        sides.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut end = sides.first().map_or(0.0, |first| first.0);
        for (start, next_end) in sides {
            assert!(start <= end + tolerance / 10.0, "{start} {end} {rects:?}");
            end = end.max(next_end);
        }
    }
    let mut counts = (0, 0);
    for (block, content) in layout.document().blocks().iter().enumerate() {
        let Block::Paragraph(paragraph) = content else {
            continue;
        };
        for run in paragraph.runs() {
            if !run.decoration.is_warichu || run.bytes.is_empty() {
                continue;
            }
            let position = |offset| TextPosition::new(block, offset);
            let range = PositionRange::new(position(run.bytes.start), position(run.bytes.end));
            let rects = layout.rects(range);
            for pair in rects.windows(2) {
                let (first, second) = (&pair[0], &pair[1]);
                assert!(first.line <= second.line, "{paragraph:?}");
                if first.line < second.line {
                    counts.1 += 1;
                    continue;
                }
                let (first_along, second_along) =
                    (along(first.rect, mode), along(second.rect, mode));
                let (first, second) = (across(layout, first.rect), across(layout, second.rect));
                // The parts of a line follow each other, or are beside each other.
                let follows = first_along.1 <= second_along.0 + tolerance;
                let is_below = first.1 <= second.0 + tolerance;
                assert!(follows || is_below, "{pair:?} in {paragraph:?}");
                counts.0 += usize::from(is_below);
            }
        }
    }
    let bodies = layout
        .glyph_runs()
        .filter(|run| run.role() == Role::Body)
        .flat_map(|run| run.glyphs().collect::<Vec<_>>());
    for glyph in bodies {
        assert!(glyph.origin().x.is_finite() && glyph.origin().y.is_finite());
    }
    counts
}

/// Returns the least box around the outline of `glyph` on the page, or `None` without an outline.
fn ink_of(glyph: &koton::Glyph<'_>, outline: &[Point]) -> Option<Rect> {
    let points = outline.iter().map(|&point| on_page(glyph, point));
    let boxes = points.map(|Point { x, y }| Rect {
        left: x,
        top: y,
        right: x,
        bottom: y,
    });
    boxes.reduce(|a, b| Rect {
        left: a.left.min(b.left),
        top: a.top.min(b.top),
        right: a.right.max(b.right),
        bottom: a.bottom.max(b.bottom),
    })
}

/// Returns a paragraph with a note of `characters`, which have annotations of any kind and any font size.
/// The numbers are the length of its longest ruby and its largest font size in ems.
fn annotated_note(random: &mut Random, characters: &[&str]) -> (Paragraph, f32, f32) {
    let (mut longest_ruby, mut largest) = (0.0_f32, SMALL);
    let has_brackets = random.one_in(2);
    let mut paragraph = Paragraph::from(&*"山".repeat(random.below(8)));
    if has_brackets {
        paragraph = paragraph.warichu("（");
    }
    for _ in 0..1 + random.below(6) {
        let mut text: String = (0..1 + random.below(5))
            .map(|_| *random.pick(characters))
            .collect();
        let mut decoration = Decoration::new().with_warichu();
        let mut ruby_length = 0;
        if random.one_in(2) {
            let count = 1 + random.below(8);
            let ruby: String = (0..count)
                .map(|_| *random.pick(&["か", "き", "しょ"]))
                .collect();
            // Half of the rubies have a part for each of two characters.
            let middle = ruby.char_indices().nth(1).map_or(0, |(middle, _)| middle);
            if random.one_in(2) && middle > 0 {
                let parts = [("山", &ruby[..middle]), ("川", &ruby[middle..])];
                text = "山川".to_owned();
                decoration = decoration.with_ruby_parts(parts);
            } else {
                decoration = decoration.with_ruby(&ruby);
            }
            ruby_length = ruby.chars().count();
        }
        if random.one_in(3) {
            let marks = [
                Emphasis::Standard,
                Emphasis::Sesame,
                Emphasis::BlackCircle,
                Emphasis::Bullseye,
            ];
            decoration = decoration.with_emphasis(*random.pick(&marks));
        }
        if random.one_in(3) {
            decoration = decoration.with_underline(Underline::Solid);
        }
        if random.one_in(6) {
            decoration = decoration.with_scale(*random.pick(&[0.5, 0.8, 1.2, 1.5, 2.0]));
        }
        let size = SMALL * decoration.scale;
        largest = largest.max(size);
        longest_ruby = longest_ruby.max(ruby_length as f32 * size / 2.0);
        paragraph = paragraph.decorated(&text, decoration);
    }
    if has_brackets {
        paragraph = paragraph.warichu("）");
    }
    (paragraph.text("川川"), longest_ruby, largest)
}

#[test]
fn the_characters_and_the_annotations_of_a_note_do_not_overlap() {
    let mut random = Random::new(905);
    let (mut compared, mut in_two_rows) = (0, 0);
    let characters = ["山", "川", "字", "国", "あ", "ア", "っ", "、", "A1"];
    let with_descenders = [&characters[..], &["g", "j", "p", "y", "Q"]].concat();
    for index in 0..1500 {
        // The rows have no space between them for the parts of Latin letters outside their em.
        let (characters, descender) = match index % 3 {
            0 => (&with_descenders[..], 0.15),
            _ => (&characters[..], 0.0),
        };
        let (paragraph, longest_ruby, largest) = annotated_note(&mut random, characters);
        let tolerance = (0.005 + descender * largest) * EM;
        for mode in MODES {
            let length = 3 + random.below(37) as u32;
            // The characters of a ruby that is longer than a line with the brackets of the note overlap.
            if longest_ruby + 2.0 * SMALL > length as f32 {
                continue;
            }
            let layout = lines_of(paragraph.clone(), mode, length);
            let mut inks: Vec<(usize, Role, Rect)> = layout
                .shapes()
                .map(|shape| (shape.line, shape.role, shape.rect))
                .collect();
            for run in layout.glyph_runs() {
                let outlines = outlines_of(&run);
                for line in run.lines() {
                    let of_line = outlines[run.glyphs_of_line(line)].iter();
                    let boxes = of_line.filter_map(|(glyph, outline)| ink_of(glyph, outline));
                    inks.extend(boxes.map(|ink| (line, run.role(), ink)));
                }
            }
            for (index, first) in inks.iter().enumerate() {
                for second in &inks[index + 1..] {
                    if first.0 != second.0 {
                        continue;
                    }
                    let (a, b) = (first.2, second.2);
                    let width = a.right.min(b.right) - a.left.max(b.left);
                    let height = a.bottom.min(b.bottom) - a.top.max(b.top);
                    assert!(
                        width.min(height) < tolerance,
                        "{first:?} {second:?} in {paragraph:?} {mode:?} {length}"
                    );
                    compared += 1;
                }
            }
            in_two_rows += layout
                .lines()
                .filter(|line| has_two_rows(&layout, *line))
                .count();
        }
    }
    assert!(
        compared > 500_000 && in_two_rows > 2000,
        "{compared} {in_two_rows}"
    );
}

/// Returns whether a part of `line` is beside another one.
fn has_two_rows(layout: &Layout, line: koton::Line<'_>) -> bool {
    let rects = layout.rects(line.range());
    let sides = rects.iter().map(|rect| across(layout, rect.rect));
    let sides: Vec<_> = sides.collect();
    let is_beside = |side: &(f32, f32)| sides.iter().any(|other| side.1 <= other.0 + 0.01);
    sides.iter().any(is_beside)
}

#[test]
fn a_line_ends_before_a_note_whose_ruby_is_longer_than_its_rows() {
    let note = |body: usize, base: &str, ruby: &str| {
        let decoration = Decoration::new().with_warichu().with_ruby(ruby);
        let paragraph = Paragraph::from(&*"山".repeat(body)).warichu("（");
        let paragraph = paragraph.decorated(base, decoration);
        paragraph.warichu("川川川川川川川川川川）").text("川")
    };
    for mode in MODES {
        for (base, ruby) in [("躊躇", "ちゅうちょ"), ("国", "うけたまわ")] {
            // The ruby is 1.5 ems long. A row has 1.4 ems after 18 characters and the bracket, and 2.4 ems
            // after 17.
            let first_line = |body: usize| {
                let layout = lines_of(note(body, base, ruby), mode, 20);
                layout.line(0).expect("a line").range().end().offset / "山".len()
            };
            assert_eq!(first_line(18), 18, "{base} in {mode:?}");
            assert!(first_line(17) > 18, "{base} in {mode:?}");

            // The characters of the ruby keep their distances in both places.
            for body in [17, 18] {
                let layout = lines_of(note(body, base, ruby), mode, 20);
                let runs = layout.glyph_runs().filter(|run| run.role() == Role::Ruby);
                let starts: Vec<f32> = runs
                    .flat_map(|run| run.glyphs().collect::<Vec<_>>())
                    .map(|glyph| match mode {
                        HorizontalTb => glyph.origin().x / EM,
                        VerticalRl => glyph.origin().y / EM,
                    })
                    .collect();
                assert_eq!(starts.len(), ruby.chars().count());
                let steps = starts.windows(2).map(|pair| pair[1] - pair[0]);
                assert!(
                    steps.clone().all(|step| is_near(step, SMALL / 2.0)),
                    "{starts:?}"
                );
            }
        }
    }
    // A line that starts with the note has no place to end before it.
    for mode in MODES {
        let layout = lines_of(note(0, "国", "うけたまわ"), mode, 2);
        assert!(layout.line(0).expect("a line").range().end().offset > "（".len());
    }
}
