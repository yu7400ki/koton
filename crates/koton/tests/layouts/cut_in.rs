//! Headings that stand beside the lines after them. Lengths are in ems.

use koton::{
    Block, Decoration, Document, Frame, Image, Layout, LayoutOptions, Note, NotePlacement,
    Paragraph, ParagraphFormat, TextAlignment, Underline, WritingMode,
};

use crate::fixtures::serif;
use crate::random::Random;
use crate::support::*;

/// The length of the lines of the body.
const LENGTH: u32 = 20;

fn heading(count: usize) -> Paragraph {
    heading_with(&"山".repeat(count), ParagraphFormat::new())
}

fn heading_with(text: &str, format: ParagraphFormat) -> Paragraph {
    let paragraph = Paragraph::from(text).with_heading(3);
    paragraph.with_format(format.with_cut_in())
}

fn text(count: usize) -> Paragraph {
    Paragraph::from(&*"川".repeat(count))
}

/// The number of characters of a line, where they start and end along it, and their center across from
/// that of the first place of the page.
type LineInEms = (usize, f32, f32, f32);

fn lines_in_ems(layout: &Layout) -> Vec<LineInEms> {
    let mode = layout.frame().writing_mode();
    let metrics = layout.metrics();
    let first_center = metrics.annotation_band + metrics.character_band / 2.0;
    let lines = layout.lines().map(|line| {
        let (start, end) = along(line.rect(), mode);
        let (first, last) = across(layout, line.rect());
        let center = (first + last) / 2.0 - first_center;
        let text = layout.document().text(line.range());
        let count = text.chars().filter(|&character| character != '\n').count();
        (count, start / EM, end / EM, center / EM)
    });
    lines.collect()
}

#[track_caller]
fn assert_lines<const N: usize>(blocks: [Block; N], expected: &[LineInEms]) {
    for mode in MODES {
        let layout = lay_out(blocks.clone(), Frame::grid(mode, LENGTH, 20));
        let lines = lines_in_ems(&layout);
        let is_same = |(line, expected): (&LineInEms, &LineInEms)| {
            line.0 == expected.0
                && is_near(line.1, expected.1)
                && is_near(line.2, expected.2)
                && is_near(line.3, expected.3)
        };
        let are_same = lines.iter().zip(expected).all(is_same);
        assert!(
            are_same && lines.len() == expected.len(),
            "{mode:?} {lines:?} is not {expected:?}"
        );
    }
}

#[test]
fn a_short_heading_stands_beside_two_lines() {
    assert_lines(
        [heading(5).into(), text(40).into()],
        &[
            (5, 0.5, 5.5, LINE_HEIGHT / 2.0),
            (13, 7.0, 20.0, 0.0),
            (13, 7.0, 20.0, LINE_HEIGHT),
            (14, 0.0, 14.0, 2.0 * LINE_HEIGHT),
        ],
    );
}

#[test]
fn a_longer_heading_has_more_lines() {
    // The lines have as many characters as they need, and a quarter em between them.
    let [first, second] = [1.075, 2.325];
    assert_lines(
        [heading(13).into(), text(40).into()],
        &[
            (7, 0.5, 7.5, first),
            (6, 0.5, 6.5, second),
            (11, 9.0, 20.0, 0.0),
            (11, 9.0, 20.0, LINE_HEIGHT),
            (11, 9.0, 20.0, 2.0 * LINE_HEIGHT),
            (7, 0.0, 7.0, 3.0 * LINE_HEIGHT),
        ],
    );
    let [first, second, third] = [0.45, 1.7, 2.95];
    assert_lines(
        [heading(22).into(), text(20).into()],
        &[
            (8, 0.5, 8.5, first),
            (8, 0.5, 8.5, second),
            (6, 0.5, 6.5, third),
            (10, 10.0, 20.0, 0.0),
            (10, 10.0, 20.0, LINE_HEIGHT),
        ],
    );
    for (count, lines) in [(6, 1), (7, 2), (20, 2), (21, 3)] {
        let layout = lay_out([heading(count), text(1)], Frame::grid(MODES[0], 40, 20));
        assert_eq!(layout.lines().len(), lines + 1, "{count}");
    }
}

#[test]
fn line_ends_divide_a_heading() {
    let format = ParagraphFormat::new;
    assert_lines(
        [
            heading_with("山山\n山山山山\n山\n山", format()).into(),
            text(12).into(),
        ],
        &[
            (2, 0.5, 2.5, 0.675),
            (4, 0.5, 4.5, 1.925),
            (1, 0.5, 1.5, 3.175),
            (1, 0.5, 1.5, 4.425),
            (12, 6.0, 18.0, 0.0),
        ],
    );
}

#[test]
fn the_format_of_a_heading_sets_its_size() {
    let format = ParagraphFormat::new()
        .with_scale(1.5)
        .with_line_height_ratio(2.0);
    // The two lines are 3 ems apart, and need 4 places of 1.7 ems.
    assert_lines(
        [
            heading_with(&"山".repeat(8), format).into(),
            text(12).into(),
        ],
        &[
            (4, 0.5, 6.5, 1.05),
            (4, 0.5, 6.5, 4.05),
            (12, 8.0, 20.0, 0.0),
        ],
    );
    let format = ParagraphFormat::new().with_line_span(3);
    assert_lines(
        [
            heading_with("山", format).into(),
            text(13).into(),
            text(1).into(),
        ],
        &[
            (1, 0.5, 1.5, LINE_HEIGHT),
            (13, 3.0, 16.0, 0.0),
            (1, 3.0, 4.0, LINE_HEIGHT),
        ],
    );
}

#[test]
fn lines_of_several_paragraphs_stand_beside_a_heading() {
    let indented = text(16).with_format(ParagraphFormat::new().with_first_indent(1.0));
    assert_lines(
        [
            heading(13).into(),
            text(3).into(),
            indented.clone().into(),
            text(4).into(),
            indented.into(),
        ],
        &[
            (7, 0.5, 7.5, 1.075),
            (6, 0.5, 6.5, 2.325),
            (3, 9.0, 12.0, 0.0),
            (10, 10.0, 20.0, LINE_HEIGHT),
            (6, 9.0, 15.0, 2.0 * LINE_HEIGHT),
            (4, 0.0, 4.0, 3.0 * LINE_HEIGHT),
            (16, 1.0, 17.0, 4.0 * LINE_HEIGHT),
        ],
    );
}

#[test]
fn what_cannot_stand_beside_a_heading_is_after_it() {
    let after = |block: Block, center: f32| {
        for mode in MODES {
            let blocks = [
                heading(13).into(),
                text(3).into(),
                block.clone(),
                text(1).into(),
            ];
            let layout = lay_out(blocks, Frame::grid(mode, LENGTH, 20));
            let lines = lines_in_ems(&layout);
            assert!(is_near(lines[3].1, 0.0), "{lines:?}");
            assert!(is_near(lines[3].3, center), "{lines:?}");
        }
    };
    let next = 3.0 * LINE_HEIGHT;
    after(text(2).with_heading(1).into(), next);
    let span = ParagraphFormat::new().with_line_span(2);
    after(text(2).with_format(span).into(), next + LINE_HEIGHT / 2.0);
    let size = Some(koton::Size {
        width: 20.0 * EM,
        height: 20.0 * EM,
    });
    let image = Block::from(Image::new("image", size));
    for mode in MODES {
        let blocks = [heading(13).into(), text(3).into(), image.clone()];
        let layout = lay_out(blocks, Frame::grid(mode, LENGTH, 20));
        let lines: Vec<_> = layout
            .lines()
            .map(|line| across(&layout, line.rect()))
            .collect();
        assert!(lines[3].0 >= lines[1].1, "{lines:?}");
        assert!(lines[3].0 >= (2.0 * LINE_HEIGHT + 1.0) * EM);
    }
    // A second heading has a place of its own.
    assert_lines(
        [
            heading(1).into(),
            text(3).into(),
            heading(2).into(),
            text(3).into(),
        ],
        &[
            (1, 0.5, 1.5, LINE_HEIGHT / 2.0),
            (3, 3.0, 6.0, 0.0),
            (2, 0.5, 2.5, 2.5 * LINE_HEIGHT),
            (3, 4.0, 7.0, 2.0 * LINE_HEIGHT),
        ],
    );
}

#[test]
fn a_heading_that_nothing_can_stand_beside_is_an_ordinary_one() {
    let is_ordinary = |blocks: Vec<Block>, length: u32, lines: u32| {
        MODES.into_iter().all(|mode| {
            let lay_out = |blocks: Vec<Block>| {
                let document = Document::from_iter(blocks);
                let frame = Frame::grid(mode, length, lines);
                let layout = Layout::new(&document, serif(), &options(), frame);
                lines_in_ems(&layout.expect("a layout"))
            };
            let ordinary = blocks.iter().map(|block| match block {
                Block::Paragraph(paragraph) => {
                    let mut format = paragraph.format().clone();
                    format.is_cut_in = false;
                    paragraph.clone().with_format(format).into()
                }
                other => other.clone(),
            });
            lay_out(ordinary.collect()) == lay_out(blocks.clone())
        })
    };
    let with = |blocks: Vec<Block>| [vec![text(1).into()], blocks].concat();
    assert!(is_ordinary(with(vec![heading(5).into()]), LENGTH, 20));
    let title = text(2).with_heading(1);
    assert!(is_ordinary(
        with(vec![heading(5).into(), title.into()]),
        LENGTH,
        20
    ));
    assert!(is_ordinary(
        with(vec![heading(5).into(), Block::PageBreak, text(3).into()]),
        LENGTH,
        20
    ));
    // The lines beside the heading need 8 characters.
    let both = with(vec![heading(5).into(), text(20).into()]);
    assert!(is_ordinary(both.clone(), 14, 20));
    assert!(!is_ordinary(both.clone(), 15, 20));
    // A page needs the lines of the area.
    assert!(is_ordinary(both.clone(), 20, 1));
    assert!(!is_ordinary(both, 20, 2));
    let long = with(vec![heading(7).into(), text(20).into()]);
    assert!(is_ordinary(long.clone(), 20, 2));
    assert!(!is_ordinary(long, 20, 3));
}

#[test]
fn a_paragraph_whose_indents_leave_no_room_is_after_a_heading() {
    let format = ParagraphFormat::new;
    // The place of the heading is 7 ems long, so 13 are left.
    let room = LENGTH as f32 - 7.0 - 8.0;
    let formats = |extra: f32| {
        let half = room / 2.0;
        [
            format().with_indent(room + extra),
            format().with_end_indent(room + extra),
            format().with_first_indent(room + extra),
            format().with_rest_indent(room + extra),
            format()
                .with_scale(0.5)
                .with_first_indent(2.0 * room + extra),
            format()
                .with_indent(half)
                .with_first_indent(half + extra)
                .with_rest_indent(1.0),
        ]
    };
    for (extra, is_beside) in [(0.0, true), (0.5, false)] {
        for format in formats(extra) {
            for mode in MODES {
                let frame = Frame::grid(mode, LENGTH, 20);
                let lay_out = |blocks: [Paragraph; 3]| {
                    let layout = lay_out(blocks, frame);
                    lines_in_ems(&layout)
                };
                let indented = || text(3).with_format(format.clone());
                let is_first_beside = |lines: &[LineInEms], line: usize| {
                    let (_, start, _, center) = lines[line];
                    start >= 7.0 && center < 2.0 * LINE_HEIGHT - 0.01
                };
                // Without a line beside it, the heading is an ordinary one.
                let lines = lay_out([heading(5), indented(), text(1)]);
                assert_eq!(
                    is_first_beside(&lines, 1),
                    is_beside,
                    "{format:?} {lines:?}"
                );
                assert!(is_near(lines[0].1, if is_beside { 0.5 } else { 0.0 }));
                // Such a paragraph after another one is after the heading.
                let lines = lay_out([heading(5), text(3), indented()]);
                assert!(is_first_beside(&lines, 1));
                assert_eq!(
                    is_first_beside(&lines, 2),
                    is_beside,
                    "{format:?} {lines:?}"
                );
            }
        }
    }
}

#[test]
fn a_heading_and_the_lines_beside_it_share_a_page() {
    for mode in MODES {
        for lines_before in 0..5 {
            let mut blocks: Vec<Block> = vec![text(1).into(); lines_before];
            blocks.extend([heading(13).into(), text(40).into()]);
            let document = Document::from_iter(blocks);
            let frame = Frame::grid(mode, LENGTH, 4);
            let layout = Layout::new(&document, serif(), &options(), frame);
            let layout = layout.expect("a layout");
            let pages: Vec<_> = layout.lines().map(|line| line.page()).collect();
            let page = if lines_before < 2 { 0 } else { 1 };
            let page = if lines_before == 4 { 1 } else { page };
            assert_eq!(
                pages[lines_before..lines_before + 5],
                [page; 5],
                "{lines_before}"
            );
            // The rest goes on wherever it has a place.
            let has_room = lines_before == 0 || page == 1;
            assert_eq!(pages[lines_before + 5], if has_room { page } else { 1 });
        }
    }
}

#[test]
fn a_point_beside_a_heading_finds_the_line_of_a_plain_paragraph() {
    let text = Paragraph::from("山\n").ruby("川", "かわ").text("\n森\n林");
    for mode in MODES {
        let frame = Frame::grid(mode, LENGTH, 20);
        let before = Paragraph::from("花");
        let layouts = [
            lay_out([before.clone(), heading(5), text.clone()], frame),
            lay_out([before, text.clone()], frame),
        ];
        for place in 0..80 {
            let across = place as f32 * 0.1 * EM;
            let [beside, plain] = layouts.each_ref().map(|layout| {
                let point = match mode {
                    WritingMode::HorizontalTb => koton::Point {
                        x: 7.1 * EM,
                        y: across,
                    },
                    WritingMode::VerticalRl => koton::Point {
                        x: layout.page_size().width - across,
                        y: 7.1 * EM,
                    },
                };
                layout.hit_test(0, point).expect("a hit").line
            });
            let expected = if plain == 0 { 0 } else { plain + 1 };
            assert_eq!(beside, expected, "{mode:?} {across}");
        }
    }
}

#[test]
fn a_point_on_a_line_of_an_area_finds_it_in_a_column_and_in_a_note() {
    let blocks = || [heading(5), text(60)].map(Block::from);
    let in_column = Document::from_iter([text(100).into()].into_iter().chain(blocks()));
    let mut in_note = Document::from_iter([Block::from(text(40).note_mark("1", 0))]);
    in_note.push_note(Note::from_iter(blocks()));
    let options = options().with_note_placement(NotePlacement::PageEnd);
    for (document, count, heading) in [(in_column, 2, (None, 1)), (in_note, 1, (Some(0), 0))] {
        for mode in MODES {
            let frame = Frame::grid(mode, LENGTH, 11).with_columns(count, 1.0);
            let layout = Layout::new(&document, serif(), &options, frame).expect("a layout");
            assert_eq!(layout.page_count(), 1);
            for line in layout.lines() {
                let rect = line.rect();
                let point = koton::Point {
                    x: (rect.left + rect.right) / 2.0,
                    y: (rect.top + rect.bottom) / 2.0,
                };
                let hit = layout.hit_test(0, point).expect("a hit");
                assert_eq!(hit.line, line.index(), "{mode:?} {count}");
            }
            // The heading is in the middle of two places, and the next line has the end of them nearer.
            let mut lines = layout.lines();
            let heading = lines
                .find(|line| (line.note(), line.block()) == heading)
                .expect("the heading");
            let rect = heading.rect();
            let (x, y) = (
                (rect.left + rect.right) / 2.0,
                (rect.top + rect.bottom) / 2.0,
            );
            let distance = (LINE_HEIGHT + 1.0) / 2.0 * EM - 0.1 * EM;
            let point = match mode {
                WritingMode::HorizontalTb => koton::Point { x, y: y + distance },
                WritingMode::VerticalRl => koton::Point { x: x - distance, y },
            };
            let hit = layout.hit_test(0, point).expect("a hit");
            assert_eq!(hit.line, heading.index(), "{mode:?} {count}");
        }
    }
}

#[test]
fn a_point_finds_the_nearest_line_on_its_side() {
    for mode in MODES {
        let layout = lay_out([heading(5), text(40)], Frame::grid(mode, LENGTH, 20));
        let line_at = |x: f32, y: f32| {
            let band = layout.metrics().annotation_band;
            let (x, y) = (x * EM, y * EM + band);
            let point = match mode {
                WritingMode::HorizontalTb => koton::Point { x, y },
                WritingMode::VerticalRl => koton::Point {
                    x: layout.page_size().width - y,
                    y: x,
                },
            };
            layout.hit_test(0, point).expect("a hit").line
        };
        // The characters of the heading are from 0.85 to 1.85, and those of the body from 0 to 1, from
        // 1.7 to 2.7, and from 3.4 to 4.4.
        for (x, y, expected) in [
            (1.0, 0.95, 0),
            (1.0, 1.5, 0),
            (1.0, 1.75, 0),
            (1.0, 1.8, 0),
            (6.9, 1.5, 0),
            (7.1, 0.95, 1),
            (7.1, 1.75, 2),
            // The places of the heading and of the lines beside it are from 0 to 2.7.
            (1.0, 0.1, 0),
            (1.0, 2.6, 0),
            (7.1, 0.65, 1),
            (7.1, 1.05, 2),
            (19.0, 1.4, 2),
            // The place of the annotations of the next line.
            (7.1, 2.9, 3),
            (1.0, 3.6, 3),
            (1.0, 6.0, 3),
        ] {
            assert_eq!(line_at(x, y), expected, "{x} {y}");
        }
    }
}

/// Returns `document` with headings that stand beside other lines in the place of some paragraphs.
fn with_cut_ins(document: &Document, random: &mut Random) -> Document {
    let blocks = document.blocks().iter().map(|block| match block {
        Block::Paragraph(paragraph) if paragraph.caption().is_none() && random.one_in(3) => {
            let mut format = paragraph.format().clone();
            format.is_cut_in = true;
            let count = random.below(30);
            let start: String = paragraph.as_str().chars().take(count).collect();
            let heading = if random.one_in(4) {
                paragraph.clone()
            } else {
                Paragraph::from(&*start)
            };
            heading.with_format(format).into()
        }
        other => other.clone(),
    });
    let mut changed = Document::from_iter(blocks);
    for note in document.notes() {
        changed.push_note(note.clone());
    }
    changed
}

#[test]
fn the_lines_beside_random_headings_do_not_overlap() {
    let mut random = Random::new(71);
    let mut count = 0;
    for index in 0..300 {
        let document = random.document_with_notes(EM);
        let document = with_cut_ins(&document, &mut random);
        let placement = [NotePlacement::PageEnd, NotePlacement::AfterParagraph][index % 2];
        let options = random.options().with_note_placement(placement);
        let (length, lines) = (12 + random.below(20) as u32, 3 + random.below(12) as u32);
        let frames = [
            Frame::grid(MODES[0], length, lines),
            Frame::grid(MODES[1], length, lines),
            Frame::continuous(length as f32 * EM),
        ];
        for frame in frames {
            let mode = frame.writing_mode();
            let layout = Layout::new(&document, serif(), &options, frame).expect("a layout");
            let mut covered = 0;
            for line in layout.lines() {
                covered += layout.document().text(line.range()).len();
            }
            let texts = layout.document().blocks().iter().map(|block| match block {
                Block::Paragraph(paragraph) => paragraph.as_str().len(),
                _ => 0,
            });
            assert!(covered >= texts.sum(), "{document:?}");
            for page in layout.pages() {
                let lines = page
                    .lines()
                    .map(|index| layout.line(index).expect("a line"));
                let lines: Vec<_> = lines
                    .map(|line| {
                        let start = line.range().start();
                        let sides = across(&layout, line.rect());
                        (start.note, start.block, along(line.rect(), mode), sides)
                    })
                    .collect();
                for &(note, block, line, sides) in &lines {
                    let blocks = match note {
                        Some(note) => layout.document().notes()[note].blocks(),
                        None => layout.document().blocks(),
                    };
                    if !matches!(&blocks[block], Block::Paragraph(p) if p.format().is_cut_in) {
                        continue;
                    }
                    let after = lines.iter().filter(|line| line.0 == note && line.1 > block);
                    let is_beside = |other: (f32, f32)| other.0 >= line.1 + 0.99 * EM;
                    let first = after.clone().next();
                    if !first.is_some_and(|first| first.1 == block + 1 && is_beside(first.2)) {
                        continue;
                    }
                    count += 1;
                    for &(_, _, other, other_sides) in after {
                        assert!(
                            is_beside(other) || other_sides.0 >= sides.1 - 0.01 * EM,
                            "{line:?} {sides:?} {other:?} {other_sides:?} {document:?}"
                        );
                    }
                }
            }
        }
    }
    assert!(count > 80, "{count}");
}

#[test]
fn a_line_that_is_longer_after_the_heading_does_not_start_beside_it() {
    // The second line starts just after the area of the heading, unless it has the large character,
    // which only the length after the heading has room for.
    let paragraph = text(13 + 14)
        .decorated("川", scale(2.0))
        .text(&"川".repeat(20))
        .with_format(ParagraphFormat::new().with_line_height_ratio(2.8));
    assert_lines(
        [heading(5).into(), paragraph.into()],
        &[
            (5, 0.5, 5.5, LINE_HEIGHT / 2.0),
            (13, 7.0, 20.0, 0.0),
            (13, 7.0, 20.0, 2.8),
            (19, 0.0, 20.0, 5.6),
            (3, 0.0, 3.0, 8.4),
        ],
    );
}

#[test]
fn the_mark_of_a_note_is_no_character_of_a_heading() {
    for (count, lines) in [(6, 1), (20, 2)] {
        for at in [0, 3, count] {
            let paragraph = Paragraph::from(&*"山".repeat(at)).note_mark("注", 0);
            let paragraph = paragraph.text(&"山".repeat(count - at)).with_heading(3);
            let paragraph = paragraph.with_format(ParagraphFormat::new().with_cut_in());
            let layout = lay_out([paragraph, text(1)], Frame::grid(MODES[0], 40, 20));
            assert_eq!(layout.lines().len(), lines + 1, "{count} {at}");
        }
    }
}

#[test]
fn a_heading_is_not_divided_within_a_word() {
    assert_lines(
        [
            heading_with("山wordword", ParagraphFormat::new()).into(),
            text(1).into(),
        ],
        &[
            (1, 0.5, 1.5, 1.075),
            (8, 0.5, 5.474, 2.325),
            (1, 7.0, 8.0, 0.0),
        ],
    );
}

#[test]
fn a_word_stays_whole_on_a_line_of_a_heading() {
    for mode in MODES {
        let heading = heading_with("wordwordword", ParagraphFormat::new());
        let layout = lay_out([heading, text(1)], Frame::grid(mode, LENGTH, 20));
        assert_eq!(layout.line_count(), 2);
        assert!(lines_in_ems(&layout)[1].1 > 8.0);
    }
}

#[test]
fn a_heading_that_is_longer_than_its_room_is_an_ordinary_one() {
    let large = ParagraphFormat::new().with_scale(2.0);
    // The room is one and a half ems, or nothing.
    for (heading, length) in [
        (heading_with("山", large), 11),
        (heading_with("", ParagraphFormat::new()), 9),
    ] {
        for mode in MODES {
            let layout = lay_out([heading.clone(), text(1)], Frame::grid(mode, length, 20));
            let lines = lines_in_ems(&layout);
            assert!(is_near(lines[1].1, 0.0), "{lines:?}");
        }
    }
}

#[test]
fn no_mark_hangs_from_a_heading() {
    assert_lines(
        [
            heading_with("山山山山山、山山山", ParagraphFormat::new()).into(),
            text(1).into(),
        ],
        &[
            (4, 0.5, 4.5, 1.075),
            (5, 0.5, 5.5, 2.325),
            (1, 7.0, 8.0, 0.0),
        ],
    );
}

#[test]
fn a_heading_does_not_make_its_image_smaller() {
    let heading = |mode: WritingMode, count: usize| {
        let size = match mode {
            WritingMode::HorizontalTb => koton::Size {
                width: 12.0 * EM,
                height: EM,
            },
            WritingMode::VerticalRl => koton::Size {
                width: EM,
                height: 12.0 * EM,
            },
        };
        let image = Decoration::new().with_image("川", Image::new("image", Some(size)));
        let text = "山".repeat(count);
        let paragraph = Paragraph::from(&*text).decorated("川", image);
        let paragraph = paragraph.text(&text).with_heading(3);
        paragraph.with_format(ParagraphFormat::new().with_cut_in())
    };
    for mode in MODES {
        for (count, line_count) in [(3, 2), (10, 3)] {
            let blocks = [heading(mode, count), text(1)];
            let layout = lay_out(blocks, Frame::grid(mode, 40, 20));
            assert_eq!(layout.line_count(), line_count + 1);
            let rect = layout.images().next().expect("an image").rect;
            let (start, end) = along(rect, mode);
            assert!(is_near((end - start) / EM, 12.0), "{start} {end}");
        }
        let blocks = [heading(mode, 3), text(1)];
        // Less than nothing is left for the heading.
        let layout = lay_out(blocks, Frame::grid(mode, 9, 20));
        assert!(is_near(
            lines_in_ems(&layout).last().expect("a line").1,
            0.0
        ));
    }
}

#[test]
fn a_heading_has_its_alignment() {
    let format = ParagraphFormat::new().with_alignment(TextAlignment::Center);
    assert_lines(
        [
            heading_with(&"山".repeat(13), format).into(),
            text(1).into(),
        ],
        &[
            (7, 0.5, 7.5, 1.075),
            (6, 1.0, 7.0, 2.325),
            (1, 9.0, 10.0, 0.0),
        ],
    );
}

#[test]
fn a_heading_has_room_for_what_is_beside_its_characters() {
    let distance = |first: Decoration, second: Decoration| {
        let paragraph = Paragraph::new()
            .decorated("山", first)
            .text("\n")
            .decorated("川", second)
            .with_heading(3);
        let format = ParagraphFormat::new()
            .with_line_height_ratio(1.0)
            .with_cut_in();
        let blocks = [paragraph.with_format(format), text(1)];
        let layout = lay_out(blocks, Frame::grid(WritingMode::HorizontalTb, LENGTH, 20));
        let lines = lines_in_ems(&layout);
        assert!(is_near(lines[2].3, 0.0), "{lines:?}");
        lines[1].3 - lines[0].3
    };
    let plain = Decoration::new;
    for (first, second, expected) in [
        (plain(), plain(), 1.0),
        (scale(2.0), plain(), 1.5),
        (plain(), scale(2.0), 1.5),
        (plain(), plain().with_ruby("か"), 1.5),
        (plain().with_underline(Underline::Solid), plain(), 1.1),
    ] {
        let actual = distance(first.clone(), second.clone());
        assert!(is_near(actual, expected), "{first:?} {second:?} {actual}");
    }
}

#[test]
fn a_paragraph_that_is_no_heading_can_stand_beside_others() {
    let flagged = text(3).with_format(ParagraphFormat::new().with_cut_in());
    assert_lines(
        [flagged.clone().into(), flagged.into(), text(3).into()],
        &[
            (3, 0.0, 3.0, 0.0),
            (3, 0.5, 3.5, 1.5 * LINE_HEIGHT),
            (3, 5.0, 8.0, LINE_HEIGHT),
        ],
    );
}

#[test]
fn a_heading_in_a_note_is_after_its_indent() {
    let mut document = Document::from_iter([text(1).note_mark("", 0).into()]);
    document.push_note(Note::from_iter([Block::from(heading(5)), text(40).into()]));
    let options = options()
        .with_note_placement(NotePlacement::AfterParagraph)
        .with_note_indent(2.0)
        .with_note_scale(0.8);
    for mode in MODES {
        let lines = |length: u32| {
            let frame = Frame::grid(mode, length, 20);
            let layout = Layout::new(&document, serif(), &options, frame);
            lines_in_ems(&layout.expect("a layout"))
        };
        // The heading has 4 ems in a space of 6, and the lines beside it need 8 more.
        let beside = lines(16);
        assert!(
            is_near(beside[1].1, 2.5) && is_near(beside[1].2, 6.5),
            "{beside:?}"
        );
        assert!(is_near(beside[2].1, 8.0), "{beside:?}");
        let after = lines(15);
        // The lines have 16 characters of the 16.25 that they have room for.
        assert!(is_near(after[2].1, 2.2), "{after:?}");
    }
}

#[test]
fn a_heading_in_a_note_of_a_page_needs_room_beside_the_line_before_the_notes() {
    let mut document = Document::from_iter([text(1).note_mark("", 0).into()]);
    document.push_note(Note::from_iter([Block::from(heading(13)), text(20).into()]));
    let options = options().with_note_placement(NotePlacement::PageEnd);
    for mode in MODES {
        for (lines, is_beside) in [(3, false), (4, true)] {
            let frame = Frame::grid(mode, 30, lines);
            let layout = Layout::new(&document, serif(), &options, frame).expect("a layout");
            let body = lines_in_ems(&layout).pop().expect("a line");
            assert_eq!(body.1 > 1.0, is_beside, "{lines} {body:?}");
        }
    }
}

#[test]
fn a_line_after_the_place_of_a_heading_has_the_whole_length() {
    let paragraph =
        |text: Paragraph| text.with_format(ParagraphFormat::new().with_line_height_ratio(2.8));
    // The second line starts a tenth of an em after the end of the heading.
    assert_lines(
        [heading(5).into(), paragraph(text(40)).into()],
        &[
            (5, 0.5, 5.5, LINE_HEIGHT / 2.0),
            (13, 7.0, 20.0, 0.0),
            (20, 0.0, 20.0, 2.8),
            (7, 0.0, 7.0, 5.6),
        ],
    );
    // The ruby of a larger character starts before that.
    let with_ruby = text(13)
        .decorated("川", scale(1.2).with_ruby("か"))
        .text(&"川".repeat(20));
    let layout = lay_out(
        [heading(5), paragraph(with_ruby)],
        Frame::grid(MODES[0], LENGTH, 20),
    );
    let starts = lines_in_ems(&layout).into_iter().map(|line| line.1);
    let starts: Vec<f32> = starts.collect();
    assert!(
        is_near(starts[2], 7.0) && is_near(starts[3], 0.0),
        "{starts:?}"
    );
}

#[test]
fn lines_of_the_text_count_as_lines_beside_a_heading() {
    let paragraph = Paragraph::from(&*format!("{}\n{}", "川".repeat(20), "川".repeat(30)));
    assert_lines(
        [heading(13).into(), paragraph.into()],
        &[
            (7, 0.5, 7.5, 1.075),
            (6, 0.5, 6.5, 2.325),
            (11, 9.0, 20.0, 0.0),
            (9, 9.0, 18.0, LINE_HEIGHT),
            (11, 9.0, 20.0, 2.0 * LINE_HEIGHT),
            (19, 0.0, 19.0, 3.0 * LINE_HEIGHT),
        ],
    );
}

#[test]
fn a_note_in_two_rows_has_the_length_after_the_heading() {
    // Each row of the note is longer than a line beside the heading.
    let paragraph = text(26).warichu(&"山".repeat(44));
    for mode in MODES {
        let layout = lay_out(
            [heading(5), paragraph.clone()],
            Frame::grid(mode, LENGTH, 20),
        );
        let lines = lines_in_ems(&layout);
        assert_eq!(lines.len(), 4, "{lines:?}");
        assert!(is_near(lines[3].2, 13.2), "{lines:?}");
    }
}

#[test]
fn empty_lines_are_before_a_heading_and_after_the_lines_beside_it() {
    let before = ParagraphFormat::new().with_lines_before(1);
    let heading = |count: usize| heading_with(&"山".repeat(count), before.clone());
    let after = ParagraphFormat::new().with_lines_after(1);
    let title = || text(2).with_heading(1);
    // The empty line is a part of the place of the heading.
    assert_lines(
        [
            text(1).into(),
            heading(13).into(),
            text(3).with_format(after.clone()).into(),
            title().into(),
        ],
        &[
            (1, 0.0, 1.0, 0.0),
            (7, 0.5, 7.5, 2.0 * LINE_HEIGHT + 1.075),
            (6, 0.5, 6.5, 2.0 * LINE_HEIGHT + 2.325),
            (3, 9.0, 12.0, 2.0 * LINE_HEIGHT),
            (2, 0.0, 2.0, 5.0 * LINE_HEIGHT),
        ],
    );
    // More of them go on after it.
    let after = ParagraphFormat::new().with_lines_after(2);
    assert_lines(
        [
            heading(5).into(),
            text(3).with_format(after).into(),
            title().into(),
        ],
        &[
            (5, 0.5, 5.5, 1.5 * LINE_HEIGHT),
            (3, 7.0, 10.0, LINE_HEIGHT),
            (2, 0.0, 2.0, 4.0 * LINE_HEIGHT),
        ],
    );
    // A page starts with the empty line.
    for mode in MODES {
        let blocks = [text(4 * LENGTH as usize), heading(5), text(3)];
        let layout = lay_out(blocks, Frame::grid(mode, LENGTH, 5));
        let lines = lines_in_ems(&layout);
        assert_eq!(layout.line(4).expect("a line").page(), 1);
        assert!(is_near(lines[4].3, 1.5 * LINE_HEIGHT), "{lines:?}");
        assert!(is_near(lines[5].3, LINE_HEIGHT), "{lines:?}");
    }
}

#[test]
fn a_continuous_surface_holds_a_heading_that_is_longer_than_the_lines_beside_it() {
    let frame = Frame::continuous(LENGTH as f32 * EM);
    let height = |lines_after: u32| {
        let format = ParagraphFormat::new().with_lines_after(lines_after);
        let beside = text(3).with_format(format);
        lay_out([heading(3), beside], frame).page_size().height
    };
    let two_lines = lay_out([text(1), text(1)], frame).page_size().height;
    for lines_after in 0..4 {
        assert!(is_near(height(lines_after), two_lines), "{lines_after}");
    }
}

#[test]
fn a_page_after_the_lines_beside_a_heading_has_whole_lines() {
    for mode in MODES {
        let layout = lay_out([heading(5), text(40)], Frame::grid(mode, LENGTH, 2));
        let lines = lines_in_ems(&layout);
        let pages: Vec<usize> = layout.lines().map(|line| line.page()).collect();
        assert_eq!(pages, [0, 0, 0, 1]);
        assert!(
            is_near(lines[2].1, 7.0) && is_near(lines[3].1, 0.0),
            "{lines:?}"
        );
    }
}

#[test]
fn a_heading_moves_with_a_line_that_ends_after_its_place() {
    let paragraph = text(18).decorated("川", scale(3.0)).text("川川川川川");
    for mode in MODES {
        let blocks = |before: usize| {
            let before = std::iter::repeat_with(|| Block::from(text(1))).take(before);
            let blocks = before.chain([heading(5).into(), paragraph.clone().into()]);
            Document::from_iter(blocks)
        };
        let pages = |before: usize| {
            let frame = Frame::grid(mode, LENGTH, 5);
            let layout = Layout::new(&blocks(before), serif(), &options(), frame);
            let lines = layout.expect("a layout");
            lines.lines().map(|line| line.page()).collect::<Vec<_>>()
        };
        assert_eq!(pages(1), [0; 4]);
        // The page has two places for the heading.
        assert_eq!(pages(3), [0, 0, 0, 1, 1, 1]);
    }
}

#[test]
fn a_line_at_the_end_of_the_place_of_a_heading_is_after_it() {
    for step in 0..300 {
        // No space is between the lines.
        let size = 9.0 + step as f32 * 0.037;
        let options = LayoutOptions::new(size).with_line_height(size);
        let document = Document::from_iter([heading(5), text(60)].map(Block::from));
        let frame = Frame::grid(MODES[step % 2], LENGTH, 20);
        let layout = Layout::new(&document, serif(), &options, frame).expect("a layout");
        let starts = layout
            .lines()
            .map(|line| along(line.rect(), MODES[step % 2]).0);
        assert_eq!(starts.filter(|&start| start > 0.0).count(), 3, "{size}");
    }
}

#[test]
fn a_title_is_on_the_page_of_the_heading_after_it() {
    for mode in MODES {
        let blocks = [
            text(2 * LENGTH as usize),
            text(2).with_heading(1),
            heading(5),
            text(3),
        ];
        let layout = lay_out(blocks, Frame::grid(mode, LENGTH, 4));
        let pages: Vec<usize> = layout.lines().map(|line| line.page()).collect();
        assert_eq!(pages, [0, 0, 1, 1, 1]);
    }
}

#[test]
fn lines_beside_a_heading_have_notes() {
    let format = |lines_after: u32| ParagraphFormat::new().with_lines_after(lines_after);
    let layout = |placement: NotePlacement, lines_after: u32, mode: WritingMode| {
        let beside = text(3).note_mark("", 0).with_format(format(lines_after));
        let mut document = Document::from_iter([heading(5), beside, text(1)].map(Block::from));
        document.push_note(Note::from_iter([Block::from(text(2))]));
        let options = options().with_note_placement(placement);
        let frame = Frame::grid(mode, LENGTH, 20);
        Layout::new(&document, serif(), &options, frame).expect("a layout")
    };
    for mode in MODES {
        let at_end = layout(NotePlacement::PageEnd, 0, mode);
        let notes: Vec<_> = at_end.lines().map(|line| line.note()).collect();
        assert_eq!(notes, [None, None, None, Some(0)]);
        // The note comes before the empty lines.
        let [close, far] = [0, 2].map(|lines_after| {
            let layout = layout(NotePlacement::AfterParagraph, lines_after, mode);
            lines_in_ems(&layout)
        });
        assert_eq!(close[..3], far[..3]);
        assert!(is_near(far[3].3 - close[3].3, 2.0 * LINE_HEIGHT), "{far:?}");
    }
}

#[test]
fn larger_characters_around_the_start_of_a_heading_do_not_overlap() {
    let line = |size: f32, ruby: &str| {
        let decoration = Decoration::new().with_scale(size).with_ruby(ruby);
        Paragraph::new().decorated("川", decoration)
    };
    // The heading stands in the middle of two places, and the line beside it in one of them.
    for (before, beside, place, place_beside) in [
        (line(1.0, ""), line(1.0, ""), 2.0, 2.0),
        (line(2.0, ""), line(1.0, ""), 2.0, 2.0),
        (line(1.0, ""), line(2.0, ""), 2.0, 2.0),
        (line(2.0, ""), line(2.0, ""), 3.0, 3.0),
        (line(2.0, ""), line(1.0, "か"), 3.0, 3.0),
        (line(1.0, ""), line(2.0, "か"), 2.0, 3.0),
    ] {
        for mode in MODES {
            let blocks = [body(), before.clone(), heading(4), beside.clone()];
            let layout = lay_out(blocks, Frame::grid(mode, LENGTH, 20));
            let lines = lines_in_ems(&layout);
            let places: Vec<f32> = lines.iter().map(|line| line.3 / LINE_HEIGHT).collect();
            let expected = [0.0, 1.0, place + 0.5, place_beside];
            let are_same = places.iter().zip(expected).all(|(&a, b)| is_near(a, b));
            assert!(are_same, "{mode:?} {places:?} is not {expected:?}");
        }
    }
}
