//! Where the lines of paragraphs with a format stand.

use koton::{
    Document, Frame, Item, Layout, LayoutError, LayoutOptions, Line, Paragraph, ParagraphFormat,
    Point, PositionRange, Rect, Role, TextAlignment, TextPosition, WritingMode,
};

use crate::fixtures::{fonts, serif};
use crate::random::Random;

const EM: f32 = 16.0;
const MODES: [WritingMode; 2] = [WritingMode::HorizontalTb, WritingMode::VerticalRl];

fn along(rect: Rect, mode: WritingMode) -> (f32, f32) {
    match mode {
        WritingMode::HorizontalTb => (rect.left, rect.right),
        WritingMode::VerticalRl => (rect.top, rect.bottom),
    }
}

fn lay_out(paragraph: &Paragraph, options: &LayoutOptions, frame: Frame) -> Layout {
    let document = Document::from_iter([paragraph.clone().into()]);
    Layout::new(&document, &serif(), options, frame).expect("the document is laid out")
}

/// Returns the text of each line of `paragraph` and its sides along it in ems.
fn lines_of(
    paragraph: &Paragraph,
    options: &LayoutOptions,
    frame: Frame,
) -> Vec<(String, f32, f32)> {
    let layout = lay_out(paragraph, options, frame);
    let lines = layout.lines().map(|line| {
        let (start, end) = along(line.rect(), frame.writing_mode());
        let text = layout.document().text(line.range());
        (text, start / EM, end / EM)
    });
    lines.collect()
}

fn is_near(a: f32, b: f32) -> bool {
    (a - b).abs() < 0.01
}

/// Checks the lines of `paragraph` on lines of `characters` in both writing modes.
fn assert_lines(
    paragraph: &Paragraph,
    options: &LayoutOptions,
    characters: u32,
    expected: &[(&str, f32, f32)],
) {
    for mode in MODES {
        let lines = lines_of(paragraph, options, Frame::grid(mode, characters, 10));
        let is_equal = |(line, expected): (&(String, f32, f32), &(&str, f32, f32))| {
            line.0 == expected.0 && is_near(line.1, expected.1) && is_near(line.2, expected.2)
        };
        assert!(
            lines.len() == expected.len() && lines.iter().zip(expected).all(is_equal),
            "{mode:?}: {lines:?} != {expected:?}"
        );
    }
}

/// Returns the glyphs of `line` with their coordinates along and across it.
fn glyphs(line: Line<'_>, mode: WritingMode) -> Vec<(u32, f32, f32)> {
    let mut places = Vec::new();
    for item in line.items() {
        if let Item::Glyphs(run) = item {
            places.extend(run.glyphs().map(|glyph| {
                let Point { x, y } = glyph.origin();
                match mode {
                    WritingMode::HorizontalTb => (glyph.id(), x, y),
                    WritingMode::VerticalRl => (glyph.id(), y, x),
                }
            }));
        }
    }
    places
}

/// Checks that `line` has the glyphs of `expected` at a distance of `shift` along the line.
fn assert_shifted(line: Line<'_>, expected: Line<'_>, shift: f32, mode: WritingMode, em: f32) {
    let context = format!("line {}", line.index());
    let is_near = |a: f32, b: f32| (a - b).abs() < 0.01 * em;
    let (start, end) = along(line.rect(), mode);
    let (other_start, other_end) = along(expected.rect(), mode);
    assert!(
        is_near(start, other_start + shift) && is_near(end, other_end + shift),
        "{context}: {start} to {end} is not {other_start} to {other_end} shifted by {shift}"
    );
    let (glyphs, others) = (glyphs(line, mode), glyphs(expected, mode));
    assert_eq!(glyphs.len(), others.len(), "{context}");
    for ((id, along, across), (other_id, other_along, other_across)) in glyphs.iter().zip(&others) {
        assert_eq!((id, across), (other_id, other_across), "{context}");
        assert!(is_near(*along, other_along + shift), "{context}");
    }
}

#[test]
fn an_indented_paragraph_is_like_one_on_shorter_lines() {
    let mut random = Random::new(31);
    let fonts = fonts();
    for index in 0..400 {
        let options = random.options();
        let em = options.font_size();
        let paragraph = random.paragraphs().swap_remove(0);
        let (_, font) = &fonts[index % 2];
        let characters = 1 + random.below(30) as u32;
        let (indent, end_indent) = (random.below(6) as u32, random.below(4) as u32);
        let format = ParagraphFormat::new()
            .with_indent(indent as f32)
            .with_end_indent(end_indent as f32);
        let indented = Document::from_iter([paragraph.clone().with_format(format).into()]);
        let plain = Document::from_iter([paragraph.into()]);
        for mode in MODES {
            let lay_out = |document, characters| {
                Layout::new(document, font, &options, Frame::grid(mode, characters, 7))
                    .expect("the document is laid out")
            };
            let indented = lay_out(&indented, characters + indent + end_indent);
            let plain = lay_out(&plain, characters);
            assert_eq!(indented.line_count(), plain.line_count());
            for (line, expected) in indented.lines().zip(plain.lines()) {
                assert_eq!(line.range(), expected.range(), "document {index}");
                assert_shifted(line, expected, indent as f32 * em, mode, em);
            }
        }
    }
}

#[test]
fn only_the_first_line_has_the_first_indent() {
    let options = LayoutOptions::new(EM);
    let assert_lines = |text: &str, first, rest, expected: &[(&str, f32, f32)]| {
        let format = ParagraphFormat::new()
            .with_first_indent(first)
            .with_rest_indent(rest);
        let paragraph = Paragraph::from(text).with_format(format);
        assert_lines(&paragraph, &options, 5, expected);
    };
    assert_lines(
        "あいうえおかきくけこ",
        1.0,
        0.0,
        &[
            ("あいうえ", 1.0, 5.0),
            ("おかきくけ", 0.0, 5.0),
            ("こ", 0.0, 1.0),
        ],
    );
    assert_lines(
        "一あいうえおかき",
        0.0,
        1.0,
        &[("一あいうえ", 0.0, 5.0), ("おかき", 1.0, 4.0)],
    );
    // The lines after a line end of the text belong to the paragraph.
    assert_lines(
        "あい\nうえ\n\nお",
        2.0,
        1.0,
        &[
            ("あい\n", 2.0, 4.0),
            ("うえ\n", 1.0, 3.0),
            ("\n", 1.0, 1.0),
            ("お", 1.0, 2.0),
        ],
    );
    assert_lines("\nあ", 2.0, 1.0, &[("\n", 2.0, 2.0), ("あ", 1.0, 2.0)]);
    // An opening bracket has no space before it. Its half of an em and that of the indent are one.
    assert_lines(
        "「あいうえおかき",
        0.5,
        0.0,
        &[("「あいうえ", 0.5, 5.0), ("おかき", 0.0, 3.0)],
    );
    // The space of the text is added to the indent.
    assert_lines(
        "　あいうえお",
        1.0,
        0.0,
        &[("　あいう", 1.0, 5.0), ("えお", 0.0, 2.0)],
    );
}

#[test]
fn a_line_has_a_character_however_long_the_indents_are() {
    let options = LayoutOptions::new(EM);
    for (indent, end_indent) in [
        (4.0, 0.0),
        (2.0, 2.0),
        (3.0, 3.0),
        (0.0, 9.0),
        (100.0, 100.0),
    ] {
        let format = ParagraphFormat::new()
            .with_indent(indent)
            .with_end_indent(end_indent);
        let paragraph = Paragraph::from("あいう").with_format(format);
        let start = 4.0_f32.min(indent);
        let lines = ["あ", "い", "う"].map(|text| (text, start, start + 1.0));
        assert_lines(&paragraph, &options, 5, &lines);
    }
}

#[test]
fn lines_stand_in_the_center_or_at_the_end() {
    let options = LayoutOptions::new(EM);
    for (text, center, end) in [
        (
            "あいうえおかき",
            [("あいうえお", 1.0, 6.0), ("かき", 2.5, 4.5)],
            [("あいうえお", 1.0, 6.0), ("かき", 4.0, 6.0)],
        ),
        // The space after the last mark does not count.
        (
            "あいうえ、「う。",
            [("あいうえ、", 1.25, 5.75), ("「う。", 2.5, 4.5)],
            [("あいうえ、", 1.5, 6.0), ("「う。", 4.0, 6.0)],
        ),
        // No mark hangs.
        (
            "あいうえお。",
            [("あいうえ", 1.5, 5.5), ("お。", 2.75, 4.25)],
            [("あいうえ", 2.0, 6.0), ("お。", 4.5, 6.0)],
        ),
        (
            "\nあ",
            [("\n", 3.5, 3.5), ("あ", 3.0, 4.0)],
            [("\n", 6.0, 6.0), ("あ", 5.0, 6.0)],
        ),
    ] {
        for (alignment, expected) in [(TextAlignment::Center, center), (TextAlignment::End, end)] {
            let format = ParagraphFormat::new()
                .with_indent(1.0)
                .with_alignment(alignment);
            let paragraph = Paragraph::from(text).with_format(format);
            assert_lines(&paragraph, &options, 6, &expected);
        }
    }
}

#[test]
fn the_alignment_of_a_paragraph_takes_precedence() {
    let text = "あいうえお。";
    let options = |alignment| LayoutOptions::new(EM).with_alignment(alignment);
    let plain = Paragraph::from(text);
    let with = |alignment| {
        let format = ParagraphFormat::new().with_alignment(alignment);
        plain.clone().with_format(format)
    };
    let unjustified = [
        TextAlignment::Start,
        TextAlignment::Center,
        TextAlignment::End,
    ];
    for alignment in unjustified {
        for other in [TextAlignment::Justify, TextAlignment::Start] {
            for mode in MODES {
                let frame = Frame::grid(mode, 5, 4);
                assert_eq!(
                    lines_of(&with(alignment), &options(other), frame),
                    lines_of(&plain, &options(alignment), frame)
                );
            }
        }
        // Without justified lines in the options, the page has no place for a hanging mark.
        let justified = with(TextAlignment::Justify);
        let expected = [("あいうえ", 0.0, 4.0), ("お。", 0.0, 1.5)];
        assert_lines(&justified, &options(alignment), 5, &expected);
    }
    let justified = options(TextAlignment::Justify);
    assert_lines(&plain, &justified, 5, &[(text, 0.0, 5.5)]);
}

/// Returns the sides of the ruby of `line` in ems from the edge of the page.
fn ruby_sides(line: Line<'_>, mode: WritingMode) -> (f32, f32) {
    let (mut start, mut end) = (f32::MAX, f32::MIN);
    for item in line.items() {
        let Item::Glyphs(run) = item else {
            continue;
        };
        if run.role() != Role::Ruby {
            continue;
        }
        for glyph in run.glyphs() {
            // The origin of an upright glyph is 0.88 em below the top of its box.
            let place = match mode {
                WritingMode::HorizontalTb => glyph.origin().x,
                WritingMode::VerticalRl => glyph.origin().y - 0.88 * run.size(),
            };
            start = start.min(place);
            end = end.max(place + run.size());
        }
    }
    (start / EM, end / EM)
}

/// Checks the sides of the first line of `paragraph` and those of its rubies in ems.
fn assert_first_line(
    paragraph: &Paragraph,
    alignment: TextAlignment,
    characters: u32,
    line: (f32, f32),
    ruby: (f32, f32),
) {
    let format = ParagraphFormat::new().with_alignment(alignment);
    let paragraph = paragraph.clone().with_format(format);
    for mode in MODES {
        let frame = Frame::grid(mode, characters, 4);
        let layout = lay_out(&paragraph, &LayoutOptions::new(EM), frame);
        let first = layout.line(0).expect("a line");
        let (start, end) = along(first.rect(), mode);
        let actual = [(start / EM, end / EM), ruby_sides(first, mode)];
        for (actual, expected) in actual.into_iter().zip([line, ruby]) {
            assert!(
                is_near(actual.0, expected.0) && is_near(actual.1, expected.1),
                "{:?} {alignment:?} {characters} {mode:?}: {actual:?} != {expected:?}",
                paragraph.as_str()
            );
        }
    }
}

#[test]
fn a_long_ruby_beside_room_is_in_the_center_of_its_base() {
    // Each ruby is two ems longer than its base.
    let ruby = "かきかきかき";
    let first = Paragraph::new().ruby("山", ruby).text("漢字");
    let last = Paragraph::new().text("漢字").ruby("川", ruby);
    let both = first.clone().ruby("川", ruby);
    let single = Paragraph::new().ruby("山", ruby);
    let (center, end) = (TextAlignment::Center, TextAlignment::End);
    for (paragraph, alignment, line, ruby) in [
        (&both, center, (2.0, 8.0), (1.0, 9.0)),
        (&both, end, (3.0, 10.0), (2.0, 10.0)),
        (&first, center, (3.5, 7.5), (2.5, 5.5)),
        (&first, end, (6.0, 10.0), (5.0, 8.0)),
        (&last, center, (2.5, 6.5), (4.5, 7.5)),
        // The base ends where the other lines do.
        (&last, end, (5.0, 10.0), (7.0, 10.0)),
        (&single, center, (4.5, 5.5), (3.5, 6.5)),
        (&single, end, (9.0, 10.0), (7.0, 10.0)),
    ] {
        assert_first_line(paragraph, alignment, 10, line, ruby);
    }
}

#[test]
fn a_long_ruby_without_room_starts_with_its_base() {
    // The ruby is half an em longer than its base. The kana take all of that, or a half of it.
    let paragraph = Paragraph::new().ruby("山", "かきか").text("かき");
    for (alignment, line, ruby) in [
        (TextAlignment::Center, (0.625, 3.625), (0.375, 1.875)),
        (TextAlignment::End, (1.0, 4.0), (0.75, 2.25)),
    ] {
        assert_first_line(&paragraph, alignment, 4, line, ruby);
        assert_first_line(&paragraph, alignment, 3, (0.0, 3.0), (0.0, 1.5));
    }
}

#[test]
fn unjustified_lines_have_the_same_characters() {
    let mut random = Random::new(32);
    let fonts = fonts();
    let mut moved = 0;
    for index in 0..500 {
        let options = random.options();
        let em = options.font_size();
        let paragraph = random.paragraphs().swap_remove(0);
        let (_, font) = &fonts[index % 2];
        let characters = 3 + random.below(24) as u32;
        let format = ParagraphFormat::new()
            .with_indent(3.0 * random.fraction())
            .with_end_indent(3.0 * random.fraction())
            .with_first_indent(3.0 * random.fraction())
            .with_rest_indent(3.0 * random.fraction());
        for mode in MODES {
            let lay_out = |alignment| {
                let format = format.clone().with_alignment(alignment);
                let paragraph = paragraph.clone().with_format(format);
                let document = Document::from_iter([paragraph.into()]);
                let frame = Frame::grid(mode, characters, 5);
                Layout::new(&document, font, &options, frame).expect("the document is laid out")
            };
            let start = lay_out(TextAlignment::Start);
            let has_ruby = paragraph
                .runs()
                .iter()
                .any(|run| run.decoration.ruby.is_some());
            for (alignment, share) in [(TextAlignment::Center, 0.5), (TextAlignment::End, 1.0)] {
                let other = lay_out(alignment);
                assert_eq!(other.line_count(), start.line_count(), "document {index}");
                for (line, expected) in other.lines().zip(start.lines()) {
                    assert_eq!(line.range(), expected.range(), "document {index}");
                    if has_ruby {
                        continue;
                    }
                    let own_indent = if line.index() == 0 {
                        format.first_indent
                    } else {
                        format.rest_indent
                    };
                    let length = characters as f32 * em;
                    let line_start = (format.indent + own_indent) * em;
                    if line_start + em > length - format.end_indent * em {
                        continue;
                    }
                    let (_, expected_end) = along(expected.rect(), mode);
                    let room = (length - format.end_indent * em - expected_end).max(0.0);
                    assert_shifted(line, expected, room * share, mode, em);
                    moved += 1;
                }
            }
        }
    }
    assert!(moved > 1000, "{moved} lines are compared");
}

#[test]
fn characters_are_found_where_they_stand() {
    let options = LayoutOptions::new(EM);
    for (alignment, start) in [
        (TextAlignment::Start, 2.0),
        (TextAlignment::Center, 5.0),
        (TextAlignment::End, 8.0),
    ] {
        let format = ParagraphFormat::new()
            .with_indent(2.0)
            .with_alignment(alignment);
        let paragraph = Paragraph::from("あい").with_format(format);
        for mode in MODES {
            let layout = lay_out(&paragraph, &options, Frame::grid(mode, 10, 4));
            let position = |offset| TextPosition { block: 0, offset };
            for (offset, place) in [(0, start), (3, start + 1.0), (6, start + 2.0)] {
                let caret = layout.caret(position(offset)).expect("a caret").rect;
                assert_eq!(along(caret, mode), (place * EM, place * EM));
            }
            let rects = layout.rects(PositionRange::new(position(3), position(6)));
            let expected = ((start + 1.0) * EM, (start + 2.0) * EM);
            assert_eq!(along(rects[0].rect, mode), expected);

            let line = layout.line(0).expect("a line").rect();
            let hit = |place: f32| {
                let point = match mode {
                    WritingMode::HorizontalTb => Point {
                        x: place * EM,
                        y: line.top + 1.0,
                    },
                    WritingMode::VerticalRl => Point {
                        x: line.left + 1.0,
                        y: place * EM,
                    },
                };
                let hit = layout.hit_test(0, point).expect("a page");
                (hit.position.offset, hit.is_inside)
            };
            assert_eq!(hit(start - 0.3), (0, false));
            assert_eq!(hit(start + 0.3), (0, true));
            assert_eq!(hit(start + 0.8), (3, true));
            assert_eq!(hit(start + 1.8), (6, true));
            assert_eq!(hit(start + 2.3), (6, false));
        }
    }
}

#[test]
fn an_indent_is_a_finite_length() {
    let format = ParagraphFormat::new;
    for value in [-1.0, f32::NAN, f32::INFINITY] {
        for (format, expected) in [
            (format().with_indent(value), "indent"),
            (format().with_end_indent(value), "end_indent"),
            (format().with_first_indent(value), "first_indent"),
            (format().with_rest_indent(value), "rest_indent"),
        ] {
            let paragraph = Paragraph::from("あ").with_format(format);
            let document = Document::from_iter([Paragraph::from("山川").into(), paragraph.into()]);
            let options = LayoutOptions::new(EM);
            let result = Layout::new(&document, &serif(), &options, Frame::continuous(100.0));
            assert!(
                matches!(
                    result,
                    Err(LayoutError::InvalidDocument { position, name, .. })
                        if name == expected && position == TextPosition::new(1, 0)
                ),
                "{expected} of {value}: {result:?}"
            );
        }
    }
}

#[test]
fn the_lines_after_a_paragraph_stand_where_those_of_a_plain_document_do() {
    let mut random = Random::new(33);
    let font = serif();
    for index in 0..300 {
        let options = random.options();
        let em = options.font_size();
        let line_count = 1 + random.below(9) as u32;
        let paragraphs: Vec<Paragraph> = random.paragraphs();
        let formats: Vec<ParagraphFormat> = (0..paragraphs.len())
            .map(|_| {
                ParagraphFormat::new()
                    .with_indent(random.below(3) as f32)
                    .with_lines_before(random.below(4) as u32)
                    .with_lines_after(random.below(4) as u32)
            })
            .collect();
        for mode in MODES {
            for frame in [
                Frame::grid(mode, 12, line_count),
                Frame::continuous(12.5 * em),
            ] {
                let blocks = paragraphs.iter().zip(&formats);
                let document = Document::from_iter(blocks.map(|(paragraph, format)| {
                    paragraph.clone().with_format(format.clone()).into()
                }));
                let layout = Layout::new(&document, &font, &options, frame)
                    .expect("the document is laid out");
                let metrics = layout.metrics();
                let place_of = |line: Line<'_>| {
                    let rect = line.rect();
                    let distance = match frame.writing_mode() {
                        WritingMode::HorizontalTb => rect.top,
                        WritingMode::VerticalRl => layout.page_size().width - rect.right,
                    };
                    let place = (distance - metrics.annotation_band) / metrics.line_height;
                    assert!((place - place.round()).abs() < 0.01, "document {index}");
                    place.round() as u32
                };
                // The place that the rules give to each line.
                let is_paged = frame != Frame::continuous(12.5 * em);
                let mut next = (0, 0);
                let mut after = 0;
                let mut previous_block = None;
                for line in layout.lines() {
                    let mut before = 0;
                    if previous_block != Some(line.block()) {
                        previous_block = Some(line.block());
                        before = formats[line.block()].lines_before;
                        next.1 += after;
                        after = formats[line.block()].lines_after;
                    }
                    if is_paged {
                        next.1 = next.1.min(line_count);
                        if next.1 + before >= line_count && next.1 > 0 {
                            next = (next.0 + 1, 0);
                        }
                        before = before.min(line_count - 1);
                    }
                    next.1 += before;
                    assert_eq!((line.page(), place_of(line)), next, "document {index}");
                    next.1 += 1;
                }
                let pages = layout.pages().map(|page| page.lines());
                assert!(pages.into_iter().all(|lines| !lines.is_empty()));
            }
        }
    }
}

#[test]
fn a_space_is_too_large_only_on_a_continuous_surface() {
    let format = ParagraphFormat::new().with_lines_before(u32::MAX);
    let document = Document::from_iter([Paragraph::from("あ").with_format(format).into()]);
    let lay_out = |frame| Layout::new(&document, &serif(), &LayoutOptions::new(EM), frame);
    let layout = lay_out(Frame::continuous(100.0));
    assert!(matches!(layout, Err(LayoutError::TooLarge)), "{layout:?}");
    for mode in MODES {
        let layout = lay_out(Frame::grid(mode, 5, 4)).expect("the document is laid out");
        assert_eq!((layout.page_count(), layout.line_count()), (1, 1));
    }
}
