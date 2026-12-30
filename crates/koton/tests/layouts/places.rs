//! What holds for the places of the characters of every layout.

use std::ops::Range;

use koton::{
    Block, Hit, Item, Layout, LineRect, Point, PositionRange, Rect, Role, ShapeKind, TextPosition,
    WritingMode,
};

use crate::fixtures::{fonts, minimal_fonts};
use crate::random::Random;

/// The start and the end along the lines.
fn along(layout: &Layout, rect: Rect) -> (f32, f32) {
    match layout.frame().writing_mode() {
        WritingMode::HorizontalTb => (rect.left, rect.right),
        WritingMode::VerticalRl => (rect.top, rect.bottom),
    }
}

fn paragraph_text(layout: &Layout, block: usize) -> &str {
    match layout.document().blocks().get(block) {
        Some(Block::Paragraph(paragraph)) => paragraph.as_str(),
        _ => "",
    }
}

/// Returns the bytes of the paragraph that the line at `index` has.
fn bytes_of_line(layout: &Layout, index: usize) -> Range<usize> {
    let line = layout.line(index).expect("a line");
    let range = line.range();
    let end = if range.end().block == line.block() {
        range.end().offset
    } else {
        paragraph_text(layout, line.block()).len()
    };
    range.start().offset..end
}

/// Checks that the glyphs of each line stand for its text, each character once. The dashes of a
/// line with a shape can have no glyphs, and neither have the characters that the font lacks and
/// the layout does not report.
fn check_glyph_texts(layout: &Layout, context: &str) {
    let is_reported = |character| {
        let mut missing = layout.missing_characters().iter();
        missing.any(|missing| missing.character == character)
    };
    let is_left_out =
        |character| !layout.fonts()[0].has_glyph(character) && !is_reported(character);
    for line in layout.lines() {
        let text = paragraph_text(layout, line.block());
        let mut ranges = Vec::new();
        let mut has_rectangle = false;
        for item in line.items() {
            let run = match item {
                Item::Glyphs(run) => run,
                Item::Shape(shape) => {
                    has_rectangle |= shape.kind == ShapeKind::Rectangle;
                    continue;
                }
                _ => continue,
            };
            for glyph in run.glyphs() {
                match (run.role(), glyph.text()) {
                    (Role::Body, Some(part)) => {
                        let start = part.as_ptr() as usize - text.as_ptr() as usize;
                        ranges.push(start..start + part.len());
                    }
                    (Role::Emphasis, text) => assert_eq!(text, None),
                    _ => {}
                }
            }
        }
        ranges.sort_unstable_by_key(|range| range.start);
        let bytes = bytes_of_line(layout, line.index());
        let shown = text[bytes.clone()].trim_end_matches(['\r', '\n']).len();
        let expected = bytes.start + shown;
        let mut end = bytes.start;
        for range in ranges.iter().chain([&(expected..expected)]) {
            let has_no_glyph =
                |character| has_rectangle && "—―─".contains(character) || is_left_out(character);
            assert!(
                text.get(end..range.start)
                    .is_some_and(|part| part.chars().all(has_no_glyph)),
                "{context}: {ranges:?} is not {bytes:?}"
            );
            end = range.end;
        }
    }
}

/// Checks that the rectangles of the characters of each line meet, and that a caret is at the
/// start of its character.
fn check_boxes(layout: &Layout, context: &str) {
    for line in layout.lines() {
        let block = line.block();
        let text = paragraph_text(layout, block);
        let bytes = bytes_of_line(layout, line.index());
        let (start, end) = along(layout, line.rect());
        if matches!(layout.document().blocks()[block], Block::Image(_)) {
            assert_eq!(layout.rects(line.range()), [], "{context}");
            continue;
        }
        assert!(start >= 0.0, "{context}");
        let position = |offset| TextPosition { block, offset };
        let rect = |range: Range<usize>| -> Option<(f32, f32)> {
            let range = PositionRange::new(position(range.start), position(range.end));
            match layout.rects(range)[..] {
                [] => None,
                [
                    LineRect {
                        page,
                        line: found,
                        rect,
                        ..
                    },
                ] => {
                    assert_eq!((page, found), (line.page(), line.index()));
                    Some(along(layout, rect))
                }
                ref rects => panic!("{context}: {rects:?} are on one line"),
            }
        };
        let whole = (start < end).then_some((start, end));
        assert_eq!(rect(bytes.clone()), whole, "{context}");

        let characters = text[bytes.clone()].char_indices();
        let mut previous: Option<(f32, f32)> = None;
        for (offset, character) in characters {
            let offset = bytes.start + offset;
            let caret = layout.caret(position(offset)).expect("a line");
            assert_eq!(caret.line, line.index(), "{context} at {offset}");
            let coordinate = along(layout, caret.rect).0;
            let before = previous.map_or(start, |previous| previous.1);
            if let Some(found) = rect(offset..offset + character.len_utf8()) {
                assert_eq!(found.0, coordinate, "{context} at {offset}");
                // The characters of one box share its rectangle.
                assert!(
                    found.0 == before || previous == Some(found),
                    "{context}: {found:?} at {offset} does not follow {previous:?}"
                );
                previous = Some(found);
            }
            assert!((start..=end).contains(&coordinate), "{context} at {offset}");
        }
        let last = previous.map_or(start, |previous| previous.1);
        assert_eq!(last, end, "{context}: the boxes end before the line");
    }
}

/// Checks that a point on a caret has a position with the same coordinate.
fn check_hits(layout: &Layout, context: &str) {
    for line in layout.lines() {
        let block = line.block();
        let bytes = bytes_of_line(layout, line.index());
        for offset in bytes.clone().chain([bytes.end]) {
            let position = TextPosition { block, offset };
            let caret = layout.caret(position).expect("a line");
            let center = Point {
                x: (caret.rect.left + caret.rect.right) / 2.0,
                y: (caret.rect.top + caret.rect.bottom) / 2.0,
            };
            let hit = layout.hit_test(caret.page, center).expect("a page");
            assert_eq!(hit.line, caret.line, "{context} at {offset}");
            check_character(layout, hit, center, context);
            assert_eq!(hit.position.block, caret_block(layout, caret), "{context}");
            if layout.line_of(hit.position) == Some(caret.line) {
                let hit = layout.caret(hit.position).expect("a line");
                assert_eq!(hit.rect, caret.rect, "{context} at {offset}");
            }
        }
    }
}

/// Checks that the rectangle of the character of `hit` contains `point` when the point is on the
/// characters of the line.
fn check_character(layout: &Layout, hit: Hit, point: Point, context: &str) {
    if hit.character.is_empty() {
        assert_eq!(hit.character.start(), hit.position, "{context}");
        return;
    }
    let rects = layout.rects(hit.character);
    let [rect] = rects[..] else {
        panic!("{context}: {rects:?} is not one character");
    };
    let line = layout.line(hit.line).expect("the line of a hit");
    assert_eq!((rect.page, rect.line), (line.page(), line.index()));
    let is_in = |rect: Rect| {
        (rect.left..=rect.right).contains(&point.x) && (rect.top..=rect.bottom).contains(&point.y)
    };
    if is_in(line.rect()) {
        assert!(is_in(rect.rect), "{context}: {point:?} is not in {rect:?}");
    }
}

fn caret_block(layout: &Layout, caret: LineRect) -> usize {
    layout
        .line(caret.line)
        .expect("the line of a caret")
        .block()
}

/// Checks the answers for positions and points that need not be in the document.
fn check_any_place(layout: &Layout, random: &mut Random, context: &str) {
    let blocks = layout.document().blocks().len();
    let lines = layout.line_count();
    for _ in 0..20 {
        let mut position = || TextPosition {
            block: random.below(blocks + 2),
            offset: random.below(200),
        };
        let (a, b) = (position(), position());
        let line = layout.line_of(a);
        assert_eq!(line.is_some(), lines > 0, "{context}");
        assert_eq!(layout.page_of(a).is_some(), lines > 0, "{context}");
        assert_eq!(layout.caret(a).map(|caret| caret.line), line, "{context}");
        for rect in layout.rects(PositionRange::new(a, b)) {
            let (start, end) = along(layout, rect.rect);
            assert!(start < end, "{context}: {rect:?} is empty");
        }
        let size = layout.page_size();
        let point = Point {
            x: size.width * (random.fraction() * 2.0 - 0.5),
            y: size.height * (random.fraction() * 2.0 - 0.5),
        };
        let page = random.below(layout.page_count() + 1);
        let hit = layout.hit_test(page, point);
        assert_eq!(hit.is_some(), page < layout.page_count(), "{context}");
        if let Some(hit) = hit {
            let line = layout.line(hit.line).expect("the line of a hit");
            assert_eq!(line.page(), page, "{context}");
            assert_eq!(line.block(), hit.position.block, "{context}");
            check_character(layout, hit, point, context);
        }
    }
}

#[test]
fn every_character_has_a_place() {
    let mut random = Random::new(7);
    let fonts: Vec<_> = fonts().into_iter().chain(minimal_fonts()).collect();
    for index in 0..400 {
        let options = random.options();
        let document = random.document(options.font_size());
        // The fonts of the tests lay out half of the documents.
        let (name, font) = match random.below(2) {
            0 => &fonts[random.below(2)],
            _ => &fonts[random.below(fonts.len())],
        };
        for frame in random.frames(options.font_size()) {
            let layout = Layout::new(&document, font, &options, frame).expect("a layout");
            let context = format!("document {index}, {name}, {options:?}, {frame:?}");
            check_glyph_texts(&layout, &context);
            check_boxes(&layout, &context);
            check_hits(&layout, &context);
            check_any_place(&layout, &mut random, &context);
        }
    }
}
