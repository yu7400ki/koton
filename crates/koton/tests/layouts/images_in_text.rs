//! The images in the place of characters. Lengths are in ems.

use koton::{
    Block, Decoration, Document, Emphasis, FontSet, Frame, Image, Item, Layout, LayoutOptions,
    Paragraph, ParagraphFormat, Point, PositionRange, Rect, Role, Size, TextOrientation,
    TextPosition, Underline, WritingMode,
};

use crate::fixtures::{minimal_font, serif};
use crate::random::Random;
use crate::support::*;

/// Returns an image whose sides have the ratio of `width` to `height`.
fn image(width: f32, height: f32) -> Image {
    Image::new("image", Some(Size { width, height }))
}

fn square() -> Image {
    image(40.0, 40.0)
}

fn at(offset: usize) -> TextPosition {
    TextPosition::new(0, offset)
}

/// Lays `paragraph` out in lines of `length` characters.
fn lines_of(paragraph: Paragraph, mode: WritingMode, length: u32) -> Layout {
    lay_out([paragraph], Frame::grid(mode, length, 9))
}

/// Returns the line and the sides of each image along it.
fn images_of(layout: &Layout) -> Vec<(usize, f32, f32)> {
    let mode = layout.frame().writing_mode();
    let images = layout.images().map(|image| {
        let (start, end) = along(image.rect, mode);
        (image.line, start / EM, end / EM)
    });
    images.collect()
}

fn line_starts(layout: &Layout) -> Vec<usize> {
    let starts = layout.lines().map(|line| line.range().start().offset);
    starts.collect()
}

/// Returns the glyphs that do not draw `left_out`, each with its role and its place in ems.
fn glyphs_without(layout: &Layout, left_out: &str) -> Vec<(Role, u32, f32, f32)> {
    let glyphs = layout.glyph_runs().flat_map(|run| {
        let glyphs = run.glyphs();
        let glyphs = glyphs.filter(|glyph| {
            run.role() != Role::Body || glyph.text().is_none_or(|text| text != left_out)
        });
        let places = glyphs.map(|glyph| {
            let Point { x, y } = glyph.origin();
            (run.role(), glyph.id(), x / EM, y / EM)
        });
        places.collect::<Vec<_>>()
    });
    glyphs.collect()
}

#[track_caller]
fn assert_rects_near(actual: Rect, expected: Rect) {
    let sides = |rect: Rect| [rect.left, rect.top, rect.right, rect.bottom];
    let is_equal = sides(actual)
        .iter()
        .zip(sides(expected))
        .all(|(&a, b)| is_near(a, b));
    assert!(is_equal, "{actual:?} is not {expected:?}");
}

#[test]
fn a_square_image_has_the_box_of_a_character() {
    for mode in MODES {
        for scale in [1.0, 1.75] {
            let decoration = scaled_decoration(scale);
            let text = |decoration| {
                Paragraph::from("川、")
                    .decorated("山", decoration)
                    .text("」か")
            };
            let with_image = lines_of(text(decoration.clone().with_image("山", square())), mode, 9);
            let with_character = lines_of(text(decoration), mode, 9);
            let rect_of = |layout: &Layout| layout.rects(PositionRange::new(at(6), at(9)))[0].rect;
            assert_rects_near(rect_of(&with_image), rect_of(&with_character));
            let image = with_image.images().next().expect("an image");
            assert_rects_near(image.rect, rect_of(&with_character));
            assert_eq!((image.line, image.position), (0, at(6)));
            assert_eq!(image.image, &square());
        }
    }
}

fn scaled_decoration(scale: f32) -> Decoration {
    Decoration::new().with_scale(scale)
}

#[test]
fn a_smaller_character_is_at_the_center_of_the_line() {
    for mode in MODES {
        let small = scaled_decoration(0.5).with_image("山", square());
        let layout = lines_of(Paragraph::from("川").decorated("山", small), mode, 9);
        let image = layout.images().next().expect("an image");
        let center = |rect| {
            let (start, end) = across(&layout, rect);
            (start + end) / 2.0
        };
        assert!(is_near(
            center(image.rect),
            center(layout.line(0).expect("a line").rect())
        ));
        let (start, end) = across(&layout, image.rect);
        assert!(is_near(end - start, 0.5 * EM));
    }
}

/// Checks the length and the width of the image of `size` in the middle of a line of 6 characters.
#[track_caller]
fn assert_size(size: Option<Size>, mode: WritingMode, expected: (f32, f32)) {
    let paragraph = Paragraph::from("山").image("*", Image::new("image", size));
    let layout = lines_of(paragraph.text("川"), mode, 6);
    let rect = layout.images().next().expect("an image").rect;
    let ((start, end), (top, bottom)) = (along(rect, mode), across(&layout, rect));
    let actual = ((end - start) / EM, (bottom - top) / EM);
    assert!(
        is_near(actual.0, expected.0) && is_near(actual.1, expected.1),
        "{size:?} {mode:?}: {actual:?} is not {expected:?}"
    );
}

#[test]
fn an_image_is_as_high_as_a_character_and_no_longer_than_a_line() {
    use WritingMode::{HorizontalTb, VerticalRl};
    let size = |width, height| Some(Size { width, height });
    for (size, horizontal, vertical) in [
        (size(30.0, 20.0), (1.5, 1.0), (2.0 / 3.0, 1.0)),
        (size(1.0, 4.0), (0.25, 1.0), (4.0, 1.0)),
        (size(6.0, 1.0), (6.0, 1.0), (1.0 / 6.0, 1.0)),
        // It shrinks on both sides.
        (size(1200.0, 100.0), (6.0, 0.5), (1.0 / 12.0, 1.0)),
        (size(1.0, 24.0), (1.0 / 24.0, 1.0), (6.0, 0.25)),
        (size(f32::MAX, f32::MIN_POSITIVE), (6.0, 0.0), (0.0, 1.0)),
        // The size is unknown.
        (None, (1.0, 1.0), (1.0, 1.0)),
    ] {
        assert_size(size, HorizontalTb, horizontal);
        assert_size(size, VerticalRl, vertical);
    }
}

#[test]
fn an_image_fits_the_shortest_line_of_its_paragraph() {
    for (first, rest) in [(2.0, 0.0), (0.0, 2.0)] {
        let format = ParagraphFormat::new()
            .with_first_indent(first)
            .with_rest_indent(rest);
        let paragraph = Paragraph::new().image("山", image(9.0, 1.0)).text("川");
        let layout = lines_of(paragraph.with_format(format), WritingMode::HorizontalTb, 6);
        assert_eq!(images_of(&layout), [(0, first, first + 4.0)]);
    }
}

#[test]
fn a_long_image_moves_to_the_next_line_as_a_whole() {
    for mode in MODES {
        let long = match mode {
            WritingMode::HorizontalTb => image(3.0, 1.0),
            WritingMode::VerticalRl => image(1.0, 3.0),
        };
        let paragraph = Paragraph::from("山川か")
            .image("a long sign", long)
            .text("。か");
        let layout = lines_of(paragraph, mode, 5);
        assert_eq!(line_starts(&layout), [0, 9]);
        assert_eq!(images_of(&layout), [(1, 0.0, 3.0)]);
    }
}

#[test]
fn the_text_of_an_image_has_no_effect_on_the_layout() {
    let with_text = |text: &str| {
        Paragraph::from("山「")
            .image(text, square())
            .text("」。12")
            .ruby_parts([("川", "かわ"), ("か", "")])
            .note_mark("1", 0)
            .image(text, image(2.0, 1.0))
            .text("AV、……山か")
            .emphasis("川")
            .image(text, square())
            .text("山川か")
    };
    let shapes = |layout: &Layout| layout.shapes().collect::<Vec<_>>();
    for mode in MODES {
        let expected = lines_of(with_text("山"), mode, 7);
        for text in [
            "」",
            "（",
            "。",
            "ー",
            "1",
            "a",
            "!",
            " ",
            "a b",
            "\n",
            "\r",
            "―",
            "ж",
            "\u{3099}",
            "\u{200D}",
            "a long description\r\nof the image",
            "👩\u{200D}🚀",
        ] {
            let layout = lines_of(with_text(text), mode, 7);
            assert_eq!(images_of(&layout), images_of(&expected), "{text:?}");
            assert_eq!(shapes(&layout), shapes(&expected), "{text:?}");
            assert_eq!(
                glyphs_without(&layout, ""),
                glyphs_without(&expected, ""),
                "{text:?}"
            );
            assert_eq!(layout.missing_characters(), []);
            let texts = |layout: &Layout| {
                let runs = layout.glyph_runs();
                runs.flat_map(|run| run.glyphs().map(|glyph| glyph.text().map(str::to_owned)))
                    .collect::<Vec<_>>()
            };
            assert_eq!(texts(&layout), texts(&expected), "{text:?}");
        }
    }
}

#[test]
fn an_image_has_no_effect_on_the_fonts_of_the_text() {
    let fonts = FontSet::new(minimal_font("symbols.ttf"))
        .with_latin(serif())
        .with_fallback(serif());
    for mode in MODES {
        let fonts_of = |text: &str| -> Vec<(usize, String)> {
            let paragraph = Paragraph::from("12").image(text, square()).text("34山");
            let document = Document::from_iter([Block::from(paragraph)]);
            let frame = Frame::grid(mode, 9, 9);
            let layout = Layout::new(&document, &fonts, &options(), frame).expect("a layout");
            assert_eq!(layout.missing_characters(), []);
            let runs = layout.glyph_runs();
            runs.map(|run| {
                let texts = run.glyphs().filter_map(|glyph| glyph.text());
                (run.font_index(), texts.collect())
            })
            .collect()
        };
        for text in ["5", "ж", "é", "5é"] {
            assert_eq!(fonts_of(text), fonts_of("山"));
        }
    }
}

#[test]
fn an_image_divides_a_word() {
    let paragraph = |text: &str| Paragraph::from("1").image(text, square()).text("2");
    let layout = lines_of(paragraph("3"), WritingMode::VerticalRl, 9);
    // The digits are not side by side, and not turned as a part of `132`.
    assert_eq!(images_of(&layout), [(0, 1.0, 2.0)]);
    let orientations: Vec<_> = layout.glyph_runs().map(|run| run.orientation()).collect();
    assert_eq!(orientations, [koton::GlyphOrientation::Upright]);
}

#[test]
fn the_first_image_is_drawn_and_the_longer_one_of_two_with_the_same_start() {
    let images = |text: &str, images: &[&str]| -> Vec<(String, usize)> {
        let decoration = images.iter().fold(Decoration::new(), |decoration, text| {
            decoration.with_image(text, Image::new(text, None))
        });
        let layout = lines_of(
            Paragraph::new().decorated(text, decoration),
            WritingMode::HorizontalTb,
            20,
        );
        let images = layout.images();
        images
            .map(|image| (image.image.key.to_string(), image.position.offset))
            .collect()
    };
    let expected = |images: &[(&str, usize)]| -> Vec<(String, usize)> {
        let images = images.iter();
        images
            .map(|&(key, offset)| (key.to_owned(), offset))
            .collect()
    };
    assert_eq!(images("abcab", &["ab"]), expected(&[("ab", 0), ("ab", 3)]));
    assert_eq!(images("aaa", &["aa"]), expected(&[("aa", 0)]));
    assert_eq!(images("abcd", &["bcd", "ab"]), expected(&[("ab", 0)]));
    assert_eq!(images("abab", &["ab", "aba"]), expected(&[("aba", 0)]));
    assert_eq!(images("ab", &["", "c"]), []);
    assert_eq!(images("", &["a", ""]), []);
    // A text does not continue in the next run.
    let decoration = || Decoration::new().with_image("ab", square());
    let paragraph = Paragraph::new()
        .decorated("a", decoration())
        .decorated("b", decoration());
    let layout = lines_of(paragraph, WritingMode::HorizontalTb, 9);
    assert_eq!(layout.images().len(), 0);
    // The first one of two with the same text.
    let decoration = Decoration::new()
        .with_image("a", square())
        .with_image("a", image(1.0, 2.0));
    let layout = lines_of(
        Paragraph::new().decorated("a", decoration),
        WritingMode::HorizontalTb,
        9,
    );
    assert_eq!(layout.images().next().expect("an image").image, &square());
    let nothing = Paragraph::new().image("", square());
    let layout = lines_of(nothing, WritingMode::HorizontalTb, 9);
    assert!(layout.is_blank());
}

#[test]
fn the_text_of_an_image_is_one_character() {
    let text = "a sign\r\nand";
    let paragraph = Paragraph::from("山")
        .image(text, image(2.0, 1.0))
        .text("\n川");
    for mode in MODES {
        let layout = lines_of(paragraph.clone(), mode, 9);
        let end = 3 + text.len();
        assert_eq!(line_starts(&layout), [0, end + 1]);
        let document = layout.document();
        assert_eq!(document.text(PositionRange::new(at(3), at(end))), text);
        let rect = layout.images().next().expect("an image").rect;
        for offset in 3..end {
            assert_eq!(document.text(PositionRange::new(at(3), at(offset))), "");
            assert_eq!(layout.caret(at(offset)), layout.caret(at(3)));
        }
        let rects = layout.rects(PositionRange::new(at(3), at(end)));
        assert_eq!(rects.len(), 1);
        assert_rects_near(rects[0].rect, rect);
        let center = Point {
            x: (rect.left + rect.right) / 2.0,
            y: (rect.top + rect.bottom) / 2.0,
        };
        let hit = layout.hit_test(0, center).expect("a line");
        assert_eq!(hit.character, PositionRange::new(at(3), at(end)));
        assert!(hit.is_inside);
        let start = Point {
            x: rect.left + 1.0,
            y: rect.top + 1.0,
        };
        assert_eq!(layout.hit_test(0, start).expect("a line").position, at(3));
    }
}

#[test]
fn a_mark_after_an_image_is_not_a_part_of_it() {
    let decoration = Decoration::new().with_image("e", square());
    let paragraph = Paragraph::new().decorated("e\u{301}山", decoration);
    for mode in MODES {
        let layout = lines_of(paragraph.clone(), mode, 9);
        let runs = layout.glyph_runs();
        let texts = runs.flat_map(|run| {
            let texts = run.glyphs().filter_map(|glyph| glyph.text());
            texts.map(str::to_owned).collect::<Vec<_>>()
        });
        let mut texts: Vec<String> = texts.collect();
        texts.sort();
        assert_eq!(texts, ["\u{301}", "山"], "{mode:?}");
    }
}

#[test]
fn a_line_end_beside_an_image_is_a_character() {
    // The `\r` is a part of the image, and the `\n` is not.
    let layout = lines_of(
        Paragraph::new().image("\r", square()).text("\n山"),
        WritingMode::HorizontalTb,
        9,
    );
    assert_eq!(line_starts(&layout), [0, 2]);
    let line_end = PositionRange::new(at(1), at(2));
    assert_eq!(layout.document().text(line_end), "\n");
    let blank = Paragraph::new().image(" ", square());
    assert!(!lines_of(blank, WritingMode::HorizontalTb, 9).is_blank());
}

#[test]
fn an_image_can_have_annotations() {
    for mode in MODES {
        let decorations = [
            Decoration::new().with_ruby("かき"),
            Decoration::new().with_emphasis(Emphasis::Standard),
            Decoration::new().with_underline(Underline::Solid),
            Decoration::new().with_ruby_parts([("山", "かき"), ("川", "か")]),
        ];
        for decoration in decorations {
            let paragraph = |decoration| Paragraph::from("か").decorated("山川", decoration);
            let with_characters = lines_of(paragraph(decoration.clone()), mode, 9);
            let with_image = lines_of(paragraph(decoration.with_image("山", square())), mode, 9);
            assert_eq!(
                glyphs_without(&with_image, "山"),
                glyphs_without(&with_characters, "山")
            );
            let shapes = |layout: &Layout| layout.shapes().collect::<Vec<_>>();
            assert_eq!(shapes(&with_image), shapes(&with_characters));
            assert_eq!(with_image.images().len(), 1);
        }
    }
}

#[test]
fn the_characters_beside_an_image_keep_the_reading_of_their_part() {
    let word = |parts: &[(&str, &str)]| -> (String, Decoration) {
        let bases = parts.iter().map(|&(base, _)| base);
        let decoration = Decoration::new().with_ruby_parts(parts.iter().copied());
        (bases.collect(), decoration)
    };
    let (text, decoration) = word(&[("森鷗", "もりおう"), ("外記", "げき")]);
    for (image_text, parts) in [
        ("鷗", [("森漢", "もりおう"), ("外記", "げき")]),
        ("外", [("森鷗", "もりおう"), ("漢記", "げき")]),
        // The image starts in the first part and takes a character of the second one.
        ("鷗外", [("森漢", "もりおう"), ("記", "げき")]),
    ] {
        let decoration = decoration.clone().with_image(image_text, square());
        let (like, like_decoration) = word(&parts);
        for mode in MODES {
            let of = |text: &str, decoration: Decoration| {
                let paragraph = Paragraph::from("川").decorated(text, decoration);
                lines_of(paragraph.text("山"), mode, 9)
            };
            let with_image = of(&text, decoration.clone());
            let with_character = of(&like, like_decoration.clone());
            assert_eq!(
                glyphs_without(&with_image, "漢"),
                glyphs_without(&with_character, "漢"),
                "{image_text} {mode:?}"
            );
            let runs = with_image.glyph_runs();
            let rubies = runs.filter(|run| run.role() == Role::Ruby);
            let rubies = rubies.map(|run| run.glyphs().count());
            assert_eq!(rubies.sum::<usize>(), 6, "{image_text} {mode:?}");
        }
    }
}

#[test]
fn images_are_items_of_their_lines() {
    let blocks = [
        Block::from(
            Paragraph::from("山")
                .image("川", square())
                .text("か山")
                .image("川", square()),
        ),
        square().into(),
        Paragraph::new().image("川", square()).into(),
    ];
    let layout = lay_out(blocks, Frame::grid(WritingMode::HorizontalTb, 4, 20));
    let of_lines: Vec<(usize, TextPosition)> = layout
        .lines()
        .flat_map(|line| line.items().collect::<Vec<_>>())
        .filter_map(|item| match item {
            Item::Image(image) => Some((image.line, image.position)),
            _ => None,
        })
        .collect();
    let expected = [
        (0, at(3)),
        (1, at(12)),
        (2, TextPosition::new(1, 0)),
        (3, TextPosition::new(2, 0)),
    ];
    assert_eq!(of_lines, expected);
    let of_layout = layout.images().map(|image| (image.line, image.position));
    assert_eq!(of_layout.collect::<Vec<_>>(), expected);
    // The annotation band is a part of the lines of a text, and not of an image that is a line.
    let above = |line: usize| {
        let rect = layout.line(line).expect("a line").rect();
        let point = Point {
            x: rect.left + 1.0,
            y: rect.top - 1.0,
        };
        layout.hit_test(0, point).expect("a line").is_inside
    };
    assert_eq!([0, 2, 3].map(above), [true, false, true]);
}

/// Returns the widths of the images in the texts of `layout`.
fn widths_in_text(layout: &Layout) -> Vec<f32> {
    let is_in_text =
        |position| !matches!(layout.document().block_at(position), Some(Block::Image(_)));
    let images = layout.images().filter(|image| is_in_text(image.position));
    images
        .map(|image| image.rect.right - image.rect.left)
        .collect()
}

#[test]
fn an_image_in_the_place_of_a_character_changes_no_other_place() {
    let mut random = Random::new(41);
    let (mut image_count, mut shrunk_count) = (0, 0);
    for _ in 0..600 {
        let options = random.options();
        let document = random.document(options.font_size());
        // An image divides the characters that share one em.
        let apart = |mut decoration: Decoration| {
            decoration.orientation = decoration
                .orientation
                .filter(|&orientation| orientation != TextOrientation::Combined);
            decoration
        };
        let with_images = document.blocks().iter().map(|block| match block {
            Block::Paragraph(paragraph) => rebuilt(paragraph, |decoration| {
                apart(decoration).with_image("山", square())
            })
            .into(),
            other => other.clone(),
        });
        let rebuilt_blocks = document.blocks().iter().map(|block| match block {
            Block::Paragraph(paragraph) => rebuilt(paragraph, apart).into(),
            other => other.clone(),
        });
        let frames = random.frames(options.font_size());
        let frame = *random.pick(&frames);
        let lay_out = |document: &Document, options: &LayoutOptions| {
            Layout::new(document, serif(), options, frame).expect("a layout")
        };
        let expected = lay_out(&rebuilt_blocks.collect(), &options);
        let actual = lay_out(&with_images.collect(), &options);
        // An image shrinks to a line that a character is too large for.
        let runs = expected.glyph_runs().filter(|run| run.role() == Role::Body);
        let sizes = runs.flat_map(|run| {
            let glyphs = run.glyphs().filter(|glyph| glyph.text() == Some("山"));
            glyphs.map(move |_| run.size())
        });
        let mut sizes: Vec<f32> = sizes.collect();
        let mut widths = widths_in_text(&actual);
        assert_eq!(widths.len(), sizes.len());
        sizes.sort_by(f32::total_cmp);
        widths.sort_by(f32::total_cmp);
        if widths
            .iter()
            .zip(&sizes)
            .any(|(width, size)| *width < 0.99 * size)
        {
            shrunk_count += 1;
            continue;
        }
        let lines = |layout: &Layout| -> Vec<(usize, PositionRange)> {
            let lines = layout.lines().map(|line| (line.page(), line.range()));
            lines.collect()
        };
        assert_eq!(lines(&actual), lines(&expected), "{document:?}");
        let (actual_glyphs, expected_glyphs) = (
            glyphs_without(&actual, "山"),
            glyphs_without(&expected, "山"),
        );
        assert_eq!(actual_glyphs.len(), expected_glyphs.len());
        let tolerance = 0.002 * options.font_size();
        for (actual, expected) in actual_glyphs.iter().zip(&expected_glyphs) {
            assert_eq!((actual.0, actual.1), (expected.0, expected.1));
            assert!(
                (actual.2 - expected.2).abs() < tolerance
                    && (actual.3 - expected.3).abs() < tolerance,
                "{actual:?} is not {expected:?} in {document:?}"
            );
        }
        image_count += widths.len();
    }
    assert!(image_count > 500, "{image_count}");
    assert!(shrunk_count < 60, "{shrunk_count}");
}
