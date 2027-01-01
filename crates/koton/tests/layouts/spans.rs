//! Paragraphs that take the place of a number of lines of the body.

use koton::{
    Decoration, Document, Emphasis, Frame, Layout, LayoutOptions, Paragraph, ParagraphFormat,
    Underline, WritingMode::HorizontalTb,
};

use crate::fixtures::serif;
use crate::support::*;

/// Returns `text` with `scale` times the font size of the body in the place of `lines` lines.
fn spanning(text: &str, scale: f32, lines: u32) -> Paragraph {
    let format = ParagraphFormat::new()
        .with_scale(scale)
        .with_line_span(lines);
    Paragraph::from(text).with_format(format)
}

#[test]
fn a_paragraph_stands_in_the_middle_of_its_lines() {
    // The places are at 0, 1.7, 3.4, 5.1, and 6.8.
    assert_places(
        [body(), spanning("山", 1.6, 3), body()],
        10,
        &[(0, 0.0, 1.0), (0, 3.1, 4.7), (0, 6.8, 7.8)],
    );
    assert_places(
        [body(), spanning("山", 1.0, 2), body()],
        10,
        &[(0, 0.0, 1.0), (0, 2.55, 3.55), (0, 5.1, 6.1)],
    );
    // 0 stands for 1.
    for lines in [0, 1] {
        assert_places(
            [body(), spanning("山", 0.8, lines), body()],
            10,
            &[(0, 0.0, 1.0), (0, 1.8, 2.6), (0, 3.4, 4.4)],
        );
    }
    // The start of a page has the same space.
    assert_places(
        [spanning("山", 1.6, 3), body()],
        10,
        &[(0, 1.4, 3.0), (0, 5.1, 6.1)],
    );
}

#[test]
fn a_paragraph_after_another_one_takes_lines_of_its_own() {
    assert_places(
        [
            body(),
            spanning("山", 1.6, 3),
            spanning("山", 1.2, 2),
            body(),
        ],
        10,
        &[
            (0, 0.0, 1.0),
            (0, 3.1, 4.7),
            (0, 7.55, 8.75),
            (0, 10.2, 11.2),
        ],
    );
    // The space before small lines is as large as after a line of the body.
    assert_places(
        [spanning("山", 1.0, 1), scaled("山", 0.8)],
        10,
        &[(0, 0.0, 1.0), (0, 1.7, 2.5)],
    );
}

#[test]
fn a_wrapped_paragraph_keeps_the_space_beside_it() {
    // Each line has 4 characters.
    assert_places(
        [body(), spanning("山川山川山", 1.6, 3), body()],
        10,
        &[(0, 0.0, 1.0), (0, 3.6, 5.2), (0, 6.0, 7.6), (0, 10.2, 11.2)],
    );
    // A line end in the text is a part of what the lines are for.
    assert_places(
        [body(), spanning("山\n川", 1.6, 3), body()],
        10,
        &[(0, 0.0, 1.0), (0, 1.9, 3.5), (0, 4.3, 5.9), (0, 6.8, 7.8)],
    );
    assert_places(
        [body(), spanning("山\n川", 1.0, 2), body()],
        10,
        &[(0, 0.0, 1.0), (0, 1.8, 2.8), (0, 3.3, 4.3), (0, 5.1, 6.1)],
    );
}

#[test]
fn a_paragraph_that_does_not_fit_takes_more_lines() {
    assert_places(
        [body(), spanning("山", 2.0, 1), body()],
        10,
        &[(0, 0.0, 1.0), (0, 2.05, 4.05), (0, 5.1, 6.1)],
    );
    // The larger characters of a part of the text count as well.
    let large = Paragraph::from("山")
        .decorated("川", Decoration::new().with_scale(2.0))
        .with_format(ParagraphFormat::new().with_line_span(1));
    assert_places(
        [body(), large, body()],
        10,
        &[(0, 0.0, 1.0), (0, 2.05, 4.05), (0, 5.1, 6.1)],
    );
}

#[test]
fn ruby_reaches_over_the_start_of_the_lines_by_that_of_the_body_at_most() {
    let with = |decoration: Decoration| {
        let format = ParagraphFormat::new().with_scale(2.0).with_line_span(2);
        Paragraph::new()
            .decorated("山", decoration)
            .with_format(format)
    };
    // The ruby is 1 em of the body, and there are 0.7 between two lines of the body.
    let ruby = Decoration::new().with_ruby("か");
    assert_places(
        [body(), with(ruby.clone()), body()],
        10,
        &[(0, 0.0, 1.0), (0, 2.05, 4.05), (0, 5.1, 6.1)],
    );
    // With the mark, 2 em are before the characters.
    let both = ruby.with_emphasis(Emphasis::Standard);
    assert_places(
        [body(), with(both), body()],
        10,
        &[(0, 0.0, 1.0), (0, 3.75, 5.75), (0, 8.5, 9.5)],
    );
}

#[test]
fn ruby_does_not_reach_over_the_whole_space_of_lines_that_are_far_apart() {
    // 2 em are between two lines of the body, whose ruby takes 1 of them. That of the paragraph
    // takes 1.25 ems for each of the ruby and the mark.
    let decoration = Decoration::new()
        .with_ruby("か")
        .with_emphasis(Emphasis::Standard);
    let format = ParagraphFormat::new().with_scale(2.5).with_line_span(1);
    let large = Paragraph::new()
        .decorated("山", decoration)
        .with_format(format);
    for mode in MODES {
        let document = Document::from_iter([large.clone().into(), body().into()]);
        let options = options().with_line_height(3.0 * EM);
        let layout = Layout::new(&document, serif(), &options, Frame::grid(mode, 7, 9));
        let layout = layout.expect("a layout");
        let place_of = |index| {
            let rect = layout.line(index).expect("a line").rect();
            across(&layout, rect).0 / EM - 1.0
        };
        assert!(is_near(place_of(0), 2.25) && is_near(place_of(1), 9.0));
    }
}

#[test]
fn a_page_has_all_lines_of_a_paragraph() {
    assert_places(
        [body(), body(), body(), spanning("山", 1.6, 3), body()],
        5,
        &[
            (0, 0.0, 1.0),
            (0, 1.7, 2.7),
            (0, 3.4, 4.4),
            (1, 1.4, 3.0),
            (1, 5.1, 6.1),
        ],
    );
    assert_places(
        [body(), body(), spanning("山", 1.6, 3), body()],
        5,
        &[(0, 0.0, 1.0), (0, 1.7, 2.7), (0, 4.8, 6.4), (1, 0.0, 1.0)],
    );
}

#[test]
fn empty_lines_are_beside_the_lines_that_a_paragraph_takes() {
    let with_spaces = |before, after| {
        let format = ParagraphFormat::new()
            .with_line_span(1)
            .with_lines_before(before)
            .with_lines_after(after);
        body().with_format(format)
    };
    assert_places(
        [body(), with_spaces(1, 2), body()],
        10,
        &[(0, 0.0, 1.0), (0, 3.4, 4.4), (0, 8.5, 9.5)],
    );
    // The empty lines after the last paragraph of a page are not at the start of the next one.
    assert_places(
        [body(), body(), with_spaces(1, 2), with_spaces(1, 0)],
        4,
        &[(0, 0.0, 1.0), (0, 1.7, 2.7), (0, 5.1, 6.1), (1, 1.7, 2.7)],
    );
    // A page has as many empty lines as it has room for.
    let format = ParagraphFormat::new()
        .with_scale(1.6)
        .with_line_span(3)
        .with_lines_before(4);
    assert_places([body().with_format(format)], 5, &[(0, 4.8, 6.4)]);
}

#[test]
fn a_page_without_enough_lines_has_a_wrapped_paragraph_with_less_space() {
    let wrapped = || spanning("山川山川山", 1.6, 3);
    assert_places([wrapped()], 3, &[(0, 0.2, 1.8), (0, 2.6, 4.2)]);
    // The two lines need 4 em, and two lines of the body have 2.7.
    assert_places([wrapped()], 2, &[(0, 0.6, 2.2), (1, 0.6, 2.2)]);
    // The two lines need 2.704 em, which is as much as the page has except for a rounding error. The
    // ruby reaches 0.1 em over the space between the lines of the body, and as much is after them.
    let format = ParagraphFormat::new()
        .with_scale(1.6)
        .with_line_span(3)
        .with_line_height_ratio(0.904 / 1.6);
    let lines = Paragraph::new()
        .ruby("山", "か")
        .text("\n山")
        .with_format(format);
    assert_places([lines], 2, &[(0, 0.098, 1.698), (0, 1.002, 2.602)]);
}

#[test]
fn a_surface_ends_with_the_lines_that_a_paragraph_takes() {
    let layout = lay_out([spanning("山", 1.6, 3)], Frame::continuous(7.0 * EM));
    let metrics = layout.metrics();
    let expected = metrics.annotation_band + (2.0 * LINE_HEIGHT + 1.0) * EM;
    assert!(is_near(layout.page_size().height / EM, expected / EM));
}

#[test]
fn a_larger_character_makes_room_in_the_middle_of_the_lines() {
    let larger = |first: &str| Paragraph::from(first).decorated("山", scale(1.6));
    // The wrapped lines keep the 1.1 em that one line of 1.6 em leaves in 2 places.
    let wrapped = larger("山山山山山山山").with_format(ParagraphFormat::new().with_line_span(2));
    assert_places(
        [body(), wrapped, body()],
        10,
        &[(0, 0.0, 1.0), (0, 2.5, 3.5), (0, 3.7, 5.3), (0, 6.8, 7.8)],
    );
    // The lines are 1.3 em apart instead of 1.
    let format = ParagraphFormat::new()
        .with_line_span(3)
        .with_line_height_ratio(1.0);
    assert_places(
        [body(), larger("山\n").with_format(format), body()],
        10,
        &[(0, 0.0, 1.0), (0, 2.6, 3.6), (0, 3.6, 5.2), (0, 6.8, 7.8)],
    );
}

#[test]
fn a_wrapped_underline_makes_room_beside_the_lines() {
    let underlined = |scale| {
        Decoration::new()
            .with_scale(scale)
            .with_underline(Underline::Solid)
    };
    let scaled = |scale| Decoration::new().with_scale(scale);
    // The first 8 characters are two lines, and the underline is in the second one.
    for (second, third) in [
        (underlined(2.0), scaled(1.0)),
        (underlined(1.0), scaled(1.65)),
    ] {
        let paragraph = Paragraph::from("山山山山山山山")
            .decorated("山\n", second.clone())
            .decorated("山", third)
            .with_format(
                ParagraphFormat::new()
                    .with_line_height_ratio(1.0)
                    .with_line_span(1),
            );
        let layout = lay_out([paragraph, body()], Frame::grid(HorizontalTb, 7, 10));
        let last = layout.lines().last().expect("a line").rect();
        let place = (last.top - layout.metrics().annotation_band) / (LINE_HEIGHT * EM);
        // Without the break, the lines take 3 places and leave the same space beside them.
        assert!(is_near(place, 4.0), "{second:?}: {place}");
    }
}

#[test]
fn a_line_takes_one_place_where_the_lines_touch() {
    let document = Document::from_iter([body(), spanning("山", 1.0, 1), body()].map(Into::into));
    let options = LayoutOptions::new(EM).with_line_height(EM);
    for mode in MODES {
        let frame = Frame::grid(mode, 7, 10);
        let layout = Layout::new(&document, serif(), &options, frame).expect("a layout");
        let first = across(&layout, layout.line(0).expect("a line").rect()).0;
        for (index, line) in layout.lines().enumerate() {
            let start = across(&layout, line.rect()).0 - first;
            assert!(is_near(start / EM, index as f32), "{mode:?}: {start}");
        }
    }
}

#[test]
fn lines_like_those_of_the_body_take_as_many_places_at_every_size() {
    for step in 0..400 {
        let font_size = 7.0 + step as f32 * 0.173;
        let ratio = 1.1 + (step % 13) as f32 * 0.07;
        let count = 2 + step % 9;
        let format = ParagraphFormat::new()
            .with_line_span(1)
            .with_line_height_ratio(ratio);
        let text = vec!["山"; count].join("\n");
        let paragraph = Paragraph::from(text.as_str()).with_format(format);
        let document = Document::from_iter([paragraph, body()].map(Into::into));
        let options = LayoutOptions::new(font_size).with_line_height(ratio * font_size);
        for (lines, page_of_body) in [(count, 1), (count + 1, 0)] {
            let frame = Frame::grid(MODES[step % 2], 7, lines as u32);
            let layout = Layout::new(&document, serif(), &options, frame).expect("a layout");
            let pages: Vec<_> = layout.lines().map(|line| line.page()).collect();
            let context = format!("{font_size}, {ratio}, {lines}");
            assert!(pages[..count].iter().all(|&page| page == 0), "{context}");
            assert_eq!(pages[count..], [page_of_body], "{context}");
        }
    }
}

#[test]
fn larger_characters_around_the_start_of_the_lines_do_not_overlap() {
    let large = |ruby: &str| Decoration::new().with_scale(2.0).with_ruby(ruby);
    let line = Paragraph::new().decorated("山", large(""));
    let spanning = |ruby: &str| {
        let format = ParagraphFormat::new().with_line_span(2);
        let paragraph = Paragraph::new().decorated("山", large(ruby));
        paragraph.with_format(format)
    };
    // The center of the lines is between two places, and the line before them is at the second place.
    for (before, ruby, place) in [
        (body(), "", 2.5),
        (line.clone(), "", 2.5),
        (body(), "か", 2.5),
        (line, "か", 3.5),
    ] {
        let half = if before == body() { 0.5 } else { 1.0 };
        let (start, end) = (LINE_HEIGHT + 0.5, place * LINE_HEIGHT + 0.5);
        let after = (place + 1.5) * LINE_HEIGHT;
        assert_places(
            [body(), before, spanning(ruby), body()],
            20,
            &[
                (0, 0.0, 1.0),
                (0, start - half, start + half),
                (0, end - 1.0, end + 1.0),
                (0, after, after + 1.0),
            ],
        );
    }
}
