//! The notes at the ends of the pages.

use std::collections::VecDeque;

use koton::{
    Block, Caption, Decoration, Document, Emphasis, Frame, Image, Item, Layout, LayoutOptions,
    Line, Note, NotePlacement, Paragraph, ParagraphFormat, Role, ShapeKind, Size, TextPosition,
    Underline, WritingMode,
};

use crate::fixtures::serif;
use crate::random::Random;
use crate::support::*;

/// The font size of the notes in ems of the body.
const NOTE_EM: f32 = 0.8;

fn page_end() -> LayoutOptions {
    options().with_note_placement(NotePlacement::PageEnd)
}

fn lay_out_with(options: &LayoutOptions, document: &Document, frame: Frame) -> Layout {
    Layout::new(document, serif(), options, frame).expect("the document is laid out")
}

fn lay_out_notes(document: &Document, frame: Frame) -> Layout {
    lay_out_with(&page_end(), document, frame)
}

/// Returns the sides of the line before the notes of each page, and the index of its page.
fn separators(layout: &Layout) -> Vec<(usize, f32, f32)> {
    let shapes = layout.shapes();
    let shapes = shapes.filter(|shape| shape.role == Role::NoteSeparator);
    shapes
        .map(|shape| {
            let page = layout.line(shape.line).expect("a line").page();
            let (start, end) = across(layout, shape.rect);
            (page, start, end)
        })
        .collect()
}

/// A line of the body or of a note, with its page.
type PlacedLine = (usize, Option<usize>, TextPosition);

/// Places the lines of a document whose paragraphs have no formats by the steps of the rules. `lines`
/// are those of the body with the notes of the marks in each, and `notes` the lines of each note.
fn model(
    lines: &[(TextPosition, Vec<Vec<usize>>)],
    notes: &[Vec<TextPosition>],
    per_page: usize,
) -> Vec<PlacedLine> {
    let page_end = LINE_HEIGHT * (per_page - 1) as f32 + 1.0;
    // Whether a page has room for `body` lines of the body and `count` lines of notes.
    let fits = |body: usize, count: usize| {
        let start = match body {
            0 => -1.0,
            _ => LINE_HEIGHT * (body - 1) as f32 + 1.0 + (LINE_HEIGHT - 1.0),
        };
        let extent =
            0.04 + 0.75 * NOTE_EM + NOTE_EM + 1.5 * NOTE_EM * count.saturating_sub(1) as f32;
        body <= per_page && (count == 0 || start + extent <= page_end + 0.005)
    };
    let mut placed = Vec::new();
    let mut waiting: VecDeque<(usize, TextPosition)> = VecDeque::new();
    let mut lines = lines.iter().peekable();
    let mut page = 0;
    while lines.peek().is_some() || !waiting.is_empty() {
        let (mut body, mut on_page) = (0, Vec::new());
        while !waiting.is_empty() && (on_page.is_empty() || fits(0, on_page.len() + 1)) {
            on_page.extend(waiting.pop_front());
        }
        while waiting.is_empty()
            && let Some((position, marks)) = lines.peek()
        {
            let is_first = body == 0;
            let needed = match marks.split_last() {
                None => 0,
                Some(_) if is_first => 1,
                Some((_, whole)) => {
                    let whole = whole.iter().flatten().map(|&note| notes[note].len());
                    whole.sum::<usize>() + 1
                }
            };
            let is_forced = is_first && on_page.is_empty();
            if !is_forced && !fits(body + 1, on_page.len() + needed) {
                break;
            }
            placed.push((page, None, *position));
            body += 1;
            let marks = marks.iter().flatten();
            waiting
                .extend(marks.flat_map(|&note| notes[note].iter().map(move |&line| (note, line))));
            while !waiting.is_empty() && fits(body, on_page.len() + 1) {
                on_page.extend(waiting.pop_front());
            }
            lines.next();
        }
        placed.extend(
            on_page
                .into_iter()
                .map(|(note, line)| (page, Some(note), line)),
        );
        page += 1;
    }
    placed
}

/// Returns a paragraph with invisible marks for some of `notes`.
fn marked(
    random: &mut Random,
    length: usize,
    notes: &mut VecDeque<usize>,
    count: usize,
) -> Paragraph {
    let mut paragraph = Paragraph::new();
    for _ in 0..length {
        paragraph = paragraph.text("山");
        if random.one_in(count) {
            // Some notes have more than one mark.
            let note = match notes.pop_front() {
                Some(note) => note,
                None => continue,
            };
            paragraph = paragraph.note_mark("", note);
            if random.one_in(4) {
                paragraph = paragraph.note_mark("", note);
            }
        }
    }
    paragraph
}

#[test]
fn the_pages_of_the_lines_follow_the_steps_of_the_rules() {
    let mut random = Random::new(60);
    let mut counts = [0; 3];
    for _ in 0..600 {
        let count = random.below(9);
        let mut numbers: VecDeque<usize> = (0..count).collect();
        let density = 1 + random.below(40);
        let blocks: Vec<Block> = (0..1 + random.below(5))
            .map(|_| {
                let length = 1 + random.below(80);
                marked(&mut random, length, &mut numbers, density).into()
            })
            .collect();
        let mut document = Document::from_iter(blocks);
        for _ in 0..count {
            let length = 1 + random.below(120);
            let note = marked(&mut random, length, &mut numbers, 60);
            document.push_note(note);
        }
        let characters = 9 + random.below(6) as u32;
        let per_page = 1 + random.below(12);
        for mode in MODES {
            let frame = Frame::grid(mode, characters, per_page as u32);
            let end = options().with_note_indent(0.0);
            let end = lay_out_with(&end, &document, frame);

            // The notes of each mark, and those that follow the body.
            let mut taken = vec![false; count];
            let mut notes: Vec<Vec<TextPosition>> = vec![Vec::new(); count];
            let mut nested: Vec<Vec<usize>> = vec![Vec::new(); count];
            for line in end.lines() {
                if let Some(note) = line.note() {
                    notes[note].push(line.range().start());
                }
            }
            for mark in end.note_marks() {
                if let Some(note) = end.line(mark.line).and_then(|line| line.note()) {
                    nested[note].push(mark.mark.note);
                }
            }
            fn take(note: usize, nested: &[Vec<usize>], taken: &mut [bool], into: &mut Vec<usize>) {
                if !std::mem::replace(&mut taken[note], true) {
                    into.push(note);
                    for &next in &nested[note] {
                        take(next, nested, taken, into);
                    }
                }
            }
            let mut lines: Vec<(TextPosition, Vec<Vec<usize>>)> = Vec::new();
            for line in end.lines().filter(|line| line.note().is_none()) {
                let marks = end.note_marks().filter(|mark| mark.line == line.index());
                let marks = marks.map(|mark| {
                    let mut notes = Vec::new();
                    take(mark.mark.note, &nested, &mut taken, &mut notes);
                    notes
                });
                let marks = marks.filter(|notes| !notes.is_empty()).collect();
                lines.push((line.range().start(), marks));
            }
            if taken.contains(&false) {
                continue;
            }
            let expected = model(&lines, &notes, per_page);
            let layout = lay_out_notes(&document, frame);
            let actual: Vec<PlacedLine> = layout
                .lines()
                .map(|line| (line.page(), line.note(), line.range().start()))
                .collect();
            assert_eq!(actual, expected, "{per_page} lines in {document:?}");
            counts[0] += 1;
            counts[1] += usize::from(layout.page_count() > 1);
            counts[2] += separators(&layout).len();
        }
    }
    assert!(counts.iter().all(|&count| count > 500), "{counts:?}");
}

/// Returns a note with a paragraph of `lines` lines that have ten characters, which is as many as a line
/// of eight characters of the body has room for.
fn note_of(lines: usize) -> Note {
    Note::from(Paragraph::new().text(&"山川森林木山川森林木".repeat(lines)))
}

fn with_notes(blocks: impl IntoIterator<Item = Block>, notes: &[usize]) -> Document {
    let mut document = Document::from_iter(blocks);
    for &lines in notes {
        document.push_note(note_of(lines));
    }
    document
}

/// Returns a paragraph of `lines` lines with eight characters, the first of which has a mark for each of
/// `notes`.
fn lines_with_marks(lines: usize, notes: &[usize]) -> Paragraph {
    let paragraph = Paragraph::from("山");
    let paragraph = notes
        .iter()
        .fold(paragraph, |paragraph, &note| paragraph.note_mark("", note));
    paragraph.text(&"川".repeat(8 * lines - 1))
}

/// The page, the note, and the sides across the lines of each line, in ems from the first line of the
/// body on a page.
type LineOnPage = (usize, Option<usize>, f32, f32);

/// Checks the lines on pages of `lines` lines. The notes of `expected` are where the pages end. In vertical
/// text, those of the pages `before_breaks`, which have these numbers of lines of notes, follow the body.
#[track_caller]
fn assert_lines(
    document: &Document,
    lines: u32,
    expected: &[LineOnPage],
    before_breaks: &[(usize, usize)],
) {
    for mode in MODES {
        let layout = lay_out_notes(document, Frame::grid(mode, 8, lines));
        let actual: Vec<LineOnPage> = layout.lines().map(|line| of_line(&layout, line)).collect();
        let mut expected = expected.to_vec();
        if mode == WritingMode::VerticalRl {
            for &(page, count) in before_breaks {
                follow_body(&mut expected, page, count);
            }
        }
        assert_eq!(actual.len(), expected.len(), "{mode:?} {actual:?}");
        for (actual, expected) in actual.iter().zip(&expected) {
            let is_same = (actual.0, actual.1) == (expected.0, expected.1);
            let is_there = is_near(actual.2, expected.2) && is_near(actual.3, expected.3);
            assert!(
                is_same && is_there,
                "{mode:?} {actual:?} is not {expected:?}"
            );
        }
    }
}

/// Moves the last `count` lines of `page`, which are its notes, to where they follow the others.
fn follow_body(lines: &mut [LineOnPage], page: usize, count: usize) {
    let end = lines
        .iter()
        .rposition(|line| line.0 == page)
        .expect("a line")
        + 1;
    let notes = end - count;
    let before = lines[..notes].last().filter(|line| line.0 == page);
    let start = before.map_or(-1.0, |line| line.3 + LINE_HEIGHT - 1.0) + 0.04 + 0.75 * NOTE_EM;
    let shift = start - lines[notes].2;
    for line in &mut lines[notes..end] {
        line.2 += shift;
        line.3 += shift;
    }
}

fn of_line(layout: &Layout, line: Line<'_>) -> LineOnPage {
    let band = layout.metrics().annotation_band;
    let (start, end) = across(layout, line.rect());
    let from_band = |distance: f32| (distance - band) / EM;
    (line.page(), line.note(), from_band(start), from_band(end))
}

/// The lines of a note that are the last ones on a page of `lines` lines.
fn at_end(page: usize, note: usize, count: usize, lines: u32) -> Vec<LineOnPage> {
    let end = LINE_HEIGHT * (lines - 1) as f32 + 1.0;
    let starts = (0..count)
        .rev()
        .map(|after| end - NOTE_EM - 1.5 * NOTE_EM * after as f32);
    starts
        .map(|start| (page, Some(note), start, start + NOTE_EM))
        .collect()
}

/// A line of the body at the place `index`.
fn at_place(page: usize, index: usize) -> LineOnPage {
    let start = LINE_HEIGHT * index as f32;
    (page, None, start, start + 1.0)
}

fn heading(text: &str) -> Paragraph {
    Paragraph::from(text).with_heading(1)
}

fn image(width: f32, height: f32) -> Image {
    let size = Size {
        width: width * EM,
        height: height * EM,
    };
    Image::new("image", Some(size))
}

#[test]
fn notes_end_where_the_last_line_of_the_page_would() {
    let document = with_notes([lines_with_marks(1, &[0]).into(), body().into()], &[2]);
    let expected = [vec![at_place(0, 0), at_place(0, 1)], at_end(0, 0, 2, 5)].concat();
    assert_lines(&document, 5, &expected, &[(0, 2)]);
}

#[test]
fn a_line_is_before_the_notes_of_each_page() {
    let document = with_notes([lines_with_marks(1, &[0]).into(), body().into()], &[8]);
    for mode in MODES {
        let layout = lay_out_notes(&document, Frame::grid(mode, 8, 5));
        let shapes: Vec<_> = layout.shapes().collect();
        assert_eq!(shapes.len(), 2);
        for (page, shape) in shapes.iter().enumerate() {
            assert_eq!(
                (shape.role, shape.kind),
                (Role::NoteSeparator, ShapeKind::Rectangle)
            );
            let line = layout.line(shape.line).expect("a line");
            assert_eq!((line.page(), line.note()), (page, Some(0)));
            let before = layout.line(shape.line - 1).expect("a line");
            assert_eq!((before.page(), before.note()), (page, None));
            let (start, end) = along(shape.rect, mode);
            assert!(start == 0.0 && is_near(end, 8.0 * EM / 3.0));
            let (start, end) = across(&layout, shape.rect);
            assert!(is_near(end - start, 0.04 * EM));
            let (start_of_note, _) = across(&layout, line.rect());
            assert!(is_near(start_of_note - end, 0.75 * NOTE_EM * EM));
        }
    }
}

#[test]
fn the_rest_of_a_note_is_before_the_notes_of_the_next_page() {
    let blocks = [
        lines_with_marks(1, &[0]).into(),
        lines_with_marks(1, &[1]).into(),
    ];
    let document = with_notes(blocks, &[6, 1]);
    let layout = lay_out_notes(&document, Frame::grid(MODES[0], 8, 5));
    let notes: Vec<_> = layout
        .lines()
        .map(|line| (line.page(), line.note()))
        .collect();
    let of_note = |page, note, count| vec![(page, Some(note)); count];
    let expected = [
        vec![(0, None)],
        of_note(0, 0, 4),
        vec![(1, None)],
        of_note(1, 0, 2),
        of_note(1, 1, 1),
    ];
    assert_eq!(notes, expected.concat());
}

#[test]
fn a_page_break_is_after_the_rest_of_the_notes() {
    let first = Block::from(lines_with_marks(1, &[0]));
    let expected = |last: LineOnPage| {
        let notes = [at_end(0, 0, 4, 5), at_end(1, 0, 4, 5)];
        [&[at_place(0, 0)], &*notes.concat(), &[last]].concat()
    };
    let document = with_notes([first.clone(), Block::PageBreak, body().into()], &[8]);
    assert_lines(&document, 5, &expected(at_place(2, 0)), &[(1, 4)]);
    // Without the break, the body goes on beside them.
    let layout = lay_out_notes(
        &with_notes([first, body().into()], &[8]),
        Frame::grid(MODES[0], 8, 5),
    );
    assert_eq!(layout.page_count(), 2);
}

#[test]
fn a_line_is_on_a_page_with_all_of_its_notes_but_the_last() {
    // The second page has room for three lines of notes beside two of the body.
    let blocks = [body().into(), lines_with_marks(1, &[0, 1]).into()];
    let last = at_end(1, 1, 1, 5);
    let notes = at_end(1, 0, 4, 5)[..3].to_vec();
    let expected = [
        vec![at_place(0, 0), at_place(1, 0)],
        notes,
        last,
        at_end(2, 1, 2, 5),
    ];
    assert_lines(
        &with_notes(blocks.clone(), &[3, 3]),
        5,
        &expected.concat(),
        &[(2, 2)],
    );
    let expected = [vec![at_place(0, 0), at_place(0, 1)], at_end(0, 0, 3, 5)].concat();
    let layout = lay_out_notes(&with_notes(blocks, &[2, 3]), Frame::grid(MODES[0], 8, 5));
    let lines = layout.lines().take(5).map(|line| of_line(&layout, line));
    for (line, expected) in lines.zip(expected) {
        assert!(line.0 == 0 && is_near(line.2, expected.2), "{line:?}");
    }
}

#[test]
fn a_heading_is_on_a_page_with_its_text_and_the_notes_of_both() {
    for marks in [[true, false], [false, true]] {
        let mark = |paragraph: Paragraph, has_mark: bool| {
            if has_mark {
                paragraph.note_mark("", 0)
            } else {
                paragraph
            }
        };
        let heading = mark(heading("山"), marks[0]);
        let text = mark(body(), marks[1]).text("山川森林木山川森林");
        let blocks = [lines_with_marks(2, &[]).into(), heading.into(), text.into()];
        let on_one_page: Vec<_> = (0..5).map(|index| at_place(0, index)).collect();
        assert_lines(&with_notes(blocks.clone(), &[]), 5, &on_one_page, &[]);
        let expected = [
            (0..2).map(|index| at_place(0, index)).collect(),
            (0..3).map(|index| at_place(1, index)).collect(),
            at_end(1, 0, 1, 5),
        ];
        assert_lines(&with_notes(blocks, &[1]), 5, &expected.concat(), &[(1, 1)]);
    }
}

#[test]
fn a_figure_is_on_a_page_with_the_notes_of_its_captions() {
    let caption = body().with_caption(Caption::OfPrevious).note_mark("", 0);
    let blocks = [
        lines_with_marks(2, &[]).into(),
        image(2.0, 2.0).into(),
        caption.into(),
    ];
    let pages = |notes: &[usize]| {
        MODES.map(|mode| {
            let layout = lay_out_notes(&with_notes(blocks.clone(), notes), Frame::grid(mode, 8, 5));
            layout.lines().map(|line| line.page()).collect::<Vec<_>>()
        })
    };
    assert_eq!(pages(&[]), [[0, 0, 0, 0]; 2]);
    assert_eq!(pages(&[1]), [[0, 0, 1, 1, 1]; 2]);
}

#[test]
fn a_paragraph_in_a_number_of_places_is_on_one_page_with_its_notes() {
    let format = ParagraphFormat::new().with_line_span(3);
    let paragraph = |lines: usize| lines_with_marks(lines, &[0]).with_format(format.clone());
    let pages = |lines: usize, per_page: u32| {
        let document = with_notes([body().into(), paragraph(lines).into()], &[1]);
        MODES.map(|mode| {
            let layout = lay_out_notes(&document, Frame::grid(mode, 8, per_page));
            layout.lines().map(|line| line.page()).collect::<Vec<_>>()
        })
    };
    // The space beside the lines makes it one place longer.
    assert_eq!(pages(2, 7), [[0, 0, 0, 0]; 2]);
    assert_eq!(pages(2, 6), [[0, 1, 1, 1]; 2]);
    // A page that does not hold its lines gets them one after another.
    assert_eq!(pages(4, 3), [[0, 1, 1, 2, 2, 2]; 2]);
}

#[test]
fn an_image_in_a_note_is_not_larger_than_its_page() {
    let mut document = with_notes([lines_with_marks(1, &[0]).into(), body().into()], &[]);
    document.push_note(Note::from_iter([
        Block::from(Image::new("image", None)),
        body().into(),
    ]));
    for mode in MODES {
        let layout = lay_out_notes(&document, Frame::grid(mode, 8, 5));
        let lines: Vec<_> = layout.lines().map(|line| of_line(&layout, line)).collect();
        let image = lines[1];
        assert_eq!((image.0, image.1), (1, Some(0)));
        assert!(is_near(image.3, 7.8) && image.2 > -0.4, "{image:?}");
        let (_, start, _) = separators(&layout)[0];
        assert!(start >= 0.0);
        let rest: Vec<_> = lines[2..].iter().map(|line| (line.0, line.1)).collect();
        assert_eq!(rest, [(2, None), (2, Some(0))]);
    }
}

#[test]
fn two_images_in_notes_are_apart() {
    let mark = Paragraph::from("山").note_mark("1", 0).note_mark("2", 1);
    for tenths in 15..35 {
        let image = || Block::from(image(3.0, tenths as f32 / 10.0));
        let mut document = Document::from_iter([Block::from(mark.clone())]);
        document.push_note(Note::from_iter([image(), image()]));
        document.push_note(Note::from_iter([image()]));
        for line_height in [1.5, LINE_HEIGHT, 2.0] {
            let options = page_end().with_line_height(line_height * EM);
            for mode in MODES {
                let layout = lay_out_with(&options, &document, Frame::grid(mode, 12, 16));
                assert_eq!(layout.page_count(), 1);
                let sides = layout.images().map(|image| across(&layout, image.rect));
                let sides: Vec<_> = sides.collect();
                assert_eq!(sides.len(), 3);
                for pair in sides.windows(2) {
                    assert!(pair[0].1 <= pair[1].0, "{line_height} {sides:?}");
                }
            }
        }
    }
}

#[test]
fn an_image_in_a_note_has_a_size_on_a_page_of_one_line() {
    let mut document = with_notes([lines_with_marks(1, &[0]).into()], &[]);
    document.push_note(Note::from_iter([Block::from(Image::new("image", None))]));
    for mode in MODES {
        // The line before the notes and its space can need more than the whole page.
        for (scale, start) in [(0.8, 0.04 + 0.75 * 0.8), (4.0, 0.0)] {
            let options = page_end().with_note_scale(scale);
            let layout = lay_out_with(&options, &document, Frame::grid(mode, 8, 1));
            let image = of_line(&layout, layout.line(1).expect("a line"));
            assert!(
                is_near(image.2, start - 1.0) && is_near(image.3, 1.0),
                "{image:?}"
            );
            assert!(separators(&layout)[0].1 >= 0.0);
        }
    }
}

#[test]
fn notes_without_a_mark_are_after_the_body() {
    let mut document = with_notes([lines_with_marks(1, &[0]).into()], &[]);
    document.push_note(body().note_mark("", 2));
    document.push_note(body());
    document.push_note(body());
    let start = 2.0 * LINE_HEIGHT;
    let expected = [
        at_place(0, 0),
        (0, Some(1), start, start + NOTE_EM),
        (0, Some(0), 5.8, 6.6),
        (0, Some(2), 7.0, 7.8),
    ];
    assert_lines(&document, 5, &expected, &[(0, 2)]);
}

#[test]
fn a_continuous_surface_has_the_notes_after_the_body() {
    let mut random = Random::new(61);
    for _ in 0..50 {
        let document = random.document_with_notes(EM);
        let frame = Frame::continuous(10.0 * EM);
        let at_ends = lay_out_notes(&document, frame);
        let after = lay_out_with(&options().with_note_indent(0.0), &document, frame);
        let lines = |layout: &Layout| -> Vec<_> {
            let lines = layout.lines().map(|line| (line.range(), line.rect()));
            lines.collect()
        };
        assert_eq!(lines(&at_ends), lines(&after));
        assert!(separators(&at_ends).is_empty());
    }
}

#[test]
fn the_indent_of_the_notes_of_a_page_is_none_unless_it_is_set() {
    let document = with_notes([lines_with_marks(1, &[0]).into()], &[1]);
    let start = |options: &LayoutOptions| {
        let layout = lay_out_with(options, &document, Frame::grid(MODES[0], 8, 5));
        layout.line(1).expect("a line").rect().left / EM
    };
    assert_eq!(page_end().note_indent(), 0.0);
    assert_eq!(start(&page_end()), 0.0);
    assert_eq!(start(&page_end().with_note_indent(1.6)), 1.6);
    let options = options().with_note_indent(0.8);
    assert_eq!(
        start(&options.with_note_placement(NotePlacement::PageEnd)),
        0.8
    );
}

#[test]
fn the_empty_lines_before_a_note_are_after_the_line_before_the_notes() {
    let first_note = |lines_before: u32, per_page: u32| {
        let mut document = with_notes([lines_with_marks(1, &[0]).into()], &[]);
        let format = ParagraphFormat::new().with_lines_before(lines_before);
        document.push_note(body().with_format(format));
        let layout = lay_out_notes(&document, Frame::grid(MODES[0], 8, per_page));
        let line = layout.lines().last().expect("a line");
        let line = of_line(&layout, line);
        let (_, _, end) = separators(&layout)[0];
        (line.0, line.2, line.2 - (end / EM - 1.0))
    };
    let near = |actual: (usize, f32, f32), expected: (usize, f32, f32)| {
        let is_there = is_near(actual.1, expected.1) && is_near(actual.2, expected.2);
        assert!(actual.0 == expected.0 && is_there, "{actual:?}");
    };
    near(first_note(0, 5), (0, 7.0, 0.6));
    near(first_note(1, 5), (0, 7.0, 0.6 + LINE_HEIGHT));
    // A page has fewer empty lines than these.
    near(first_note(9, 5), (1, 7.0, 0.6 + 4.0 * LINE_HEIGHT));
    near(first_note(u32::MAX, 5), (1, 7.0, 0.6 + 4.0 * LINE_HEIGHT));
}

#[test]
fn the_line_before_the_notes_is_beside_no_other_mark() {
    // Lines with less space between them than an underline needs.
    let options = LayoutOptions::new(EM)
        .with_line_height(1.05 * EM)
        .with_note_placement(NotePlacement::PageEnd);
    let underlined =
        Paragraph::new().decorated("山", Decoration::new().with_underline(Underline::Solid));
    let mut document = Document::from_iter([Block::from(underlined.clone().note_mark("", 0))]);
    let large = Paragraph::new().decorated("山", scale(3.0).with_ruby("か"));
    document.push_note(Note::from(large));
    let layout = lay_out_with(&options, &document, Frame::grid(MODES[0], 8, 10));
    let bottom_of = |role: Role| {
        let shape = layout.shapes().find(|shape| shape.role == role);
        shape.expect("a shape").rect.bottom
    };
    let separator = bottom_of(Role::NoteSeparator);
    assert!(separator - 0.04 * EM >= bottom_of(Role::Underline) - 0.001);
    let ruby = layout
        .glyph_runs()
        .find(|run| run.role() == Role::Ruby)
        .expect("a ruby");
    let baseline = ruby.glyphs().next().expect("a glyph").origin().y;
    assert!(
        baseline - ruby.size() * 0.88 >= separator - 0.01,
        "{baseline} {separator}"
    );
}

#[test]
fn a_page_of_one_line_has_a_line_of_the_notes_at_a_time() {
    let document = with_notes([lines_with_marks(1, &[0]).into(), body().into()], &[2]);
    let expected = [
        at_place(0, 0),
        (1, Some(0), 0.2, 1.0),
        (2, Some(0), 0.2, 1.0),
        at_place(3, 0),
    ];
    assert_lines(&document, 1, &expected, &[]);
}

#[test]
fn the_line_before_the_notes_is_apart_from_an_image() {
    let blocks = [lines_with_marks(1, &[0]).into(), image(2.0, 2.0).into()];
    let layout = lay_out_notes(
        &with_notes(blocks, &[1]),
        Frame::grid(WritingMode::VerticalRl, 8, 8),
    );
    let (_, end) = across(&layout, layout.line(1).expect("a line").rect());
    let (_, start, _) = separators(&layout)[0];
    assert!(
        is_near((start - end) / EM, LINE_HEIGHT - 1.0),
        "{start} {end}"
    );
}

#[test]
fn the_line_before_the_notes_is_after_characters_that_reach_the_next_line() {
    let options = page_end().with_line_height(0.8 * EM);
    let document = with_notes([lines_with_marks(2, &[0]).into()], &[1]);
    let layout = lay_out_with(
        &options,
        &document,
        Frame::grid(WritingMode::VerticalRl, 8, 8),
    );
    let (_, end) = across(&layout, layout.line(1).expect("a line").rect());
    let (_, start, _) = separators(&layout)[0];
    assert!(is_near(start, end), "{start} {end}");
}

#[test]
fn the_line_before_the_notes_is_before_their_annotations() {
    let space =
        |decoration: Decoration, line_span: Option<u32>, lines_before: u32, mode: WritingMode| {
            let mut document = Document::from_iter([lines_with_marks(1, &[0]).into()]);
            let mut format = ParagraphFormat::new().with_lines_before(lines_before);
            format.line_span = line_span;
            document.push_note(
                Paragraph::new()
                    .decorated("山", decoration)
                    .with_format(format),
            );
            let layout = lay_out_notes(&document, Frame::grid(mode, 8, 8));
            let (start, _) = across(&layout, layout.line(1).expect("a line").rect());
            let (_, _, end) = separators(&layout)[0];
            (start - end) / EM / NOTE_EM
        };
    for mode in MODES {
        let ruby = Decoration::new().with_ruby("やま");
        assert!(is_near(space(ruby.clone(), None, 0, mode), 0.75));
        let both = ruby.with_emphasis(Emphasis::Standard);
        for line_span in [None, Some(1)] {
            assert!(is_near(space(both.clone(), line_span, 0, mode), 1.0));
            // The empty line is after the line.
            let space = space(both.clone(), line_span, 1, mode);
            assert!(is_near(space, 1.0 + LINE_HEIGHT / NOTE_EM), "{space}");
        }
    }
}

#[test]
fn the_line_before_the_notes_is_after_an_underline() {
    // The page has room for the notes after the characters of the fourth line, but not after an
    // underline.
    let options = page_end().with_line_height(EM).with_note_scale(0.5);
    let pages = |decoration: Decoration| {
        let last = Paragraph::new().decorated("川", decoration);
        let blocks = [
            lines_with_marks(3, &[]).into(),
            last.note_mark("", 0).into(),
        ];
        let frame = Frame::grid(WritingMode::HorizontalTb, 8, 5);
        let layout = lay_out_with(&options, &with_notes(blocks, &[1]), frame);
        layout.lines().map(|line| line.page()).collect::<Vec<_>>()
    };
    assert_eq!(pages(Decoration::new()), [0; 5]);
    let underline = Decoration::new().with_underline(Underline::Solid);
    assert_eq!(pages(underline), [0, 0, 0, 1, 1]);
}

#[test]
fn the_rubies_of_a_note_have_their_text() {
    let ruby = |ruby: &str| Paragraph::new().ruby("山", ruby);
    let mut document = Document::from_iter([
        ruby("あ").note_mark("", 0).into(),
        Block::from(ruby("い").note_mark("", 1)),
    ]);
    document.push_note(ruby("う"));
    document.push_note(ruby("え"));
    for mode in MODES {
        let layout = lay_out_notes(&document, Frame::grid(mode, 8, 6));
        let rubies: Vec<_> = layout
            .lines()
            .flat_map(|line| line.items())
            .filter_map(|item| match item {
                Item::Glyphs(run) if run.role() == Role::Ruby => Some(run),
                _ => None,
            })
            .flat_map(|run| run.glyphs())
            .filter_map(|glyph| glyph.text())
            .collect();
        assert_eq!(rubies, ["あ", "い", "う", "え"]);
    }
}

#[test]
fn missing_characters_are_in_the_order_of_the_lines() {
    let rest = "川".repeat(7);
    let paragraph = Paragraph::from("\u{E000}").note_mark("", 0);
    let paragraph = paragraph.text(&format!("{rest}\u{E001}{rest}"));
    let mut document = Document::from_iter([paragraph.into()]);
    document.push_note(Paragraph::from("\u{E002}"));
    for mode in MODES {
        let layout = lay_out_notes(&document, Frame::grid(mode, 8, 3));
        let pages: Vec<usize> = layout.lines().map(|line| line.page()).collect();
        assert_eq!(pages, [0, 0, 1]);
        let missing = layout.missing_characters().iter();
        let missing: Vec<char> = missing.map(|missing| missing.character).collect();
        assert_eq!(missing, ['\u{E000}', '\u{E002}', '\u{E001}']);
    }
}

#[test]
fn the_lines_of_a_page_with_notes_do_not_overlap() {
    let mut random = Random::new(62);
    let mut count = 0;
    for index in 0..500 {
        let has_tables = index >= 300;
        let document = if has_tables {
            random.document_with_tables(EM)
        } else {
            random.document_with_notes(EM)
        };
        for frame in random.frames(EM) {
            let layout = lay_out_notes(&document, frame);
            let separators = separators(&layout);
            count += separators.len();
            for (page, start, end) in separators {
                let page = layout.page(page).expect("a page");
                // A page takes a line of notes for which it has no room when it has nothing else. The row of a
                // table can have several of them.
                let is_small = has_tables && page_extent(&layout) < 12.0 * EM;
                if page.lines().len() == 1 || is_small {
                    continue;
                }
                let shape = layout.shapes().find(|shape| {
                    shape.role == Role::NoteSeparator && page.lines().contains(&shape.line)
                });
                let first = shape.expect("a line before the notes").line;
                for line in page.lines() {
                    let sides = across(&layout, layout.line(line).expect("a line").rect());
                    if line < first {
                        assert!(
                            sides.1 <= start + 0.01 * EM,
                            "{sides:?} {start} {document:?}"
                        );
                    } else {
                        assert!(sides.0 >= end - 0.01 * EM, "{sides:?} {end} {document:?}");
                        assert!(sides.1 <= page_extent(&layout) + 0.01 * EM);
                    }
                }
            }
        }
    }
    assert!(count > 100, "{count}");
}

#[test]
fn notes_without_lines_do_not_change_the_body() {
    let mut random = Random::new(63);
    for _ in 0..300 {
        let document = random.document_with_notes(EM);
        let mut document = Document::from_iter(document.blocks().iter().cloned());
        for _ in 0..20 {
            document.push_note(Note::default());
        }
        let options = random.options();
        for frame in random.frames(EM) {
            let [at_ends, hidden] =
                [NotePlacement::PageEnd, NotePlacement::Hidden].map(|placement| {
                    let options = options.clone().with_note_placement(placement);
                    let layout = lay_out_with(&options, &document, frame);
                    let lines = layout
                        .lines()
                        .map(|line| (line.page(), line.range(), line.rect()));
                    lines.collect::<Vec<_>>()
                });
            assert_eq!(at_ends, hidden, "{document:?}");
        }
    }
}

#[test]
fn the_line_before_the_notes_follows_the_body_of_the_last_vertical_page() {
    let blocks = [
        lines_with_marks(2, &[0]).into(),
        Block::PageBreak,
        body().note_mark("", 1).into(),
    ];
    let document = with_notes(blocks, &[1, 1]);
    for (mode, expected) in MODES.into_iter().zip([[6.36, 6.36], [3.4, 1.7]]) {
        let layout = lay_out_notes(&document, Frame::grid(mode, 8, 5));
        let starts = separators(&layout).into_iter();
        let starts: Vec<f32> = starts.map(|(_, start, _)| start / EM - 1.0).collect();
        assert!(
            starts
                .iter()
                .zip(expected)
                .all(|(&start, expected)| is_near(start, expected)),
            "{starts:?}"
        );
    }
}
