//! Headings and the pages that they stand on.

use koton::{
    Block, Document, Frame, Heading, Image, Layout, Paragraph, ParagraphFormat, PositionRange,
    Role, Size, TextPosition, WritingMode,
};

use crate::fixtures::{minimal_fonts, serif};
use crate::random::Random;
use crate::support::*;

fn heading(text: &str) -> Paragraph {
    Paragraph::from(text).with_heading(1)
}

fn lines(count: usize) -> Block {
    let text = vec!["山"; count].join("\n");
    Paragraph::from(text.as_str()).into()
}

/// Returns whether all of `paragraph` is a heading.
fn is_display_heading(paragraph: &Paragraph) -> bool {
    let heading = paragraph.heading();
    heading.is_some_and(|heading| heading.bytes.end == paragraph.as_str().len())
}

/// Returns the pages of the lines and the images on pages of 5 lines with 7 characters.
fn pages(blocks: &[Block]) -> Vec<usize> {
    let document = Document::from_iter(blocks.iter().cloned());
    let [horizontal, vertical] = MODES.map(|mode| {
        let frame = Frame::grid(mode, 7, 5);
        let layout = Layout::new(&document, serif(), &options(), frame).expect("a layout");
        layout.lines().map(|line| line.page()).collect::<Vec<_>>()
    });
    assert_eq!(horizontal, vertical);
    horizontal
}

/// Returns an image as wide as a line that takes `count` places.
fn image(count: usize) -> Block {
    let extent = (count as f32 - 0.5) * LINE_HEIGHT * EM;
    let size = Size {
        width: extent,
        height: extent,
    };
    Image::new("image", Some(size)).into()
}

#[test]
fn a_heading_has_a_level_and_a_title() {
    let found = |paragraph: Paragraph| {
        let heading = paragraph.heading();
        heading.map(|Heading { level, bytes, .. }| (level, bytes))
    };
    assert_eq!(found(heading("山川")), Some((1, 0..6)));
    assert_eq!(
        found(Paragraph::from("山").with_heading(3)),
        Some((3, 0..3))
    );
    assert_eq!(
        found(Paragraph::from("山").with_heading(0)),
        Some((1, 0..3))
    );
    // The text that is appended later is a part of the title.
    let paragraph = Paragraph::from("山").with_heading(2).ruby("川", "か");
    assert_eq!(found(paragraph), Some((2, 0..6)));
    assert_eq!(found(body()), None);
    assert_eq!(found(heading("")), None);
    let run_in = Paragraph::from("山川").with_run_in_heading(0);
    assert_eq!(found(run_in.clone()), Some((1, 0..6)));
    assert_eq!(found(run_in.text("山")), Some((1, 0..6)));
    let without_title = Paragraph::new().with_run_in_heading(1).text("山");
    assert_eq!(found(without_title), None);
    // The last call is the one that counts.
    let whole = Paragraph::from("山").with_run_in_heading(1).text("川");
    assert_eq!(found(whole.with_heading(2)), Some((2, 0..6)));
}

/// Returns the starts in ems of the characters of the first line of `title` with `text` after it.
fn run_in(title: Paragraph, text: &str, mode: WritingMode) -> Vec<f32> {
    let paragraph = title.with_run_in_heading(1).text(text);
    let characters = paragraph.as_str().to_owned();
    let layout = lay_out([paragraph], Frame::grid(mode, 12, 5));
    let end = layout.line(0).expect("a line").range().end().offset;
    let offsets = characters.char_indices().map(|(offset, _)| offset);
    offsets
        .take_while(|&offset| offset < end)
        .map(|offset| {
            let caret = layout.caret(TextPosition::new(0, offset)).expect("a line");
            match mode {
                WritingMode::HorizontalTb => caret.rect.left / EM,
                WritingMode::VerticalRl => caret.rect.top / EM,
            }
        })
        .collect()
}

#[test]
fn text_follows_a_run_in_heading_after_one_em() {
    let plain = |text: &str| Paragraph::from(text);
    for mode in MODES {
        let assert_starts = |title: Paragraph, text: &str, expected: &[f32]| {
            let starts = run_in(title.clone(), text, mode);
            let is_equal = starts.len() == expected.len()
                && starts.iter().zip(expected).all(|(&a, &b)| is_near(a, b));
            assert!(is_equal, "{title:?} {text}: {starts:?} in {mode:?}");
        };
        assert_starts(plain("山"), "川山", &[0.0, 2.0, 3.0]);
        // The space is not added to that of the punctuation.
        assert_starts(plain("山」"), "川", &[0.0, 1.0, 2.5]);
        assert_starts(plain("山"), "「川", &[0.0, 2.0, 2.5]);
        // The text has its own space.
        assert_starts(plain("山"), "　川", &[0.0, 1.0, 2.0]);
        // The space depends on the font size of the paragraph, not on that of the title.
        let large = Paragraph::new().decorated("山", scale(2.0));
        assert_starts(large, "川", &[0.0, 3.0]);
        // The numbers are two words.
        assert_starts(plain("1"), "2", &run_in(plain("1"), "2山", mode)[..2]);
    }
    // Two digits of one word share one em of a vertical line.
    let starts = run_in(plain("第1"), "2山", WritingMode::VerticalRl);
    assert!(is_near(starts[2] - starts[1], 2.0), "{starts:?}");
}

#[test]
fn the_space_after_a_run_in_heading_does_not_change_with_the_line() {
    let mut random = Random::new(53);
    let mut compared = 0;
    for index in 0..300 {
        let title = random.japanese_paragraph().text("山");
        let start = title.as_str().len();
        let paragraph = title
            .with_run_in_heading(1)
            .text("川山山山山山山山山山山山山山");
        for mode in MODES {
            let layout = lay_out([paragraph.clone()], Frame::grid(mode, 20, 9));
            let ruby = |run: &koton::Run| run.decoration.ruby.is_some();
            if paragraph.runs().iter().any(ruby) {
                continue;
            }
            let rect = |start| {
                let position = |offset| TextPosition::new(0, offset);
                layout.rects(PositionRange::new(position(start), position(start + 3)))[0]
            };
            let (title, text) = (rect(start - 3), rect(start));
            if title.line != text.line {
                continue;
            }
            // The last character of the title is 1 em long as well.
            let distance = (along(text.rect, mode).0 - along(title.rect, mode).0) / EM;
            assert!(is_near(distance, 2.0), "document {index}: {distance}");
            compared += 1;
        }
    }
    assert!(compared > 50, "{compared} spaces are compared");
}

#[test]
fn a_line_can_end_between_a_run_in_heading_and_the_text() {
    for mode in MODES {
        let lay_out = |title: &str, text: &str| {
            let paragraph = Paragraph::from(title).with_run_in_heading(1).text(text);
            let layout = lay_out([paragraph], Frame::grid(mode, 7, 5));
            let starts = layout.lines().map(|line| line.range().start().offset);
            let start = layout.line(1).map(|line| along(line.rect(), mode).0);
            (starts.collect::<Vec<_>>(), start)
        };
        // The space is not at the start of the line.
        assert_eq!(lay_out("山山山山山山山", "川"), (vec![0, 21], Some(0.0)));
        assert_eq!(lay_out("山山山山山山", "川"), (vec![0, 18], Some(0.0)));
        // A bracket that closes does not start a line.
        assert_eq!(lay_out("山山山山山山", "）").0, [0, 15]);
        // The letters are two words.
        assert_eq!(lay_out("abcabcabc", "abcabcabc").0, [0, 9]);
    }
}

#[test]
fn a_run_in_heading_can_be_at_the_end_of_a_page() {
    let paragraph = Paragraph::from("山").with_run_in_heading(1).text("川\n山");
    assert_eq!(pages(&[lines(4), paragraph.into()]), [0, 0, 0, 0, 0, 1]);
    // Without text after it, it is like other headings.
    let alone = Paragraph::from("山").with_run_in_heading(1);
    assert_eq!(
        pages(&[lines(4), alone.into(), lines(1)]),
        [0, 0, 0, 0, 1, 1]
    );
}

#[test]
fn a_line_end_is_between_a_run_in_heading_and_the_text() {
    for (title, text) in [("山\n", "川"), ("山", "\n川"), ("山\n川", "山")] {
        for mode in MODES {
            let paragraph = Paragraph::from(title).with_run_in_heading(1).text(text);
            let layout = lay_out([paragraph.clone()], Frame::grid(mode, 7, 5));
            assert_eq!(layout.line_count(), 2, "{title:?} {text:?}");
            let last = layout.line(1).expect("a line").rect();
            let (start, end) = along(last, mode);
            let expected = if title.ends_with('川') { 3.0 } else { 1.0 };
            assert!(
                is_near(start, 0.0) && is_near(end / EM, expected),
                "{title:?}"
            );
        }
    }
}

#[test]
fn a_heading_is_on_the_page_of_the_text_after_it() {
    let title = || heading("山").into();
    assert_eq!(pages(&[lines(3), title(), lines(1)]), [0, 0, 0, 0, 0]);
    assert_eq!(pages(&[lines(4), title(), lines(1)]), [0, 0, 0, 0, 1, 1]);
    // Only the first line shares the page.
    assert_eq!(pages(&[lines(3), title(), lines(2)]), [0, 0, 0, 0, 0, 1]);
    // A paragraph that is no heading ends a page.
    assert_eq!(pages(&[lines(4), lines(1), lines(1)]), [0, 0, 0, 0, 0, 1]);
}

#[test]
fn a_heading_is_on_the_page_of_the_image_after_it() {
    let title = || heading("山").into();
    assert_eq!(pages(&[lines(2), title(), image(2)]), [0, 0, 0, 0]);
    assert_eq!(pages(&[lines(3), title(), image(2)]), [0, 0, 0, 1, 1]);
    // The image needs a page of its own.
    assert_eq!(pages(&[lines(3), title(), image(5)]), [0, 0, 0, 0, 1]);
}

#[test]
fn lines_without_text_do_not_separate_a_heading_from_the_text() {
    let title = || heading("山").into();
    let paragraph = |text: &str| Block::from(Paragraph::from(text));
    for blank in ["", "　", "　 "] {
        assert_eq!(
            pages(&[lines(3), title(), paragraph(blank), lines(1)]),
            [0, 0, 0, 1, 1, 1],
            "{blank:?}"
        );
    }
    assert_eq!(
        pages(&[lines(3), title(), paragraph("\n山")]),
        [0, 0, 0, 1, 1, 1]
    );
    assert_eq!(
        pages(&[lines(2), title(), paragraph("\n山")]),
        [0, 0, 0, 0, 0]
    );
    // The space of the paragraphs counts as well.
    let spaced = |format| Block::from(heading("山").with_format(format));
    let after = ParagraphFormat::new().with_lines_after(1);
    assert_eq!(
        pages(&[lines(3), spaced(after.clone()), lines(1)]),
        [0, 0, 0, 1, 1]
    );
    assert_eq!(pages(&[lines(2), spaced(after), lines(1)]), [0, 0, 0, 0]);
}

#[test]
fn headings_that_follow_each_other_are_on_one_page() {
    let title = || Block::from(heading("山"));
    assert_eq!(
        pages(&[lines(3), title(), title(), lines(1)]),
        [0, 0, 0, 1, 1, 1]
    );
    // Six lines do not fit. The first heading stays, and the others are with the text.
    let mut blocks = vec![lines(1)];
    blocks.extend((0..5).map(|_| title()));
    blocks.push(lines(1));
    assert_eq!(pages(&blocks), [0, 0, 1, 1, 1, 1, 1]);
}

#[test]
fn a_heading_is_not_divided_between_two_pages() {
    let wrapped = || Block::from(heading("山\n川\n山"));
    assert_eq!(pages(&[lines(3), wrapped()]), [0, 0, 0, 1, 1, 1]);
    assert_eq!(pages(&[lines(2), wrapped()]), [0, 0, 0, 0, 0]);
    // The heading and the text do not fit on a page together.
    let long = || Block::from(heading("山\n川\n山\n川\n山"));
    assert_eq!(pages(&[lines(1), long(), lines(1)]), [0, 1, 1, 1, 1, 1, 2]);
    // No page holds the heading, so its first lines are after the text.
    let longest = heading("山\n川\n山\n川\n山\n川").into();
    assert_eq!(
        pages(&[lines(3), longest, lines(1)]),
        [0, 0, 0, 0, 0, 1, 1, 1, 1, 1]
    );
}

#[test]
fn a_heading_before_the_end_of_a_page_or_the_document_stays() {
    let title = || Block::from(heading("山"));
    assert_eq!(pages(&[lines(4), title()]), [0; 5]);
    assert_eq!(
        pages(&[lines(4), title(), Block::PageBreak, lines(1)]),
        [0, 0, 0, 0, 0, 1]
    );
    let empty = || Block::from(Paragraph::new());
    assert_eq!(pages(&[lines(4), title(), empty()]), [0, 0, 0, 0, 0, 1]);
}

#[test]
fn a_heading_in_the_place_of_lines_is_on_the_page_of_the_text() {
    let format = ParagraphFormat::new().with_scale(1.6).with_line_span(3);
    let title = || Block::from(heading("山").with_format(format.clone()));
    assert_eq!(pages(&[lines(1), title(), lines(1)]), [0, 0, 0]);
    assert_eq!(pages(&[lines(2), title(), lines(1)]), [0, 0, 1, 1]);
}

#[test]
fn a_surface_has_headings_where_paragraphs_are() {
    let mut random = Random::new(51);
    for _ in 0..100 {
        let font_size = 16.0;
        let document = random.document(font_size);
        let plain = document.blocks().iter().map(|block| match block {
            Block::Paragraph(paragraph) if is_display_heading(paragraph) => {
                let copy = Paragraph::new().with_format(paragraph.format().clone());
                let text = paragraph.as_str();
                let runs = paragraph.runs().iter().cloned();
                runs.fold(copy, |copy, run| {
                    copy.decorated(&text[run.bytes], run.decoration)
                })
                .into()
            }
            other => other.clone(),
        });
        let frame = Frame::continuous(200.0);
        let [with, without] = [document.clone(), plain.collect()].map(|document| {
            let layout = Layout::new(&document, serif(), &options(), frame).expect("a layout");
            layout.lines().map(|line| line.rect()).collect::<Vec<_>>()
        });
        assert_eq!(with, without);
    }
}

/// Checks the pages of the headings of any document against the rule that defines them.
#[test]
fn a_heading_that_stands_alone_does_not_fit_with_the_text() {
    let mut random = Random::new(52);
    let (mut together, mut apart) = (0, 0);
    for index in 0..2500 {
        let options = random.options();
        let document = random.document(options.font_size());
        let blocks = document.blocks();
        let frame = Frame::grid(MODES[index % 2], 14, 2 + random.below(16) as u32);
        let lay_out = |blocks: &[Block]| {
            let document = Document::from_iter(blocks.iter().cloned());
            Layout::new(&document, serif(), &options, frame).expect("a layout")
        };
        let layout = lay_out(blocks);
        let lines: Vec<_> = layout.lines().collect();
        let has_text = |line: &koton::Line<'_>| match &blocks[line.block()] {
            Block::Paragraph(_) => {
                let text = document.text(line.range());
                text.contains(|character: char| !character.is_whitespace())
            }
            _ => true,
        };
        for (first, block) in blocks.iter().enumerate() {
            let Block::Paragraph(paragraph) = block else {
                continue;
            };
            if !is_display_heading(paragraph) {
                continue;
            }
            let start = lines.iter().position(|line| line.block() == first);
            let start = start.expect("a heading has a line");
            let is_heading = |line: &koton::Line<'_>| match &blocks[line.block()] {
                Block::Paragraph(paragraph) => is_display_heading(paragraph),
                _ => false,
            };
            let content = lines[start..]
                .iter()
                .find(|line| !is_heading(line) && has_text(line));
            let end_of_page = blocks[first..]
                .iter()
                .position(|block| *block == Block::PageBreak)
                .map_or(blocks.len(), |count| first + count);
            let Some(content) = content.filter(|line| line.block() < end_of_page) else {
                continue;
            };
            if content.page() == lines[start].page() {
                together += 1;
                continue;
            }
            apart += 1;
            // The heading, what is between, and the text need more than an empty page. All of a
            // figure counts.
            let figure = figure_of(blocks, content.block());
            let end = figure.map_or(content.block() + 1, |figure| figure.end);
            let alone = lay_out(&blocks[first..end]);
            let last = alone.lines().nth(content.index() - start).expect("a line");
            assert!(last.page() > 0, "document {index}, block {first}");
        }
    }
    assert!(together > 50 && apart > 50, "{together} and {apart}");
}

#[test]
fn a_dash_after_a_run_in_heading_is_another_dash() {
    let fonts = minimal_fonts();
    let (_, font) = fonts
        .iter()
        .find(|(name, _)| *name == "no-dash-characters.ttf")
        .expect("the font without dashes");
    let title = Paragraph::from("山――").with_run_in_heading(1);
    let document = Document::from_iter([title.text("――川").into()]);
    for mode in MODES {
        let frame = Frame::grid(mode, 12, 5);
        let layout = Layout::new(&document, font, &options(), frame).expect("a layout");
        let dashes: Vec<_> = layout
            .shapes()
            .map(|shape| along(shape.rect, mode))
            .collect();
        let [(first_start, first_end), (start, end)] = dashes[..] else {
            panic!("{dashes:?} are not two dashes in {mode:?}");
        };
        let sides = [first_start, first_end, start, end].map(|side| side / EM);
        let is_equal = |(a, b): (f32, f32)| is_near(a, b);
        assert!(
            sides.into_iter().zip([1.0, 3.0, 4.0, 6.0]).all(is_equal),
            "{sides:?} in {mode:?}"
        );
    }
}

/// The role and the index of a glyph, and its place in ems along its line and across it.
type GlyphOnLine = (Role, u32, f32, f32);

/// Returns the range of each line with the glyphs on it.
fn glyphs_of_lines(layout: &Layout) -> Vec<(PositionRange, Vec<GlyphOnLine>)> {
    let mode = layout.frame().writing_mode();
    let em = layout.metrics().font_size;
    let mut lines: Vec<_> = layout
        .lines()
        .map(|line| (line.range(), Vec::new()))
        .collect();
    for run in layout.glyph_runs() {
        for index in run.lines() {
            let line = layout.line(index).expect("a line").rect();
            let glyphs: Vec<_> = run.glyphs().collect();
            lines[index]
                .1
                .extend(glyphs[run.glyphs_of_line(index)].iter().map(|glyph| {
                    let origin = glyph.origin();
                    let (along, across) = match mode {
                        WritingMode::HorizontalTb => (origin.x, origin.y - line.top),
                        WritingMode::VerticalRl => (origin.y, line.right - origin.x),
                    };
                    (run.role(), glyph.id(), along / em, across / em)
                }));
        }
    }
    lines
}

#[test]
fn the_level_of_a_heading_does_not_change_its_lines() {
    let mut random = Random::new(903);
    let mut compared = 0;
    for _ in 0..400 {
        let options = random.options();
        let paragraphs = random.paragraphs();
        let plain = paragraphs
            .iter()
            .all(|paragraph| paragraph.heading().is_none() && paragraph.caption().is_none());
        if !plain {
            continue;
        }
        let levels: Vec<u8> = paragraphs.iter().map(|_| random.below(7) as u8).collect();
        let with_levels = paragraphs.iter().zip(&levels).map(|(paragraph, &level)| {
            let paragraph = paragraph.clone();
            // The others stay text, with which the headings share a page.
            Block::from(if level == 0 {
                paragraph
            } else {
                paragraph.with_heading(level)
            })
        });
        let headings: Document = with_levels.collect();
        let document: Document = paragraphs.iter().cloned().map(Block::from).collect();
        for frame in random.frames(options.font_size()) {
            let lines = |document: &Document| {
                let layout = Layout::new(document, serif(), &options, frame).expect("a layout");
                glyphs_of_lines(&layout)
            };
            let (actual, expected) = (lines(&headings), lines(&document));
            assert_eq!(actual.len(), expected.len(), "{paragraphs:?} {levels:?}");
            for (actual, expected) in actual.iter().zip(&expected) {
                assert_eq!(actual.0, expected.0, "{paragraphs:?} {levels:?}");
                let is_equal = actual.1.len() == expected.1.len()
                    && actual.1.iter().zip(&expected.1).all(|(a, b)| {
                        (a.0, a.1) == (b.0, b.1) && is_near(a.2, b.2) && is_near(a.3, b.3)
                    });
                assert!(is_equal, "{actual:?} {expected:?} {levels:?} {frame:?}");
                compared += 1;
            }
        }
    }
    assert!(compared > 5000, "{compared}");
}
