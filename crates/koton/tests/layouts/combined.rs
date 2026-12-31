//! Characters that a decoration puts side by side in one em of a vertical line. Lengths are in ems.

use koton::{
    Decoration, Document, Emphasis, Font, FontSet, Frame, GlyphOrientation, Image, Item, Layout,
    LayoutOptions, Paragraph, Point, PositionRange, Role, ScriptPosition, TextOrientation,
    TextPosition, Underline, WritingMode,
};

use crate::fixtures::{fonts, minimal_font, serif};
use crate::support::{body, is_near};

use WritingMode::{HorizontalTb, VerticalRl};

fn combined() -> Decoration {
    Decoration::new().with_orientation(TextOrientation::Combined)
}

fn at(offset: usize) -> TextPosition {
    TextPosition::new(0, offset)
}

/// Lays `paragraph` out in lines of `length` characters of the size 1.
fn lines_of(paragraph: &Paragraph, fonts: impl Into<FontSet>, length: u32) -> Layout {
    lines_in(VerticalRl, paragraph, fonts, length)
}

fn lines_in(
    mode: WritingMode,
    paragraph: &Paragraph,
    fonts: impl Into<FontSet>,
    length: u32,
) -> Layout {
    let document = Document::from_iter([paragraph.clone().into()]);
    let options = LayoutOptions::new(1.0).with_line_height(2.0);
    let layout = Layout::new(&document, fonts, &options, Frame::grid(mode, length, 9));
    layout.expect("the paragraph is laid out")
}

#[derive(Debug, Clone, PartialEq)]
struct Drawn {
    text: String,
    id: u32,
    size: f32,
    /// The distance from the left side of the characters of the line.
    x: f32,
    y: f32,
}

/// Returns the glyphs with `role` on the first line, which have to be upright, in the order of the text.
fn drawn(layout: &Layout, role: Role) -> Vec<Drawn> {
    let line = layout.lines().next().expect("a line");
    let center = (line.rect().left + line.rect().right) / 2.0;
    let runs = line.items().filter_map(|item| match item {
        Item::Glyphs(run) if run.role() == role => Some(run),
        _ => None,
    });
    let glyphs = runs.flat_map(|run| {
        assert_eq!(run.orientation(), GlyphOrientation::Upright);
        let glyphs = run.glyphs().map(|glyph| Drawn {
            text: glyph.text().unwrap_or_default().to_owned(),
            id: glyph.id(),
            size: run.size(),
            x: glyph.origin().x - center + 0.5,
            y: glyph.origin().y,
        });
        glyphs.collect::<Vec<_>>()
    });
    glyphs.collect()
}

/// Returns the glyphs and their places.
fn glyphs_of(layout: &Layout) -> Vec<(u32, f32, Point)> {
    let runs = layout.glyph_runs();
    let glyphs = runs.flat_map(|run| {
        let glyphs = run.glyphs();
        glyphs.map(move |glyph| (glyph.id(), run.size(), glyph.origin()))
    });
    glyphs.collect()
}

/// Returns the glyphs of `text` as the only group of a line.
fn group(text: &str, fonts: impl Into<FontSet>) -> Vec<Drawn> {
    let paragraph = Paragraph::new().decorated(text, combined());
    drawn(&lines_of(&paragraph, fonts, 9), Role::Body)
}

/// Returns the sides along the line of the box of the characters `text` in the first line of `layout`.
fn sides(layout: &Layout, paragraph: &Paragraph, text: &str) -> (f32, f32) {
    let start = paragraph.as_str().find(text).expect("the text is there");
    let rects = layout.rects(PositionRange::new(at(start), at(start + text.len())));
    assert_eq!(rects.len(), 1);
    (rects[0].rect.top, rects[0].rect.bottom)
}

/// Returns the text of each line.
fn texts(layout: &Layout, paragraph: &Paragraph) -> Vec<String> {
    let mut starts: Vec<usize> = layout
        .lines()
        .map(|line| line.range().start().offset)
        .collect();
    starts.push(paragraph.as_str().len());
    let texts = starts.windows(2);
    texts
        .map(|ends| paragraph.as_str()[ends[0]..ends[1]].to_owned())
        .collect()
}

#[test]
fn all_characters_share_one_em_in_forms_of_half_the_width() {
    for (name, font) in fonts() {
        for (text, narrow) in [
            ("29", "29"),
            ("123", "123"),
            ("（29）", "(29)"),
            ("（２９）", "(29)"),
            ("（ａ）", "(a)"),
            ("Ａ１", "A1"),
            ("！？", "!?"),
        ] {
            let glyphs = group(text, font.clone());
            let ids = |glyphs: &[Drawn]| -> Vec<u32> { glyphs.iter().map(|g| g.id).collect() };
            assert_eq!(
                ids(&glyphs),
                ids(&group(narrow, font.clone())),
                "{name} {text}"
            );
            let drawn: String = glyphs.iter().map(|glyph| glyph.text.as_str()).collect();
            assert_eq!(drawn, text);
            assert!(glyphs.windows(2).all(|pair| {
                pair[0].x < pair[1].x && pair[0].y == pair[1].y && pair[0].size == pair[1].size
            }));
        }
        // The digits have the glyphs of a number that shares one em on its own.
        let number = drawn(&lines_of(&"29".into(), font.clone(), 9), Role::Body);
        for (glyph, expected) in group("２９", font.clone()).iter().zip(number) {
            assert!(is_near(glyph.x, expected.x) && is_near(glyph.y, expected.y));
            assert_eq!(glyph.id, expected.id);
        }
    }
}

#[test]
fn a_wide_group_shrinks_to_one_em_in_the_center() {
    // The digits are half an em wide, and the parentheses have the width of their glyphs.
    let parenthesis = |font: &Font| {
        let paragraph = Paragraph::from("(a");
        let layout = lines_in(HorizontalTb, &paragraph, font.clone(), 9);
        layout.caret(at(1)).expect("a caret").rect.left
    };
    for (name, font) in fonts() {
        let bracket = parenthesis(&font);
        for (text, width) in [
            ("1", 0.5),
            ("12", 1.0),
            ("123", 1.5),
            ("123456", 3.0),
            ("（29）", 1.0 + 2.0 * bracket),
            ("（一）", 1.0 + 2.0 * bracket),
            // A bracket without a form of half the width loses its blank half.
            ("「山」", 2.0),
            ("【1】", 1.5),
            ("一二", 2.0),
        ] {
            let ratio = 1.0_f32.min(1.0 / width);
            let glyphs = group(text, font.clone());
            for glyph in &glyphs {
                assert!(is_near(glyph.size, ratio), "{name} {text}: {glyphs:?}");
                // The middle of the characters, 0.38 above the baseline, is that of the em.
                assert!(is_near(glyph.y, 0.5 + 0.38 * ratio), "{name} {text}");
            }
            let blank = if "「【".contains(&glyphs[0].text) {
                0.5
            } else {
                0.0
            };
            let start = (1.0 - width * ratio) / 2.0;
            assert!(
                is_near(glyphs[0].x + blank * ratio, start),
                "{name} {text}: {glyphs:?}"
            );
        }
        let brackets = group("「山」", font.clone());
        assert!(is_near(brackets[1].x, 0.25) && is_near(brackets[2].x, 0.75));
    }
}

#[test]
fn a_bracket_without_a_blank_half_keeps_its_width() {
    let glyphs = group("「山」", minimal_font("narrow-punctuation.ttf"));
    let places: Vec<(f32, f32)> = glyphs.iter().map(|glyph| (glyph.x, glyph.size)).collect();
    assert_eq!(places, [(0.0, 0.5), (0.25, 0.5), (0.75, 0.5)]);
}

#[test]
fn a_character_without_a_narrow_glyph_has_its_own() {
    let font = minimal_font("no-exclamation.ttf");
    let paragraph = Paragraph::from("山").decorated("Ａ！％", combined());
    let missing = |fonts: FontSet| -> Vec<(char, usize)> {
        let layout = lines_of(&paragraph, fonts, 9);
        let missing = layout.missing_characters().iter();
        missing.map(|m| (m.character, m.position.offset)).collect()
    };
    assert!(font.has_glyph('！') && !font.has_glyph('!'));
    // Another character that no font has is the one of the text.
    assert_eq!(missing(font.clone().into()), [('％', 9)]);
    let own = drawn(&lines_of(&"！".into(), font.clone(), 9), Role::Body);
    assert_eq!(group("a！", font.clone())[1].id, own[0].id);

    let fallback = FontSet::new(font).with_fallback(serif());
    assert_eq!(missing(fallback.clone()), []);
    // The font with a glyph for the character comes first.
    assert_eq!(group("a！", fallback)[1].id, own[0].id);
}

#[test]
fn letters_and_digits_have_the_latin_font() {
    let latin = minimal_font("latin.ttf");
    let fonts = FontSet::new(serif()).with_latin(latin);
    let fonts_of = |text: &str| -> Vec<usize> {
        let paragraph = Paragraph::from("山a").decorated(text, combined());
        let layout = lines_of(&paragraph, fonts.clone(), 9);
        let runs = layout.glyph_runs();
        let mut fonts: Vec<(usize, usize)> = runs
            .flat_map(|run| {
                let font = run.font_index();
                let glyphs = run.glyphs().filter_map(|glyph| glyph.text());
                let offset = |text: &str| text.as_ptr() as usize;
                glyphs
                    .map(move |text| (offset(text), font))
                    .collect::<Vec<_>>()
            })
            .collect();
        fonts.sort_unstable();
        fonts.into_iter().map(|(_, font)| font).skip(2).collect()
    };
    assert_eq!(fonts_of("１２"), [1, 1]);
    assert_eq!(fonts_of("Ａ２"), [1, 1]);
    // A font draws all characters of a group when it can.
    assert_eq!(fonts_of("一２"), [0, 0]);
    assert_eq!(fonts_of("!?"), [0, 0]);
    // The characters beside a group are not in one word with it: the Latin font has no b.
    let paragraph = Paragraph::from("山").decorated("b", combined()).text("A");
    let layout = lines_of(&paragraph, fonts.clone(), 9);
    let mut runs = layout.glyph_runs();
    let letter = runs.find(|run| run.glyphs().any(|glyph| glyph.text() == Some("A")));
    assert_eq!(letter.expect("the letter").font_index(), 1);
}

/// The text of a run, and the character that has the rules of the run when it is a group.
type Part<'a> = (&'a str, Option<char>);

/// Checks that the groups of `parts` have the places of the characters beside them.
fn assert_like_one_character(parts: &[Part<'_>], decoration: &Decoration) {
    let mut paragraph = Paragraph::from("山川");
    let mut expected = paragraph.clone();
    let mut plain = decoration.clone();
    plain.orientation = None;
    for &(text, character) in parts {
        match character {
            Some(character) => {
                paragraph = paragraph.decorated(text, decoration.clone());
                expected = expected.decorated(&character.to_string(), plain.clone());
            }
            None => {
                paragraph = paragraph.text(text);
                expected = expected.text(text);
            }
        }
    }
    let places = |paragraph: &Paragraph, lengths: &[Vec<usize>], length| {
        let layout = lines_of(paragraph, serif(), length);
        let mut start = "山川".len();
        let mut places = Vec::new();
        for length in lengths.iter().flatten() {
            places.push(layout.rects(PositionRange::new(at(start), at(start + length))));
            start += length;
        }
        assert_eq!(start, paragraph.as_str().len());
        (places, layout.line_count())
    };
    let characters = |text: &str| text.chars().map(char::len_utf8).collect();
    let lengths = parts.iter().map(|&(text, character)| match character {
        Some(character) => (vec![text.len()], vec![character.len_utf8()]),
        None => (characters(text), characters(text)),
    });
    let (lengths, expected_lengths): (Vec<_>, Vec<_>) = lengths.unzip();
    for length in 3..12 {
        let actual = places(&paragraph, &lengths, length);
        let expected = places(&expected, &expected_lengths, length);
        assert_eq!(actual, expected, "{parts:?} in lines of {length}");
    }
}

#[test]
fn the_text_beside_a_group_is_like_that_beside_a_kanji() {
    let (kanji, mark, digit) = (Some('漢'), Some('！'), Some('０'));
    let groups = [
        ("29", kanji),
        ("（29）", kanji),
        ("(c)", kanji),
        ("Ａ１", kanji),
        ("「一」", kanji),
        ("、。", kanji),
        ("―", kanji),
        ("A", kanji),
        ("“”", kanji),
        ("a b", kanji),
        ("!", mark),
        ("!?!", mark),
        ("？？", mark),
    ];
    for group in groups {
        for (before, after) in [
            ("かな", "かな漢字かな"),
            ("か「", "」か、か。か"),
            ("か」", "「か」か、か"),
            ("か。", "・か、か。か"),
            ("abc", "abc か d か"),
            ("か1", "2か34か"),
            ("か“", "”か“か”"),
            ("か―", "―か――か"),
            ("か　", "　か、か"),
            ("か…", "…か、っか"),
            ("か$", "%か-か々か"),
        ] {
            assert_like_one_character(&[(before, None), group, (after, None)], &combined());
        }
        assert_like_one_character(&[("か", None), group, group, ("か", None)], &combined());
    }
    for unit in ["℃か", "°か", "′30″か", "％か", "㎏か"] {
        assert_like_one_character(&[("か", None), ("100", digit), (unit, None)], &combined());
    }
    for decoration in [
        combined().with_ruby("かき"),
        combined().with_ruby("かきかきかきかき"),
        combined()
            .with_emphasis(Emphasis::Standard)
            .with_underline(Underline::Solid),
        combined().with_scale(1.5),
        combined().with_scale(0.7),
    ] {
        let parts = [
            ("かな漢", None),
            ("（29）", kanji),
            ("字かな漢字、か", None),
        ];
        assert_like_one_character(&parts, &decoration);
    }
}

#[test]
fn the_lines_after_a_group_end_where_those_after_a_kanji_do() {
    let paragraphs: [fn(Paragraph) -> Paragraph; 3] = [
        // The dots of two sizes are apart.
        |start| {
            start
                .text("か…")
                .decorated("…か", Decoration::new().with_scale(0.7))
        },
        |start| start.text("か").decorated("1", script()).text("か"),
        |start| start.text("A").with_run_in_heading(1).text("b、か"),
    ];
    for (index, rest) in paragraphs.into_iter().enumerate() {
        let group = rest(Paragraph::from("山").decorated("（29）", combined()));
        let kanji = rest(Paragraph::from("山漢"));
        for length in 1..8 {
            let last_lines = |paragraph: &Paragraph| -> Vec<usize> {
                let layout = lines_of(paragraph, serif(), length);
                let starts = layout.lines().map(|line| line.range().start().offset);
                starts
                    .map(|start| paragraph.as_str().len() - start)
                    .collect()
            };
            let (group, kanji) = (last_lines(&group), last_lines(&kanji));
            assert_eq!(
                group[2.min(group.len())..],
                kanji[2.min(kanji.len())..],
                "{index}, {length}"
            );
        }
    }
}

fn script() -> Decoration {
    Decoration::new().with_script_position(ScriptPosition::Superscript)
}

#[test]
fn the_symbol_of_a_unit_stands_like_its_number() {
    for unit in ["℃", "°", "′", "″"] {
        let paragraph = body().decorated("100", combined()).text(unit).text("山");
        // All glyphs have to be upright.
        assert_eq!(
            drawn(&lines_of(&paragraph, serif(), 9), Role::Body).len(),
            6,
            "{unit}"
        );
        let sideways = Decoration::new().with_orientation(TextOrientation::Sideways);
        let paragraph = body()
            .decorated("100", combined())
            .decorated(unit, sideways);
        let layout = lines_of(&paragraph, serif(), 9);
        let is_sideways = layout
            .glyph_runs()
            .any(|run| run.orientation() == GlyphOrientation::Sideways);
        assert_eq!(is_sideways, unit != "℃", "{unit}");
    }
}

#[test]
fn a_group_is_one_character_with_its_annotations() {
    let paragraph = body().decorated("（29）", combined()).text("山");
    let layout = lines_of(&paragraph, serif(), 9);
    assert_eq!(sides(&layout, &paragraph, "（29）"), (1.0, 2.0));
    // A character within the group has the box of all of it.
    assert_eq!(sides(&layout, &paragraph, "2"), (1.0, 2.0));

    let marked = combined().with_emphasis(Emphasis::Standard);
    for (text, marks) in [("（29）", 1), ("一二三", 1), ("!?", 0), ("（）", 0)] {
        let paragraph = Paragraph::new().decorated(text, marked.clone());
        let marks_of = drawn(&lines_of(&paragraph, serif(), 9), Role::Emphasis);
        assert_eq!(marks_of.len(), marks, "{text}");
    }
}

/// Returns the text of each group or character in the order of the lines, by their boxes.
fn boxes(paragraph: &Paragraph) -> Vec<String> {
    let layout = lines_of(paragraph, serif(), 20);
    let text = paragraph.as_str();
    let mut boxes: Vec<((usize, f32), String)> = Vec::new();
    for (start, character) in text.char_indices() {
        let end = start + character.len_utf8();
        let rects = layout.rects(PositionRange::new(at(start), at(end)));
        let Some(top) = rects.first().map(|rect| (rect.line, rect.rect.top)) else {
            continue;
        };
        match boxes.last_mut() {
            Some((last, text)) if *last == top => text.push(character),
            _ => boxes.push((top, character.into())),
        }
    }
    boxes.into_iter().map(|(_, text)| text).collect()
}

#[test]
fn a_run_is_one_group_except_beside_readings_images_and_marks() {
    let two = Paragraph::new()
        .decorated("12", combined())
        .decorated("34", combined());
    assert_eq!(boxes(&two), ["12", "34"]);

    let parts = [("12", "かき"), ("345", "かきか"), ("A", ""), ("B", "")];
    let word = Paragraph::new().decorated("12345AB", combined().with_ruby_parts(parts));
    assert_eq!(boxes(&word), ["12", "345", "AB"]);

    let image = Image::new("sign", None);
    let image = Paragraph::new().decorated("12●34", combined().with_image("●", image));
    assert_eq!(boxes(&image), ["12", "●", "34"]);

    let mut document = Document::new();
    let note = document.push_note(body());
    let marks = Paragraph::new()
        .decorated("12", combined())
        .note_mark("*", note);
    document.push(marks.decorated("34", combined()));
    let layout = Layout::new(
        &document,
        serif(),
        &LayoutOptions::new(1.0).with_line_height(2.0),
        Frame::grid(VerticalRl, 9, 9),
    );
    let rects = |start, end| {
        let layout = layout.as_ref().expect("the document is laid out");
        layout.rects(PositionRange::new(at(start), at(end)))[0].rect
    };
    assert_eq!((rects(0, 1).top, rects(0, 1).bottom), (0.0, 1.0));
    assert_eq!(rects(2, 3).bottom - rects(2, 3).top, 1.0);

    let image = Image::new("sign", None);
    let later = Paragraph::new().decorated("12", combined()).text("か");
    let later = later.decorated("●", Decoration::new().with_image("●", image));
    assert_eq!(boxes(&later), ["12", "か", "●"]);

    let ends = Paragraph::new().decorated("12\n34", combined());
    assert_eq!(texts(&lines_of(&ends, serif(), 9), &ends), ["12\n", "34"]);
    assert_eq!(boxes(&ends), ["12", "34"]);
}

#[test]
fn horizontal_lines_spaces_and_readings_do_not_change() {
    let paragraph = |decoration: &Decoration| {
        let text = body()
            .decorated("（29）ＡＢ12", decoration.clone())
            .text("山");
        text.decorated("一", decoration.clone()).text("か")
    };
    let glyphs = |mode, decoration: &Decoration| {
        glyphs_of(&lines_in(mode, &paragraph(decoration), serif(), 5))
    };
    let plain = Decoration::new();
    assert_eq!(
        glyphs(HorizontalTb, &combined()),
        glyphs(HorizontalTb, &plain)
    );
    assert_ne!(glyphs(VerticalRl, &combined()), glyphs(VerticalRl, &plain));

    let spaces = |decoration: &Decoration| {
        let paragraph = body().decorated("　 　", decoration.clone()).text("山");
        let layout = lines_of(&paragraph, serif(), 9);
        sides(&layout, &paragraph, "　 　")
    };
    assert_eq!(spaces(&combined()), spaces(&plain));

    let ruby = |decoration: Decoration| {
        let paragraph = Paragraph::new().decorated("山", decoration.with_ruby("かA1"));
        let layout = lines_of(&paragraph, serif(), 9);
        let runs = layout.glyph_runs().filter(|run| run.role() == Role::Ruby);
        let glyphs = runs.flat_map(|run| run.glyphs().map(|glyph| glyph.origin()));
        glyphs.collect::<Vec<_>>()
    };
    assert_eq!(ruby(combined()), ruby(plain));
}

#[test]
fn a_script_of_a_japanese_character_has_a_group_of_its_size() {
    let small = combined().with_script_position(ScriptPosition::Superscript);
    for base in ["山", ""] {
        let paragraph = Paragraph::from(base).decorated("（2）", small.clone());
        let layout = lines_of(&paragraph, serif(), 9);
        let (start, end) = sides(&layout, &paragraph, "（2）");
        assert!(is_near(end - start, 0.6), "{base}: {start} to {end}");
    }
    // Those of a Western character stand like the word.
    let places = |decoration: &Decoration| {
        let paragraph = Paragraph::from("x").decorated("(2、か）", decoration.clone());
        let layout = lines_of(&paragraph, serif(), 9);
        (glyphs_of(&layout), sides(&layout, &paragraph, "2"))
    };
    let plain = Decoration::new().with_script_position(ScriptPosition::Superscript);
    assert_eq!(places(&small), places(&plain));
    let before = |text: &str, decoration: Decoration| {
        let paragraph = Paragraph::new()
            .decorated("(2)", plain.clone())
            .decorated(text, decoration);
        sides(&lines_of(&paragraph, serif(), 9), &paragraph, "(2)")
    };
    // A group is a Japanese base whatever its characters are.
    assert_eq!(before("A", combined()), before("山", Decoration::new()));
    let after = |text: &str, decoration: Decoration| {
        let paragraph = Paragraph::new()
            .decorated(text, decoration)
            .decorated("(2)", plain.clone());
        let layout = lines_of(&paragraph, serif(), 9);
        sides(&layout, &paragraph, "(2)")
    };
    assert_eq!(after("29", combined()), after("山", Decoration::new()));
}

#[test]
fn a_note_in_the_line_has_groups_in_its_rows() {
    let note = |decoration: Decoration| {
        let paragraph = Paragraph::from("山").decorated("（", decoration.clone().with_warichu());
        let paragraph = paragraph.decorated("（29）", combined().with_warichu());
        paragraph.decorated("山川山）", decoration.with_warichu())
    };
    let paragraph = note(Decoration::new());
    let layout = lines_of(&paragraph, serif(), 9);
    let (start, end) = sides(&layout, &paragraph, "（29）");
    assert!(is_near(end - start, 0.6), "{start} to {end}");
    // The brackets around the note keep their glyphs.
    let bracket = |decoration: Decoration| {
        let glyphs = drawn(&lines_of(&note(decoration), serif(), 9), Role::Body);
        let is_bracket = |glyph: &Drawn| glyph.text == "）" && glyph.size > 1.0;
        let bracket = glyphs.into_iter().find(is_bracket).expect("a bracket");
        (bracket.id, bracket.size, bracket.x)
    };
    assert_eq!(bracket(combined()), bracket(Decoration::new()));
}
