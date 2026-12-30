//! Tests of what the layout does without the glyphs and values that fonts can lack.

use super::test_support::*;
use crate::document::{Block, Decoration, Document, Emphasis, Paragraph};
use crate::drawing::{GlyphOrientation, Item, Role, ShapeKind};
use crate::font::{Font, Substitution};
use crate::geometry::{Point, Rect};
use crate::layout::Layout;
use crate::options::{Frame, LayoutOptions, WritingMode};
use crate::position::{PositionRange, TextPosition};

use Substitution::*;
use WritingMode::{HorizontalTb, VerticalRl};

macro_rules! minimal {
    ($name:literal) => {
        minimal!($name, "ttf")
    };
    ($name:literal, $extension:literal) => {
        Font::from_data(
            include_bytes!(concat!(
                "../../../../fixtures/fonts/minimal/",
                $name,
                ".",
                $extension
            )),
            0,
        )
        .expect("the font loads")
    };
}

const EM: f32 = 100.0;

/// The width of the pages of vertical lines: the annotations of a line, and the line.
const WIDTH: f32 = 2.0 * EM;

/// The start of the characters of a horizontal line across it.
const TOP: f32 = EM;

/// Something that is drawn and the rectangle of its ink on the page.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Drawn {
    what: What,
    role: Role,
    ink: Rect,
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum What {
    /// The glyph for the first character, and its size.
    Glyph(char, f32),
    Shape(ShapeKind),
}

/// Lays `paragraph` out in lines of `characters` characters on one page.
fn lay_out(font: &Font, paragraph: Paragraph, mode: WritingMode, characters: u32) -> Layout {
    let document = Document::from_iter([Block::from(paragraph)]);
    let options = LayoutOptions::new(EM).with_line_height(3.0 * EM);
    let frame = Frame::grid(mode, characters, 1);
    Layout::new(&document, font, &options, frame).expect("the layout succeeds")
}

fn drawn_items(font: &Font, layout: &Layout) -> Vec<Drawn> {
    let mut drawn = Vec::new();
    for item in layout.pages().flat_map(|page| page.items()) {
        match item {
            Item::Glyphs(run) => drawn.extend(run.glyphs().map(|glyph| {
                let [left, top, right, bottom] = glyph_ink(font, glyph.id(), run.size());
                let (x, y) = (glyph.origin().x, glyph.origin().y);
                let ink = match run.orientation() {
                    GlyphOrientation::Upright => [x + left, y + top, x + right, y + bottom],
                    GlyphOrientation::Sideways => [x - bottom, y + left, x - top, y + right],
                };
                let character = glyph.text().and_then(|text| text.chars().next());
                Drawn {
                    what: What::Glyph(character.unwrap_or(' '), run.size()),
                    role: run.role(),
                    ink: Rect {
                        left: ink[0],
                        top: ink[1],
                        right: ink[2],
                        bottom: ink[3],
                    },
                }
            })),
            Item::Shape(shape) => drawn.push(Drawn {
                what: What::Shape(shape.kind),
                role: shape.role,
                ink: shape.rect,
            }),
            Item::Image(_) => {}
        }
    }
    drawn
}

/// Returns what is drawn for `paragraph` in a line that is long enough for it.
fn draw(font: &Font, paragraph: impl Into<Paragraph>, mode: WritingMode) -> Vec<Drawn> {
    drawn_items(font, &lay_out(font, paragraph.into(), mode, 20))
}

/// Checks the ink of `drawn`: the start and the end along the line, and the sides across it from
/// the side of the annotations.
fn assert_ink(drawn: &Drawn, mode: WritingMode, along: (f32, f32), across: (f32, f32)) {
    let (start, end) = drawn.ink.along(mode);
    let (first, last) = drawn.ink.across(mode);
    let (first, last) = match mode {
        HorizontalTb => (first - TOP, last - TOP),
        VerticalRl => (WIDTH - TOP - last, WIDTH - TOP - first),
    };
    let actual = [start, end, first, last];
    let expected = [along.0, along.1, across.0, across.1];
    assert!(
        actual
            .iter()
            .zip(expected)
            .all(|(a, b)| (a - b).abs() < 0.05),
        "{mode:?} {drawn:?}: {actual:?} is not {expected:?}"
    );
}

/// Checks that the characters of `text` have boxes of one em each, whatever is drawn for them.
fn assert_full_width_boxes(font: &Font, text: &str) {
    for mode in [HorizontalTb, VerticalRl] {
        let layout = lay_out(font, text.into(), mode, 20);
        for (index, (offset, character)) in text.char_indices().enumerate() {
            let position = |offset| TextPosition { block: 0, offset };
            let range =
                PositionRange::new(position(offset), position(offset + character.len_utf8()));
            let rects = layout.rects(range);
            let [rect] = rects[..] else {
                panic!("{rects:?} is not one box");
            };
            let start = index as f32 * EM;
            let (box_start, box_end) = rect.rect.along(mode);
            assert!((box_start - start).abs() < 0.01, "{text} {index} {rect:?}");
            assert!(
                (box_end - start - EM).abs() < 0.01,
                "{text} {index} {rect:?}"
            );
            let (first, last) = rect.rect.across(mode);
            assert!((last - first - EM).abs() < 0.01, "{rect:?}");
        }
    }
}

#[test]
fn a_font_lists_what_it_lacks() {
    for (font, expected) in [
        (minimal!("complete"), &[][..]),
        (minimal!("no-sesame-mark"), &[EmphasisMark]),
        (minimal!("no-bullet"), &[EmphasisMark]),
        (minimal!("no-emphasis-marks"), &[EmphasisMark]),
        (minimal!("no-dash"), &[Dash]),
        (minimal!("no-dash-characters"), &[Dash]),
        (minimal!("no-bar"), &[Dash]),
        (minimal!("no-dash-ligature"), &[]),
        (minimal!("no-long-dash"), &[LongDash]),
        (minimal!("thick-bar"), &[LongDash]),
        (minimal!("high-bar"), &[LongDash]),
        (minimal!("near-bar"), &[]),
        (minimal!("only-em-dash"), &[Dash]),
        (minimal!("no-vertical-forms"), &[VerticalForms]),
        (minimal!("only-vrt2"), &[VerticalForms]),
        (minimal!("vertical-punctuation"), &[VerticalForms]),
        (minimal!("no-vertical-metrics"), &[VerticalMetrics]),
        (minimal!("tall-line"), &[LineMetrics]),
        (minimal!("no-line"), &[LineMetrics]),
        (minimal!("only-hhea"), &[]),
        (minimal!("wide-digits"), &[UprightGroups]),
        (minimal!("narrow-punctuation"), &[PunctuationWidth]),
        (minimal!("negative-advance"), &[]),
        (minimal!("variable"), &[]),
        (minimal!("visible-controls"), &[]),
    ] {
        assert_eq!(font.substitutions(), expected, "{font:?}");
    }
    for font in test_fonts() {
        assert_eq!(font.substitutions(), []);
    }
}

#[test]
fn an_emphasis_mark_has_a_glyph_or_is_an_ellipse() {
    let text = || Paragraph::new().emphasis("あい");
    for mode in [HorizontalTb, VerticalRl] {
        // The band next to the line is half an em wide, and the marks are in its center.
        let center = -0.25 * EM;
        // The ink of `•` is a square, and that of `﹅` is 60 wide and 50 high.
        let (glyph, ink) = match mode {
            HorizontalTb => (What::Glyph(' ', EM * 0.22 / 0.35), (0.22, 0.22)),
            VerticalRl => (What::Glyph(' ', EM * 0.25 / 0.6), (0.25, 0.25 * 5.0 / 6.0)),
        };
        let ellipse = (What::Shape(ShapeKind::Ellipse), (0.22, 0.22));
        let (without_sesame, without_bullet) = match mode {
            HorizontalTb => ((glyph, ink), ellipse),
            VerticalRl => (ellipse, (glyph, ink)),
        };
        for (font, (what, (width, height))) in [
            (minimal!("complete"), (glyph, ink)),
            (minimal!("no-sesame-mark"), without_sesame),
            (minimal!("no-bullet"), without_bullet),
            (minimal!("no-emphasis-marks"), ellipse),
        ] {
            let (length, thickness) = match mode {
                HorizontalTb => (width, height),
                VerticalRl => (height, width),
            };
            let drawn = draw(&font, text(), mode);
            let marks: Vec<_> = drawn
                .iter()
                .filter(|drawn| drawn.role == Role::Emphasis)
                .collect();
            assert_eq!(marks.len(), 2, "{font:?}");
            for (index, mark) in marks.into_iter().enumerate() {
                match (mark.what, what) {
                    (What::Glyph(_, size), What::Glyph(_, expected)) => {
                        assert!((size - expected).abs() < 1e-3, "{size} is not {expected}");
                    }
                    (actual, expected) => assert_eq!(actual, expected),
                }
                let middle = (index as f32 + 0.5) * EM;
                let sides = |center: f32, extent: f32| {
                    (center - extent * EM / 2.0, center + extent * EM / 2.0)
                };
                assert_ink(mark, mode, sides(middle, length), sides(center, thickness));
            }
        }
    }
    assert!(!lay_out(&minimal!("no-emphasis-marks"), text(), VerticalRl, 5).is_blank());
}

/// The line of the dashes of the fonts of boxes across the line.
const DASH_LINE: (f32, f32) = (48.0, 52.0);

#[test]
fn a_dash_without_a_ligature_has_overlapping_bars() {
    for (font, bar) in [
        (minimal!("no-dash"), (0.0, EM)),
        (minimal!("no-dash-ligature"), (0.0, EM)),
    ] {
        for (text, count) in [("――", 2), ("——", 2), ("─―—―", 4)] {
            assert_full_width_boxes(&font, text);
            for mode in [HorizontalTb, VerticalRl] {
                let drawn = draw(&font, text, mode);
                assert_eq!(drawn.len(), count, "{text}");
                for (index, dash) in drawn.iter().enumerate() {
                    let start = 0.97 * EM * index as f32;
                    assert_ink(dash, mode, (start + bar.0, start + bar.1), DASH_LINE);
                }
            }
        }
    }
    // A single dash keeps the margins of its glyph.
    for mode in [HorizontalTb, VerticalRl] {
        let drawn = draw(&minimal!("no-dash"), "あ—", mode);
        assert_ink(&drawn[1], mode, (EM + 5.0, 2.0 * EM - 5.0), DASH_LINE);
    }
}

#[test]
fn a_dash_without_a_bar_is_a_rectangle() {
    let rectangle = What::Shape(ShapeKind::Rectangle);
    for (font, text) in [
        (minimal!("no-bar"), "――"),
        (minimal!("no-bar"), "―——―"),
        (minimal!("no-dash-characters"), "―"),
        (minimal!("no-dash-characters"), "——"),
        (minimal!("no-long-dash"), "―――"),
        (minimal!("thick-bar"), "―――――"),
        (minimal!("high-bar"), "――――"),
    ] {
        assert_full_width_boxes(&font, text);
        for mode in [HorizontalTb, VerticalRl] {
            // The line of the font without dashes is as thick as the glyphs of the others and in
            // the same place.
            let drawn = draw(&font, &*format!("あ{text}い"), mode);
            let end = EM * (1 + text.chars().count()) as f32;
            let shapes: Vec<_> = drawn.iter().filter(|it| it.what == rectangle).collect();
            assert_eq!((drawn.len(), shapes.len()), (3, 1), "{font:?} {text}");
            assert_eq!(shapes[0].role, Role::Body);
            assert_ink(shapes[0], mode, (EM, end), DASH_LINE);
            let layout = lay_out(&font, text.into(), mode, 20);
            assert_eq!(layout.missing_characters(), []);
            assert_eq!(layout.shapes().len(), 1);
            assert!(!layout.is_blank());
        }
    }
    for font in [minimal!("no-long-dash"), minimal!("thick-bar")] {
        for (text, length) in [("―", 1.0), ("――", 2.0)] {
            for mode in [HorizontalTb, VerticalRl] {
                let drawn = draw(&font, text, mode);
                assert_eq!(drawn.len(), 1);
                assert!(matches!(drawn[0].what, What::Glyph(..)));
                assert_ink(&drawn[0], mode, (0.0, length * EM), DASH_LINE);
            }
        }
    }
}

#[test]
fn an_em_dash_gives_its_line_to_the_dashes_of_a_font_without_others() {
    let font = minimal!("only-em-dash");
    // The ink is 30 to 35 above the baseline, which is 88 below the top of the em box. The right
    // side of a turned glyph is the top.
    let sides = (53.0, 58.0);
    for mode in [HorizontalTb, VerticalRl] {
        let drawn = draw(&font, "あ――い―", mode);
        assert_eq!(drawn.len(), 4);
        let rectangle = drawn
            .iter()
            .find(|it| it.what == What::Shape(ShapeKind::Rectangle));
        assert_ink(rectangle.expect("the dash"), mode, (EM, 3.0 * EM), sides);
        // The ink of a single dash is 70 wide, in the center of an advance of 80.
        let single = drawn.iter().find(|it| it.what == What::Glyph('―', EM));
        assert_ink(
            single.expect("the dash"),
            mode,
            (4.0 * EM + 15.0, 5.0 * EM - 15.0),
            sides,
        );
    }
}

#[test]
fn a_line_can_have_several_dashes() {
    let rectangles = |paragraph: Paragraph| -> Vec<(f32, f32)> {
        let layout = lay_out(&minimal!("no-bar"), paragraph, VerticalRl, 20);
        let shapes = layout.shapes();
        shapes.map(|shape| shape.rect.along(VerticalRl)).collect()
    };
    assert_eq!(
        rectangles("――あ―――い――".into()),
        [(0.0, 2.0 * EM), (3.0 * EM, 6.0 * EM), (7.0 * EM, 9.0 * EM)]
    );
    // Wide ruby moves the characters of a dash apart, and the line still joins them.
    let ruby = Paragraph::new().ruby("―", "かかかかか").text("――");
    let layout = lay_out(&minimal!("no-bar"), ruby.clone(), VerticalRl, 20);
    let end = layout.caret(layout.document().end()).expect("a line");
    let end = end.rect.along(VerticalRl).0;
    assert!(end > 3.2 * EM, "{end}");
    let [(start, rectangle_end)] = rectangles(ruby)[..] else {
        panic!("the dash has one rectangle");
    };
    assert_eq!((start, rectangle_end), (0.0, end));
}

#[test]
fn each_line_of_a_divided_dash_has_its_rectangle() {
    let font = minimal!("no-bar");
    let layout = lay_out(&font, "あ――い―――".into(), VerticalRl, 3);
    let shapes: Vec<_> = layout
        .shapes()
        .map(|shape| (shape.line, shape.rect.along(VerticalRl)))
        .collect();
    let on_pages: Vec<_> = layout
        .pages()
        .map(|page| {
            page.items()
                .filter(|item| matches!(item, Item::Shape(_)))
                .count()
        })
        .collect();
    assert_eq!(on_pages.iter().sum::<usize>(), shapes.len());
    assert_eq!(shapes[0], (0, (EM, 3.0 * EM)));
    let lines: Vec<_> = shapes.iter().map(|&(line, _)| line).collect();
    assert!(lines.is_sorted(), "{lines:?}");
    let total: f32 = shapes.iter().map(|(_, (start, end))| end - start).sum();
    assert_eq!(total, 5.0 * EM);
}

/// Returns the offset of a table in the data of a font.
fn table(data: &[u8], tag: &[u8; 4]) -> usize {
    let record = data[12..]
        .as_chunks::<16>()
        .0
        .iter()
        .find(|record| record[..4] == tag[..]);
    let offset = record.and_then(|record| record[8..12].try_into().ok());
    u32::from_be_bytes(offset.expect("the font has the table")) as usize
}

fn read_u16(data: &[u8], offset: usize) -> usize {
    u16::from_be_bytes([data[offset], data[offset + 1]]).into()
}

/// Returns `font` with another advance of `character` in a horizontal line.
fn with_advance(font: &Font, character: char, advance: u16) -> Font {
    let glyph = font.face().charmap().map_unicode(character);
    let glyph = glyph.expect("the character has a glyph").to_u32() as usize;
    let mut data = font.data().to_vec();
    assert!(glyph < read_u16(&data, table(&data, b"hhea") + 34));
    let offset = table(&data, b"hmtx") + 4 * glyph;
    data[offset..offset + 2].copy_from_slice(&advance.to_be_bytes());
    Font::from_data(data, 0).expect("the font loads")
}

#[test]
fn each_advance_that_matters_is_measured() {
    let complete = minimal!("complete");
    for character in ['、', '。', '「', '」', '・'] {
        let font = with_advance(&complete, character, 985);
        assert_eq!(font.substitutions(), [PunctuationWidth], "{character}");
        let font = with_advance(&complete, character, 991);
        assert_eq!(font.substitutions(), [], "{character}");
    }
    // The marks are 300 and 450 wide.
    assert_eq!(
        with_advance(&complete, '!', 560).substitutions(),
        [UprightGroups]
    );
    assert_eq!(
        with_advance(&complete, '?', 720).substitutions(),
        [UprightGroups]
    );
    assert_eq!(with_advance(&complete, '?', 500).substitutions(), []);
}

/// Returns the offsets in `data` of the start, the end, and the difference to the glyph of the
/// segment of `character`, which is next to no other character of the font.
fn segment_of(data: &[u8], character: char) -> [usize; 3] {
    // The segments of a cmap subtable of the format 4: the ends, two bytes, the starts, and the
    // differences between the characters and the glyphs.
    let subtable = table(data, b"cmap") + 20;
    assert_eq!(read_u16(data, subtable), 4);
    let length = read_u16(data, subtable + 6);
    let ends = subtable + 14;
    let segment = (0..length)
        .step_by(2)
        .find(|segment| read_u16(data, ends + segment) == character as usize)
        .expect("the character has a segment");
    let starts = ends + 2 + length;
    [starts + segment, ends + segment, starts + length + segment]
}

/// Returns `font` with `glyph` as the number of the glyph of `character`, which is next to no
/// other character of the font.
fn with_glyph(font: &Font, character: char, glyph: u16) -> Font {
    let mut data = font.data().to_vec();
    let [_, _, delta] = segment_of(&data, character);
    let character = u16::try_from(u32::from(character)).expect("one unit");
    let difference = glyph.wrapping_sub(character);
    data[delta..delta + 2].copy_from_slice(&difference.to_be_bytes());
    Font::from_data(data, 0).expect("the font loads")
}

/// Returns `font` with the glyph of `from` for `to` instead. No other character of the font is
/// between them or next to them.
fn with_character(font: &Font, from: char, to: char) -> Font {
    let mut data = font.data().to_vec();
    let segment = segment_of(&data, from);
    let glyph = font.face().charmap().map_unicode(from);
    let glyph = glyph.expect("the character has a glyph").to_u32() as u16;
    let to = u16::try_from(u32::from(to)).expect("one unit");
    for (offset, value) in segment.into_iter().zip([to, to, glyph.wrapping_sub(to)]) {
        data[offset..offset + 2].copy_from_slice(&value.to_be_bytes());
    }
    Font::from_data(data, 0).expect("the font loads")
}

#[test]
fn the_format_of_the_outlines_does_not_matter() {
    // The second font has top side bearings but no `VORG` table.
    for font in [minimal!("cff", "otf"), minimal!("no-origins", "otf")] {
        assert_eq!(font.substitutions(), []);
        let paragraph = Paragraph::new()
            .text("あ、「か」12か―――!?一")
            .emphasis("きっ");
        for mode in [HorizontalTb, VerticalRl] {
            assert_eq!(
                draw(&font, paragraph.clone(), mode),
                draw(&minimal!("complete"), paragraph.clone(), mode)
            );
        }
    }
}

#[test]
fn vertical_origins_follow_the_top_side_bearings_of_a_variable_font() {
    // The character is 180 high at the end of the axis, and 80 at the start.
    for (font, weight, top, bottom) in [
        (minimal!("no-origins-variable", "otf"), 400.0, 0.46, 0.54),
        (minimal!("no-origins-variable", "otf"), 900.0, 0.36, 0.54),
        (minimal!("no-origins-moving", "otf"), 400.0, 0.46, 0.54),
        (minimal!("no-origins-moving", "otf"), 650.0, 0.395, 0.525),
        (minimal!("no-origins-moving", "otf"), 900.0, 0.33, 0.51),
    ] {
        let tag = *b"wght";
        let variation = crate::font::Variation { tag, value: weight };
        let font = font
            .with_variations(&[variation])
            .expect("the axis is known");
        let drawn = draw(&font, "一", VerticalRl);
        let [character] = drawn[..] else {
            panic!("{drawn:?} is not one character");
        };
        let (start, end) = character.ink.along(VerticalRl);
        assert!((start / EM - top).abs() < 0.002, "{weight} {start}");
        assert!((end / EM - bottom).abs() < 0.002, "{weight} {end}");
    }
}

/// The kinds of emphasis marks with a character of their own, the character, and the length in ems
/// of the longer side of its ink.
const MARKS: [(Emphasis, char, f32); 10] = [
    (Emphasis::Sesame, '﹅', 0.25),
    (Emphasis::WhiteSesame, '﹆', 0.25),
    (Emphasis::Bullet, '•', 0.22),
    (Emphasis::WhiteBullet, '◦', 0.22),
    (Emphasis::BlackCircle, '●', 0.3),
    (Emphasis::WhiteCircle, '○', 0.3),
    (Emphasis::Bullseye, '◎', 0.3),
    (Emphasis::Fisheye, '◉', 0.3),
    (Emphasis::BlackTriangle, '▲', 0.3),
    (Emphasis::WhiteTriangle, '△', 0.3),
];

/// Checks that each kind of mark stands beside a character in both writing modes, with the glyph
/// of the character that `drawn_as` returns for its own, or as an ellipse.
fn assert_marks(font: &Font, drawn_as: impl Fn(char) -> Option<char>) {
    let glyph_of = |character| font.face().ink_of(character).map(|(glyph, _)| glyph);
    for (kind, character, extent) in MARKS {
        for mode in [HorizontalTb, VerticalRl] {
            let decoration = Decoration::new().with_emphasis(kind);
            let paragraph = Paragraph::new().decorated("か", decoration);
            let layout = lay_out(font, paragraph, mode, 5);
            let drawn = drawn_items(font, &layout);
            let [mark] = drawn
                .iter()
                .filter(|item| item.role == Role::Emphasis)
                .collect::<Vec<_>>()[..]
            else {
                panic!("{kind:?} is not one mark: {drawn:?}");
            };
            let glyphs =
                layout
                    .pages()
                    .flat_map(|page| page.items())
                    .filter_map(|item| match item {
                        Item::Glyphs(run) if run.role() == Role::Emphasis => run.glyphs().next(),
                        _ => None,
                    });
            let glyphs: Vec<_> = glyphs.map(|glyph| Some(glyph.id())).collect();
            match drawn_as(character) {
                Some(character) => assert_eq!(glyphs, [glyph_of(character)], "{kind:?}"),
                None => assert_eq!(mark.what, What::Shape(ShapeKind::Ellipse), "{kind:?}"),
            }
            let ((start, end), (first, last)) = (mark.ink.along(mode), mark.ink.across(mode));
            let length = (end - start).max(last - first);
            assert!((length - extent * EM).abs() < 0.05, "{kind:?}: {length}");
            // The middle of the character and that of the annotation band.
            let band = match mode {
                HorizontalTb => TOP - EM / 4.0,
                VerticalRl => WIDTH - TOP + EM / 4.0,
            };
            assert!(
                (start + end - EM).abs() < 0.05,
                "{kind:?}: {start} to {end}"
            );
            assert!(
                (first + last - 2.0 * band).abs() < 0.05,
                "{kind:?}: {first} to {last}"
            );
        }
    }
}

#[test]
fn a_kind_of_mark_is_the_same_in_both_writing_modes() {
    for font in test_fonts() {
        assert_marks(&font, Some);
    }
}

#[test]
fn a_hollow_mark_without_a_glyph_is_a_circle() {
    let has_glyph = |character| matches!(character, '﹅' | '•');
    let complete = minimal!("complete");
    assert_marks(&complete, |character| {
        has_glyph(character).then_some(character)
    });
    let with_circle = with_character(&complete, '─', '○');
    assert_marks(&with_circle, |character| match character {
        '﹆' | '◦' | '○' | '◎' | '△' => Some('○'),
        _ => has_glyph(character).then_some(character),
    });
    // Only the usual marks of the two writing modes are expected of a font.
    assert!(!with_circle.substitutions().contains(&EmphasisMark));
}

#[test]
fn a_character_with_the_glyph_of_missing_ones_has_no_emphasis_mark() {
    for mark in ['•', '﹅'] {
        let font = with_glyph(&minimal!("complete"), mark, 0);
        assert_eq!(font.substitutions(), [EmphasisMark]);
        assert!(!font.has_glyph(mark));
    }
}

#[test]
fn a_glyph_beyond_those_of_the_font_has_a_place() {
    for character in ['•', '﹅', '山', '─', '…'] {
        for glyph in [70, 5000, u16::MAX] {
            let font = with_glyph(&minimal!("complete"), character, glyph);
            assert!(font.has_glyph(character), "{character} {glyph}");
            let text = format!("あ{character}あ{character}{character}");
            for mode in [HorizontalTb, VerticalRl] {
                let paragraph = Paragraph::new().emphasis(&text).ruby(&text, &text);
                let layout = lay_out(&font, paragraph, mode, 4);
                let ends: Vec<_> = layout
                    .lines()
                    .map(|line| line.rect().along(mode).1)
                    .collect();
                assert!(
                    ends.iter().all(|end| (0.0..=6.0 * EM).contains(end)),
                    "{ends:?}"
                );
            }
        }
    }
}

#[test]
fn vertical_forms_stand_in_for_those_that_the_font_lacks() {
    for font in [minimal!("no-vertical-forms"), minimal!("only-vrt2")] {
        // The marks take the margins that they have at the left and the bottom to the right and
        // the top. Their boxes are half an em long.
        let drawn = draw(&font, "あ、あ。あっあぁ", VerticalRl);
        assert_eq!(drawn.len(), 8);
        assert_ink(&drawn[1], VerticalRl, (104.0, 124.0), (10.0, 30.0));
        assert_ink(&drawn[3], VerticalRl, (304.0, 329.0), (10.0, 35.0));
        // Small kana move by a tenth of an em each way.
        assert_ink(&drawn[5], VerticalRl, (533.0, 583.0), (10.0, 70.0));
        assert_ink(&drawn[7], VerticalRl, (723.0, 783.0), (10.0, 70.0));

        let layout = lay_out(&font, "「あー」".into(), VerticalRl, 20);
        let orientations: Vec<_> = layout
            .glyph_runs()
            .map(|run| (run.orientation(), run.glyphs().len()))
            .collect();
        assert_eq!(
            orientations,
            [
                (GlyphOrientation::Upright, 1),
                (GlyphOrientation::Sideways, 3)
            ]
        );

        // The box for a character without a glyph stays in the center of its cell.
        let without_kana = with_glyph(&font, 'っ', 0);
        let drawn = draw(&without_kana, "あっ", VerticalRl);
        assert_ink(&drawn[1], VerticalRl, (110.0, 190.0), (10.0, 90.0));

        // Ruby moves by the parts of its own size.
        let ruby = Paragraph::new().ruby("山川", "あっ");
        let drawn = draw(&font, ruby, VerticalRl);
        let small = drawn
            .iter()
            .find(|it| it.what == What::Glyph('っ', EM / 2.0));
        let small = small.expect("the small kana").ink;
        assert!((small.right - small.left - 30.0).abs() < 0.01);
        // The band is from 100 to 150, and a small kana ends 20 of 100 before the end of its box.
        assert!(
            (small.right - (150.0 - 10.0 + 5.0)).abs() < 0.05,
            "{small:?}"
        );
        // Nothing moves in a horizontal line.
        let complete = draw(&minimal!("complete"), "あ、っ", HorizontalTb);
        assert_eq!(draw(&font, "あ、っ", HorizontalTb), complete);
    }
}

#[test]
fn the_characters_for_vertical_punctuation_are_not_moved() {
    let (font, complete) = (minimal!("vertical-punctuation"), minimal!("complete"));
    for paragraph in [
        Paragraph::from("あ、あ。あ"),
        Paragraph::new().ruby("山川", "あ、か。"),
    ] {
        assert_eq!(
            draw(&font, paragraph.clone(), VerticalRl),
            draw(&complete, paragraph, VerticalRl)
        );
    }
    // The font has no other vertical forms.
    let drawn = draw(&font, "あっ", VerticalRl);
    assert_ink(&drawn[1], VerticalRl, (133.0, 183.0), (10.0, 70.0));
}

#[test]
fn a_font_without_vertical_metrics_has_full_cells() {
    let (font, complete) = (minimal!("no-vertical-metrics"), minimal!("complete"));
    let text = "あ1か、「きー";
    let (actual, expected) = (
        draw(&font, text, VerticalRl),
        draw(&complete, text, VerticalRl),
    );
    assert_eq!(actual.len(), expected.len());
    for (actual, expected) in actual.iter().zip(&expected) {
        let sides = |rect: Rect| [rect.left, rect.top, rect.right, rect.bottom];
        let pairs = sides(actual.ink).into_iter().zip(sides(expected.ink));
        for (actual, expected) in pairs {
            assert!(
                (actual - expected).abs() < 0.05,
                "{actual} is not {expected}"
            );
        }
    }
    assert_full_width_boxes(&font, "あか一きあ");

    // With 2000 units per em, the glyphs are half as large and the cells stay.
    let mut data = font.data().to_vec();
    let units_per_em = table(&data, b"head") + 18;
    data[units_per_em..units_per_em + 2].copy_from_slice(&2000_u16.to_be_bytes());
    let font = Font::from_data(data, 0).expect("the font loads");
    let drawn = draw(&font, "あか", VerticalRl);
    for (glyph, start) in drawn.iter().zip([0.0, EM]) {
        // The ink is from 830 above the baseline to 70 below it, and the baseline is 88 of 100
        // below the top of the cell.
        let along = (start + 46.5, start + 91.5);
        assert_ink(glyph, VerticalRl, along, (27.5, 72.5));
    }
}

#[test]
fn lines_are_one_em_wide() {
    for (font, ascent) in [
        (minimal!("tall-line"), 1160.0 / 1448.0),
        (minimal!("no-line"), 0.88),
        (minimal!("only-hhea"), 0.9),
    ] {
        for mode in [HorizontalTb, VerticalRl] {
            let layout = lay_out(&font, "あ".into(), mode, 5);
            let metrics = layout.metrics();
            assert!((metrics.character_band - EM).abs() < 0.01);
            assert!((metrics.annotation_band - EM).abs() < 0.01);
            assert!((metrics.character_ascent - ascent * EM).abs() < 0.01);
        }
        let layout = lay_out(&font, "あ".into(), HorizontalTb, 5);
        let run = layout.glyph_runs().next().expect("a run");
        let origin = run.glyphs().next().expect("a glyph").origin();
        assert!((origin.y - TOP - ascent * EM).abs() < 0.01);
    }
}

#[test]
fn groups_that_are_too_wide_are_reduced_to_one_em() {
    let font = minimal!("wide-digits");
    // "33" is the widest group with 120. "12" is 112 wide, and the marks are 75 wide.
    let size = EM / 1.2;
    let layout = lay_out(&font, "あ12い!?う3え".into(), VerticalRl, 20);
    let sizes: Vec<_> = layout
        .glyph_runs()
        .map(|run| (run.size(), run.glyphs().len()))
        .collect();
    assert_eq!(sizes.len(), 2);
    assert_eq!(sizes[0], (EM, 7));
    assert!(
        (sizes[1].0 - size).abs() < 1e-3 && sizes[1].1 == 2,
        "{sizes:?}"
    );
    let drawn = drawn_items(&font, &layout);
    let reduced = &drawn[7..];
    // The ink of a digit starts and ends 6 of 56 inside its advance, and is 70 high.
    let margin = 0.06 * size + (EM - 1.12 * size) / 2.0;
    let (left, right) = (reduced[0].ink.left, reduced[1].ink.right);
    assert!((left - margin).abs() < 0.05, "{left}");
    assert!((right - (EM - margin)).abs() < 0.05, "{right}");
    // The em box of the reduced glyphs is in the center of the one that they stand in.
    let baseline = 1.5 * EM + 0.38 * size;
    assert!((reduced[0].ink.bottom - baseline).abs() < 0.05);
    assert!((reduced[0].ink.top - (baseline - 0.7 * size)).abs() < 0.05);

    let position = |offset| TextPosition { block: 0, offset };
    let group = layout.rects(PositionRange::new(position(3), position(4)));
    assert_eq!(group[0].rect.along(VerticalRl), (EM, 2.0 * EM));
}

/// Returns the ink along the line of what `font` draws for `text`.
fn inks(font: &Font, text: impl Into<Paragraph>, mode: WritingMode) -> Vec<(f32, f32)> {
    let drawn = draw(font, text, mode);
    drawn.iter().map(|drawn| drawn.ink.along(mode)).collect()
}

fn assert_starts(actual: &[(f32, f32)], expected: &[f32]) {
    assert_eq!(actual.len(), expected.len());
    for ((start, _), expected) in actual.iter().zip(expected) {
        assert!((start - expected).abs() < 0.05, "{actual:?}: {expected}");
    }
}

#[test]
fn narrow_punctuation_adds_no_space() {
    let font = minimal!("narrow-punctuation");
    // Each letter starts 5 after its box, and the advances of the marks are 50.
    let ink = |text| inks(&font, text, HorizontalTb);
    assert_starts(&ink("あ、あ"), &[5.0, 110.0, 155.0]);
    assert_starts(&ink("あ「あ」あ"), &[5.0, 115.0, 155.0, 255.0, 305.0]);
    assert_starts(&ink("あ・あ"), &[5.0, 115.0, 155.0]);
    assert_starts(&ink("あ」「あ"), &[5.0, 105.0, 165.0, 205.0]);
    // The space beside Western letters stays.
    assert_starts(&ink("あ、aあ"), &[5.0, 110.0, 155.0, 230.0]);

    // The box of a combining mark without a glyph is not a part of the comma.
    let narrow = with_advance(&test_font(), '、', 500);
    let layout = lay_out(&narrow, "あ、\u{0711}あ".into(), HorizontalTb, 20);
    let end = layout.caret(layout.document().end()).expect("a line");
    assert!((end.rect.left - 3.5 * EM).abs() < 0.01, "{end:?}");

    // The marks have full cells in a vertical line.
    let vertical = "あ、あ「あ」あ";
    assert_eq!(
        inks(&font, vertical, VerticalRl),
        inks(&minimal!("complete"), vertical, VerticalRl)
    );

    // Such a mark neither hangs nor leaves space at the end of a line.
    let lines = |text: &str, characters| -> Vec<usize> {
        let layout = lay_out(&font, text.into(), HorizontalTb, characters);
        layout
            .lines()
            .map(|line| line.range().start().offset)
            .collect()
    };
    assert_eq!(lines("あかき、あ", 3), [0, "あか".len()]);
}

/// Returns the glyphs of `paragraph` in a horizontal line: the characters that each one stands
/// for, and its origin along the line in ems.
fn glyph_places(font: &Font, paragraph: impl Into<Paragraph>) -> Vec<(String, f32)> {
    let layout = lay_out(font, paragraph.into(), HorizontalTb, 20);
    layout
        .glyph_runs()
        .flat_map(|run| run.glyphs())
        .map(|glyph| {
            let text = glyph.text().unwrap_or_default().to_owned();
            (text, glyph.origin().x / EM)
        })
        .collect()
}

#[test]
fn invisible_characters_without_a_glyph_take_their_space_without_a_box() {
    for font in [test_font(), minimal!("complete")] {
        for character in [
            "\t", "\u{1}", "\u{85}", "\u{FFF9}", "\u{2028}", "\u{2029}", "\u{115F}", "\u{1160}",
            "\u{3164}", "\u{FFA0}",
        ] {
            let text = format!("あ{character}い");
            for mode in [HorizontalTb, VerticalRl] {
                let layout = lay_out(&font, text.as_str().into(), mode, 20);
                let runs: Vec<_> = layout.glyph_runs().collect();
                assert_eq!(runs.len(), 1, "{text:?}");
                let glyphs: Vec<_> = runs[0].glyphs().collect();
                let texts: Vec<_> = glyphs.iter().map(|glyph| glyph.text()).collect();
                assert_eq!(texts, [Some("あ"), Some("い")], "{text:?}");

                // The character has a box as wide as that of the font for missing ones.
                let position = |offset| TextPosition { block: 0, offset };
                let (start, end) = (position(3), position(3 + character.len()));
                let rects = layout.rects(PositionRange::new(start, end));
                assert_eq!(rects.len(), 1, "{text:?}");
                let (from, to) = rects[0].rect.along(mode);
                assert!(to - from >= EM - 0.01, "{text:?}: {rects:?}");
                let caret = layout.caret(end).expect("a line").rect;
                assert_eq!(caret.along(mode).0, to);
                let origin = |index: usize| glyphs[index].origin().along_and_across(mode).0;
                assert!((origin(1) - origin(0) - to).abs() < 0.05, "{text:?}");
                let across = rects[0].rect.across(mode);
                let middle = ((from + to) / 2.0 + 1.0, (across.0 + across.1) / 2.0);
                let point = match mode {
                    HorizontalTb => Point {
                        x: middle.0,
                        y: middle.1,
                    },
                    VerticalRl => Point {
                        x: middle.1,
                        y: middle.0,
                    },
                };
                let hit = layout.hit_test(0, point).expect("a line");
                assert_eq!((hit.position, hit.is_inside), (end, true), "{text:?}");
            }
        }
        let layout = lay_out(&font, "\t\u{1}".into(), HorizontalTb, 20);
        assert!(layout.is_blank());

        let ruby = |text| glyph_places(&font, Paragraph::new().ruby("山川山川", text));
        let expected: Vec<_> = ruby("あ山い")
            .into_iter()
            .enumerate()
            .filter_map(|(index, place)| (index != 5).then_some(place))
            .collect();
        assert_eq!(ruby("あ\tい"), expected);
    }
}

#[test]
fn a_font_that_substitutes_its_box_shows_none_for_an_invisible_character() {
    let font = minimal!("substituted-box");
    for text in ["1\u{200D}2", "!\u{FE00}?", "あ\u{200D}山", "a\u{34F}A"] {
        for mode in [HorizontalTb, VerticalRl] {
            for paragraph in [Paragraph::from(text), Paragraph::new().ruby("山山", text)] {
                let layout = lay_out(&font, paragraph, mode, 20);
                let mut glyphs = layout.glyph_runs().flat_map(|run| run.glyphs());
                assert!(glyphs.all(|glyph| glyph.id() != 0), "{text:?}");
                assert_eq!(layout.missing_characters(), [], "{text:?}");
            }
        }
    }
    // A character is missing once, and not when it is the font that gives it the box.
    let layout = lay_out(&font, "川1\u{E000}".into(), VerticalRl, 20);
    let missing = layout.missing_characters().iter();
    let characters: Vec<_> = missing.map(|missing| missing.character).collect();
    assert_eq!(characters, ['\u{E000}']);
}

#[test]
fn a_visible_character_keeps_its_box_beside_an_invisible_one() {
    let font = test_font();
    let place = |text: &str, start| (text.to_owned(), start);
    // The font has no glyph for U+0711.
    for letter in ["あ", "\u{5E9}"] {
        assert_eq!(
            glyph_places(&font, [letter, "\t\u{711}い"].concat().as_str()),
            [
                place(letter, 0.0),
                place("\t\u{711}", 2.0),
                place("い", 3.0)
            ]
        );
    }
    // The font has a glyph for the mark.
    assert_eq!(
        glyph_places(&font, "あ\t\u{3099}い"),
        [place("あ", 0.0), place("\u{3099}", 2.0), place("い", 2.0)]
    );
}

#[test]
fn a_character_with_the_glyph_of_another_one_is_not_missing() {
    // Shaping draws spaces with the glyph of U+0020, and the mark has no glyph.
    let font = minimal!("complete");
    for character in ['\u{A0}', '\u{2003}', '\u{202F}', '\u{3099}'] {
        assert!(!font.has_glyph(character));
    }
    for text in [
        "\u{2003}\u{3099}",
        "\u{A0}\u{3099}\u{3099}",
        "あ\u{202F}\u{3099}",
        "\u{2003}\t\u{3099}",
    ] {
        for paragraph in [Paragraph::from(text), Paragraph::new().ruby("山", text)] {
            for mode in [HorizontalTb, VerticalRl] {
                let layout = lay_out(&font, paragraph.clone(), mode, 20);
                let missing = layout.missing_characters().iter();
                let characters: Vec<_> = missing.map(|missing| missing.character).collect();
                let marks = text.matches('\u{3099}').count();
                assert_eq!(characters, vec!['\u{3099}'; marks], "{text:?}");
            }
        }
    }
}

#[test]
fn a_font_can_draw_controls() {
    let font = minimal!("visible-controls");
    let places = glyph_places(&font, "あ\tい\u{600}い\u{2028}い\u{1}い");
    let texts: Vec<_> = places.iter().map(|(text, _)| text.as_str()).collect();
    assert_eq!(
        texts,
        ["あ", "\t", "い", "\u{600}", "い", "\u{2028}", "い", "い"]
    );
}

/// Returns the start of `character` in `text`, which is a horizontal line.
fn start_of(layout: &Layout, text: &str, character: char) -> f32 {
    let offset = text.find(character).expect("a part of the text");
    let caret = layout.caret(TextPosition { block: 0, offset });
    caret.expect("a line").rect.left
}

#[test]
fn a_mark_without_a_glyph_does_not_take_the_space_of_punctuation() {
    // The font has no glyph for U+0711 and draws a box of one em.
    for font in test_fonts() {
        for mode in [HorizontalTb, VerticalRl] {
            let layout = lay_out(&font, "あ『\u{0711}い".into(), mode, 20);
            let start = layout.caret(TextPosition {
                block: 0,
                offset: 3,
            });
            let start = start.expect("a line").rect.along(mode).0;
            assert!((start - 1.5 * EM).abs() < 0.01, "{start}");
        }
        // The glyph of U+0301 has no width of its own.
        let text = "。\u{0301}い";
        let layout = lay_out(&font, text.into(), HorizontalTb, 20);
        let caret = layout.caret(TextPosition {
            block: 0,
            offset: 5,
        });
        let start = caret.expect("a line").rect.left;
        assert!((start - EM).abs() < 0.01, "{start}");
        // The box of U+10D6B has the same width after Hebrew letters as after Japanese ones.
        let [hebrew, japanese] = ["\u{5E9}。\u{10D6B}い", "あ。\u{10D6B}い"].map(|text| {
            let layout = lay_out(&font, text.into(), HorizontalTb, 20);
            start_of(&layout, text, 'い') - start_of(&layout, text, '。')
        });
        assert!((hebrew - japanese).abs() < 0.01, "{hebrew} {japanese}");
        // The glyph of the bracket is one of those for the mark before it. The invisible glyph of
        // U+200C, which the bracket has instead, is not narrow punctuation.
        let text = "\u{10D69}（\u{35D}\u{200C}い";
        let layout = lay_out(&font, text.into(), HorizontalTb, 20);
        let start = start_of(&layout, text, 'い');
        assert!((start - 3.5 * EM).abs() < 0.01, "{start}");
    }
}

#[test]
fn quotation_marks_keep_the_space_beside_japanese() {
    for font in test_fonts() {
        for (text, before, after) in [("あ“い”う", 0.5, 0.5), ("あ‘い’う", 0.5, 0.5)]
        {
            let layout = lay_out(&font, text.into(), HorizontalTb, 20);
            let box_of = |index: usize| {
                let (offset, character) = text.char_indices().nth(index).expect("a character");
                let caret = |offset| {
                    let caret = layout.caret(TextPosition { block: 0, offset });
                    caret.expect("a line").rect.left
                };
                (caret(offset), caret(offset + character.len_utf8()))
            };
            // The space before a character belongs to the box of the one before it.
            assert!((box_of(0).1 - EM * (1.0 + before)).abs() < 0.01, "{text}");
            let advance = horizontal_advances(&font, &text[9..12], EM)[0];
            let end = box_of(3).1 - box_of(3).0;
            assert!((end - advance - after * EM).abs() < 0.01, "{text}: {end}");
        }
    }
}

#[test]
fn decorations_do_not_change_the_rectangle_of_a_dash() {
    let font = minimal!("no-bar");
    let decoration = Decoration::new()
        .with_ruby("あ")
        .with_emphasis(Emphasis::Standard);
    for mode in [HorizontalTb, VerticalRl] {
        let paragraph = Paragraph::new().decorated("――", decoration.clone());
        let drawn = draw(&font, paragraph, mode);
        let shape = drawn
            .iter()
            .find(|it| it.what == What::Shape(ShapeKind::Rectangle));
        assert_ink(shape.expect("the dash"), mode, (0.0, 2.0 * EM), DASH_LINE);
    }
}
