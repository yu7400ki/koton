//! Where characters and lines of different sizes stand.

use koton::{
    Block, Decoration, Document, Emphasis, Frame, Image, Item, Layout, LayoutError, Line, Note,
    Paragraph, ParagraphFormat, Point, PositionRange, Role, Size, Table, TextPosition, WritingMode,
};

use crate::fixtures::{fonts, serif};
use crate::random::Random;
use crate::support::*;

/// Returns the start in ems of the character at `offset` along its line.
fn start_of(layout: &Layout, offset: usize) -> f32 {
    let position = |offset| TextPosition::new(0, offset);
    let rects = layout.rects(PositionRange::new(position(offset), position(offset + 3)));
    along(rects[0].rect, layout.frame().writing_mode()).0 / EM
}

#[test]
fn a_body_after_other_sizes_stands_at_a_place_again() {
    // JLREQ 4.2.4. The places are at 0, 1.7, 3.4, 5.1, and 6.8.
    assert_places(
        [body(), scaled("山川山川山川山川か", 0.8), body()],
        10,
        &[(0, 0.0, 1.0), (0, 1.7, 2.5), (0, 2.9, 3.7), (0, 5.1, 6.1)],
    );
    assert_places(
        [body(), scaled("山", 1.6), body()],
        10,
        &[(0, 0.0, 1.0), (0, 1.8, 3.4), (0, 5.1, 6.1)],
    );
    // The space after the small lines is exactly that of the body.
    assert_places(
        [body(), scaled("山", 0.4), scaled("山", 0.4), body()],
        10,
        &[(0, 0.0, 1.0), (0, 1.7, 2.1), (0, 2.3, 2.7), (0, 3.4, 4.4)],
    );
}

#[test]
fn a_line_height_of_a_paragraph_is_between_its_lines_only() {
    let format = |line_height| ParagraphFormat::new().with_line_height_ratio(line_height);
    let wide = |text: &str| Paragraph::from(text).with_format(format(2.0));
    assert_places(
        [body(), wide("山川山川山川山川"), wide("山"), body()],
        10,
        &[
            (0, 0.0, 1.0),
            (0, 1.7, 2.7),
            (0, 3.7, 4.7),
            (0, 5.7, 6.7),
            (0, 8.5, 9.5),
        ],
    );
    assert_places(
        [body(), body().with_format(format(LINE_HEIGHT)), body()],
        10,
        &[(0, 0.0, 1.0), (0, 1.7, 2.7), (0, 3.4, 4.4)],
    );
}

#[test]
fn a_line_height_that_is_nearly_that_of_the_body_is_the_same() {
    let text = "山\n".repeat(30);
    let format = ParagraphFormat::new().with_line_height_ratio(LINE_HEIGHT + 0.0005);
    for mode in MODES {
        let [plain, other] = [ParagraphFormat::new(), format.clone()].map(|format| {
            let paragraph = Paragraph::from(text.as_str()).with_format(format);
            let layout = lay_out([paragraph], Frame::grid(mode, 7, 40));
            layout.lines().map(|line| line.rect()).collect::<Vec<_>>()
        });
        assert_eq!(plain, other);
    }
}

#[test]
fn the_distance_of_many_lines_does_not_drift() {
    let text = "山\n".repeat(20_000);
    let paragraph = scaled(&text, 0.7);
    let layout = lay_out([paragraph], Frame::continuous(100.0));
    let pitch = 0.7 * 1.5 * EM;
    let first = layout.line(0).expect("a line").rect().top;
    for line in layout.lines() {
        let expected = first + line.index() as f32 * pitch;
        let top = line.rect().top;
        assert!(
            (top - expected).abs() <= expected * 1e-6,
            "{top} {expected}"
        );
    }
}

#[test]
fn a_page_has_a_line_after_any_space() {
    let format = ParagraphFormat::new().with_scale(0.8);
    // The characters of the last place end at 7.8.
    for (spaces, start) in [(1, 1.7), (3, 5.1), (4, 6.8), (5, 6.8), (30, 6.8)] {
        let small = body().with_format(format.clone().with_lines_before(spaces));
        assert_places([small.clone()], 5, &[(0, start, start + 0.8)]);
        if spaces > 3 {
            let expected = [(0, 0.0, 1.0), (1, start, start + 0.8)];
            assert_places([body(), small], 5, &expected);
        }
    }
}

#[test]
fn a_line_that_no_place_holds_stands_between_them() {
    for mode in MODES {
        // The size is as large as the page allows. The character and its ruby fill the page.
        let large = Paragraph::new().decorated("山", scale(100.0).with_ruby("か"));
        let layout = lay_out([large], Frame::grid(mode, 40, 2));
        let extent = page_extent(&layout);
        let (start, end) = across(&layout, layout.line(0).expect("a line").rect());
        let ruby = (end - start) / 2.0;
        assert!(start - ruby >= -0.2 && end <= extent + 0.2, "{start} {end}");
        assert_eq!(layout.page_count(), 1);
    }
}

#[test]
fn the_space_around_a_paragraph_is_added_to_that_between_two_sizes() {
    let format = ParagraphFormat::new()
        .with_scale(1.6)
        .with_lines_before(1)
        .with_lines_after(1);
    let large = body().with_format(format);
    assert_places(
        [body(), large.clone(), body()],
        10,
        &[(0, 0.0, 1.0), (0, 3.5, 5.1), (0, 8.5, 9.5)],
    );
    assert_places(
        [body(), large.clone(), large],
        10,
        &[(0, 0.0, 1.0), (0, 3.5, 5.1), (0, 9.3, 10.9)],
    );
}

#[test]
fn a_page_starts_with_the_larger_band_and_ends_with_the_characters() {
    let layout = lay_out([body()], Frame::grid(WritingMode::HorizontalTb, 7, 3));
    let band = layout.metrics().annotation_band / EM;
    let start = 0.6 * band;
    assert_places([scaled("山", 0.5)], 3, &[(0, 0.0, 0.5)]);
    // The characters of the last place end at 4.4. A line of 1.6 would end at 5.1.
    assert_places(
        [body(), body(), scaled("山", 1.6), body()],
        3,
        &[
            (0, 0.0, 1.0),
            (0, 1.7, 2.7),
            (1, start, start + 1.6),
            (1, 3.4, 4.4),
        ],
    );
    assert_places(
        [body(), body(), scaled("山", 0.8), body()],
        3,
        &[(0, 0.0, 1.0), (0, 1.7, 2.7), (0, 3.4, 4.2), (1, 0.0, 1.0)],
    );
}

#[test]
fn a_line_with_a_large_character_moves_only_when_it_overlaps_another() {
    let around = |place: f32, size: f32| {
        let center = place * LINE_HEIGHT + 0.5;
        (0, center - size / 2.0, center + size / 2.0)
    };
    let ruby = |size| scale(size).with_ruby("か");
    // The centers of two lines are 1.7 apart, or 3.4 after a move.
    for (large, place, after) in [
        (scale(1.2), 1.0, 2.0),
        (scale(2.4), 1.0, 2.0),
        (scale(2.5), 2.0, 4.0),
        (ruby(1.2), 1.0, 2.0),
        (ruby(1.3), 2.0, 3.0),
        (ruby(2.0), 2.0, 3.0),
        (ruby(0.5), 1.0, 2.0),
    ] {
        let size = large.scale.max(1.0);
        let line = Paragraph::new().decorated("山", large);
        let expected = [around(0.0, 1.0), around(place, size), around(after, 1.0)];
        assert_places([body(), line, body()], 10, &expected);
    }
    let with_ruby = Decoration::new().with_ruby("か");
    let with_mark = Decoration::new().with_emphasis(Emphasis::Standard);
    let with_both = with_ruby.clone().with_emphasis(Emphasis::Standard);
    for (next, size, place) in [
        (&with_ruby, 1.4, 2.0),
        (&with_ruby, 1.5, 3.0),
        (&with_mark, 1.4, 2.0),
        (&with_mark, 1.5, 3.0),
        (&with_both, 1.0, 2.0),
        (&with_both, 1.1, 3.0),
    ] {
        let line = Paragraph::new().decorated("山", scale(size));
        let next = Paragraph::new().decorated("川", next.clone());
        let expected = [around(0.0, 1.0), around(1.0, size), around(place, 1.0)];
        assert_places([body(), line, next], 10, &expected);
    }
}

#[test]
fn text_and_images_leave_a_page_that_ends_with_an_empty_place() {
    let format = |lines| ParagraphFormat::new().with_lines_after(lines);
    let large = |lines| {
        Paragraph::new()
            .decorated("山", scale(4.0))
            .with_format(format(lines))
    };
    let size = Some(Size {
        width: EM,
        height: EM,
    });
    for mode in MODES {
        for (lines, height) in [(1000, 2.0), (1000, LINE_HEIGHT), (3, 2.0)] {
            let page_of_last = |last: Block| {
                let lines_before = Paragraph::from("山\n山\n山\n山");
                let blocks = [lines_before.into(), large(lines).into(), last];
                let options = options().with_line_height(height * EM);
                let frame = Frame::grid(mode, 7, 8);
                let layout = Layout::new(&Document::from_iter(blocks), serif(), &options, frame);
                let layout = layout.expect("a layout");
                let line = layout.lines().last().expect("a line");
                line.page()
            };
            assert_eq!(page_of_last(body().into()), 1);
            assert_eq!(page_of_last(Image::new("image", size).into()), 1);
        }
    }
}

#[test]
fn a_large_character_is_on_its_page() {
    for mode in MODES {
        let large = Paragraph::new().decorated("山", scale(3.0).with_ruby("か"));
        let layout = lay_out([large, body()], Frame::grid(mode, 7, 5));
        let (start, end) = across(&layout, layout.line(0).expect("a line").rect());
        // The ruby is as wide as 1.5 characters of the body.
        assert!(start >= 1.49 * EM, "{start}");
        let band = layout.metrics().annotation_band;
        let place = ((start + end) / 2.0 - band - EM / 2.0) / (LINE_HEIGHT * EM);
        assert!(is_near(place, place.round()), "{place} is not a place");
    }
}

#[test]
fn a_size_is_limited_by_the_line_and_the_page() {
    for mode in MODES {
        let size_of = |paragraph: &Paragraph, characters, lines| {
            let layout = lay_out([paragraph.clone()], Frame::grid(mode, characters, lines));
            assert_eq!(layout.page_count(), 1);
            let (start, end) = across(&layout, layout.line(0).expect("a line").rect());
            assert!(start >= -0.01 && end <= page_extent(&layout) + 0.01);
            layout.glyph_runs().next().expect("a run").size() / EM
        };
        let layout = lay_out([body()], Frame::grid(mode, 40, 3));
        let metrics = layout.metrics();
        let lines = (metrics.annotation_band + (2.0 * LINE_HEIGHT + 1.0) * EM)
            / (metrics.annotation_band + EM);
        for paragraph in [
            scaled("山", 100.0),
            scaled("山", f32::MAX),
            Paragraph::new().decorated("山", scale(100.0)),
        ] {
            for (characters, line_count, expected) in [(3, 20, 3.0), (40, 3, lines), (1, 1, 1.0)] {
                let size = size_of(&paragraph, characters, line_count);
                assert!(is_near(size, expected), "{size} is not {expected}");
            }
        }
    }
}

#[test]
fn lines_of_other_sizes_hold_whole_characters() {
    let characters = "山".repeat(20);
    for mode in MODES {
        let sides_of = |format: ParagraphFormat, line| {
            let paragraph = Paragraph::from(characters.as_str()).with_format(format);
            let layout = lay_out([paragraph], Frame::grid(mode, 7, 20));
            let (start, end) = along(layout.line(line).expect("a line").rect(), mode);
            (start / EM, end / EM)
        };
        let format = ParagraphFormat::new;
        // The first indent is as long as characters of the paragraph, and the others are as long as
        // those of the body.
        let indented = format()
            .with_scale(0.5)
            .with_indent(1.0)
            .with_end_indent(1.0)
            .with_first_indent(1.0);
        for (format, line, (start, end)) in [
            // 8 characters. The rest is at the start.
            (format().with_scale(0.8), 0, (0.6, 7.0)),
            // 4 characters. The rest is at the end.
            (format().with_scale(1.6), 0, (0.0, 6.4)),
            (indented.clone(), 0, (1.5, 6.0)),
            (indented, 1, (1.0, 6.0)),
        ] {
            let sides = sides_of(format, line);
            assert!(
                is_near(sides.0, start) && is_near(sides.1, end),
                "{sides:?}"
            );
        }
    }
}

#[test]
fn a_mark_that_is_larger_than_the_body_does_not_hang() {
    let characters = "山".repeat(7);
    for mode in MODES {
        for (size, hangs) in [(0.8, true), (1.0, true), (1.2, false)] {
            let paragraph = Paragraph::from(characters.as_str())
                .decorated("。", scale(size))
                .text("山");
            let layout = lay_out([paragraph], Frame::grid(mode, 7, 5));
            let first = layout.line(0).expect("a line").range();
            let has_mark = layout.document().text(first).ends_with('。');
            assert_eq!(has_mark, hangs, "{size} in {mode:?}");
        }
    }
}

#[test]
fn the_space_of_punctuation_is_as_large_as_the_mark() {
    let start_after = |parts: &[(&str, f32)], mode| {
        let paragraph = parts.iter().fold(Paragraph::new(), |paragraph, part| {
            paragraph.decorated(part.0, scale(part.1))
        });
        let last: usize = parts[..parts.len() - 1]
            .iter()
            .map(|part| part.0.len())
            .sum();
        start_of(&lay_out([paragraph], Frame::grid(mode, 20, 5)), last)
    };
    for mode in MODES {
        for (parts, expected) in [
            (&[("山」", 1.0), ("山", 2.0)][..], 2.0),
            (&[("山」", 2.0), ("山", 1.0)], 4.0),
            (&[("山", 1.0), ("「", 2.0)], 2.0),
            (&[("山", 2.0), ("「", 1.0)], 2.5),
            // Both have a space, and the larger one is left.
            (&[("山」", 1.0), ("「", 2.0)], 2.5),
            (&[("山」", 2.0), ("「", 1.0)], 4.0),
            // The space between a bracket and a middle dot is that of the dot.
            (&[("山」", 1.0), ("・", 2.0)], 2.0),
            (&[("山」", 2.0), ("・", 1.0)], 3.25),
            (&[("山・", 1.0), ("「", 2.0)], 2.0),
            (&[("山・", 2.0), ("「", 1.0)], 4.0),
            // The full stop and the dot have a space.
            (&[("山。", 1.0), ("・", 2.0)], 3.0),
        ] {
            let start = start_after(parts, mode);
            assert!(is_near(start, expected), "{parts:?} in {mode:?}: {start}");
        }
    }
}

#[test]
fn the_space_beside_western_letters_is_as_large_as_the_japanese_character() {
    for mode in MODES {
        for (japanese, western) in [(1.0, 1.0), (1.0, 2.0), (2.0, 1.0)] {
            let paragraph = Paragraph::new()
                .decorated("山", scale(japanese))
                .decorated("kg", scale(western))
                .decorated("山", scale(japanese));
            let layout = lay_out([paragraph], Frame::grid(mode, 20, 5));
            let letters = lay_out(
                [Paragraph::new().decorated("kg", scale(western))],
                Frame::grid(mode, 20, 5),
            );
            let (_, letters) = along(letters.line(0).expect("a line").rect(), mode);
            let (_, end) = along(layout.line(0).expect("a line").rect(), mode);
            let spaces = (end - letters) / EM - 2.0 * japanese;
            assert!(
                is_near(spaces, 0.5 * japanese),
                "{mode:?}: {spaces} beside {japanese}"
            );
        }
    }
}

#[test]
fn boxes_of_every_size_have_the_same_center() {
    for mode in MODES {
        let paragraph = Paragraph::new()
            .text("山")
            .decorated("山", scale(2.0))
            .decorated("山", scale(0.5));
        let layout = lay_out([paragraph], Frame::grid(mode, 7, 5));
        let metrics = layout.metrics();
        let center = metrics.annotation_band + EM / 2.0;
        let mut sizes = Vec::new();
        for run in layout.glyph_runs().filter(|run| run.role() == Role::Body) {
            let size = run.size() / EM;
            sizes.push(size);
            let origin = run.glyphs().next().expect("a glyph").origin();
            if mode == WritingMode::HorizontalTb {
                let box_center = origin.y + (EM / 2.0 - metrics.character_ascent) * size;
                assert!(is_near(box_center, center), "{box_center} of {size}");
            }
        }
        sizes.sort_by(f32::total_cmp);
        assert_eq!(sizes, [0.5, 1.0, 2.0]);
        let (start, end) = across(&layout, layout.line(0).expect("a line").rect());
        assert!(is_near((start + end) / 2.0, center) && is_near(end - start, 2.0 * EM));
    }
}

#[test]
fn dashes_and_ellipses_of_two_sizes_are_two_runs() {
    for mode in MODES {
        for character in ["―", "…"] {
            for (size, expected) in [(1.0, 6), (0.8, 7)] {
                let paragraph = Paragraph::from("山".repeat(6).as_str())
                    .text(character)
                    .decorated(character, scale(size))
                    .text("山");
                let layout = lay_out([paragraph], Frame::grid(mode, 7, 5));
                let first = layout.line(0).expect("a line").range();
                let count = layout.document().text(first).chars().count();
                assert_eq!(count, expected, "{character} of {size}");
            }
        }
    }
}

#[test]
fn the_distance_of_two_rubies_is_that_of_the_larger_one() {
    for mode in MODES {
        for (first, second) in [(2.0, 1.0), (1.0, 2.0)] {
            let ruby = |size| scale(size).with_ruby("かきかき");
            let paragraph = Paragraph::from("山")
                .decorated("山", ruby(first))
                .decorated("川", ruby(second))
                .text("山");
            let layout = lay_out([paragraph], Frame::grid(mode, 30, 5));
            // A half of what the rubies have beyond their bases, and a half of the larger ruby.
            let space = start_of(&layout, 6) - start_of(&layout, 3) - first;
            assert!(is_near(space, 0.5 * (first + second) + 0.5), "{space}");
        }
    }
}

#[test]
fn ruby_does_not_cover_a_larger_character() {
    // The ruby is one em longer than its base. Without a character that it can cover, the spaces
    // beside the base are half an em.
    for mode in MODES {
        for (after, size, expected) in [
            ("か", 1.0, 2.25),
            ("か", 0.8, 2.1),
            ("か", 1.5, 3.0),
            ("」", 1.0, 2.25),
            ("」", 1.5, 3.0),
            // The space before the bracket and the ideographic space are blank.
            ("「", 1.5, 2.75),
            ("　", 1.5, 2.75),
        ] {
            let paragraph = Paragraph::from("山")
                .ruby("川", "かきかき")
                .decorated(after, scale(size))
                .text("山");
            let layout = lay_out([paragraph], Frame::grid(mode, 20, 5));
            let distance = start_of(&layout, 9) - start_of(&layout, 3);
            assert!(is_near(distance, expected), "{after} of {size}: {distance}");
        }
    }
}

#[test]
fn a_scale_is_a_positive_length() {
    for value in [0.0, -1.0, f32::NAN, f32::INFINITY] {
        let line_height = ParagraphFormat::new().with_line_height_ratio(value);
        for (paragraph, expected, offset) in [
            (scaled("山", value), "scale", 0),
            (
                Paragraph::from("山").decorated("川", scale(value)),
                "scale",
                3,
            ),
            (body().with_format(line_height), "line_height_ratio", 0),
        ] {
            let document = Document::from_iter([body().into(), paragraph.into()]);
            let result = Layout::new(&document, serif(), &options(), Frame::continuous(100.0));
            assert!(
                matches!(
                    result,
                    Err(LayoutError::InvalidDocument { position, name, .. })
                        if name == expected && position == TextPosition::new(1, offset)
                ),
                "{expected} of {value}: {result:?}"
            );
        }
    }
}

#[test]
fn the_lengths_of_an_image_are_positive() {
    let result = |document: Document| {
        Layout::new(&document, serif(), &options(), Frame::continuous(100.0)).map(|_| ())
    };
    for value in [0.0, -1.0, f32::NEG_INFINITY, f32::INFINITY, f32::NAN] {
        for (width, height, expected) in [(value, 1.0, "width"), (1.0, value, "height")] {
            let image = Image::new("image", Some(Size { width, height }));
            let of_text = Paragraph::from("山").image("川", image.clone());
            let table = Table::new().row([body(), of_text.clone()]);
            let in_note = |block| {
                let mut document = Document::from_iter([body().into()]);
                document.push_note(Note::from_iter([block]));
                document
            };
            let in_body = |block| Document::from_iter([body().into(), block]);
            let position = |offset| TextPosition::new(1, offset);
            for (document, expected_position) in [
                (in_body(image.clone().into()), position(0)),
                (in_body(of_text.clone().into()), position(3)),
                (in_body(table.into()), position(7)),
                (in_note(image.into()), TextPosition::in_note(0, 0, 0)),
            ] {
                let error = result(document).expect_err("a length is wrong");
                let LayoutError::InvalidDocument {
                    position,
                    name,
                    value: actual,
                } = error
                else {
                    panic!("{error:?}");
                };
                assert_eq!((position, name), (expected_position, expected));
                assert!(actual == value || actual.is_nan() && value.is_nan());
            }
        }
    }
    // The first wrong value in the text is that of the error.
    let image = Image::new(
        "image",
        Some(Size {
            width: 0.0,
            height: 1.0,
        }),
    );
    for (paragraph, expected) in [
        (
            Paragraph::new()
                .image("川", image.clone())
                .decorated("山", scale(-1.0)),
            "width",
        ),
        (
            Paragraph::new()
                .decorated("山", scale(-1.0))
                .image("川", image),
            "scale",
        ),
    ] {
        let error = result(Document::from_iter([paragraph.into()]));
        assert!(
            matches!(error, Err(LayoutError::InvalidDocument { name, .. }) if name == expected)
        );
    }
    let unknown = Document::from_iter([Image::new("image", None).into()]);
    assert_eq!(result(unknown), Ok(()));
}

#[test]
fn characters_of_every_size_are_found_where_they_stand() {
    for mode in MODES {
        let paragraph = Paragraph::from("山").decorated("川", scale(2.0));
        let layout = lay_out([paragraph], Frame::grid(mode, 7, 5));
        let rect = layout.line(0).expect("a line").rect();
        let (start, end) = along(rect, mode);
        assert!(is_near(start, 0.0) && is_near(end, 3.0 * EM));
        for (place, offset) in [(0.3, 0), (1.4, 3), (2.6, 6)] {
            let point = match mode {
                WritingMode::HorizontalTb => Point {
                    x: place * EM,
                    y: rect.top + 1.0,
                },
                WritingMode::VerticalRl => Point {
                    x: rect.left + 1.0,
                    y: place * EM,
                },
            };
            let hit = layout.hit_test(0, point).expect("a page");
            assert_eq!((hit.position.offset, hit.is_inside), (offset, true));
        }
    }
}

/// Returns the start of the ruby of `line` across the lines.
fn ruby_start(layout: &Layout, line: Line<'_>) -> Option<f32> {
    let metrics = layout.metrics();
    let starts = line.items().filter_map(|item| match item {
        Item::Glyphs(run) if run.role() == Role::Ruby => {
            let share = run.size() / metrics.font_size;
            Some(match layout.frame().writing_mode() {
                WritingMode::HorizontalTb => {
                    run.glyphs().next()?.origin().y - metrics.character_ascent * share
                }
                WritingMode::VerticalRl => {
                    across(layout, line.rect()).0 - metrics.character_band * share
                }
            })
        }
        _ => None,
    });
    starts.reduce(f32::min)
}

#[test]
fn ruby_of_another_size_does_not_cover_the_line_before_it() {
    let mut random = Random::new(41);
    let font = serif();
    let mut compared = 0;
    for index in 0..300 {
        let blocks = random.paragraphs().into_iter().map(|paragraph| {
            let scale = 0.5 + 2.0 * random.fraction();
            let format = ParagraphFormat::new().with_scale(scale);
            paragraph.with_format(format).into()
        });
        let document = Document::from_iter(blocks);
        for mode in MODES {
            let frame = Frame::grid(mode, 20, 12);
            let layout = Layout::new(&document, &font, &options(), frame).expect("a layout");
            let lines: Vec<_> = layout.lines().collect();
            for pair in lines.windows(2) {
                let (_, end) = across(&layout, pair[0].rect());
                let start = ruby_start(&layout, pair[1]);
                if let Some(start) = start.filter(|_| pair[0].page() == pair[1].page()) {
                    assert!(
                        start >= end - 0.02 * EM,
                        "document {index}: {start} < {end}"
                    );
                    compared += 1;
                }
            }
        }
    }
    assert!(compared > 500, "{compared} rubies are compared");
}

#[test]
fn lines_of_the_body_stand_at_the_places_of_a_plain_document() {
    let mut random = Random::new(42);
    let (mut of_body, mut others) = (0, 0);
    for index in 0..400 {
        let options = random.options();
        let document = random.document(options.font_size());
        let line_count = 2 + random.below(20) as u32;
        let (_, font) = &fonts()[index % 2];
        for mode in MODES {
            let frame = Frame::grid(mode, 14, line_count);
            let layout = Layout::new(&document, font, &options, frame).expect("a layout");
            let metrics = layout.metrics();
            let tolerance = 0.02 * metrics.font_size;
            let mut previous = (0, 0.0);
            for line in layout.lines() {
                let context = format!("document {index} {mode:?} line {}", line.index());
                let (start, end) = across(&layout, line.rect());
                let is_on_page = start >= -tolerance && end <= page_extent(&layout) + tolerance;
                assert!(is_on_page, "{context}: from {start} to {end}");
                let center = (start + end) / 2.0;
                let place = (line.page(), center);
                assert!(previous < place, "{context}: {place:?} after {previous:?}");
                previous = place;
                let Block::Paragraph(paragraph) = &document.blocks()[line.block()] else {
                    continue;
                };
                let format = paragraph.format();
                let is_between_places = format.scale != 1.0
                    || format.line_height_ratio.is_some()
                    || format.line_span.is_some()
                    || figure_of(document.blocks(), line.block()).is_some();
                if is_between_places {
                    others += 1;
                    continue;
                }
                let distance = center - metrics.annotation_band - metrics.character_band / 2.0;
                let place = distance / metrics.line_height;
                let is_large = end - start > metrics.character_band + tolerance;
                assert!(
                    is_large || (place - place.round()).abs() < 0.02,
                    "{context}: {place} is not a place"
                );
                of_body += 1;
            }
        }
    }
    assert!(
        of_body > 500 && others > 500,
        "{of_body} and {others} lines"
    );
}

#[test]
fn a_point_between_two_lines_is_beside_the_nearer_one() {
    // The annotations of the small line are between 1.2 and 1.7 from the start of the first line.
    for mode in MODES {
        let layout = lay_out([body(), scaled("山", 0.5)], Frame::grid(mode, 7, 5));
        let first = layout.line(0).expect("a line").rect();
        for (distance, expected) in [(0.9, 0), (1.05, 0), (1.25, 1), (1.8, 1)] {
            let point = match mode {
                WritingMode::HorizontalTb => Point {
                    x: 1.0,
                    y: first.top + distance * EM,
                },
                WritingMode::VerticalRl => Point {
                    x: first.right - distance * EM,
                    y: 1.0,
                },
            };
            let hit = layout.hit_test(0, point).expect("a page");
            assert_eq!(hit.line, expected, "{distance} in {mode:?}");
        }
    }
}
