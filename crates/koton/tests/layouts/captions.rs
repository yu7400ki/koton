//! Images with their captions. Lengths are in ems, and one line of the body starts 1.7 after another.

use koton::{
    Block, Caption, Decoration, Document, Emphasis, Frame, Image, Layout, Paragraph,
    ParagraphFormat, Size, WritingMode,
};

use crate::fixtures::serif;
use crate::random::Random;
use crate::support::*;

/// Returns an image with these lengths along and across the lines of `mode`.
fn image(mode: WritingMode, along: f32, across: f32) -> Block {
    let (along, across) = (along * EM, across * EM);
    let (width, height) = match mode {
        WritingMode::HorizontalTb => (along, across),
        WritingMode::VerticalRl => (across, along),
    };
    Image::new("image", Some(Size { width, height })).into()
}

fn caption(text: &str, caption: Caption) -> Paragraph {
    Paragraph::from(text).with_caption(caption)
}

fn before(text: &str) -> Block {
    caption(text, Caption::OfNext).into()
}

fn after(text: &str) -> Block {
    caption(text, Caption::OfPrevious).into()
}

/// Returns the page of each line and its sides across the lines, from the start of the annotation band
/// of its page.
fn places(layout: &Layout) -> Vec<(usize, f32, f32)> {
    let lines = layout.lines().map(|line| {
        let (start, end) = across(layout, line.rect());
        (line.page(), start / EM, end / EM)
    });
    lines.collect()
}

/// Checks the places of `blocks` on pages of `lines` lines with 7 characters. An image is one block
/// that `blocks` returns for a writing mode.
fn check(lines: u32, blocks: impl Fn(WritingMode) -> Vec<Block>, expected: &[(usize, f32, f32)]) {
    for mode in MODES {
        let document = Document::from_iter(blocks(mode));
        let frame = Frame::grid(mode, 7, lines);
        let layout = Layout::new(&document, serif(), &options(), frame).expect("a layout");
        let places = places(&layout);
        let is_equal = |(a, b): (&(usize, f32, f32), &(usize, f32, f32))| {
            a.0 == b.0 && is_near(a.1, b.1) && is_near(a.2, b.2)
        };
        assert!(
            places.len() == expected.len() && places.iter().zip(expected).all(is_equal),
            "{mode:?}: {places:?} are not {expected:?}"
        );
    }
}

#[test]
fn a_paragraph_is_a_heading_or_a_caption() {
    let paragraph = body().with_heading(1).with_caption(Caption::OfNext);
    assert_eq!(paragraph.caption(), Some(Caption::OfNext));
    assert_eq!(paragraph.heading(), None);
    let paragraph = paragraph.with_heading(2);
    assert_eq!(paragraph.caption(), None);
    assert!(paragraph.heading().is_some());
    assert_eq!(body().caption(), None);
}

#[test]
fn the_spaces_before_and_after_an_image_with_its_captions_are_equal() {
    // The annotations of the caption need 1 em beside the image. The figure of 4 em starts after the
    // annotation band of the page. It takes 3 places, and the characters of the fourth one start at 6.1.
    check(
        10,
        |mode| vec![image(mode, 4.0, 2.0), after("川"), body().into()],
        &[(0, 1.1, 3.1), (0, 4.1, 5.1), (0, 6.1, 7.1)],
    );
    // The space before the caption is a part of the space before the figure, and of the annotation band.
    check(
        10,
        |mode| vec![before("川"), image(mode, 4.0, 2.0), body().into()],
        &[(0, 1.05, 2.05), (0, 3.05, 5.05), (0, 6.1, 7.1)],
    );
    // After a line, the figure is between its characters and those of the next line.
    check(
        10,
        |mode| {
            vec![
                body().into(),
                before("川"),
                image(mode, 4.0, 2.0),
                body().into(),
            ]
        },
        &[
            (0, 1.0, 2.0),
            (0, 3.75, 4.75),
            (0, 5.75, 7.75),
            (0, 9.5, 10.5),
        ],
    );
}

#[test]
fn an_image_is_between_the_characters_beside_it_and_leaves_room_for_annotations() {
    // The characters of the first line end at 2. Those of the line after the image start at 6.1 or 4.4,
    // and its annotations 1 em before them.
    for (extent, start, next) in [(2.0, 3.05, 6.1), (3.0, 2.1, 6.1), (1.0, 2.4, 4.4)] {
        check(
            10,
            |mode| vec![body().into(), image(mode, 4.0, extent), body().into()],
            &[
                (0, 1.0, 2.0),
                (0, start, start + extent),
                (0, next, next + 1.0),
            ],
        );
    }
    // The place after the image is empty.
    check(
        10,
        |mode| {
            vec![
                body().into(),
                image(mode, 4.0, 2.0),
                Block::PageBreak,
                body().into(),
            ]
        },
        &[(0, 1.0, 2.0), (0, 3.05, 5.05), (1, 1.0, 2.0)],
    );
    // The image has the last place of the page, whose characters end at 3.7.
    check(
        2,
        |mode| vec![body().into(), image(mode, 4.0, 1.0), body().into()],
        &[(0, 1.0, 2.0), (0, 2.35, 3.35), (1, 1.0, 2.0)],
    );
    // The place of the second image starts at 5.1, and the characters after it start at 9.5. The first
    // image is in the middle of its own places.
    check(
        10,
        |mode| {
            vec![
                body().into(),
                image(mode, 4.0, 2.0),
                image(mode, 4.0, 2.0),
                body().into(),
            ]
        },
        &[
            (0, 1.0, 2.0),
            (0, 2.55, 4.55),
            (0, 6.3, 8.3),
            (0, 9.5, 10.5),
        ],
    );
    // Before the caption of another image, it is the same as before a line. The figure of 5 em is in 3
    // places.
    check(
        10,
        |mode| {
            vec![
                image(mode, 4.0, 2.0),
                before("川"),
                image(mode, 4.0, 2.0),
                body().into(),
            ]
        },
        &[
            (0, 1.4, 3.4),
            (0, 4.45, 5.45),
            (0, 6.45, 8.45),
            (0, 9.5, 10.5),
        ],
    );
}

#[test]
fn an_image_that_fills_a_page_starts_with_the_characters_of_the_first_line() {
    let large = Size {
        width: 1000.0 * EM,
        height: 1000.0 * EM,
    };
    for mode in MODES {
        for size in [Some(large), None] {
            let image = || Block::from(Image::new("image", size));
            let page = match mode {
                WritingMode::HorizontalTb => Frame::page(mode, 10.0 * EM, 9.0 * EM),
                WritingMode::VerticalRl => Frame::page(mode, 9.0 * EM, 10.0 * EM),
            };
            // The annotation band has 1 em. The characters of the fifth line end at 8.8.
            for frame in [
                Frame::grid(mode, 10, 5),
                Frame::grid(mode, 21, 5).with_columns(2, 1.0),
                page,
            ] {
                let layout = lay_out([image(), body().into(), image(), image()], frame);
                let images: Vec<_> = layout.images().collect();
                assert_eq!(images.len(), 3);
                for image in images {
                    let (start, end) = across(&layout, image.rect);
                    let is_whole = is_near(start / EM, 1.0) && is_near(end / EM, 8.8);
                    assert!(is_whole, "{frame:?}: from {start} to {end}");
                }
            }
        }
    }
}

#[test]
fn captions_of_one_image_follow_each_other_like_paragraphs() {
    // The second caption has lines of 1 em that are 2 em apart, and an empty place before them.
    let format = ParagraphFormat::new()
        .with_line_height_ratio(2.0)
        .with_lines_before(1);
    let second = || caption("川\n川", Caption::OfPrevious).with_format(format.clone());
    // Image 1 to 3, 1 em, 4 to 5, 0.7 em and 1.7 em, 7.4 to 8.4, and 9.4 to 10.4 in 7 places of 11.9.
    check(
        12,
        |mode| {
            vec![
                image(mode, 4.0, 2.0),
                after("川"),
                second().into(),
                body().into(),
            ]
        },
        &[
            (0, 2.25, 4.25),
            (0, 5.25, 6.25),
            (0, 8.65, 9.65),
            (0, 10.65, 11.65),
            (0, 12.9, 13.9),
        ],
    );
}

#[test]
fn the_spaces_of_a_caption_are_a_part_of_the_figure() {
    let spaced = |side| {
        let format = ParagraphFormat::new()
            .with_lines_before(1)
            .with_lines_after(2);
        caption("川", side).with_format(format)
    };
    // 1 em and a place, the caption, 1 em and two places, and the image: 10.1 em in 6 places.
    check(
        12,
        |mode| {
            vec![
                spaced(Caption::OfNext).into(),
                image(mode, 4.0, 2.0),
                body().into(),
            ]
        },
        &[(0, 2.75, 3.75), (0, 8.15, 10.15), (0, 11.2, 12.2)],
    );
    // 5.7 em in 4 places. The spaces after the last caption are after the figure.
    check(
        12,
        |mode| {
            vec![
                image(mode, 4.0, 2.0),
                spaced(Caption::OfPrevious).into(),
                body().into(),
            ]
        },
        &[(0, 1.1, 3.1), (0, 5.8, 6.8), (0, 11.2, 12.2)],
    );
}

#[test]
fn the_space_after_a_caption_is_added_to_that_before_the_next_one() {
    let spaced = |before, after| {
        let format = ParagraphFormat::new()
            .with_lines_before(before)
            .with_lines_after(after);
        caption("川", Caption::OfPrevious).with_format(format)
    };
    for mode in MODES {
        let blocks = [
            image(mode, 4.0, 2.0),
            spaced(0, 2).into(),
            spaced(1, 0).into(),
        ];
        let layout = lay_out(blocks, Frame::grid(mode, 7, 12));
        let places = places(&layout);
        let distance = places[2].1 - places[1].1;
        assert!(is_near(distance, 4.0 * LINE_HEIGHT), "{places:?}");
    }
}

#[test]
fn a_smaller_caption_has_the_space_of_the_body_around_it() {
    let small = scaled("川", 0.5).with_caption(Caption::OfPrevious);
    // 2, 0.7, and 0.5 em after 1 em, in 3 places that end at 5.1.
    check(
        10,
        |mode| vec![image(mode, 4.0, 2.0), small.clone().into(), body().into()],
        &[(0, 1.9, 3.9), (0, 4.6, 5.1), (0, 6.1, 7.1)],
    );
    // Before the image, 0.3 em of the annotation band is left before the space of 0.7 em. The figure
    // takes 3.9 of the 4.8 em up to 5.1.
    let small = scaled("川", 0.5).with_caption(Caption::OfNext);
    check(
        10,
        |mode| vec![small.clone().into(), image(mode, 4.0, 2.0), body().into()],
        &[(0, 1.6, 2.1), (0, 2.8, 4.8), (0, 6.1, 7.1)],
    );
    // On a full page, its characters start where those of the body do.
    check(
        4,
        |mode| vec![small.clone().into(), image(mode, 4.0, 6.0)],
        &[(0, 1.0, 1.5), (0, 2.2, 7.1)],
    );
}

#[test]
fn a_figure_is_on_one_page() {
    // The page has 4 places. The figure needs 3 of them.
    check(
        4,
        |mode| {
            vec![
                body().into(),
                body().into(),
                image(mode, 4.0, 2.0),
                after("川"),
            ]
        },
        &[(0, 1.0, 2.0), (0, 2.7, 3.7), (1, 1.1, 3.1), (1, 4.1, 5.1)],
    );
}

#[test]
fn an_image_is_scaled_down_for_its_captions() {
    // The page has 6.1 em after its first annotation band, and leaves 4.1 em of 6 to the image.
    let blocks = |mode| vec![image(mode, 4.0, 6.0), after("川")];
    check(4, blocks, &[(0, 1.0, 5.1), (0, 6.1, 7.1)]);
    for mode in MODES {
        let blocks = [image(mode, 4.0, 6.0), after("川")];
        let layout = lay_out(blocks, Frame::grid(mode, 7, 4));
        let (start, end) = along(layout.line(0).expect("an image").rect(), mode);
        assert!(is_near((end - start) / EM, 4.0 * 4.1 / 6.0), "{mode:?}");
        assert!(is_near((start + end) / EM, 7.0), "{mode:?}");
    }
    // Without captions, it has its size.
    check(4, |mode| vec![image(mode, 4.0, 6.0)], &[(0, 1.05, 7.05)]);
}

#[test]
fn an_image_is_not_scaled_down_on_a_continuous_surface() {
    let picture = image(WritingMode::HorizontalTb, 4.0, 15.0);
    let layout = lay_out([picture, after("川\n川")], Frame::continuous(7.0 * EM));
    let places = places(&layout);
    assert!(is_near(places[0].2 - places[0].1, 15.0), "{places:?}");
}

#[test]
fn the_lines_that_are_farther_from_an_image_leave_its_page() {
    // At half its size, the image takes 3.05 em of 7.1, and the page holds one line beside it.
    check(
        4,
        |mode| vec![image(mode, 4.0, 7.0), after("川\n川\n川"), body().into()],
        &[
            (0, 1.525, 4.575),
            (0, 5.575, 6.575),
            (1, 1.0, 2.0),
            (1, 2.7, 3.7),
            (1, 4.4, 5.4),
        ],
    );
    // A page of 8.8 em holds two lines before an image of 3.9 em.
    check(
        5,
        |mode| vec![before("川\n川\n川"), image(mode, 4.0, 8.0)],
        &[(0, 1.0, 2.0), (1, 1.1, 2.1), (1, 2.8, 3.8), (1, 4.8, 8.7)],
    );
    // The caption after the image leaves it before the one before the image.
    check(
        5,
        |mode| vec![before("川"), image(mode, 4.0, 8.0), after("川")],
        &[(0, 1.95, 2.95), (0, 3.95, 7.85), (1, 1.0, 2.0)],
    );
}

#[test]
fn the_lines_on_both_sides_leave_the_page_in_their_order() {
    // At half its size, the image takes 3.05 em of 7.1. A line before it needs 3 em more, and one
    // after it needs 2 em more. The first line on both sides does not fit.
    check(
        4,
        |mode| vec![before("川\n川"), image(mode, 4.0, 7.0), after("川")],
        &[
            (0, 1.0, 2.0),
            (1, 1.525, 2.525),
            (1, 3.525, 6.575),
            (2, 1.0, 2.0),
        ],
    );
    // The page of 5.4 em holds an image of 2.2 em with a line after it, but not with the one before it
    // and its space.
    let format = ParagraphFormat::new().with_lines_before(1);
    let spaced = caption("川", Caption::OfNext).with_format(format);
    check(
        3,
        |mode| vec![spaced.clone().into(), image(mode, 4.0, 5.0), after("川")],
        &[(0, 2.7, 3.7), (1, 1.1, 3.3), (1, 4.3, 5.3)],
    );
}

#[test]
fn the_lines_of_a_caption_on_another_page_are_not_beside_the_image() {
    // Two lines are 2.5 em apart, so that the second one does not belong to the figure. The page has
    // a place for it.
    let wide = |side| {
        let format = ParagraphFormat::new().with_line_height_ratio(2.5);
        caption("川\n川", side).with_format(format)
    };
    check(
        4,
        |mode| vec![image(mode, 4.0, 5.6), wide(Caption::OfPrevious).into()],
        &[(0, 1.65, 4.45), (0, 5.45, 6.45), (1, 1.0, 2.0)],
    );
    check(
        4,
        |mode| vec![wide(Caption::OfNext).into(), image(mode, 4.0, 4.0)],
        &[(0, 1.0, 2.0), (1, 1.05, 2.05), (1, 3.05, 5.05)],
    );
    // The spaces of a caption that is not beside the image.
    let format = ParagraphFormat::new()
        .with_lines_before(1)
        .with_lines_after(1);
    let spaced = caption("川", Caption::OfPrevious).with_format(format);
    check(
        4,
        |mode| {
            vec![
                image(mode, 4.0, 7.0),
                after("川"),
                spaced.clone().into(),
                body().into(),
            ]
        },
        &[
            (0, 1.525, 4.575),
            (0, 5.575, 6.575),
            (1, 2.7, 3.7),
            (1, 6.1, 7.1),
        ],
    );
}

#[test]
fn an_image_without_room_for_a_line_beside_it_is_between_paragraphs() {
    // A line and its spaces leave 0.7 em of the page to the image, which is less than half of it.
    check(
        2,
        |mode| vec![before("川"), image(mode, 4.0, 1.6)],
        &[(0, 1.0, 2.0), (0, 2.05, 3.65)],
    );
    // Lines of 5 em leave 1 em of 6 to an image of 4 em. The line after it is at the second place.
    for mode in MODES {
        let image = || image(mode, 4.0, 4.0);
        let blocks = Document::from_iter([image(), after("川"), image()]);
        let options = options().with_line_height(5.0 * EM);
        let layout = Layout::new(&blocks, serif(), &options, Frame::grid(mode, 7, 2));
        let places = places(&layout.expect("a layout"));
        let [(0, start, _), (0, start_of_line, _), (1, ..)] = places[..] else {
            panic!("{mode:?}: {places:?}");
        };
        assert!(
            is_near(start, 1.0) && is_near(start_of_line, 6.0),
            "{places:?}"
        );
    }
}

#[test]
fn captions_that_miss_the_room_by_a_rounding_error_are_beside_the_image() {
    // Two lines leave 0.7 em to an image of 1.41 em.
    check(
        3,
        |mode| vec![image(mode, 4.0, 1.41), after("川\n川")],
        &[(0, 1.0, 1.7), (0, 2.7, 3.7), (0, 4.4, 5.4)],
    );
    // The lines alone are longer than the page by 0.004 em, even without the image.
    let format = ParagraphFormat::new().with_line_height_ratio(2.404);
    let lines = caption("川\n川", Caption::OfPrevious).with_format(format);
    check(
        3,
        |mode| vec![image(mode, 4.0, 0.01), lines.clone().into()],
        &[(0, 1.39, 1.4), (0, 2.4, 3.4), (1, 1.0, 2.0)],
    );
}

#[test]
fn larger_characters_of_a_caption_do_not_overlap_the_image() {
    // The ruby and the mark of a character of 2 em are 2 em wide.
    let annotated = scale(2.0).with_ruby("か").with_emphasis(Emphasis::Standard);
    let of = |decoration: &Decoration, side| {
        let paragraph = Paragraph::new().decorated("川", decoration.clone());
        Block::from(paragraph.with_caption(side))
    };
    check(
        10,
        |mode| {
            vec![
                image(mode, 4.0, 2.0),
                of(&annotated, Caption::OfPrevious),
                body().into(),
            ]
        },
        &[(0, 2.25, 4.25), (0, 6.25, 8.25), (0, 9.5, 10.5)],
    );
    check(
        10,
        |mode| {
            vec![
                of(&scale(2.0), Caption::OfNext),
                image(mode, 4.0, 2.0),
                body().into(),
            ]
        },
        &[(0, 1.4, 3.4), (0, 4.4, 6.4), (0, 7.8, 8.8)],
    );
    // The annotations need more space before the figure than there is after it.
    check(
        10,
        |mode| {
            vec![
                of(&annotated, Caption::OfNext),
                image(mode, 4.0, 2.0),
                body().into(),
            ]
        },
        &[(0, 2.0, 4.0), (0, 6.0, 8.0), (0, 9.5, 10.5)],
    );
    // The space before the figure is the one of its first line. The figure of 10 em is in 6 places of
    // 10.2.
    check(
        10,
        |mode| {
            vec![
                before("川"),
                of(&annotated, Caption::OfNext),
                image(mode, 4.0, 2.0),
                body().into(),
            ]
        },
        &[
            (0, 1.1, 2.1),
            (0, 4.1, 6.1),
            (0, 8.1, 10.1),
            (0, 11.2, 12.2),
        ],
    );
}

#[test]
fn a_surface_ends_with_the_last_place_of_a_figure() {
    // The figure of 4 em is in the middle of 3 places after 1 em, which end with characters at 5.4.
    let picture = image(WritingMode::HorizontalTb, 4.0, 2.0);
    let layout = lay_out([picture, after("川")], Frame::continuous(7.0 * EM));
    assert!(is_near(page_extent(&layout) / EM, 5.4));
    let places = places(&layout);
    assert!(
        is_near(places[0].1, 1.2) && is_near(places[1].1, 4.2),
        "{places:?}"
    );
}

#[test]
fn an_image_that_fills_the_page_has_its_captions_on_other_pages() {
    // The page of 3.7 em does not hold a line beside an image of 1.35 em.
    let blocks = |mode| {
        vec![
            before("川"),
            image(mode, 4.0, 3.7),
            after("川"),
            body().into(),
        ]
    };
    check(
        2,
        blocks,
        &[(0, 1.0, 2.0), (1, 1.0, 3.7), (2, 1.0, 2.0), (2, 2.7, 3.7)],
    );
}

#[test]
fn an_image_without_a_size_makes_room_for_its_captions() {
    check(
        4,
        |_| vec![Image::new("image", None).into(), after("川")],
        &[(0, 1.0, 5.1), (0, 6.1, 7.1)],
    );
}

#[test]
fn a_caption_without_an_image_beside_it_is_a_paragraph() {
    let plain = |text: &str| -> Block { Paragraph::from(text).into() };
    for mode in MODES {
        let picture = || image(mode, 4.0, 2.0);
        let documents = [
            // A paragraph or the end of the page is between the two.
            (
                vec![picture(), plain("山"), after("川")],
                vec![picture(), plain("山"), plain("川")],
            ),
            (
                vec![picture(), Block::PageBreak, after("川")],
                vec![picture(), Block::PageBreak, plain("川")],
            ),
            // The image is on the other side.
            (vec![after("川"), picture()], vec![plain("川"), picture()]),
            // Captions of two images are between the images in the wrong order.
            (
                vec![picture(), before("川"), after("山"), picture()],
                vec![picture(), plain("川"), plain("山"), picture()],
            ),
        ];
        for (blocks, same) in documents {
            let frame = Frame::grid(mode, 7, 9);
            let lay_out = |blocks| {
                let document = Document::from_iter(blocks);
                let layout = Layout::new(&document, serif(), &options(), frame);
                places(&layout.expect("a layout"))
            };
            assert_eq!(lay_out(blocks), lay_out(same));
        }
    }
}

#[test]
fn a_caption_takes_no_number_of_places_by_itself() {
    let format = ParagraphFormat::new().with_line_span(5);
    let spanning = caption("川", Caption::OfPrevious).with_format(format);
    check(
        10,
        |mode| {
            vec![
                image(mode, 4.0, 2.0),
                spanning.clone().into(),
                body().into(),
            ]
        },
        &[(0, 1.1, 3.1), (0, 4.1, 5.1), (0, 6.1, 7.1)],
    );
    // Its lines are 1.7 em apart, and not 1.5 like those in a number of places.
    let format = ParagraphFormat::new().with_line_span(5);
    let two_lines = caption("川\n川", Caption::OfPrevious).with_format(format);
    check(
        10,
        |mode| vec![image(mode, 4.0, 2.0), two_lines.clone().into()],
        &[(0, 1.1, 3.1), (0, 4.1, 5.1), (0, 5.8, 6.8)],
    );
    // Without the image, it is like others.
    check(
        10,
        |_| vec![spanning.clone().into(), body().into()],
        &[(0, 4.4, 5.4), (0, 9.5, 10.5)],
    );
}

#[test]
fn a_heading_is_on_the_page_of_the_whole_figure() {
    let heading = || Block::from(Paragraph::from("山").with_heading(1));
    // The heading and the image alone would fit after the first two lines.
    let blocks = |mode| {
        vec![
            body().into(),
            body().into(),
            heading(),
            image(mode, 4.0, 2.0),
            after("川"),
        ]
    };
    let pages = |blocks: Vec<Block>, mode, lines| -> Vec<usize> {
        let document = Document::from_iter(blocks);
        let frame = Frame::grid(mode, 7, lines);
        let layout = Layout::new(&document, serif(), &options(), frame).expect("a layout");
        layout.lines().map(|line| line.page()).collect()
    };
    for mode in MODES {
        assert_eq!(pages(blocks(mode), mode, 5), [0, 0, 1, 1, 1]);
        let without_caption = blocks(mode).into_iter().take(4).collect();
        assert_eq!(pages(without_caption, mode, 5), [0, 0, 0, 0]);
        // No page holds the heading with the figure.
        let large = vec![body().into(), heading(), image(mode, 4.0, 7.0), after("川")];
        assert_eq!(pages(large, mode, 5), [0, 0, 1, 1]);
        // The first lines of the caption stand before the page of the image, and the heading stays with
        // its text.
        let split = vec![
            body().into(),
            body().into(),
            heading(),
            before("川\n川\n川"),
            image(mode, 4.0, 6.0),
        ];
        assert_eq!(pages(split, mode, 3), [0, 0, 1, 1, 1, 2, 2]);
    }
}

#[test]
fn the_parts_of_a_figure_do_not_overlap() {
    let mut random = Random::new(41);
    for index in 0..400 {
        let document = random.document_with_figures();
        for mode in MODES {
            let frame = Frame::grid(mode, 12, 3 + index % 14);
            let layout = Layout::new(&document, serif(), &options(), frame).expect("a layout");
            let extent = page_extent(&layout) / EM;
            let places = places(&layout);
            for (line, pair) in places.windows(2).enumerate() {
                let [(page, _, end), (next_page, start, _)] = pair else {
                    continue;
                };
                assert!(
                    page < next_page || page == next_page && *end <= start + 0.02,
                    "document {index}, {mode:?}: line {line} of {places:?}"
                );
            }
            for (_, start, end) in &places {
                assert!(*start >= -0.02 && *end <= extent + 0.02, "document {index}");
            }
        }
    }
}
