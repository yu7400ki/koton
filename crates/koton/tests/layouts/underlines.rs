//! Where underlines stand, and what they move.

use koton::{
    Block, Decoration, Document, Emphasis, Frame, Image, Layout, LayoutOptions, Paragraph,
    ParagraphFormat, PositionRange, Role, Shape, ShapeKind, Size, TextPosition, Underline,
    WritingMode,
};

use crate::fixtures::{minimal_fonts, serif};
use crate::random::Random;
use crate::support::*;
use WritingMode::{HorizontalTb, VerticalRl};

fn plain() -> Decoration {
    Decoration::new()
}

fn underlined() -> Decoration {
    Decoration::new().with_underline(Underline::Solid)
}

fn underlines(layout: &Layout) -> Vec<Shape> {
    let shapes = layout.shapes();
    shapes
        .filter(|shape| shape.role == Role::Underline)
        .collect()
}

/// Lays out one paragraph with these parts in lines of 20 characters.
fn lay_out_parts(parts: &[(&str, Decoration)], mode: WritingMode) -> Layout {
    let paragraph = parts.iter().fold(Paragraph::new(), |paragraph, part| {
        paragraph.decorated(part.0, part.1.clone())
    });
    lay_out([paragraph], Frame::grid(mode, 20, 5))
}

/// The index of the line of an underline and its sides, which [`sides`] measures.
type Sides = (usize, [f32; 4]);

/// Returns the index of the line and the sides of each underline: along the line in ems, and across
/// it in ems from the center of the characters of the line toward the underline.
fn sides(layout: &Layout) -> Vec<Sides> {
    let mode = layout.frame().writing_mode();
    let sides = |shape: Shape| {
        assert_eq!(shape.kind, ShapeKind::Rectangle);
        let line = layout.line(shape.line).expect("a line").rect();
        let (first, last) = match mode {
            HorizontalTb => {
                let center = (line.top + line.bottom) / 2.0;
                (shape.rect.top - center, shape.rect.bottom - center)
            }
            VerticalRl => {
                let center = (line.left + line.right) / 2.0;
                (shape.rect.left - center, shape.rect.right - center)
            }
        };
        let (start, end) = along(shape.rect, mode);
        (shape.line, [start, end, first, last].map(|side| side / EM))
    };
    underlines(layout).into_iter().map(sides).collect()
}

fn assert_sides(layout: &Layout, expected: &[Sides]) {
    let actual = sides(layout);
    let is_equal = |(a, b): (&Sides, &Sides)| {
        a.0 == b.0 && a.1.iter().zip(b.1).all(|(a, b)| (a - b).abs() < 0.001)
    };
    assert!(
        actual.len() == expected.len() && actual.iter().zip(expected).all(is_equal),
        "{:?}: {actual:?} are not at {expected:?}",
        layout.frame().writing_mode()
    );
}

#[test]
fn an_underline_reaches_from_the_first_character_to_the_last_one() {
    for mode in MODES {
        for (parts, expected) in [
            // The line is in the middle of the tenth of an em beside the characters.
            (
                vec![("か", plain()), ("山川", underlined()), ("か", plain())],
                vec![(1.0, 3.0)],
            ),
            // The spaces of punctuation inside have it, and those at the ends do not.
            (
                vec![
                    ("か、", plain()),
                    ("「山、「川」", underlined()),
                    ("「か", plain()),
                ],
                vec![(2.0, 6.5)],
            ),
            (vec![("山　川", underlined())], vec![(0.0, 3.0)]),
            // A dash, two digits in one em of vertical lines, and a word.
            (vec![("か――", underlined())], vec![(0.0, 3.0)]),
            // Neighbors share one line.
            (
                vec![
                    ("山", underlined()),
                    ("川", underlined().with_emphasis(Emphasis::Standard)),
                    ("か", plain()),
                    ("山", underlined()),
                ],
                vec![(0.0, 2.0), (3.0, 4.0)],
            ),
            (vec![("", underlined()), ("山", plain())], vec![]),
            // The size of a space at the end does not count.
            (
                vec![("山", underlined()), ("　", underlined().with_scale(2.0))],
                vec![(0.0, 1.0)],
            ),
        ] {
            let layout = lay_out_parts(&parts, mode);
            let expected: Vec<_> = expected
                .into_iter()
                .map(|(start, end)| (0, [start, end, 0.53, 0.57]))
                .collect();
            assert_sides(&layout, &expected);
        }
    }
    let digits = lay_out_parts(&[("か", plain()), ("12", underlined())], VerticalRl);
    assert_sides(&digits, &[(0, [1.0, 2.0, 0.53, 0.57])]);
}

#[test]
fn each_line_of_the_text_has_an_underline() {
    let text = "山".repeat(9) + "　";
    let format = ParagraphFormat::new().with_indent(1.0).with_end_indent(1.0);
    for mode in MODES {
        let paragraph = Paragraph::new()
            .decorated(&text, underlined())
            .with_format(format.clone());
        // A line holds 5 characters between the indents. The space at the end has no underline.
        let layout = lay_out([paragraph], Frame::grid(mode, 7, 5));
        let sides = |end| [1.0, end, 0.53, 0.57];
        assert_sides(&layout, &[(0, sides(6.0)), (1, sides(5.0))]);
        // The mark that hangs outside the line has one.
        let hanging = Paragraph::new().decorated("山山山山山山山。山", underlined());
        let layout = lay_out([hanging], Frame::grid(mode, 7, 5));
        let sides = |end| [0.0, end, 0.53, 0.57];
        assert_sides(&layout, &[(0, sides(7.5)), (1, sides(1.0))]);
    }
}

#[test]
fn characters_of_different_sizes_share_the_underline_of_the_largest() {
    let large = |scale| underlined().with_scale(scale);
    for mode in MODES {
        for (parts, expected) in [
            (
                vec![("山", large(1.0)), ("川", large(2.0)), ("山", large(0.5))],
                [0.0, 3.5, 1.06, 1.14],
            ),
            // The larger character has no underline.
            (
                vec![("山", large(1.0)), ("川", plain().with_scale(2.0))],
                [0.0, 1.0, 0.53, 0.57],
            ),
            (vec![("山", large(0.5))], [0.0, 0.5, 0.265, 0.285]),
        ] {
            assert_sides(&lay_out_parts(&parts, mode), &[(0, expected)]);
        }
    }
}

/// Returns the distances in ems from the center of the line to the centers of the em boxes or the
/// origins of the glyphs with `role`, toward the annotations.
fn annotation_distances(layout: &Layout, role: Role) -> Vec<f32> {
    let line = layout.line(0).expect("a line").rect();
    let runs = layout.glyph_runs().filter(|run| run.role() == role);
    let glyphs = runs.flat_map(|run| run.glyphs());
    let distances = glyphs.map(|glyph| match layout.frame().writing_mode() {
        HorizontalTb => (line.top + line.bottom) / 2.0 - glyph.origin().y,
        VerticalRl => glyph.origin().x - (line.left + line.right) / 2.0,
    });
    distances.map(|distance| distance / EM).collect()
}

#[test]
fn an_underline_of_a_vertical_line_is_between_the_characters_and_their_annotations() {
    let ruby = |decoration: Decoration| decoration.with_ruby("か");
    let mark = |decoration: Decoration| decoration.with_emphasis(Emphasis::Standard);
    for mode in MODES {
        let expected = match mode {
            HorizontalTb => 0.0,
            VerticalRl => 0.1,
        };
        for (decoration, role) in [
            (ruby(plain()), Role::Ruby),
            (mark(plain()), Role::Emphasis),
            (ruby(mark(plain())), Role::Ruby),
            (ruby(mark(plain())), Role::Emphasis),
        ] {
            let distance = |decoration: Decoration| {
                let layout = lay_out_parts(&[("山", decoration), ("川", plain())], mode);
                annotation_distances(&layout, role)[0]
            };
            let moved = decoration.clone().with_underline(Underline::Solid);
            let actual = distance(moved) - distance(decoration);
            assert!((actual - expected).abs() < 0.001, "{mode:?}: {actual}");
        }
    }
    // The underline is beside the box of the larger character, 1.1 from the center.
    let distance = |parts: &[(&str, Decoration)]| {
        annotation_distances(&lay_out_parts(parts, VerticalRl), Role::Ruby)[0]
    };
    let alone = distance(&[("山", ruby(plain()))]);
    let beside_large = distance(&[
        ("山", ruby(underlined())),
        ("川", underlined().with_scale(2.0)),
    ]);
    assert!((beside_large - alone - 0.7).abs() < 0.001, "{beside_large}");
}

#[test]
fn ruby_does_not_cover_the_underline_of_its_neighbor() {
    // The ruby is half an em longer than its base.
    let start_of_last = |neighbor: Decoration, base: Decoration, mode| {
        let ruby = base.with_ruby("かかか");
        let parts = [("か", neighbor.clone()), ("山", ruby), ("か", neighbor)];
        let layout = lay_out_parts(&parts, mode);
        let position = |offset| TextPosition { block: 0, offset };
        let rects = layout.rects(PositionRange::new(position(6), position(9)));
        along(rects[0].rect, mode).0 / EM
    };
    for (neighbor, base, horizontal, vertical) in [
        (plain(), plain(), 2.0, 2.0),
        (underlined(), plain(), 2.0, 2.5),
        (plain(), underlined(), 2.0, 2.0),
        (underlined(), underlined(), 2.0, 2.0),
    ] {
        for (mode, expected) in [(HorizontalTb, horizontal), (VerticalRl, vertical)] {
            let start = start_of_last(neighbor.clone(), base.clone(), mode);
            assert!(is_near(start, expected), "{mode:?}: {start}");
        }
    }
}

#[test]
fn an_underline_does_not_leave_the_page() {
    let paragraph = || Paragraph::new().decorated("山", underlined());
    // The boxes of the lines end at 2.0 and 3.7.
    let height = 3.7;
    let page = |mode, extent: f32| match mode {
        HorizontalTb => Frame::page(mode, 10.0 * EM, extent * EM),
        VerticalRl => Frame::page(mode, extent * EM, 10.0 * EM),
    };
    for (frame, last) in [
        (Frame::grid(HorizontalTb, 10, 2), height),
        (Frame::continuous(10.0 * EM), height),
        (page(HorizontalTb, 4.41), 3.77),
        (Frame::grid(VerticalRl, 10, 2), 2.67),
        (page(VerticalRl, 3.75), 2.67),
    ] {
        let layout = lay_out([paragraph(), paragraph()], frame);
        assert_eq!(layout.page_count(), 1, "{frame:?}");
        let first = match frame.writing_mode() {
            HorizontalTb => 2.07,
            VerticalRl => 0.97,
        };
        for (underline, end) in underlines(&layout).into_iter().zip([first, last]) {
            let sides = across(&layout, underline.rect);
            assert!(
                (sides.0 / EM - (end - 0.04)).abs() < 0.001 && (sides.1 / EM - end).abs() < 0.001,
                "{frame:?}: {sides:?} does not end at {end}"
            );
            assert!(sides.1 <= page_extent(&layout), "{sides:?}");
        }
    }
}

#[test]
fn a_dash_stays_in_the_middle_of_a_line_that_leaves_its_page() {
    let fonts = minimal_fonts();
    let (_, font) = fonts
        .iter()
        .find(|(name, _)| *name == "no-dash-characters.ttf")
        .expect("the font without dashes");
    let document = Document::from_iter([Paragraph::from("――").into()]);
    let options = LayoutOptions::new(EM).with_line_height(LINE_HEIGHT * EM);
    let distance = |height: f32| {
        let frame = Frame::page(HorizontalTb, 10.0 * EM, height * EM);
        let layout = Layout::new(&document, font, &options, frame).expect("a layout");
        let shape = layout.shapes().next().expect("a dash");
        assert_eq!(shape.role, Role::Body);
        shape.rect.top - layout.line(0).expect("a line").rect().top
    };
    assert!((distance(1.0) - distance(10.0)).abs() < 0.001);
}

/// Checks the places of three lines, one with each of `decorations`.
fn assert_places_of_lines(decorations: [Decoration; 3], mode: WritingMode, expected: [f32; 3]) {
    let lines = decorations
        .clone()
        .map(|decoration| Paragraph::new().decorated("山", decoration));
    let layout = lay_out(lines, Frame::grid(mode, 7, 12));
    let band = layout.metrics().annotation_band;
    for (line, expected) in layout.lines().zip(expected) {
        let (start, end) = across(&layout, line.rect());
        let place = ((start + end) / 2.0 - band - EM / 2.0) / (LINE_HEIGHT * EM);
        assert!(
            is_near(place, expected),
            "{decorations:?} in {mode:?}: line {} is at {place}, not at {expected}",
            line.index()
        );
    }
}

#[test]
fn larger_characters_do_not_overlap_an_underline() {
    let scaled = |scale| plain().with_scale(scale);
    let lined = |scale| underlined().with_scale(scale);
    let both = |decoration: Decoration| {
        let decoration = decoration.with_ruby("か");
        decoration.with_emphasis(Emphasis::Standard)
    };
    // The centers of two lines are 1.7 apart, or 3.4 after a move.
    for (decorations, horizontal, vertical) in [
        // Without an underline, a character of 2.4 does not move, and one of 2.5 does.
        (
            [plain(), scaled(2.4), plain()],
            [0.0, 1.0, 2.0],
            [0.0, 1.0, 2.0],
        ),
        // The underline of the larger character: 0.5 and 0.6 times its size.
        (
            [plain(), lined(1.9), plain()],
            [0.0, 1.0, 2.0],
            [0.0, 1.0, 2.0],
        ),
        (
            [plain(), lined(2.1), plain()],
            [0.0, 1.0, 3.0],
            [0.0, 2.0, 3.0],
        ),
        // That of the line beside it: 0.6 and half its size.
        (
            [underlined(), scaled(2.1), plain()],
            [0.0, 1.0, 2.0],
            [0.0, 1.0, 2.0],
        ),
        (
            [underlined(), scaled(2.3), plain()],
            [0.0, 2.0, 3.0],
            [0.0, 1.0, 2.0],
        ),
        (
            [plain(), scaled(2.1), underlined()],
            [0.0, 1.0, 2.0],
            [0.0, 1.0, 2.0],
        ),
        (
            [plain(), scaled(2.3), underlined()],
            [0.0, 1.0, 2.0],
            [0.0, 1.0, 3.0],
        ),
        // Ruby and a mark beyond the underline do not leave the band of one em.
        (
            [plain(), both(lined(1.9)), plain()],
            [0.0, 2.0, 3.0],
            [0.0, 2.0, 3.0],
        ),
        (
            [plain(), both(lined(1.95)), plain()],
            [0.0, 3.0, 4.0],
            [0.0, 3.0, 4.0],
        ),
        // Lines of characters of the body do not move.
        (
            [both(underlined()), both(underlined()), underlined()],
            [0.0, 1.0, 2.0],
            [0.0, 1.0, 2.0],
        ),
    ] {
        assert_places_of_lines(decorations.clone(), HorizontalTb, horizontal);
        assert_places_of_lines(decorations, VerticalRl, vertical);
    }
}

#[test]
fn the_annotations_of_small_characters_beside_a_large_one_do_not_overlap_the_line_before() {
    // The ruby starts at 0.6 times 1.6 and is half an em wide, so that it reaches 1.46.
    let parts = |underline: bool| {
        let decorate = |decoration: Decoration| match underline {
            true => decoration.with_underline(Underline::Solid),
            false => decoration,
        };
        let paragraph = Paragraph::new()
            .decorated("山", decorate(plain().with_ruby("か")))
            .decorated("川", decorate(plain().with_scale(1.6)));
        [body(), paragraph]
    };
    for (underline, expected) in [(false, 1.0), (true, 2.0)] {
        let layout = lay_out(parts(underline), Frame::grid(VerticalRl, 7, 9));
        let [first, second] = [0, 1].map(|line| {
            let (start, end) = across(&layout, layout.line(line).expect("a line").rect());
            (start + end) / 2.0
        });
        let places = (second - first) / (LINE_HEIGHT * EM);
        assert!(is_near(places, expected), "{places} is not {expected}");
    }
}

#[test]
fn a_character_of_any_size_with_all_annotations_is_on_its_page() {
    let decoration = underlined().with_scale(100.0).with_ruby("か");
    let paragraph =
        Paragraph::new().decorated("山", decoration.with_emphasis(Emphasis::BlackCircle));
    for mode in MODES {
        for lines in 1..6 {
            let layout = lay_out([paragraph.clone()], Frame::grid(mode, 40, lines));
            let (start, end) = across(&layout, layout.line(0).expect("a line").rect());
            assert!(start >= 0.0 && end <= page_extent(&layout) + 0.01 * EM);
            let line = across(&layout, underlines(&layout)[0].rect);
            assert!(line.0 >= 0.0 && line.1 <= page_extent(&layout), "{line:?}");
        }
    }
}

#[test]
fn an_image_is_after_the_underline_of_the_line_before_it() {
    let layout = |decoration: Decoration, mode, extent: f32| {
        let (width, height) = match mode {
            HorizontalTb => (EM, extent * EM),
            VerticalRl => (extent * EM, EM),
        };
        let image = Image::new("image", Some(Size { width, height }));
        let line = Paragraph::new().decorated("山", decoration);
        let blocks: [Block; 3] = [line.into(), image.into(), body().into()];
        lay_out(blocks, Frame::grid(mode, 7, 9))
    };
    // The room is from the end of the characters at 2.0 to a place after 1.7 for each line. The small
    // image is in the middle between that end and the characters of the next line at 6.1.
    for (decoration, mode, start, next) in [
        (plain(), HorizontalTb, 3.3, 3.0),
        (underlined(), HorizontalTb, 3.35, 4.0),
        (underlined(), VerticalRl, 3.3, 3.0),
    ] {
        let small = layout(decoration.clone(), mode, 1.5);
        let image = small.images().next().expect("an image");
        let actual = across(&small, image.rect).0 / EM;
        assert!((actual - start).abs() < 0.001, "{mode:?}: {actual}");
        // An image of 3.05 fits only without the place of the underline.
        let large = layout(decoration, mode, 3.05);
        let last = across(&large, large.line(2).expect("a line").rect()).0 / EM;
        assert!(is_near(last, 1.0 + next * LINE_HEIGHT), "{mode:?}: {last}");
    }
}

/// Returns the largest font size of the characters of `line` in `bytes`, except the spaces at its end.
fn largest_size(paragraph: &Paragraph, bytes: std::ops::Range<usize>, body: f32) -> f32 {
    let runs = paragraph.runs().iter().filter(|run| {
        let (start, end) = (
            run.bytes.start.max(bytes.start),
            run.bytes.end.min(bytes.end),
        );
        start < end
    });
    let sizes = runs.map(|run| run.decoration.scale);
    sizes.fold(0.0_f32, f32::max) * paragraph.format().scale * body
}

#[test]
fn underlines_of_any_document_are_beside_their_characters() {
    let mut random = Random::new(61);
    let mut count = 0;
    for index in 0..600 {
        let options: LayoutOptions = random.options();
        let document: Document = random.document(options.font_size());
        for frame in random.frames(options.font_size()) {
            let layout = Layout::new(&document, &serif(), &options, frame).expect("a layout");
            let mode = frame.writing_mode();
            let mut shapes = underlines(&layout).into_iter().peekable();
            for line in layout.lines() {
                let Block::Paragraph(paragraph) = &document.blocks()[line.block()] else {
                    continue;
                };
                let start = line.range().start().offset;
                let end = match line.range().end() {
                    end if end.block == line.block() => end.offset,
                    _ => paragraph.as_str().len(),
                };
                let mut parts: Vec<std::ops::Range<usize>> = Vec::new();
                for run in paragraph.runs() {
                    let part = run.bytes.start.max(start)..run.bytes.end.min(end);
                    if run.decoration.underline.is_none() || part.is_empty() {
                        continue;
                    }
                    match parts.last_mut() {
                        Some(last) if last.end == part.start => last.end = part.end,
                        _ => parts.push(part),
                    }
                }
                for part in parts {
                    let position = |offset| TextPosition {
                        block: line.block(),
                        offset,
                    };
                    let range = PositionRange::new(position(part.start), position(part.end));
                    let rects = layout.rects(range);
                    let rects: Vec<_> = rects
                        .iter()
                        .filter(|rect| rect.line == line.index())
                        .collect();
                    let Some(shape) = shapes.next_if(|shape| shape.line == line.index()) else {
                        assert!(rects.is_empty(), "{index}: {part:?} has no underline");
                        continue;
                    };
                    count += 1;
                    let [rect] = rects[..] else {
                        panic!("{index}: {rects:?} is not one rectangle");
                    };
                    let tolerance = 0.01 * options.font_size();
                    let (box_start, box_end) = along(rect.rect, mode);
                    let (start, end) = along(shape.rect, mode);
                    assert!(
                        (start - box_start).abs() < tolerance,
                        "{index}: {shape:?}, {rect:?}"
                    );
                    assert!(end <= box_end + tolerance, "{index}: {shape:?}, {rect:?}");
                    let (first, last) = across(&layout, shape.rect);
                    let largest = largest_size(paragraph, part, options.font_size());
                    assert!(
                        last - first <= 0.04 * largest + tolerance,
                        "{index}: {shape:?}"
                    );
                    let line_end = across(&layout, line.rect()).1;
                    if line_end <= page_extent(&layout) + tolerance {
                        assert!(first >= -tolerance, "{index}: {shape:?}");
                        assert!(
                            last <= page_extent(&layout) + tolerance,
                            "{index}: {shape:?}"
                        );
                    }
                }
            }
            assert_eq!(shapes.next(), None, "{index}");
        }
    }
    assert!(count > 1000, "{count}");
}
