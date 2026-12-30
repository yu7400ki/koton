//! Headings and the pages that they stand on.

use koton::{Block, Document, Frame, Heading, Image, Layout, Paragraph, ParagraphFormat, Size};

use crate::fixtures::serif;
use crate::random::Random;
use crate::support::*;

fn heading(text: &str) -> Paragraph {
    Paragraph::from(text).with_heading(1)
}

fn lines(count: usize) -> Block {
    let text = vec!["山"; count].join("\n");
    Paragraph::from(text.as_str()).into()
}

/// Returns the pages of the lines and the images on pages of 5 lines with 7 characters.
fn pages(blocks: &[Block]) -> Vec<usize> {
    let document = Document::from_iter(blocks.iter().cloned());
    let [horizontal, vertical] = MODES.map(|mode| {
        let frame = Frame::grid(mode, 7, 5);
        let layout = Layout::new(&document, &serif(), &options(), frame).expect("a layout");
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
            Block::Paragraph(paragraph) => {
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
            let layout = Layout::new(&document, &serif(), &options(), frame).expect("a layout");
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
    for index in 0..1500 {
        let options = random.options();
        let document = random.document(options.font_size());
        let blocks = document.blocks();
        let frame = Frame::grid(MODES[index % 2], 14, 2 + random.below(16) as u32);
        let lay_out = |blocks: &[Block]| {
            let document = Document::from_iter(blocks.iter().cloned());
            Layout::new(&document, &serif(), &options, frame).expect("a layout")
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
            if paragraph.heading().is_none() {
                continue;
            }
            let start = lines.iter().position(|line| line.block() == first);
            let start = start.expect("a heading has a line");
            let is_heading = |line: &koton::Line<'_>| match &blocks[line.block()] {
                Block::Paragraph(paragraph) => paragraph.heading().is_some(),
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
            // The heading, what is between, and the text need more than an empty page.
            let alone = lay_out(&blocks[first..=content.block()]);
            let last = alone.lines().nth(content.index() - start).expect("a line");
            assert!(last.page() > 0, "document {index}, block {first}");
        }
    }
    assert!(together > 100 && apart > 20, "{together} and {apart}");
}
