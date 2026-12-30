//! Superscripts and subscripts. Lengths are in ems.

use koton::{
    Block, Decoration, Document, Frame, GlyphOrientation, Image, Layout, LayoutOptions, Paragraph,
    PositionRange, Role, ScriptPosition, Size, TextOrientation, TextPosition, WritingMode,
};

use crate::fixtures::{minimal_font, serif};
use crate::random::Random;
use crate::support::*;

use GlyphOrientation::{Sideways, Upright};
use ScriptPosition::{Subscript, Superscript};
use WritingMode::{HorizontalTb, VerticalRl};

/// The size of a superscript or a subscript.
const SMALL: f32 = 0.6;

fn at(offset: usize) -> TextPosition {
    TextPosition::new(0, offset)
}

/// Lays `paragraph` out in lines of `length` characters.
fn lines_of(paragraph: Paragraph, mode: WritingMode, length: u32) -> Layout {
    lay_out([paragraph], Frame::grid(mode, length, 9))
}

fn script_of(position: ScriptPosition) -> Decoration {
    Decoration::new().with_script_position(position)
}

#[derive(Debug, Clone, PartialEq)]
struct Drawn {
    text: String,
    size: f32,
    orientation: GlyphOrientation,
    x: f32,
    y: f32,
}

/// Returns the glyphs of the text in the order of the only line.
fn drawn(layout: &Layout) -> Vec<Drawn> {
    let runs = layout.glyph_runs().filter(|run| run.role() == Role::Body);
    let glyphs = runs.flat_map(|run| {
        let glyphs = run.glyphs().map(|glyph| Drawn {
            text: glyph.text().unwrap_or_default().to_owned(),
            size: run.size() / EM,
            orientation: run.orientation(),
            x: glyph.origin().x / EM,
            y: glyph.origin().y / EM,
        });
        glyphs.collect::<Vec<_>>()
    });
    let mut glyphs: Vec<_> = glyphs.collect();
    let place = |glyph: &Drawn| match layout.frame().writing_mode() {
        HorizontalTb => (glyph.x, 0.0),
        VerticalRl => (glyph.y, glyph.x),
    };
    glyphs.sort_by(|a, b| place(a).partial_cmp(&place(b)).expect("places are numbers"));
    glyphs
}

/// Returns the texts of the glyphs and how they stand.
fn orientations(paragraph: Paragraph) -> Vec<(String, GlyphOrientation)> {
    let layout = lines_of(paragraph, VerticalRl, 20);
    let glyphs = drawn(&layout).into_iter();
    glyphs
        .map(|glyph| (glyph.text, glyph.orientation))
        .collect()
}

/// Returns the sides along the line of the box of each character in the only line of `layout`.
fn boxes(layout: &Layout) -> Vec<(f32, f32)> {
    let mode = layout.frame().writing_mode();
    let Some(Block::Paragraph(paragraph)) = layout.document().blocks().first() else {
        panic!("a paragraph is expected");
    };
    assert_eq!(layout.line_count(), 1);
    let text = paragraph.as_str();
    let characters = text.char_indices().map(|(start, character)| {
        let range = PositionRange::new(at(start), at(start + character.len_utf8()));
        let (start, end) = along(layout.rects(range)[0].rect, mode);
        (start / EM, end / EM)
    });
    characters.collect()
}

/// Returns the widths of the spaces after the characters of `paragraph` except the last one. The Western
/// characters have to be on their sides in a vertical line.
fn spaces(paragraph: &Paragraph, mode: WritingMode) -> Vec<f32> {
    let boxes = boxes(&lines_of(paragraph.clone(), mode, 30));
    let widths = paragraph.runs().iter().flat_map(|run| {
        let characters = paragraph.as_str()[run.bytes.clone()].chars();
        characters.map(|character| match character {
            '」' => 0.5,
            _ => {
                let alone = Paragraph::new();
                let alone = alone.decorated(&character.to_string(), run.decoration.clone());
                let (start, end) = boxes_of_one(&lines_of(alone, HorizontalTb, 30));
                end - start
            }
        })
    });
    let spaces = boxes
        .iter()
        .zip(widths)
        .map(|((start, end), width)| end - start - width);
    spaces.take(boxes.len() - 1).collect()
}

fn boxes_of_one(layout: &Layout) -> (f32, f32) {
    boxes(layout)[0]
}

fn assert_near(actual: &[f32], expected: &[f32]) {
    assert!(
        actual.len() == expected.len() && actual.iter().zip(expected).all(|(&a, &b)| is_near(a, b)),
        "{actual:?} is not {expected:?}"
    );
}

#[test]
fn a_script_is_small_and_in_the_box_of_its_base() {
    // The boxes of the characters begin 0.88 above the baseline.
    let raised = 0.88 * (1.0 - SMALL);
    let lowered = 0.12 * (1.0 - SMALL);
    for base in ["x", "山"] {
        let paragraph = Paragraph::from(base).superscript("2").subscript("3");
        let glyphs = drawn(&lines_of(paragraph, HorizontalTb, 9));
        assert_near(
            &glyphs.iter().map(|g| g.size).collect::<Vec<_>>(),
            &[1.0, SMALL, SMALL],
        );
        let baseline = glyphs[0].y;
        assert_near(
            &[glyphs[1].y - baseline, glyphs[2].y - baseline],
            &[-raised, lowered],
        );
    }
    // The upper side of characters on their sides is the right one.
    let side = |paragraph: Paragraph| {
        let glyphs = drawn(&lines_of(paragraph, VerticalRl, 9));
        let sides = glyphs[1..].iter().map(|glyph| glyph.x - glyphs[0].x);
        (glyphs[0].orientation, sides.collect::<Vec<_>>())
    };
    let (orientation, sides) = side(Paragraph::from("x").superscript("2").subscript("3"));
    assert_eq!(orientation, Sideways);
    assert_near(&sides, &[raised, -lowered]);
    // The digits stand upright in the center of boxes at the sides.
    let digit = drawn(&lines_of(Paragraph::from("2"), VerticalRl, 9))[0].clone();
    let center = drawn(&lines_of(Paragraph::from("山"), VerticalRl, 9))[0].x + 0.5;
    let of_script = |position| {
        let script = Decoration::new().with_script_position(position);
        let (orientation, sides) = side(Paragraph::from("山").decorated("2", script));
        assert_eq!(orientation, Upright);
        sides[0]
    };
    let sides = [Superscript, Subscript].map(of_script);
    let half_width = SMALL * (center - digit.x);
    let sides: Vec<_> = sides.iter().map(|side| side - 0.5 + half_width).collect();
    let distance = (1.0 - SMALL) / 2.0;
    assert_near(&sides, &[distance, -distance]);
}

#[test]
fn a_script_has_the_size_and_the_side_of_its_own_run() {
    let large = |position| scale(2.0).with_script_position(position);
    let paragraph = Paragraph::from("山").decorated("x", scale(2.0));
    let paragraph = paragraph
        .decorated("2", large(Superscript))
        .decorated("3", large(Subscript));
    let layout = lines_of(paragraph, HorizontalTb, 9);
    let glyphs = drawn(&layout);
    assert_near(
        &[glyphs[2].size, glyphs[3].size],
        &[2.0 * SMALL, 2.0 * SMALL],
    );
    let distances = [glyphs[2].y - glyphs[1].y, glyphs[3].y - glyphs[1].y];
    assert_near(&distances, &[-2.0 * 0.352, 2.0 * 0.048]);
}

#[test]
fn a_script_is_at_the_side_of_a_large_base() {
    for (position, distance) in [(Superscript, -0.88), (Subscript, 0.12)] {
        let script = Decoration::new().with_script_position(position);
        let paragraph = Paragraph::from("山").decorated("川", scale(2.0));
        let glyphs = drawn(&lines_of(
            paragraph.decorated("森", script),
            HorizontalTb,
            9,
        ));
        assert_near(
            &[glyphs[2].size, glyphs[2].y - glyphs[1].y],
            &[SMALL, distance * (2.0 - SMALL)],
        );
        // The base follows its script.
        let paragraph = Paragraph::new().decorated("1", script_of(position));
        let glyphs = drawn(&lines_of(
            paragraph.decorated("C", scale(2.0)),
            HorizontalTb,
            9,
        ));
        assert_near(
            &[glyphs[0].size, glyphs[0].y - glyphs[1].y],
            &[SMALL, distance * (2.0 - SMALL)],
        );
    }
}

#[test]
fn a_mark_at_the_start_has_the_size_of_the_base_after_it() {
    let script = script_of(Superscript).with_scale(0.5);
    for mode in MODES {
        let size = |paragraph: Paragraph| {
            let layout = lines_of(paragraph, mode, 9);
            let mut runs = layout.glyph_runs();
            let mark = runs.find(|run| run.role() == Role::NoteMark);
            mark.expect("a mark").size()
        };
        let mark = || Paragraph::new().note_mark("1", 0);
        let with_script = mark().decorated("14", script.clone()).text("C");
        assert_eq!(size(with_script), size(mark().text("C")));
    }
}

#[test]
fn a_dash_in_a_script_stands_like_its_other_characters() {
    for mode in MODES {
        let of = |text: &str| {
            let paragraph = Paragraph::from("山").decorated(text, script_of(Superscript));
            let layout = lines_of(paragraph, mode, 9);
            assert_eq!(layout.shapes().len(), 0);
            let script = drawn(&layout).swap_remove(1);
            (script.orientation, script.y, script.size)
        };
        let ((orientation, y, _), (_, expected, _)) = (of("――"), of("川"));
        assert_eq!(orientation, Upright);
        if mode == HorizontalTb {
            assert_near(&[y], &[expected]);
        }
    }
}

#[test]
fn a_digit_in_an_upright_word_is_in_the_center_of_its_box() {
    let upright = |mut decoration: Decoration| {
        decoration.orientation = Some(TextOrientation::Upright);
        decoration
    };
    // The distance from the right side of the box, which is that of the base.
    let distance = |paragraph: Paragraph| {
        let glyphs = drawn(&lines_of(paragraph, VerticalRl, 9));
        let digit = glyphs.last().expect("a digit");
        let ideograph = drawn(&lines_of(Paragraph::from("山"), VerticalRl, 9));
        (ideograph[0].x + 1.0 - digit.x) / digit.size
    };
    let plain = Paragraph::new().decorated("x2", upright(Decoration::new()));
    let script = Paragraph::new().decorated("x", upright(Decoration::new()));
    let script = script.decorated("2", upright(script_of(Superscript)));
    // The widths of the digits for the other words differ little from these.
    let difference = distance(script) - distance(plain);
    assert!(difference.abs() < 0.001, "{difference}");
}

#[test]
fn an_upright_base_follows_its_script_without_a_space() {
    let upright = |mut decoration: Decoration| {
        decoration.orientation = Some(TextOrientation::Upright);
        decoration
    };
    let paragraph = Paragraph::new().decorated("ab", upright(script_of(Superscript)));
    let paragraph = paragraph.decorated("C", upright(Decoration::new()));
    let boxes = boxes(&lines_of(paragraph, VerticalRl, 9));
    assert_near(&[boxes[1].0, boxes[2].0], &[SMALL, 2.0 * SMALL]);
}

#[test]
fn a_script_larger_than_its_base_is_in_the_middle_of_the_line() {
    for mode in MODES {
        let place = |decoration| {
            let paragraph = Paragraph::from("山").decorated("川", decoration);
            let glyphs = drawn(&lines_of(paragraph, mode, 9));
            let distance = match mode {
                HorizontalTb => glyphs[1].y - glyphs[0].y,
                VerticalRl => glyphs[1].x - glyphs[0].x,
            };
            [glyphs[1].size, distance]
        };
        let plain = place(scale(2.0 * SMALL));
        for position in [Superscript, Subscript] {
            assert_near(&place(scale(2.0).with_script_position(position)), &plain);
        }
    }
}

#[test]
fn a_script_without_a_base_is_in_a_box_of_the_paragraph() {
    for text in ["", "山 "] {
        let paragraph = Paragraph::from(text).superscript("a").text("　山");
        let glyphs = drawn(&lines_of(paragraph, HorizontalTb, 9));
        let of = |text: &str| glyphs.iter().find(|glyph| glyph.text == text);
        let (script, body) = (of("a").expect("a glyph"), of("山").expect("a glyph"));
        assert_near(&[script.y - body.y], &[-0.352]);
    }
}

#[test]
fn scripts_do_not_change_the_places_of_the_lines() {
    for mode in MODES {
        let text = |position: Option<ScriptPosition>| {
            let mut decoration = Decoration::new();
            decoration.script_position = position;
            Paragraph::from("山川山川")
                .decorated("2", decoration)
                .text("山川山川")
        };
        let plain = lines_of(text(None), mode, 5);
        for position in [Superscript, Subscript] {
            let layout = lines_of(text(Some(position)), mode, 5);
            assert_eq!(layout.line_count(), 2);
            for (line, expected) in layout.lines().zip(plain.lines()) {
                assert_eq!(
                    across(&layout, line.rect()),
                    across(&plain, expected.rect())
                );
            }
        }
    }
}

#[test]
fn the_spaces_around_scripts_are_those_around_their_base() {
    let quarter = 0.25;
    for mode in MODES {
        let between = |paragraph: Paragraph| spaces(&paragraph, mode);
        // Between two scripts, and before the other characters.
        let paragraph = Paragraph::from("山")
            .superscript("ab")
            .subscript("川")
            .text("山");
        assert_near(&between(paragraph), &[0.0; 4]);
        let paragraph = Paragraph::from("山").superscript("ab").text("xy山");
        assert_near(&between(paragraph), &[0.0, 0.0, quarter, 0.0, quarter]);
        let paragraph = Paragraph::from("山x").superscript("2").text("山");
        assert_near(&between(paragraph), &[quarter, 0.0, quarter]);
        // The base follows its script.
        let paragraph = Paragraph::from("山").superscript("14").text("C山");
        assert_near(&between(paragraph), &[quarter, 0.0, 0.0, quarter]);
        // A script without a base.
        let paragraph = Paragraph::from("山　").superscript("ab").text("山");
        assert_near(&between(paragraph), &[0.0, 0.0, 0.0, quarter]);
        // The space after a closing bracket is not between it and its script.
        let paragraph = Paragraph::from("山」").superscript("ab").text("山");
        assert_near(&between(paragraph), &[0.0; 4]);
    }
}

#[test]
fn a_script_of_a_narrow_mark_has_no_space_of_its_own() {
    let font = minimal_font("narrow-punctuation.ttf");
    for text in ["」", "a"] {
        let paragraph = Paragraph::from("山").superscript(text).text("山");
        let document = Document::from_iter([paragraph.into()]);
        let frame = Frame::grid(HorizontalTb, 9, 9);
        let layout = Layout::new(&document, &font, &options(), frame).expect("a layout");
        let glyphs = drawn(&layout);
        let script = &glyphs[1];
        let alone = Document::from_iter([Paragraph::from(text).into()]);
        let alone = Layout::new(&alone, &font, &options(), frame).expect("a layout");
        let (start, end) = boxes_of_one(&alone);
        assert_near(&[glyphs[2].x - script.x], &[SMALL * (end - start)]);
    }
}

#[test]
fn an_empty_script_changes_nothing() {
    for (before, after) in [("山", "x"), ("a", "b"), ("山", "川"), (" ", "x")] {
        for mode in MODES {
            let of = |paragraph: Paragraph| drawn(&lines_of(paragraph.text(after), mode, 9));
            let before = Paragraph::from("山").text(before);
            let with_empty = of(before.clone().superscript(""));
            let without = of(before);
            assert_eq!(with_empty.len(), without.len());
            for (glyph, expected) in with_empty.iter().zip(&without) {
                assert_eq!(
                    (&glyph.text, glyph.orientation),
                    (&expected.text, expected.orientation)
                );
                assert_near(&[glyph.x, glyph.y], &[expected.x, expected.y]);
            }
        }
    }
}

#[test]
fn a_line_keeps_a_script_with_its_base() {
    // Lines of three characters.
    let starts = |paragraph: Paragraph, mode| {
        let layout = lines_of(paragraph, mode, 3);
        let starts: Vec<_> = layout
            .lines()
            .map(|line| line.range().start().offset)
            .collect();
        starts
    };
    for mode in MODES {
        let paragraph = Paragraph::from("山山山").superscript("2").text("山");
        assert_eq!(starts(paragraph, mode), [0, 6]);
        let paragraph = Paragraph::from("山山").superscript("山山").text("山");
        assert_eq!(starts(paragraph, mode), [0, 3, 12]);
        let paragraph = Paragraph::from("山山").superscript("111").text("CC山");
        assert_eq!(starts(paragraph, mode)[1], 6);
        // Nothing is before a base that fills the line with its scripts.
        let paragraph = Paragraph::from("山").superscript("山山山山山").text("山");
        assert_eq!(starts(paragraph, mode)[0..2], [0, 12]);
        // A space in a script.
        let paragraph = Paragraph::from("山山").superscript("aa bb").text("山");
        assert_eq!(starts(paragraph, mode)[1], 3);
        // A word can be divided after this mark, but not before its script.
        let word = |end: Paragraph| {
            let layout = lines_of(end, HorizontalTb, 4);
            let second = layout.line(1).expect("a line");
            second.range().start().offset
        };
        let start = || Paragraph::from("abcd/");
        assert_eq!(word(start().text("efghijgh")), 5);
        assert_eq!(word(start().superscript("efghij").text("gh")), 4);
    }
}

#[test]
fn a_word_is_divided_beside_a_base_with_its_scripts() {
    let numbers = ["3", "2", "2", "2", "2", "2", "3"];
    let paragraph = numbers.iter().fold(Paragraph::new(), |paragraph, number| {
        paragraph.text("CH").subscript(number)
    });
    let text = "CH3CH2CH2CH2CH2CH2CH3";
    for mode in MODES {
        for length in 2..=14 {
            let layout = lines_of(paragraph.clone(), mode, length);
            for line in layout.lines() {
                let start = line.range().start().offset;
                assert!(
                    text[start..].starts_with(['C', 'H']),
                    "{start} in lines of {length}"
                );
            }
        }
        // A line that is too short for the base and its scripts divides them.
        let paragraph = Paragraph::from("山").subscript("12345").text("山");
        let layout = lines_of(paragraph, mode, 2);
        assert!(layout.lines().all(|line| {
            let (start, end) = along(line.rect(), mode);
            end - start < 2.01 * EM
        }));
    }
}

#[test]
fn a_word_starts_after_the_scripts_of_a_japanese_base() {
    for mode in MODES {
        let start_of_second = |base: &str, following: &str| {
            let paragraph = Paragraph::from("川").text(base).superscript("ab");
            let layout = lines_of(paragraph.text(following), mode, 3);
            layout.line(1).expect("a line").range().start()
        };
        // Lines of three characters, which hold the scripts but not what follows them.
        for following in ["abcd", "ABCDE", "(abc", "1234", "……", "abcdefghijklmnop"] {
            let start = start_of_second("山", following);
            assert_eq!(start, at("川山ab".len()), "{following}");
        }
        for following in [")山山", "/abcd", "%山山", "、山山"] {
            let start = start_of_second("山", following);
            assert_ne!(start, at("川山ab".len()), "{following}");
        }
        // A word goes on after the scripts of a letter.
        assert_eq!(start_of_second("x", "abcd"), at("川".len()));
    }
}

#[test]
fn a_ruby_puts_no_spaces_between_scripts() {
    for mode in MODES {
        let ruby = Decoration::new().with_ruby("かかかかかかかか");
        let paragraph =
            Paragraph::from("山").decorated("川川", ruby.with_script_position(Superscript));
        let boxes = boxes(&lines_of(paragraph.text("山"), mode, 20));
        assert_near(&[boxes[2].0 - boxes[1].0], &[SMALL]);
    }
}

#[test]
fn a_mark_between_a_base_and_its_script_stays_with_them() {
    // Only the breaks in a word and in the base of a ruby are left.
    let ruby = Decoration::new().with_ruby("かかか");
    let after_base = Paragraph::from("abcdeCH").note_mark("1", 0).subscript("3");
    let before_base = Paragraph::new()
        .decorated("川川（", ruby)
        .superscript("14")
        .note_mark("1", 0);
    let in_script = Paragraph::from("abcdefx")
        .superscript("1")
        .note_mark("1", 0);
    for mode in MODES {
        for (paragraph, expected) in [
            (after_base.clone().text("山"), "abcdeC".len()),
            (before_base.clone().text("C山"), "川川".len()),
            (
                in_script.clone().superscript("4").text("山"),
                "abcdef".len(),
            ),
        ] {
            let whole = lines_of(paragraph.clone(), mode, 20);
            let (_, end) = along(whole.lines().next().expect("a line").rect(), mode);
            for step in 0..7 {
                // The line has no room for all of the base, the scripts, and the mark.
                let length = end - EM * (1.3 + step as f32 * 0.05);
                let frame = match mode {
                    HorizontalTb => Frame::page(mode, length, 9.0 * EM),
                    VerticalRl => Frame::page(mode, 9.0 * EM, length),
                };
                let layout = lay_out([paragraph.clone()], frame);
                let start = layout.line(1).expect("a line").range().start();
                assert_eq!(start, at(expected), "{step}");
            }
        }
    }
}

#[test]
fn a_script_ends_a_line_like_a_letter() {
    for mode in MODES {
        let paragraph = Paragraph::from("山川").superscript("（").text("森林木");
        let layout = lines_of(paragraph, mode, 3);
        let starts: Vec<_> = layout.lines().map(|line| line.range().start()).collect();
        assert_eq!(starts, [at(0), at("山川（".len())]);
    }
}

#[test]
fn a_western_base_and_its_scripts_are_a_word() {
    let sideways = |text: &str| -> Vec<(String, GlyphOrientation)> {
        text.chars().map(|c| (c.to_string(), Sideways)).collect()
    };
    for (base, script) in [
        ("A", "2"),
        ("10", "2"),
        ("NASA", "12"),
        ("x", "山川"),
        ("1", "ー"),
    ] {
        for position in [Superscript, Subscript] {
            let decoration = Decoration::new().with_script_position(position);
            let paragraph = Paragraph::from("山").decorated(base, Decoration::new());
            let paragraph = paragraph.decorated(script, decoration).text("山");
            let glyphs = orientations(paragraph);
            assert_eq!(
                glyphs[1..glyphs.len() - 1],
                sideways(&format!("{base}{script}"))
            );
        }
    }
    let paragraph = Paragraph::from("山").superscript("14").text("C山");
    assert_eq!(orientations(paragraph)[1..4], sideways("14C"));
    // Without a script, they stand upright.
    assert_eq!(orientations(Paragraph::from("山A山"))[1].1, Upright);
}

#[test]
fn scripts_of_a_japanese_base_are_a_word_of_their_own() {
    let paragraph = |script: &str| Paragraph::from("山").superscript(script).text("山");
    for script in ["2", "A", "12", "2012", "NATO", "!?"] {
        let glyphs = orientations(paragraph(script));
        assert!(glyphs.iter().all(|glyph| glyph.1 == Upright), "{script}");
    }
    for script in ["ab", "12345", "a1"] {
        let glyphs = orientations(paragraph(script));
        let of_script = &glyphs[1..glyphs.len() - 1];
        assert!(
            of_script.iter().all(|glyph| glyph.1 == Sideways),
            "{script}"
        );
    }
    // Two digits are side by side.
    let layout = lines_of(paragraph("12"), VerticalRl, 9);
    let glyphs = drawn(&layout);
    assert!(is_near(glyphs[1].y, glyphs[2].y));
    assert!(glyphs[1].x < glyphs[2].x);
    let start_of_next = boxes(&layout)[3].0;
    assert_near(&[start_of_next], &[1.0 + SMALL]);
    // The words beside them do not depend on them.
    let paragraph = Paragraph::from("山").superscript("ab").text("12山");
    let glyphs = orientations(paragraph);
    assert_eq!([glyphs[3].1, glyphs[4].1], [Upright; 2]);
}

#[test]
fn a_word_with_scripts_stands_like_its_base_is_set() {
    let set = |orientation| Decoration::new().with_orientation(orientation);
    let script = |orientation| set(orientation).with_script_position(Superscript);
    let (upright, sideways) = (TextOrientation::Upright, TextOrientation::Sideways);
    let of = |base: &str, base_set, script_set| {
        let paragraph = Paragraph::from("川").decorated(base, set(base_set));
        let glyphs = orientations(paragraph.decorated("2a", script(script_set)));
        glyphs[2..].iter().map(|glyph| glyph.1).collect::<Vec<_>>()
    };
    assert_eq!(of("x", upright, sideways), [Upright; 2]);
    assert_eq!(of("x", sideways, upright), [Sideways; 2]);
    assert_eq!(of("山", upright, sideways), [Sideways; 2]);
    assert_eq!(of("山", sideways, upright), [Upright; 2]);
    // The base after its script.
    let paragraph = Paragraph::from("川")
        .decorated("2", script(sideways))
        .decorated("x", set(upright));
    assert_eq!(
        orientations(paragraph)[1..],
        [("2".into(), Upright), ("x".into(), Upright)]
    );
}

#[test]
fn annotations_are_beside_the_box_of_the_base() {
    for mode in MODES {
        let with = |decoration: Decoration| {
            let script = decoration.clone().with_script_position(Superscript);
            Paragraph::from("山")
                .decorated("川", decoration)
                .decorated("山", script)
        };
        let layout = lines_of(with(Decoration::new().with_ruby("か")), mode, 9);
        let runs = layout.glyph_runs().filter(|run| run.role() == Role::Ruby);
        let rubies: Vec<_> = runs
            .flat_map(|run| {
                let glyphs = run.glyphs().map(|glyph| (run.size(), glyph.origin()));
                glyphs.collect::<Vec<_>>()
            })
            .collect();
        let [(first_size, first), (second_size, second)] = rubies[..] else {
            panic!("{rubies:?} are not two");
        };
        assert_eq!(first_size, second_size);
        match mode {
            HorizontalTb => assert_near(&[first.y], &[second.y]),
            VerticalRl => assert_near(&[first.x], &[second.x]),
        }
        let underline = koton::Underline::Solid;
        let layout = lines_of(with(Decoration::new().with_underline(underline)), mode, 9);
        let shapes: Vec<_> = layout.shapes().map(|shape| shape.rect).collect();
        let (start, end) = along(shapes[0], mode);
        assert_eq!(shapes.len(), 1);
        assert_near(&[start / EM, end / EM], &[1.0, 2.0 + SMALL]);
    }
}

#[test]
fn an_image_can_be_a_script() {
    let image = || {
        Image::new(
            "image",
            Some(Size {
                width: 1.0,
                height: 1.0,
            }),
        )
    };
    for mode in MODES {
        for (position, expected) in [(Superscript, 0.0), (Subscript, 1.0 - SMALL)] {
            let decoration = Decoration::new()
                .with_script_position(position)
                .with_image("*", image());
            // The base is an image too, which stays in its place.
            let paragraph = Paragraph::new().image("山", image());
            let layout = lines_of(paragraph.decorated("*", decoration), mode, 9);
            let rects: Vec<_> = layout.images().map(|image| image.rect).collect();
            let line = across(&layout, layout.line(0).expect("a line").rect());
            let places = [(0.0, 0.0, 1.0), (1.0, expected, SMALL)];
            assert_eq!(rects.len(), places.len());
            for (rect, (place, side, length)) in rects.into_iter().zip(places) {
                let (start, end) = along(rect, mode);
                assert_near(&[start / EM, end / EM], &[place, place + length]);
                let (start, end) = across(&layout, rect);
                assert_near(
                    &[(start - line.0) / EM, (end - line.0) / EM],
                    &[side, side + length],
                );
            }
        }
    }
}

#[test]
fn the_text_has_the_scripts() {
    let paragraph = Paragraph::from("H").subscript("2").text("O");
    assert_eq!(paragraph.as_str(), "H2O");
    let layout = lines_of(paragraph, HorizontalTb, 9);
    let range = PositionRange::new(at(0), at(3));
    assert_eq!(layout.document().text(range), "H2O");
}

#[test]
fn random_scripts_follow_their_bases() {
    let mut random = Random::new(43);
    let mut count = 0;
    for _ in 0..400 {
        let options = random.options();
        let document = random.document_with_scripts(options.font_size());
        for frame in random.frames(options.font_size()) {
            let layout = Layout::new(&document, serif(), &options, frame).expect("a layout");
            count += assert_scripts_follow_bases(&layout, &options);
        }
    }
    assert!(count > 1000, "{count}");
}

/// Checks the superscripts and subscripts after a character that they belong to, and returns their
/// number.
fn assert_scripts_follow_bases(layout: &Layout, _options: &LayoutOptions) -> usize {
    let document: &Document = layout.document();
    let mode = layout.frame().writing_mode();
    let mut count = 0;
    for (block, content) in document.blocks().iter().enumerate() {
        let Block::Paragraph(paragraph) = content else {
            continue;
        };
        let heading_end = paragraph.heading().map(|heading| heading.bytes.end);
        for run in paragraph.runs() {
            let start = run.bytes.start;
            if run.decoration.script_position.is_none()
                || run.bytes.is_empty()
                || Some(start) == heading_end
            {
                continue;
            }
            let text = paragraph.as_str();
            let Some(base) = text[..start].chars().next_back() else {
                continue;
            };
            let after = text[run.bytes.end..].chars().next();
            // A letter after the script can be its base.
            if base.is_whitespace() || after.is_some_and(char::is_alphabetic) {
                continue;
            }
            let position = |offset| TextPosition::new(block, offset);
            let base = PositionRange::new(position(start - base.len_utf8()), position(start));
            let rects = layout.rects(base);
            let (Some(base), Some(caret)) = (rects.last(), layout.caret(position(start))) else {
                continue;
            };
            if base.line != caret.line {
                continue;
            }
            let (_, end) = along(base.rect, mode);
            let (script, _) = along(caret.rect, mode);
            assert!(
                (end - script).abs() < 0.01 * EM,
                "{end} and {script}: {paragraph:?}"
            );
            count += 1;
        }
    }
    count
}
