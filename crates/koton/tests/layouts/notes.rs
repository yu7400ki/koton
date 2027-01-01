//! The places of the notes and the positions in them.

use std::iter;

use koton::{
    Block, Caption, Document, Frame, Image, Layout, LayoutError, LayoutOptions, Line, Note,
    NotePlacement, Paragraph, ParagraphFormat, PositionRange, Size, TextPosition, WritingMode,
};

use crate::fixtures::serif;
use crate::random::Random;
use crate::support::*;

const PLACEMENTS: [NotePlacement; 3] = [
    NotePlacement::End,
    NotePlacement::AfterParagraph,
    NotePlacement::Hidden,
];

fn lay_out_notes(document: &Document, placement: NotePlacement, frame: Frame) -> Layout {
    let options = options().with_note_placement(placement);
    Layout::new(document, serif(), &options, frame).expect("the document is laid out")
}

fn with_notes<const N: usize, const M: usize>(
    blocks: [Block; N],
    notes: [impl Into<Note>; M],
) -> Document {
    let mut document = Document::from_iter(blocks);
    for note in notes {
        document.push_note(note);
    }
    document
}

/// Returns a paragraph with an invisible mark for each of `notes`.
fn marked(text: &str, notes: &[usize]) -> Paragraph {
    let paragraph = Paragraph::from(text);
    notes
        .iter()
        .fold(paragraph, |paragraph, &note| paragraph.note_mark("", note))
}

fn image_of_one_em() -> Image {
    let size = Size {
        width: EM,
        height: EM,
    };
    Image::new("image", Some(size))
}

/// The flow and the block of each line.
fn order(layout: &Layout) -> Vec<(Option<usize>, usize)> {
    let lines = layout.lines().map(|line| (line.note(), line.block()));
    lines.collect()
}

/// Returns the notes of `document` in the order of their first lines.
fn note_order(document: &Document, placement: NotePlacement) -> Vec<usize> {
    let frame = Frame::grid(WritingMode::HorizontalTb, 20, 50);
    let mut notes: Vec<usize> = lay_out_notes(document, placement, frame)
        .lines()
        .filter_map(|line| line.note())
        .collect();
    notes.dedup();
    notes
}

/// Checks the page and the sides of each line across the lines in ems, like [`assert_places`].
#[track_caller]
fn assert_note_places(
    document: &Document,
    placement: NotePlacement,
    lines: u32,
    expected: &[(usize, f32, f32)],
) {
    for mode in MODES {
        let layout = lay_out_notes(document, placement, Frame::grid(mode, 9, lines));
        let band = layout.metrics().annotation_band;
        let actual = layout.lines().map(|line| {
            let (start, end) = across(&layout, line.rect());
            (line.page(), (start - band) / EM, (end - band) / EM)
        });
        let actual: Vec<_> = actual.collect();
        let is_equal = |(a, b): (&(usize, f32, f32), &(usize, f32, f32))| {
            a.0 == b.0 && is_near(a.1, b.1) && is_near(a.2, b.2)
        };
        assert!(
            actual.len() == expected.len() && actual.iter().zip(expected).all(is_equal),
            "{mode:?}: {actual:?} are not at {expected:?}"
        );
    }
}

#[test]
fn notes_are_small_and_indented() {
    let document = with_notes(
        [marked("山", &[0]).into()],
        [Paragraph::from("山川")
            .with_format(ParagraphFormat::new().with_scale(0.5).with_indent(1.0))],
    );
    for mode in MODES {
        for placement in [NotePlacement::End, NotePlacement::AfterParagraph] {
            let layout = lay_out_notes(&document, placement, Frame::grid(mode, 9, 9));
            let note = layout.line(1).expect("a line");
            assert_eq!((note.note(), note.block()), (Some(0), 0));
            let (start, end) = along(note.rect(), mode);
            assert!(is_near(end - start, 0.8 * EM), "{start} {end}");
            assert!(is_near(start, 3.0 * EM), "{start} {end}");
        }
        let options = options().with_note_scale(1.0).with_note_indent(0.5);
        let frame = Frame::grid(mode, 9, 9);
        let layout = Layout::new(&document, serif(), &options, frame).expect("a layout");
        let (start, end) = along(layout.line(1).expect("a line").rect(), mode);
        assert!(
            is_near(start, 1.5 * EM) && is_near(end, 2.5 * EM),
            "{start} {end}"
        );
    }
}

#[test]
fn an_empty_line_separates_the_body_from_the_notes_after_it() {
    let document = with_notes([marked("山", &[0, 1]).into()], ["川", "川"]);
    // The lines of the notes are 0.8 em high and have 0.4 em between them.
    assert_note_places(
        &document,
        NotePlacement::End,
        9,
        &[(0, 0.0, 1.0), (0, 3.4, 4.2), (0, 4.6, 5.4)],
    );
    // The page has no place for the empty line, and the next one has none.
    assert_note_places(
        &document,
        NotePlacement::End,
        1,
        &[(0, 0.0, 1.0), (1, 0.0, 0.8), (2, 0.0, 0.8)],
    );
    // The notes start where the page does.
    let after_break = with_notes([marked("山", &[0]).into(), Block::PageBreak], ["川"]);
    assert_note_places(
        &after_break,
        NotePlacement::End,
        9,
        &[(0, 0.0, 1.0), (1, 0.0, 0.8)],
    );
    let without_body = with_notes([], ["川"]);
    assert_note_places(&without_body, NotePlacement::End, 9, &[(0, 0.0, 0.8)]);
}

#[test]
fn the_body_after_a_note_is_in_its_places() {
    let spaced = marked("山", &[0]).with_format(ParagraphFormat::new().with_lines_after(1));
    let document = with_notes([marked("山", &[0]).into(), body().into()], ["川"]);
    let line = LINE_HEIGHT;
    // The space of the body is before and after the note.
    assert_note_places(
        &document,
        NotePlacement::AfterParagraph,
        9,
        &[
            (0, 0.0, 1.0),
            (0, 1.7, 2.5),
            (0, 2.0 * line, 2.0 * line + 1.0),
        ],
    );
    // The space after the paragraph is after the note.
    let document = with_notes([spaced.into(), body().into()], ["川"]);
    assert_note_places(
        &document,
        NotePlacement::AfterParagraph,
        9,
        &[
            (0, 0.0, 1.0),
            (0, 1.7, 2.5),
            (0, 3.0 * line, 3.0 * line + 1.0),
        ],
    );
    // It is added to the space after the last paragraph of the note.
    let spaced = |text| marked(text, &[0]).with_format(ParagraphFormat::new().with_lines_after(1));
    let document = with_notes([spaced("山").into(), body().into()], [spaced("川")]);
    assert_note_places(
        &document,
        NotePlacement::AfterParagraph,
        9,
        &[
            (0, 0.0, 1.0),
            (0, 1.7, 2.5),
            (0, 4.0 * line, 4.0 * line + 1.0),
        ],
    );
    // The space after another paragraph stays after it.
    let spaced = body().with_format(ParagraphFormat::new().with_lines_after(1));
    let document = with_notes([spaced.into(), marked("山", &[0]).into()], ["川"]);
    assert_note_places(
        &document,
        NotePlacement::AfterParagraph,
        9,
        &[
            (0, 0.0, 1.0),
            (0, 2.0 * line, 2.0 * line + 1.0),
            (0, 2.0 * line + 1.7, 2.0 * line + 2.5),
        ],
    );
}

#[test]
fn notes_are_in_the_order_of_their_marks() {
    let blocks = [
        marked("山", &[4, 1]).into(),
        Paragraph::from("川")
            .note_mark("1", 1)
            .note_mark("7", 7)
            .into(),
        marked("山", &[2]).into(),
    ];
    // The note 0 has no mark, 3 has one in the note 4, and 5 and 6 refer to each other.
    let notes = [
        marked("山", &[]),
        marked("山", &[]),
        marked("山", &[4]),
        marked("山", &[2]),
        marked("山", &[3, 1]),
        marked("山", &[6]),
        marked("山", &[5]),
    ];
    let document = with_notes(blocks, notes);
    assert_eq!(
        note_order(&document, NotePlacement::End),
        [4, 3, 1, 2, 0, 5, 6]
    );
    // The mark in the note 3 comes before that of the third paragraph.
    assert_eq!(
        note_order(&document, NotePlacement::AfterParagraph),
        [4, 3, 2, 1, 0, 5, 6]
    );
    assert_eq!(note_order(&document, NotePlacement::Hidden), [0; 0]);
    let frame = Frame::grid(WritingMode::HorizontalTb, 20, 50);
    let layout = lay_out_notes(&document, NotePlacement::AfterParagraph, frame);
    let flows: Vec<_> = layout.lines().map(|line| line.note()).collect();
    assert_eq!(flows[..5], [None, Some(4), Some(3), Some(2), Some(1)]);

    // The notes 0 and 1 refer to each other, and only the note 3 has a mark of the note 2.
    let notes = [&[1], &[0], &[][..], &[2]].map(|marks| marked("山", marks));
    let document = with_notes([body().into()], notes);
    assert_eq!(note_order(&document, NotePlacement::End), [3, 2, 0, 1]);
}

#[test]
fn notes_of_headings_and_captions_follow_what_these_belong_to() {
    let heading = |notes: &[usize]| Block::from(marked("山", notes).with_heading(1));
    let caption = |caption| Block::from(marked("川", &[0]).with_caption(caption));
    let image = || Block::from(image_of_one_em());
    let text = || Block::from(body());
    let blank = || Block::from(Paragraph::from("　"));
    let image_in_text = || Block::from(Paragraph::new().image("　", image_of_one_em()));
    let cases: [(Vec<Block>, usize); 10] = [
        (vec![heading(&[0]), text(), text()], 1),
        (
            vec![heading(&[0]), heading(&[]), blank(), text(), text()],
            3,
        ),
        (vec![heading(&[0]), image_in_text(), text()], 1),
        (vec![heading(&[0]), Block::PageBreak, text()], 0),
        (vec![heading(&[0]), heading(&[])], 0),
        (vec![heading(&[0]), image(), text(), text()], 2),
        (
            vec![heading(&[0]), caption(Caption::OfNext), image(), text()],
            2,
        ),
        (vec![caption(Caption::OfNext), image(), text()], 1),
        (
            vec![
                image(),
                caption(Caption::OfPrevious),
                caption(Caption::OfPrevious),
                text(),
            ],
            2,
        ),
        (
            vec![
                Paragraph::new()
                    .decorated("山", koton::Decoration::new())
                    .with_run_in_heading(1)
                    .text("川")
                    .note_mark("", 0)
                    .into(),
                text(),
            ],
            0,
        ),
    ];
    for (blocks, before) in cases {
        let mut document = Document::from_iter(blocks);
        document.push_note("川");
        let frame = Frame::grid(WritingMode::HorizontalTb, 20, 50);
        let layout = lay_out_notes(&document, NotePlacement::AfterParagraph, frame);
        let order = order(&layout);
        let note = order.iter().position(|(note, _)| note.is_some());
        let note = note.expect("the note is in the layout");
        assert_eq!(order[note - 1], (None, before), "{document:?}");
        assert!(
            order[note + 1..]
                .iter()
                .all(|&(note, block)| { note.is_none() && block > before })
        );
    }
}

#[test]
fn a_mark_of_a_note_that_is_placed_already_does_not_move_a_figure() {
    let document = |notes: &[usize]| {
        let caption = marked("川", notes).with_caption(Caption::OfPrevious);
        let blocks: [Block; 4] = [
            marked("山", &[0]).into(),
            image_of_one_em().into(),
            caption.into(),
            image_of_one_em().into(),
        ];
        with_notes(blocks, ["川"])
    };
    for mode in MODES {
        let frame = Frame::grid(mode, 20, 50);
        let rects = |notes: &[usize]| -> Vec<_> {
            let layout = lay_out_notes(&document(notes), NotePlacement::AfterParagraph, frame);
            layout.lines().map(|line| line.rect()).collect()
        };
        assert_eq!(rects(&[0]), rects(&[]), "{mode:?}");
    }
}

#[test]
fn page_breaks_in_a_note_have_no_effect() {
    let caption = || Paragraph::from("川").with_caption(Caption::OfNext);
    let image = || image_of_one_em();
    let blocks = [
        Block::from(body()),
        Block::PageBreak,
        caption().into(),
        Block::PageBreak,
        image().into(),
    ];
    let without_breaks = blocks
        .iter()
        .filter(|block| !matches!(block, Block::PageBreak));
    let documents = [blocks.to_vec(), without_breaks.cloned().collect()]
        .map(|blocks| with_notes([marked("山", &[0]).into()], [Note::from_iter(blocks)]));
    for mode in MODES {
        let [with, without] = documents.each_ref().map(|document| {
            let layout = lay_out_notes(document, NotePlacement::End, Frame::grid(mode, 9, 20));
            let lines = layout.lines().map(|line| (line.page(), line.rect()));
            lines.collect::<Vec<_>>()
        });
        assert_eq!(with, without);
    }
}

#[test]
fn a_heading_does_not_belong_to_the_notes_after_the_body() {
    let blocks = || {
        [
            body().into(),
            Block::from(marked("山", &[0]).with_heading(1)),
        ]
    };
    for (lines, page_of_heading) in [(2, 0), (3, 0)] {
        let document = with_notes(blocks(), ["川"]);
        let frame = Frame::grid(WritingMode::VerticalRl, 9, lines);
        let layout = lay_out_notes(&document, NotePlacement::End, frame);
        assert_eq!(layout.line(1).expect("a heading").page(), page_of_heading);
        // The note directly after the heading does.
        let layout = lay_out_notes(&document, NotePlacement::AfterParagraph, frame);
        assert_eq!(
            layout.line(1).expect("a heading").page(),
            usize::from(lines == 2)
        );
    }
}

#[test]
fn a_note_is_laid_out_alone_like_a_document() {
    let mut random = Random::new(43);
    for _ in 0..100 {
        let document = random.document_with_notes(EM);
        let options = random.options();
        for frame in random.frames(EM) {
            for (note, content) in document.notes().iter().enumerate() {
                let blocks = content.blocks().iter();
                let blocks = blocks.filter(|block| !matches!(block, Block::PageBreak));
                let alone = Document::from_iter(blocks.cloned());
                let expected = Layout::new(&alone, serif(), &options, frame).expect("a layout");
                let layout = Layout::of_note(&document, note, serif(), &options, frame);
                let layout = layout.expect("a layout");
                let lines = |layout: &Layout| -> Vec<_> {
                    layout
                        .lines()
                        .map(|line| (line.page(), line.rect()))
                        .collect()
                };
                assert_eq!(lines(&layout), lines(&expected));
                assert!(layout.lines().all(|line| line.note() == Some(note)));
            }
            let missing = document.notes().len();
            let layout = Layout::of_note(&document, missing, serif(), &options, frame);
            assert_eq!(layout.expect("a layout").page_count(), 0);
        }
    }
}

#[test]
fn a_position_outside_a_note_alone_is_at_its_start() {
    let notes = [
        Paragraph::from("川".repeat(10).as_str()),
        // The marks refer to the note after this one, and to the one without a mark elsewhere.
        Paragraph::from("山".repeat(12).as_str())
            .note_mark("＊", 2)
            .note_mark("＊", 0),
        Paragraph::from("海"),
    ];
    let mut document = Document::from_iter([Paragraph::from("空空").note_mark("＊", 1).into()]);
    for note in notes {
        document.push_note(note);
    }
    for mode in [WritingMode::HorizontalTb, WritingMode::VerticalRl] {
        let frame = Frame::grid(mode, 8, 1);
        let layout = Layout::of_note(&document, 1, serif(), &options(), frame);
        let layout = layout.expect("a layout");
        let ranges: Vec<_> = layout.pages().map(|page| page.range()).collect();
        let at = |offset| TextPosition::in_note(1, 0, offset);
        assert_eq!(
            ranges,
            [(at(0), at(24)), (at(24), at(36))].map(|(start, end)| PositionRange::new(start, end))
        );

        let start = layout.caret(at(0));
        assert_eq!(start.expect("a caret").line, 0);
        let last = layout.line_of(at(36));
        assert_eq!(last, Some(1));
        let others = [
            TextPosition::new(0, 3),
            TextPosition::new(5, 0),
            TextPosition::in_note(0, 0, 9),
            TextPosition::in_note(2, 0, 0),
            TextPosition::in_note(7, 0, 0),
        ];
        for other in others {
            assert_eq!(layout.line_of(other), Some(0), "{other:?}");
            assert_eq!(layout.page_of(other), Some(0), "{other:?}");
            assert_eq!(layout.caret(other), start, "{other:?}");
        }
        for (note, end) in [(None, 6), (Some(0), 30), (Some(2), 3)] {
            let at = |offset| TextPosition {
                note,
                block: 0,
                offset,
            };
            let rects = layout.rects(PositionRange::new(at(0), at(end)));
            assert_eq!(rects, [], "{note:?}");
        }
    }
}

#[test]
fn a_block_is_laid_out_alone_like_a_document() {
    let mut random = Random::new(44);
    for _ in 0..25 {
        let document = random.document_with_tables(EM);
        let options = random.options();
        let bodies = iter::once(None).chain((0..document.notes().len()).map(Some));
        let positions: Vec<TextPosition> = bodies
            .flat_map(|note| {
                let blocks = match note {
                    Some(note) => document.notes()[note].blocks(),
                    None => document.blocks(),
                };
                (0..blocks.len()).map(move |block| TextPosition {
                    note,
                    block,
                    offset: 0,
                })
            })
            .collect();
        let end_of = |start: TextPosition| {
            let after = TextPosition {
                offset: usize::MAX,
                ..start
            };
            let text = document.text(PositionRange::new(start, after));
            TextPosition {
                offset: text.len(),
                ..start
            }
        };
        for frame in random.frames(EM) {
            for &start in &positions {
                let block = document.block_at(start).expect("a block");
                let mut alone = Document::from_iter([block.clone()]);
                for _ in document.notes() {
                    // The marks refer to a note, which has no lines.
                    alone.push_note("");
                }
                let hidden = options.clone().with_note_placement(NotePlacement::Hidden);
                let expected = Layout::new(&alone, serif(), &hidden, frame).expect("a layout");
                let position = TextPosition { offset: 3, ..start };
                let layout = Layout::of_block(&document, position, serif(), &options, frame);
                let layout = layout.expect("a layout");
                let of_block = |position: TextPosition| TextPosition {
                    offset: position.offset,
                    ..start
                };
                let lines = |layout: &Layout| -> Vec<_> {
                    let lines = layout.lines().map(|line| {
                        let range = line.range();
                        let range = (of_block(range.start()), of_block(range.end()));
                        (line.page(), line.rect(), range, line.is_repeated())
                    });
                    lines.collect()
                };
                assert_eq!(lines(&layout), lines(&expected));
                let pages = |layout: &Layout| -> Vec<_> {
                    let ranges = layout.pages().map(|page| page.range());
                    ranges
                        .map(|range| (of_block(range.start()), of_block(range.end())))
                        .collect()
                };
                assert_eq!(pages(&layout), pages(&expected));
                let is_in =
                    |line: Line<'_>| (line.note(), line.block()) == (start.note, start.block);
                assert!(layout.lines().all(is_in));

                let whole = PositionRange::new(start, end_of(start));
                let rects = layout.rects(whole);
                assert_eq!(
                    rects,
                    expected.rects(PositionRange::new(
                        TextPosition::new(0, 0),
                        TextPosition::new(0, whole.end().offset)
                    ))
                );
                let end = end_of(*positions.last().expect("a block"));
                let all = PositionRange::new(TextPosition::new(0, 0), end);
                if all.start() <= whole.start() && whole.end() <= all.end() {
                    assert_eq!(layout.rects(all), rects);
                }
                // Another line can start at the same position after the mark of a note.
                let first = layout.lines().next().map(|line| {
                    let start = along(line.rect(), frame.writing_mode()).0;
                    (line.page(), line.index(), start)
                });
                for &other in positions.iter().filter(|&&other| other != start) {
                    if layout.line_count() == 0 {
                        break;
                    }
                    assert_eq!(layout.line_of(other), Some(0));
                    assert_eq!(layout.page_of(other), Some(0));
                    let caret = layout.caret(other).map(|caret| {
                        (
                            caret.page,
                            caret.line,
                            along(caret.rect, frame.writing_mode()).0,
                        )
                    });
                    assert_eq!(caret, first);
                    let end = end_of(other);
                    assert_eq!(layout.rects(PositionRange::new(other, end)), []);
                }
            }
        }
    }
}

#[test]
fn a_position_without_a_block_gives_a_layout_without_lines() {
    let mut document = Document::from_iter([Block::PageBreak]);
    document.push_note("山");
    let frame = Frame::grid(WritingMode::VerticalRl, 8, 5);
    let line_count = |document: &Document, position| {
        let layout = Layout::of_block(document, position, serif(), &options(), frame);
        layout.expect("a layout").line_count()
    };
    assert_eq!(line_count(&document, TextPosition::in_note(0, 4, 0)), 1);
    assert_eq!(line_count(&document, TextPosition::new(0, 0)), 0);
    assert_eq!(line_count(&Document::new(), TextPosition::new(0, 0)), 0);
}

#[test]
fn a_body_without_lines_is_before_the_notes() {
    let mut document = Document::from_iter([Block::PageBreak]);
    document.push_note("川川川");
    document.push_note("山");
    let frame = Frame::grid(WritingMode::VerticalRl, 8, 5);
    let layout = lay_out_notes(&document, NotePlacement::End, frame);
    let first = TextPosition::in_note(0, 0, 0);
    for position in [TextPosition::new(0, 0), TextPosition::new(3, 0)] {
        assert_eq!(layout.line_of(position), Some(0));
        assert_eq!(layout.caret(position), layout.caret(first));
    }
}

#[test]
fn notes_do_not_change_the_body() {
    let mut random = Random::new(44);
    for _ in 0..200 {
        let document = random.document_with_notes(EM);
        let options = random.options();
        for frame in random.frames(EM) {
            let [end, _, hidden] = PLACEMENTS.map(|placement| {
                let options = options.clone().with_note_placement(placement);
                let layout = Layout::new(&document, serif(), &options, frame);
                layout.expect("a layout")
            });
            let lines = |layout: &Layout| -> Vec<_> {
                let lines = layout.lines().filter(|line| line.note().is_none());
                lines
                    .map(|line| (line.page(), line.range(), line.rect()))
                    .collect()
            };
            assert_eq!(lines(&end), lines(&hidden), "{document:?}");
            let hidden_pages = hidden.pages().map(|page| page.range());
            assert!(
                hidden_pages.eq(end
                    .pages()
                    .map(|page| page.range())
                    .take(hidden.page_count()))
            );

            // Without a mark or a note, the placement makes no difference.
            let plain = Document::from_iter(document.blocks().iter().map(|block| match block {
                Block::Paragraph(paragraph) => rebuilt(paragraph, |decoration| decoration).into(),
                other => other.clone(),
            }));
            let [a, b, c] = PLACEMENTS.map(|placement| {
                let options = options.clone().with_note_placement(placement);
                let layout = Layout::new(&plain, serif(), &options, frame).expect("a layout");
                lines(&layout)
            });
            assert!(a == b && b == c);
        }
    }
}

/// Checks the places and the positions of `layout`.
fn assert_valid(document: &Document, layout: &Layout, placement: NotePlacement) {
    let mode = layout.frame().writing_mode();
    let mut ends: Vec<Option<TextPosition>> = vec![None; document.notes().len() + 1];
    let flow = |note: Option<usize>| note.map_or(0, |note| note + 1);
    // The text after a mark that has the whole line is on a line after it.
    let has_only_mark = |line: Line<'_>| {
        let mut marks = layout.note_marks();
        line.range().is_empty() && marks.any(|mark| mark.line == line.index())
    };
    for line in layout.lines() {
        // The lines of the body and of each note are in the order of the text, and without a gap.
        let range = line.range();
        assert_eq!(range.start().note, line.note());
        let end = ends[flow(line.note())].replace(range.end());
        assert!(end.is_none_or(|end| end == range.start()));
        if !has_only_mark(line) {
            assert_eq!(layout.page_of(range.start()), Some(line.page()));
            assert_eq!(layout.line_of(range.start()), Some(line.index()));
            let caret = layout.caret(range.start()).expect("a caret");
            assert_eq!(caret.line, line.index());
        }
        for rect in layout.rects(range) {
            assert_eq!(rect.line, line.index());
            let (start, end) = along(line.rect(), mode);
            let rect = along(rect.rect, mode);
            assert!(start <= rect.0 && rect.1 <= end);
        }
    }
    for (index, page) in layout.pages().enumerate() {
        let first = layout.line(page.lines().start).expect("a line");
        if !has_only_mark(first) {
            assert_eq!(layout.page_of(page.start()), Some(index));
        }
        let next = layout.page(index + 1);
        if let Some(next) = next {
            assert_eq!(page.range().end(), next.range().start());
        }
        let has_body = page
            .lines()
            .any(|line| layout.line(line).is_some_and(|line| line.note().is_none()));
        if !has_body {
            assert!(page.range().is_empty());
        }
    }
    if placement == NotePlacement::Hidden {
        assert!(layout.lines().all(|line| line.note().is_none()));
    } else {
        for (note, content) in document.notes().iter().enumerate() {
            let blocks = content.blocks().iter();
            let has_lines = blocks
                .clone()
                .any(|block| !matches!(block, Block::PageBreak));
            assert_eq!(
                ends[note + 1].is_some(),
                has_lines,
                "{note} of {document:?}"
            );
        }
    }
    for mark in layout.note_marks() {
        let note = TextPosition::in_note(mark.mark.note, 0, 0);
        let line = layout.line_of(note).expect("a line");
        if ends.get(mark.mark.note + 1).is_none_or(Option::is_none) {
            continue;
        }
        assert_eq!(layout.line(line).expect("a line").note(), note.note);
    }
}

#[test]
fn the_positions_of_a_layout_with_notes_are_valid() {
    let mut random = Random::new(45);
    for _ in 0..300 {
        let document = random.document_with_notes(EM);
        let options = random.options();
        for frame in random.frames(EM) {
            for placement in PLACEMENTS.into_iter().chain([NotePlacement::PageEnd]) {
                let options = options.clone().with_note_placement(placement);
                let layout = Layout::new(&document, serif(), &options, frame);
                assert_valid(&document, &layout.expect("a layout"), placement);
            }
        }
    }
}

#[test]
fn notes_do_not_move_the_body_off_its_places() {
    let mut random = Random::new(46);
    for _ in 0..200 {
        let count = 1 + random.below(3);
        let paragraph = |random: &mut Random| {
            let paragraph = random.japanese_paragraph();
            let paragraph = with_decorations(&paragraph, |copy, text, decoration| {
                copy.decorated(text, decoration)
                    .note_mark("1", random.below(count))
            });
            Block::from(paragraph)
        };
        let blocks: Vec<Block> = (0..4).map(|_| paragraph(&mut random)).collect();
        let mut document = Document::from_iter(blocks);
        for _ in 0..count {
            document.push_note(Note::from_iter([paragraph(&mut random)]));
        }
        for mode in MODES {
            let characters = 6 + random.below(30) as u32;
            let lines = 1 + random.below(20) as u32;
            let frame = Frame::grid(mode, characters, lines);
            for placement in PLACEMENTS {
                let layout = lay_out_notes(&document, placement, frame);
                let band = layout.metrics().annotation_band;
                for page in layout.pages() {
                    let mut last_end = 0.0;
                    for line in page.lines().filter_map(|line| layout.line(line)) {
                        let (start, end) = across(&layout, line.rect());
                        assert!(start >= last_end - 0.01, "{start} {last_end}");
                        last_end = end;
                        if line.note().is_none() {
                            let place = (start - band) / (LINE_HEIGHT * EM);
                            assert!(is_near(place, place.round()), "{place}");
                        }
                    }
                    assert!(last_end <= page_extent(&layout) + 0.01);
                }
            }
        }
    }
}

#[test]
fn a_position_in_a_hidden_note_is_at_its_mark() {
    let paragraph = Paragraph::from("山川").note_mark("1", 1).text("山");
    let second = Paragraph::from("山")
        .note_mark("1", 0)
        .text("\n川")
        .note_mark("1", 1);
    let document = with_notes([paragraph.into(), second.into()], ["川", "川", "川"]);
    for mode in MODES {
        let layout = lay_out_notes(&document, NotePlacement::Hidden, Frame::grid(mode, 9, 1));
        let at = |note| TextPosition::in_note(note, 0, 0);
        for (note, line) in [(0, 1), (1, 0), (2, 2), (3, 2)] {
            assert_eq!(layout.line_of(at(note)), Some(line), "{note}");
            assert_eq!(layout.page_of(at(note)), Some(line), "{note}");
        }
        let caret = layout.caret(at(1)).expect("a caret");
        assert!(is_near(along(caret.rect, mode).0, 2.0 * EM), "{caret:?}");
        assert_eq!(
            layout.rects(PositionRange::new(at(1), TextPosition::in_note(1, 0, 3))),
            []
        );
    }
}

#[test]
fn the_values_of_the_notes_are_checked() {
    let frame = Frame::grid(WritingMode::HorizontalTb, 9, 9);
    let lay_out = |document: &Document, options: &LayoutOptions| {
        Layout::new(document, serif(), options, frame).expect_err("the value is wrong")
    };
    let document = with_notes([body().into()], ["川"]);
    for (name, options, value) in [
        ("note_scale", options().with_note_scale(0.0), 0.0),
        (
            "note_scale",
            options().with_note_scale(f32::INFINITY),
            f32::INFINITY,
        ),
        ("note_indent", options().with_note_indent(-1.0), -1.0),
        (
            "note_indent",
            options().with_note_indent(f32::INFINITY),
            f32::INFINITY,
        ),
    ] {
        assert_eq!(
            lay_out(&document, &options),
            LayoutError::InvalidOption { name, value }
        );
    }
    let wrong = |text: &str| Paragraph::from("山").decorated(text, scale(-1.0));
    let error = |position| LayoutError::InvalidDocument {
        position,
        name: "scale",
        value: -1.0,
    };
    let notes = with_notes([body().into()], [body(), wrong("川")]);
    let hidden = options().with_note_placement(NotePlacement::Hidden);
    for options in [options(), hidden] {
        let position = TextPosition::in_note(1, 0, 3);
        assert_eq!(lay_out(&notes, &options), error(position));
    }
    let both = with_notes([wrong("川").into()], [wrong("川")]);
    assert_eq!(lay_out(&both, &options()), error(TextPosition::new(0, 3)));
    let alone = Layout::of_note(&both, 5, serif(), &options(), frame);
    assert_eq!(
        alone.expect_err("the value is wrong"),
        error(TextPosition::new(0, 3))
    );
}

#[test]
fn the_lines_of_a_note_end_where_those_of_the_body_end() {
    let mut random = Random::new(901);
    let mut compared = 0;
    for _ in 0..200 {
        let body = Paragraph::from(&*"山".repeat(60)).note_mark("1", 0);
        let mut document = Document::from_iter([body.into()]);
        document.push_note(Note::from(Paragraph::from(&*"川".repeat(200))));
        let options = options()
            .with_note_scale(*random.pick(&[0.5, 0.6, 0.7, 0.8, 0.9]))
            .with_note_indent(*random.pick(&[0.0, 0.5, 1.0, 1.5]));
        for mode in MODES {
            for placement in [
                NotePlacement::End,
                NotePlacement::AfterParagraph,
                NotePlacement::PageEnd,
            ] {
                let options = options.clone().with_note_placement(placement);
                let frame = Frame::grid(mode, 6 + random.below(20) as u32, 10);
                let layout = Layout::new(&document, serif(), &options, frame).expect("a layout");
                let end_of = |line: koton::Line<'_>| along(line.rect(), mode).1;
                let body_end = end_of(layout.line(0).expect("a line"));
                let notes: Vec<_> = layout
                    .lines()
                    .filter(|line| line.note().is_some())
                    .collect();
                for &line in &notes[..notes.len() - 1] {
                    let end = end_of(line);
                    assert!(
                        (end - body_end).abs() < 0.02 * EM,
                        "{end} {body_end} {options:?} {frame:?}"
                    );
                    compared += 1;
                }
            }
        }
    }
    assert!(compared > 5000, "{compared}");
}
