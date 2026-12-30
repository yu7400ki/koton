//! The marks that refer to notes. Lengths are in ems. A `1` is 0.55 of its font size wide.

use koton::{
    Block, Decoration, Document, Emphasis, FontSet, Frame, GlyphOrientation, GlyphRun, Layout,
    Paragraph, Point, PositionRange, Role, TextPosition, Underline, WritingMode,
};

use crate::fixtures::{minimal_font, serif};
use crate::random::Random;
use crate::support::*;

/// The width of the mark `1` beside a character of the body.
fn width_of_one(mode: WritingMode) -> f32 {
    match mode {
        WritingMode::HorizontalTb => 0.33,
        WritingMode::VerticalRl => 0.75,
    }
}

/// Lays `paragraph` out in lines of `length` characters.
fn lines_of(paragraph: &Paragraph, mode: WritingMode, length: u32) -> Layout {
    lay_out([paragraph.clone()], Frame::grid(mode, length, 9))
}

/// Returns the sides of the characters at `offset` along their line. Each of them has 3 bytes.
fn sides_of(layout: &Layout, offset: usize) -> (f32, f32) {
    let range = PositionRange::new(
        TextPosition::new(0, offset),
        TextPosition::new(0, offset + 3),
    );
    let (start, end) = along(layout.rects(range)[0].rect, layout.frame().writing_mode());
    (start / EM, end / EM)
}

/// Returns the line of each mark and its sides along it.
fn marks_of(layout: &Layout) -> Vec<(usize, f32, f32)> {
    let mode = layout.frame().writing_mode();
    let marks = layout.note_marks().map(|mark| {
        let (start, end) = along(mark.rect, mode);
        (mark.line, start / EM, end / EM)
    });
    marks.collect()
}

fn runs_of(layout: &Layout, role: Role) -> Vec<GlyphRun<'_>> {
    layout
        .glyph_runs()
        .filter(|run| run.role() == role)
        .collect()
}

#[track_caller]
fn assert_marks(layout: &Layout, expected: &[(usize, f32, f32)]) {
    let marks = marks_of(layout);
    let is_equal = |(a, b): (&(usize, f32, f32), &(usize, f32, f32))| {
        a.0 == b.0 && is_near(a.1, b.1) && is_near(a.2, b.2)
    };
    assert!(
        marks.len() == expected.len() && marks.iter().zip(expected).all(is_equal),
        "{marks:?} are not {expected:?}"
    );
}

#[test]
fn a_mark_is_a_small_character_beside_the_annotations() {
    for scale_of_base in [1.0, 2.0] {
        let paragraph = Paragraph::new()
            .decorated("山", scale(scale_of_base))
            .note_mark("注", 0)
            .text("川");
        let horizontal = lines_of(&paragraph, WritingMode::HorizontalTb, 9);
        let [body, mark] = [Role::Body, Role::NoteMark].map(|role| runs_of(&horizontal, role));
        let glyphs = [&body[0], &mark[0]].map(|run| run.glyphs().next().expect("a glyph"));
        assert!(is_near(mark[0].size(), 0.6 * scale_of_base * EM));
        assert_eq!(glyphs[1].text(), Some("注"));
        // The boxes of the characters start 0.88 above the baseline.
        let tops = [0, 1].map(|index| {
            let run = [&body[0], &mark[0]][index];
            glyphs[index].origin().y - 0.88 * run.size()
        });
        assert!(is_near(tops[0], tops[1]), "{tops:?}");

        let vertical = lines_of(&paragraph, WritingMode::VerticalRl, 9);
        let [body, mark] = [Role::Body, Role::NoteMark].map(|role| runs_of(&vertical, role));
        assert!(is_near(mark[0].size(), 0.75 * scale_of_base * EM));
        let rights = [&body[0], &mark[0]]
            .map(|run| run.glyphs().next().expect("a glyph").origin().x + run.size());
        assert!(is_near(rights[0], rights[1]), "{rights:?}");
    }
}

#[test]
fn the_glyphs_of_a_mark_have_its_characters() {
    for mode in MODES {
        for dash in ["—", "――", "─"] {
            let paragraph = Paragraph::from("山")
                .note_mark("注", 0)
                .text("川")
                .note_mark("山", 0)
                .text("\n川")
                .note_mark(dash, 0);
            let layout = lines_of(&paragraph, mode, 9);
            let runs = runs_of(&layout, Role::NoteMark);
            let glyphs = runs.iter().flat_map(|run| run.glyphs());
            let texts: Vec<_> = glyphs.filter_map(|glyph| glyph.text()).collect();
            assert_eq!(texts.concat(), format!("注山{dash}"), "{mode:?}");
        }
    }
}

#[test]
fn a_mark_after_text_without_characters_has_the_size_of_those_after_it() {
    for mode in MODES {
        let sizes = [Paragraph::new(), Paragraph::new().decorated("", scale(2.0))].map(|start| {
            let paragraph = start.note_mark("1", 0).text("山");
            let layout = lines_of(&paragraph, mode, 9);
            runs_of(&layout, Role::NoteMark)[0].size()
        });
        assert_eq!(sizes[0], sizes[1]);
    }
}

#[test]
fn a_mark_within_a_line_end_is_before_it() {
    let within = Paragraph::from("山\r").note_mark("1", 0).text("\n川");
    let before = Paragraph::from("山").note_mark("1", 0).text("\r\n川");
    for mode in MODES {
        let layouts = [&within, &before].map(|paragraph| lines_of(paragraph, mode, 9));
        assert_eq!(marks_of(&layouts[0]), marks_of(&layouts[1]));
        for offset in [0, 3, 4, 5, 8] {
            let carets = layouts.each_ref().map(|layout| {
                let caret = layout.caret(TextPosition::new(0, offset));
                format!("{caret:?}")
            });
            assert_eq!(carets[0], carets[1], "{offset}");
        }
    }
}

#[test]
fn a_character_of_a_mark_without_a_glyph_is_missing_at_the_mark() {
    let paragraph = Paragraph::from("山")
        .note_mark("1\u{FDD0}", 0)
        .text("\n川川")
        .note_mark("\u{FDD0}", 0);
    let layout = lines_of(&paragraph, WritingMode::HorizontalTb, 9);
    let missing = layout.missing_characters().iter();
    let missing: Vec<_> = missing.map(|m| (m.character, m.position)).collect();
    let at = |offset| ('\u{FDD0}', TextPosition::new(0, offset));
    assert_eq!(missing, [at(3), at(10)]);
}

#[test]
fn the_space_after_a_mark_does_not_depend_on_its_characters() {
    // The punctuation of the marks is half as wide as that of the body.
    let fonts = FontSet::new(minimal_font("narrow-punctuation.ttf")).with_named("wide", serif());
    let wide = Decoration::new().with_font("wide");
    for mode in MODES {
        for next in ["「", "・", "山"] {
            let space_after = |mark: &str| {
                let paragraph = Paragraph::from("山")
                    .note_mark(mark, 0)
                    .decorated(next, wide.clone());
                let document = Document::from_iter([paragraph.into()]);
                let layout = Layout::new(&document, &fonts, &options(), Frame::grid(mode, 20, 9));
                let layout = layout.expect("a layout");
                sides_of(&layout, 3).0 - marks_of(&layout)[0].2
            };
            let expected = space_after("山");
            for mark in ["」", "。", "・", "「"] {
                let space = space_after(mark);
                assert!(
                    is_near(space, expected),
                    "{space} from {mark} to {next} is not {expected} in {mode:?}"
                );
            }
        }
    }
}

#[test]
fn a_mark_has_the_size_of_the_character_before_it() {
    let large = || scale(2.0);
    for mode in MODES {
        let one = width_of_one(mode);
        // The first mark has no character before it.
        let paragraph = Paragraph::new()
            .note_mark("1", 0)
            .decorated("山", large())
            .note_mark("1", 0)
            .text("川")
            .note_mark("1", 0);
        let layout = lines_of(&paragraph, mode, 9);
        let after_large = 2.0 * one + 2.0;
        let last = after_large + 2.0 * one + 1.0;
        assert_marks(
            &layout,
            &[
                (0, 0.0, 2.0 * one),
                (0, after_large, after_large + 2.0 * one),
                (0, last, last + one),
            ],
        );
    }
}

#[test]
fn the_spaces_of_a_mark_do_not_depend_on_the_character_before_it() {
    for mode in MODES {
        let one = width_of_one(mode);
        for before in ["山", "、", "」", "「", "・", "　"] {
            for (after, space) in [
                ("川", 0.0),
                ("「", 0.5),
                ("・", 0.25),
                ("、", 0.0),
                ("　", 0.0),
            ] {
                let paragraph = Paragraph::from(before)
                    .note_mark("1", 0)
                    .text(after)
                    .text("山");
                let layout = lines_of(&paragraph, mode, 9);
                let (_, end) = sides_of(&layout, 0);
                let width = if "、」「".contains(before) {
                    0.5
                } else {
                    1.0
                };
                let width = if before == "・" { 0.5 } else { width };
                assert!(is_near(end, width), "{mode:?} {before} {after}: {end}");
                assert_marks(&layout, &[(0, end, end + one)]);
                let start = sides_of(&layout, before.len()).0;
                let space_after = start - end - one;
                assert!(
                    is_near(space_after, space),
                    "{mode:?} {before} {after}: {space_after}"
                );
            }
        }
    }
}

#[test]
fn a_space_separates_two_marks() {
    for (mode, size) in MODES.into_iter().zip([0.6, 0.75]) {
        let one = width_of_one(mode);
        let paragraph = Paragraph::from("山")
            .note_mark("1", 0)
            .note_mark("1", 1)
            .text("川");
        let second = 1.0 + one + size / 4.0;
        assert_marks(
            &lines_of(&paragraph, mode, 9),
            &[(0, 1.0, 1.0 + one), (0, second, second + one)],
        );
        // The brackets of a mark are half as wide as other characters.
        let paragraph = Paragraph::from("山").note_mark("（注）", 0);
        assert_marks(
            &lines_of(&paragraph, mode, 9),
            &[(0, 1.0, 1.0 + 2.0 * size)],
        );
    }
}

#[test]
fn the_digits_of_a_mark_stand_like_those_of_a_word() {
    let positions = |paragraph: Paragraph| -> Vec<(f32, f32)> {
        let layout = lines_of(&paragraph, WritingMode::VerticalRl, 9);
        let runs = runs_of(&layout, Role::NoteMark);
        let glyphs = runs.iter().flat_map(GlyphRun::glyphs);
        let origins = glyphs.map(|glyph| (glyph.origin().x, glyph.origin().y));
        origins.collect()
    };
    // Two digits are side by side.
    let two = positions(Paragraph::from("山").note_mark("12", 0));
    assert!(two[0].0 < two[1].0 && two[0].1 == two[1].1, "{two:?}");
    // The digits of the text do not belong to the word.
    let beside_digits = positions(Paragraph::from("12").note_mark("2", 0).text("月"));
    let alone = positions(Paragraph::from("山").note_mark("2", 0).text("川"));
    assert_eq!(beside_digits, alone);
}

#[test]
fn a_line_ends_after_a_mark_where_it_can_end_without_it() {
    let starts = |paragraph: &Paragraph, mode: WritingMode| -> Vec<usize> {
        let layout = lines_of(paragraph, mode, 4);
        let starts = layout.lines().map(|line| line.range().start().offset);
        starts.collect()
    };
    for mode in MODES {
        // The mark takes the character before it to the next line.
        let paragraph = Paragraph::from("山川山川").note_mark("1", 0).text("山");
        assert_eq!(starts(&paragraph, mode), [0, 9], "{mode:?}");
        // The next line starts after the mark.
        let paragraph = Paragraph::from("山川山").note_mark("1", 0).text("山川山川");
        assert_eq!(starts(&paragraph, mode), [0, 9], "{mode:?}");
        // The next character does not start a line, and does not leave the character before the mark.
        let paragraph = Paragraph::from("山川山")
            .note_mark("注注", 0)
            .text("、川山川");
        assert_eq!(starts(&paragraph, mode)[..2], [0, 6], "{mode:?}");
        // A letter of a word does not start a line.
        let paragraph = Paragraph::from("山山ab").note_mark("1", 0).text("cde");
        assert_eq!(starts(&paragraph, mode), [0, 6], "{mode:?}");
        // The mark after a line end starts the line.
        let paragraph = Paragraph::from("山\n").note_mark("1", 0).text("川");
        assert_eq!(starts(&paragraph, mode), [0, 4], "{mode:?}");
        let layout = lines_of(&paragraph, mode, 4);
        assert_marks(&layout, &[(1, 0.0, width_of_one(mode))]);
        let paragraph = Paragraph::from("山").note_mark("1", 0).text("\n川");
        let layout = lines_of(&paragraph, mode, 4);
        assert_marks(&layout, &[(0, 1.0, 1.0 + width_of_one(mode))]);
    }
    let paragraph = Paragraph::from("山ＡＢ").note_mark("1", 0).text("Ｃ");
    assert_eq!(starts(&paragraph, WritingMode::HorizontalTb), [0, 3]);
}

#[test]
fn a_line_without_a_place_to_end_divides_a_word_before_it_ends_beside_a_mark() {
    for mode in MODES {
        let starts = |paragraph: &Paragraph, length: u32| -> Vec<usize> {
            let layout = lines_of(paragraph, mode, length);
            let starts = layout.lines().map(|line| line.range().start().offset);
            starts.collect()
        };
        // An opening bracket does not end a line.
        let paragraph = Paragraph::new().ruby("山川「", "さん");
        let paragraph = paragraph.note_mark("1", 0).text("山");
        assert_eq!(starts(&paragraph, 3), [0, 6], "{mode:?}");
        // A mark at the start of the text stays with the character after it.
        let paragraph = Paragraph::new().note_mark("注", 0).ruby("山川", "さん");
        assert_eq!(starts(&paragraph, 2), [0, 3], "{mode:?}");
    }
    // A closing bracket does not start a line, so the mark is divided.
    let paragraph = Paragraph::new().note_mark("注注注", 0).text("」山");
    let layout = lines_of(&paragraph, WritingMode::HorizontalTb, 2);
    assert_marks(&layout, &[(0, 0.0, 1.2), (1, 0.0, 0.6)]);
}

#[test]
fn a_mark_without_text_has_a_line() {
    for mode in MODES {
        let paragraph = Paragraph::new().note_mark("1", 0);
        let layout = lines_of(&paragraph, mode, 4);
        assert_marks(&layout, &[(0, 0.0, width_of_one(mode))]);
        assert_eq!(runs_of(&layout, Role::NoteMark).len(), 1);
    }
}

#[test]
fn a_mark_that_no_line_holds_is_divided() {
    for mode in MODES {
        let paragraph = Paragraph::from("山")
            .note_mark("注注注注注注注注", 3)
            .text("川");
        let layout = lines_of(&paragraph, mode, 3);
        let marks: Vec<_> = layout.note_marks().collect();
        assert!(marks.len() > 1);
        for mark in &marks {
            assert_eq!(
                (mark.mark.note, mark.position),
                (3, TextPosition::new(0, 3))
            );
            let (_, end) = along(mark.rect, mode);
            assert!(end <= 3.01 * EM, "{end}");
        }
        let runs = runs_of(&layout, Role::NoteMark);
        assert_eq!(runs[0].glyphs().len(), 8);
        // The text after the mark has the last line.
        assert_eq!(
            layout.line_of(TextPosition::new(0, 3)),
            Some(layout.line_count() - 1)
        );
    }
}

#[test]
fn the_spaces_before_a_mark_do_not_change_with_the_line() {
    for mode in MODES {
        let paragraph = Paragraph::from("山川")
            .note_mark("1", 0)
            .note_mark("1", 0)
            .text("山川山川山川山川山");
        // The space of a part of a character is left on the first line.
        let layout = lines_of(&paragraph, mode, 7);
        let one = width_of_one(mode);
        let end = sides_of(&layout, 3).1;
        let marks = marks_of(&layout);
        assert!(is_near(marks[0].1, end), "{marks:?}");
        let size = one
            / if mode == WritingMode::HorizontalTb {
                0.55
            } else {
                1.0
            };
        assert!(is_near(marks[1].1 - marks[0].2, size / 4.0), "{marks:?}");
        let first_end = layout.line(0).expect("a line").rect();
        assert!(is_near(along(first_end, mode).1 / EM, 7.0));
        assert!(sides_of(&layout, 6).0 > marks[1].2 + 0.01);
    }
}

#[test]
fn annotations_do_not_reach_a_mark() {
    for mode in MODES {
        // The ruby is one character longer than its base.
        let ruby = |paragraph: Paragraph| paragraph.ruby("山", "かきかき");
        let marked = ruby(Paragraph::from("か").note_mark("1", 0))
            .note_mark("1", 0)
            .text("か");
        let layout = lines_of(&marked, mode, 9);
        let marks = marks_of(&layout);
        let start = sides_of(&layout, 3).0;
        assert!(is_near(start - marks[0].2, 0.5), "{marks:?} {start}");
        assert!(is_near(marks[1].1 - start, 1.5), "{marks:?} {start}");

        let decoration = Decoration::new()
            .with_emphasis(Emphasis::Standard)
            .with_underline(Underline::Solid);
        let marked = Paragraph::new()
            .decorated("山", decoration.clone())
            .note_mark("注", 0)
            .decorated("川", decoration);
        let layout = lines_of(&marked, mode, 9);
        let glyph_count = |role| -> usize {
            let runs = runs_of(&layout, role);
            runs.iter().map(|run| run.glyphs().len()).sum()
        };
        let dots = layout.shapes().filter(|shape| shape.role == Role::Emphasis);
        assert_eq!(glyph_count(Role::Emphasis) + dots.count(), 2);
        let lines = layout
            .shapes()
            .filter(|shape| shape.role == Role::Underline);
        assert_eq!(lines.count(), 2);
    }
}

#[test]
fn a_point_on_a_mark_is_beside_the_characters() {
    for mode in MODES {
        let paragraph = Paragraph::from("山").note_mark("1", 7).text("川");
        let layout = lines_of(&paragraph, mode, 9);
        let line = layout.line(0).expect("a line").rect();
        let (start, end) = across(&layout, line);
        let at_point = |along: f32, across: f32| {
            let (x, y) = match mode {
                WritingMode::HorizontalTb => (along * EM, across),
                WritingMode::VerticalRl => (layout.page_size().width - across, along * EM),
            };
            layout.hit_test(0, Point { x, y }).expect("a hit")
        };
        let at = |along: f32| at_point(along, (start + end) / 2.0);
        let one = width_of_one(mode);
        let hit = at(1.0 + one / 2.0);
        assert_eq!(hit.note_of_mark, Some(7));
        assert!(hit.is_inside);
        assert_eq!(hit.position, TextPosition::new(0, 3));
        let character = |start| {
            PositionRange::new(TextPosition::new(0, start), TextPosition::new(0, start + 3))
        };
        assert_eq!(hit.character, character(0));
        assert_eq!(at(0.5).note_of_mark, None);
        assert_eq!(at(0.5).character, character(0));
        assert_eq!(at(1.5 + one).note_of_mark, None);
        assert_eq!(at(1.5 + one).character, character(3));
        let outside = at_point(1.0 + one / 2.0, end + EM);
        assert_eq!((outside.note_of_mark, outside.is_inside), (None, false));

        // The mark is not a part of the characters beside it.
        let (first, second) = (sides_of(&layout, 0), sides_of(&layout, 3));
        assert!(is_near(first.1, 1.0) && is_near(second.0, 1.0 + one));
        let whole = PositionRange::new(TextPosition::new(0, 0), TextPosition::new(0, 6));
        let rects = layout.rects(whole);
        assert_eq!(rects.len(), 1);
        assert_eq!(rects[0].rect, line);
    }
}

/// Returns `document` with the marks that `mark` appends before each run.
fn marked(document: &Document, mut mark: impl FnMut(Paragraph) -> Paragraph) -> Document {
    let blocks = document.blocks().iter().map(|block| match block {
        Block::Paragraph(paragraph) => with_decorations(paragraph, |copy, text, decoration| {
            mark(copy).decorated(text, decoration)
        })
        .into(),
        other => other.clone(),
    });
    Document::from_iter(blocks)
}

#[test]
fn the_line_ends_of_a_mark_are_left_out() {
    for mode in MODES {
        let drawn = |text: &str| -> Vec<_> {
            let layout = lines_of(&Paragraph::from("山").note_mark(text, 0), mode, 9);
            assert!(layout.missing_characters().is_empty());
            let runs = runs_of(&layout, Role::NoteMark);
            let glyphs = runs.iter().flat_map(GlyphRun::glyphs);
            let glyphs = glyphs.map(|glyph| (glyph.id(), glyph.origin()));
            glyphs.collect()
        };
        assert_eq!(drawn("\n1\r\n2\r"), drawn("12"));
    }
}

#[test]
fn a_mark_without_characters_does_not_divide_a_word() {
    let layout = |mark: &str| {
        let paragraph = Paragraph::from("山1").note_mark(mark, 0).text("2山");
        lines_of(&paragraph, WritingMode::VerticalRl, 9)
    };
    let orientations = |mark: &str| -> Vec<_> {
        let layout = layout(mark);
        let runs = runs_of(&layout, Role::Body);
        runs.iter().map(GlyphRun::orientation).collect()
    };
    // Two digits are upright side by side.
    assert_eq!(orientations(""), [GlyphOrientation::Upright]);
    assert_eq!(orientations("a").len(), 2);
}

#[test]
fn a_mark_without_characters_is_after_the_character_before_it() {
    for mode in MODES {
        let paragraph = Paragraph::from("山").note_mark("", 0).text("川");
        let paragraph = paragraph.note_mark("", 1).text("山").note_mark("", 2);
        let paragraph = paragraph.note_mark("1", 3);
        let layout = lines_of(&paragraph, mode, 2);
        let of_one = (1, 1.0, 1.0 + width_of_one(mode));
        assert_marks(
            &layout,
            &[(0, 1.0, 1.0), (0, 2.0, 2.0), (1, 1.0, 1.0), of_one],
        );
    }
}

#[test]
fn a_mark_without_characters_has_no_point() {
    let paragraph = Paragraph::from("山").note_mark("", 0).text("川");
    let layout = lines_of(&paragraph, WritingMode::HorizontalTb, 9);
    let mark = layout.note_marks().next().expect("a mark").rect;
    let point = Point {
        x: mark.left,
        y: (mark.top + mark.bottom) / 2.0,
    };
    let hit = layout.hit_test(0, point).expect("a hit");
    assert_eq!((hit.note_of_mark, hit.is_inside), (None, true));
}

#[test]
fn a_mark_does_not_turn_the_characters_of_a_word() {
    let orientations = |paragraph: Paragraph| -> Vec<_> {
        let layout = lines_of(&paragraph, WritingMode::VerticalRl, 20);
        let runs = runs_of(&layout, Role::Body);
        let glyphs = runs.iter().flat_map(|run| {
            let orientation = run.orientation();
            run.glyphs()
                .map(move |glyph| (glyph.text().map(str::to_owned), orientation))
        });
        glyphs.collect()
    };
    let paragraphs = |before: &str, after: &str| {
        let before = Paragraph::from("山").text(before);
        let marked = before.clone().note_mark("1", 0).text(after).text("川");
        let whole = before.clone().text(after).text("川");
        let emphasis = Decoration::new().with_emphasis(Emphasis::Standard);
        let decorated = before.decorated(after, emphasis).text("川");
        [marked, whole, decorated].map(orientations)
    };
    for (word, is_upright) in [
        ("123", true),
        ("OECD", true),
        ("ABCDEFGH", false),
        ("word", false),
        ("12345", false),
        ("A1", false),
        ("a-b", false),
    ] {
        for index in 1..word.len() {
            let (before, after) = word.split_at(index);
            let [marked, whole, decorated] = paragraphs(before, after);
            assert_eq!(marked, whole, "{before}, {after}");
            assert_eq!(marked, decorated, "{before}, {after}");
            for (text, orientation) in marked {
                if text.is_some_and(|text| text.is_ascii()) {
                    let stands = orientation == GlyphOrientation::Upright;
                    assert_eq!(stands, is_upright, "{before}, {after}");
                }
            }
        }
    }
    // Characters that share one em do not when something is between them.
    for (before, after) in [("1", "2"), ("!", "?"), ("10!", "!")] {
        let [marked, whole, decorated] = paragraphs(before, after);
        assert_ne!(marked, whole, "{before}, {after}");
        assert_eq!(marked, decorated, "{before}, {after}");
    }
}

#[test]
fn a_mark_without_characters_changes_nothing() {
    let mut random = Random::new(41);
    for _ in 0..200 {
        let document = random.document(EM);
        let options = random.options();
        let mut count = 0;
        let marked = marked(&document, |paragraph| {
            count += 1;
            let text = if random.one_in(2) { "" } else { "\n" };
            paragraph.note_mark(text, count - 1)
        });
        for frame in random.frames(EM) {
            let [plain, marked] = [&document, &marked]
                .map(|document| Layout::new(document, serif(), &options, frame).expect("a layout"));
            let lines = |layout: &Layout| -> Vec<_> {
                let lines = layout.lines();
                lines
                    .map(|line| (line.page(), line.range(), line.rect()))
                    .collect()
            };
            assert_eq!(lines(&plain), lines(&marked), "{document:?}");
            let marks: Vec<_> = marked.note_marks().collect();
            assert_eq!(marks.len(), count);
            for (index, mark) in marks.iter().enumerate() {
                assert_eq!(mark.mark.note, index);
                let (start, end) = along(mark.rect, frame.writing_mode());
                assert_eq!(start, end);
                let line = marked.line(mark.line).expect("a line").range();
                assert!(line.start() <= mark.position && mark.position <= line.end());
            }
        }
    }
}

#[test]
fn a_mark_is_on_the_line_of_the_character_before_it() {
    let mut random = Random::new(42);
    for _ in 0..300 {
        let paragraph = random.japanese_paragraph();
        let paragraph = with_decorations(&paragraph, |copy, text, decoration| {
            copy.decorated(text, decoration)
                .note_mark(if random.one_in(2) { "（1）" } else { "2" }, 0)
        });
        for mode in MODES {
            // The line is longer than any part that it cannot divide.
            let layout = lines_of(&paragraph, mode, 40 + random.below(20) as u32);
            assert_eq!(layout.note_marks().len(), paragraph.note_marks().len());
            for mark in layout.note_marks() {
                let line = layout.line(mark.line).expect("a line");
                let range = line.range();
                assert!(range.start() < mark.position && mark.position <= range.end());
            }
        }
    }
}
