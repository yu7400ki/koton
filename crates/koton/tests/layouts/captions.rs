//! Images with their captions. Lengths are in ems, and one line of the body starts 1.7 after another.

use koton::{
    Block, Caption, Document, Frame, Image, Layout, Paragraph, ParagraphFormat, Size, WritingMode,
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
        let layout = Layout::new(&document, &serif(), &options(), frame).expect("a layout");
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
fn an_image_and_its_captions_are_in_the_middle_of_their_places() {
    // The annotations of the caption need 1 em beside the image. The figure of 4 em takes 3 places,
    // and the body goes on at the fourth one.
    check(
        10,
        |mode| vec![image(mode, 4.0, 2.0), after("川"), body().into()],
        &[(0, 0.55, 2.55), (0, 3.55, 4.55), (0, 6.1, 7.1)],
    );
    // The space before the caption is a part of the figure.
    check(
        10,
        |mode| vec![before("川"), image(mode, 4.0, 2.0), body().into()],
        &[(0, 1.05, 2.05), (0, 3.05, 5.05), (0, 6.1, 7.1)],
    );
    // After a line, the figure is between its characters and the annotations of the next line.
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
fn captions_of_one_image_follow_each_other_like_paragraphs() {
    // The second caption has lines of 1 em that are 2 em apart, and an empty place before them.
    let format = ParagraphFormat::new()
        .with_line_height_ratio(2.0)
        .with_lines_before(1);
    let second = || caption("川\n川", Caption::OfPrevious).with_format(format.clone());
    // Image 0 to 2, 1 em, 3 to 4, 0.7 em and 1.7 em, 6.4 to 7.4, and 8.4 to 9.4 in 6 places of 10.2.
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
            (0, 0.4, 2.4),
            (0, 3.4, 4.4),
            (0, 6.8, 7.8),
            (0, 8.8, 9.8),
            (0, 11.2, 12.2),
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
        &[(0, 0.55, 2.55), (0, 5.25, 6.25), (0, 11.2, 12.2)],
    );
}

#[test]
fn a_smaller_caption_has_the_space_of_the_body_around_it() {
    let small = scaled("川", 0.5).with_caption(Caption::OfPrevious);
    // 2, 0.7, and 0.5 em in 2 places of 3.4 em.
    check(
        10,
        |mode| vec![image(mode, 4.0, 2.0), small.clone().into(), body().into()],
        &[(0, 0.1, 2.1), (0, 2.8, 3.3), (0, 4.4, 5.4)],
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
        &[
            (0, 1.0, 2.0),
            (0, 2.7, 3.7),
            (1, 0.55, 2.55),
            (1, 3.55, 4.55),
        ],
    );
}

#[test]
fn an_image_is_scaled_down_for_its_captions() {
    // The page of 7.1 em leaves 5.1 em of 6 to the image.
    let blocks = |mode| vec![image(mode, 4.0, 6.0), after("川")];
    check(4, blocks, &[(0, 0.0, 5.1), (0, 6.1, 7.1)]);
    for mode in MODES {
        let blocks = [image(mode, 4.0, 6.0), after("川")];
        let layout = lay_out(blocks, Frame::grid(mode, 7, 4));
        let (start, end) = along(layout.line(0).expect("an image").rect(), mode);
        assert!(is_near((end - start) / EM, 3.4), "{mode:?}");
        assert!(is_near((start + end) / EM, 7.0), "{mode:?}");
    }
    // Without captions, it has its size.
    check(4, |mode| vec![image(mode, 4.0, 6.0)], &[(0, 0.55, 6.55)]);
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
    // At half its size, the image takes 3.5 em of 7.1, and the page holds one line beside it.
    check(
        4,
        |mode| vec![image(mode, 4.0, 7.0), after("川\n川\n川"), body().into()],
        &[
            (0, 0.8, 4.3),
            (0, 5.3, 6.3),
            (1, 1.0, 2.0),
            (1, 2.7, 3.7),
            (1, 4.4, 5.4),
        ],
    );
    // A page of 8.8 em holds two lines before an image of 4 em.
    check(
        5,
        |mode| vec![before("川\n川\n川"), image(mode, 4.0, 8.0)],
        &[
            (0, 1.0, 2.0),
            (1, 1.05, 2.05),
            (1, 2.75, 3.75),
            (1, 4.75, 8.75),
        ],
    );
    // The caption after the image leaves it before the one before the image.
    check(
        5,
        |mode| vec![before("川"), image(mode, 4.0, 8.0), after("川")],
        &[(0, 1.9, 2.9), (0, 3.9, 7.9), (1, 1.0, 2.0)],
    );
}

#[test]
fn an_image_that_fills_the_page_has_its_captions_on_other_pages() {
    // The page of 3.7 em does not hold a line beside an image of 1.85 em.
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
        &[(0, 1.0, 2.0), (1, 0.0, 3.7), (2, 1.0, 2.0), (2, 2.7, 3.7)],
    );
}

#[test]
fn an_image_without_a_size_makes_room_for_its_captions() {
    check(
        4,
        |_| vec![Image::new("image", None).into(), after("川")],
        &[(0, 0.0, 5.1), (0, 6.1, 7.1)],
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
                let layout = Layout::new(&document, &serif(), &options(), frame);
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
        &[(0, 0.55, 2.55), (0, 3.55, 4.55), (0, 6.1, 7.1)],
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
        let layout = Layout::new(&document, &serif(), &options(), frame).expect("a layout");
        layout.lines().map(|line| line.page()).collect()
    };
    for mode in MODES {
        assert_eq!(pages(blocks(mode), mode, 5), [0, 0, 1, 1, 1]);
        let without_caption = blocks(mode).into_iter().take(4).collect();
        assert_eq!(pages(without_caption, mode, 5), [0, 0, 0, 0]);
        // No page holds the heading with the figure.
        let large = vec![body().into(), heading(), image(mode, 4.0, 7.0), after("川")];
        assert_eq!(pages(large, mode, 5), [0, 0, 1, 1]);
        // The caption stands before the page of the image, and the heading stays with its text.
        let split = vec![
            body().into(),
            body().into(),
            heading(),
            before("川\n川\n川"),
            image(mode, 4.0, 6.0),
        ];
        assert_eq!(pages(split, mode, 3), [0, 0, 1, 1, 1, 2, 3]);
    }
}

#[test]
fn the_parts_of_a_figure_do_not_overlap() {
    let mut random = Random::new(41);
    for index in 0..400 {
        let document = random.document_with_figures();
        for mode in MODES {
            let frame = Frame::grid(mode, 12, 3 + index % 14);
            let layout = Layout::new(&document, &serif(), &options(), frame).expect("a layout");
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
