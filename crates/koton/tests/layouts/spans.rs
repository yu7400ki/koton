//! Paragraphs that take the place of a number of lines of the body.

use koton::{Decoration, Emphasis, Frame, Paragraph, ParagraphFormat};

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
}

#[test]
fn a_surface_ends_with_the_lines_that_a_paragraph_takes() {
    let layout = lay_out([spanning("山", 1.6, 3)], Frame::continuous(7.0 * EM));
    let metrics = layout.metrics();
    let expected = metrics.annotation_band + (2.0 * LINE_HEIGHT + 1.0) * EM;
    assert!(is_near(layout.page_size().height / EM, expected / EM));
}
