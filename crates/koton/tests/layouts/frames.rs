//! What holds for the lines and the images of every frame.

use std::fmt::Debug;

use icu_segmenter::GraphemeClusterSegmenter;
use koton::{
    Block, Decoration, Document, Emphasis, Font, Frame, GlyphRun, Item, Layout, LayoutOptions,
    LineAdjustment, NotePlacement, Paragraph, Point, PositionRange, Rect, TextAlignment,
    TextOrientation, TextPosition, Underline, WritingMode,
};
use read_fonts::model::glyph::outline::{DrawMemory, DrawOptions, PathSink};
use read_fonts::types::GlyphId;

use crate::fixtures::{fonts, minimal_fonts, serif};
use crate::random::Random;
use crate::support::{across, figure_of, rebuilt};

const MODES: [WritingMode; 2] = [WritingMode::HorizontalTb, WritingMode::VerticalRl];

fn lay_out(document: &Document, font: &Font, options: &LayoutOptions, frame: Frame) -> Layout {
    Layout::new(document, font, options, frame).expect("a layout")
}

/// Returns the number and the origin of every glyph of each line, and the rectangle of the line.
fn lines(layout: &Layout) -> Vec<(Rect, Vec<(u32, Point)>)> {
    let glyphs = |item| match item {
        Item::Glyphs(run) => run
            .glyphs()
            .map(|glyph| (glyph.id(), glyph.origin()))
            .collect(),
        _ => Vec::new(),
    };
    layout
        .lines()
        .map(|line| (line.rect(), line.items().flat_map(glyphs).collect()))
        .collect()
}

/// Checks that the ranges of the lines and the pages meet and cover the paragraphs.
fn check_ranges(document: &Document, layout: &Layout, context: &str) {
    let mut next_line = 0;
    for page in layout.pages() {
        let lines = page.lines();
        assert_eq!(lines.start, next_line, "{context}");
        assert!(
            !lines.is_empty(),
            "{context}: page {} is empty",
            page.index()
        );
        for line in lines.clone() {
            let line = layout.line(line).expect("the page has the line");
            assert_eq!(line.page(), page.index(), "{context}");
        }
        let range = |index| layout.line(index).expect("a line").range();
        let expected = PositionRange::new(range(lines.start).start(), range(lines.end - 1).end());
        assert_eq!(page.range(), expected, "{context}");
        next_line = lines.end;
    }
    assert_eq!(next_line, layout.line_count(), "{context}");

    let ranges: Vec<_> = layout.lines().map(|line| line.range()).collect();
    for (range, next) in ranges.iter().zip(&ranges[1.min(ranges.len())..]) {
        assert!(range.start() < next.start(), "{context}");
        assert_eq!(range.end(), next.start(), "{context}");
    }
    for (block, content) in document.blocks().iter().enumerate() {
        let starts: Vec<_> = ranges
            .iter()
            .map(|range| range.start())
            .filter(|start| start.block == block)
            .collect();
        let is_line = !matches!(content, Block::PageBreak);
        let first = is_line.then_some(TextPosition::new(block, 0));
        assert_eq!(starts.first().copied(), first, "{context}: block {block}");
        if matches!(content, Block::Image(_)) {
            assert_eq!(starts.len(), 1, "{context}: block {block}");
        }
    }
}

#[test]
fn lines_without_a_common_end_ignore_how_others_reach_it() {
    let mut random = Random::new(12);
    let font = serif();
    for index in 0..100 {
        let options = random.options().with_alignment(TextAlignment::Start);
        let document = random.document(options.font_size());
        for frame in random.frames(options.font_size()) {
            let expected = lines(&lay_out(&document, &font, &options, frame));
            for adjustment in [LineAdjustment::LeastChange, LineAdjustment::ShrinkFirst] {
                for hangs in [false, true] {
                    let options = options
                        .clone()
                        .with_line_adjustment(adjustment)
                        .with_hanging_punctuation(hangs);
                    let layout = lay_out(&document, &font, &options, frame);
                    assert!(lines(&layout) == expected, "document {index} {frame:?}");
                }
            }
        }
    }
}

#[test]
fn orientations_change_vertical_lines_only() {
    let mut random = Random::new(13);
    let font = serif();
    let mut changed = 0;
    for _ in 0..200 {
        let options = random.options();
        let document = random.document(options.font_size());
        let blocks = document.blocks().iter().cloned();
        let turned: Document = blocks
            .map(|block| match block {
                Block::Paragraph(paragraph) => rebuilt(&paragraph, |mut decoration| {
                    let orientation = &mut decoration.orientation;
                    *orientation = orientation.map(|_| TextOrientation::Sideways);
                    decoration
                })
                .into(),
                block => block,
            })
            .collect();
        for frame in random.frames(options.font_size()) {
            let layouts =
                [&document, &turned].map(|document| lay_out(document, &font, &options, frame));
            let is_equal = lines(&layouts[0]) == lines(&layouts[1]);
            if frame.writing_mode() == WritingMode::HorizontalTb {
                assert!(is_equal, "{frame:?}");
            } else {
                changed += usize::from(!is_equal);
            }
        }
    }
    assert!(changed > 0);
}

#[test]
fn japanese_lines_end_at_the_same_characters_in_both_writing_modes() {
    let mut random = Random::new(5);
    let fonts = fonts();
    for index in 0..1500 {
        let font = &fonts[index % 2].1;
        let options = random.options();
        let document = Document::from_iter([random.japanese_paragraph().into()]);
        let characters = 1 + random.below(30) as u32;
        let [horizontal, vertical] = MODES.map(|mode| {
            let layout = lay_out(&document, font, &options, Frame::grid(mode, characters, 10));
            let ranges: Vec<PositionRange> = layout.lines().map(|line| line.range()).collect();
            ranges
        });
        assert_eq!(
            horizontal, vertical,
            "{document:?} at {characters} with {options:?}"
        );
    }
}

#[test]
fn twice_the_lengths_give_the_same_lines_twice_as_large() {
    let mut random = Random::new(6);
    let fonts = fonts();
    for index in 0..400 {
        let font = &fonts[index % 2].1;
        let blocks = random.paragraphs().into_iter().map(Block::from);
        let document: Document = blocks.collect();
        let options = random.options();
        let font_size = options.font_size();
        let larger = LayoutOptions::new(2.0 * font_size)
            .with_line_height(2.0 * options.line_height())
            .with_alignment(options.alignment())
            .with_line_adjustment(options.line_adjustment())
            .with_hanging_punctuation(options.hanging_punctuation());
        let mut length = || font_size * (1.0 + 30.0 * random.fraction());
        let (width, height) = (length(), length());
        for mode in MODES {
            let [layout, double] = [(&options, 1.0), (&larger, 2.0)].map(|(options, scale)| {
                let frame = Frame::page(mode, scale * width, scale * height);
                lay_out(&document, font, options, frame)
            });
            let context = format!("{document:?} at {width} by {height}, {mode:?}, {options:?}");
            let ranges = |layout: &Layout| -> Vec<(usize, PositionRange)> {
                let lines = layout.lines();
                lines.map(|line| (line.page(), line.range())).collect()
            };
            assert_eq!(ranges(&layout), ranges(&double), "{context}");
            for (line, double) in lines(&layout).iter().zip(&lines(&double)) {
                assert_eq!(line.1.len(), double.1.len(), "{context}");
                for ((id, origin), (double_id, double)) in line.1.iter().zip(&double.1) {
                    let tolerance = 1e-3 * font_size.max(1.0);
                    let is_twice = (2.0 * origin.x - double.x).abs() < tolerance
                        && (2.0 * origin.y - double.y).abs() < tolerance;
                    assert!(
                        id == double_id && is_twice,
                        "{context}: {origin:?} {double:?}"
                    );
                }
            }
        }
    }
}

#[test]
fn lines_and_pages_cover_the_document() {
    let mut random = Random::new(11);
    let fonts: Vec<_> = fonts().into_iter().chain(minimal_fonts()).collect();
    for index in 0..300 {
        let options = random.options();
        let document = random.document(options.font_size());
        let (name, font) = &fonts[random.below(fonts.len())];
        for frame in random.frames(options.font_size()) {
            let layout = lay_out(&document, font, &options, frame);
            let context = format!("document {index}, {name}, {options:?}, {frame:?}");
            check_ranges(&document, &layout, &context);
        }
    }
}

#[test]
fn the_order_of_the_calls_does_not_matter() {
    let emphasis = Emphasis::Standard;
    let decorations = [
        Decoration::new().with_ruby("やま").with_emphasis(emphasis),
        Decoration::new().with_emphasis(emphasis).with_ruby("やま"),
        Decoration::new()
            .with_ruby("かわ")
            .with_emphasis(emphasis)
            .with_ruby("やま"),
    ];
    let options = [
        LayoutOptions::new(16.0).with_line_height(30.0),
        LayoutOptions::new(16.0)
            .with_line_height(20.0)
            .with_line_height(30.0),
    ];
    let mut layouts = Vec::new();
    for decoration in decorations {
        let paragraph = Paragraph::new()
            .text("朝の")
            .decorated("山", decoration)
            .text("で");
        let document = Document::from_iter([paragraph.into()]);
        for options in &options {
            let frame = Frame::grid(MODES[1], 3, 4);
            let layout = lay_out(&document, &serif(), options, frame);
            layouts.push((lines(&layout), layout.page_size()));
        }
    }
    assert_eq!(layouts.len(), 6);
    assert!(layouts.iter().all(|layout| *layout == layouts[0]));
}

#[test]
fn a_document_without_blocks_has_no_pages() {
    for frame in [Frame::grid(MODES[0], 5, 5), Frame::continuous(100.0)] {
        let layout = lay_out(&Document::new(), &serif(), &LayoutOptions::new(16.0), frame);
        assert_eq!((layout.page_count(), layout.line_count()), (0, 0));
    }
}

#[test]
fn line_ends_in_a_paragraph_and_paragraphs_give_the_same_lines() {
    let mut random = Random::new(12);
    let fonts = fonts();
    for index in 0..300 {
        let paragraphs = random.paragraphs();
        let line_end = ["\n", "\r\n", "\r"][random.below(3)];
        let mut joined = Paragraph::new();
        for (index, paragraph) in paragraphs.iter().enumerate() {
            if index > 0 {
                joined = joined.text(line_end);
            }
            for run in paragraph.runs() {
                let text = &paragraph.as_str()[run.bytes.clone()];
                joined = joined.decorated(text, run.decoration.clone());
            }
        }
        let separate = Document::from_iter(paragraphs.into_iter().map(Block::from));
        let joined = Document::from_iter([joined.into()]);
        let options = random.options();
        let (name, font) = &fonts[random.below(2)];
        for frame in random.frames(options.font_size()) {
            let separate = lay_out(&separate, font, &options, frame);
            let joined = lay_out(&joined, font, &options, frame);
            let context = format!("paragraphs {index}, {name}, {options:?}, {frame:?}");
            assert_eq!(lines(&joined), lines(&separate), "{context}");
            assert_eq!(joined.page_count(), separate.page_count(), "{context}");
            assert_eq!(joined.page_size(), separate.page_size(), "{context}");
        }
    }
}

#[test]
fn a_grid_holds_the_given_numbers_of_lines_and_characters() {
    let mut random = Random::new(13);
    let font = &minimal_fonts()[0].1;
    for line_count in 1..=60 {
        for characters in 1..=45 {
            let options = random.options();
            let mode = MODES[random.below(2)];
            let frame = Frame::grid(mode, characters, line_count);
            // A full line, as many empty ones as a page has, and one with a character too many.
            let line = "あ".repeat(characters as usize);
            let longer = format!("{line}あ");
            let empty = (0..line_count).map(|_| "");
            let lines = [&*line].into_iter().chain(empty).chain([&*longer]);
            let document = Document::from_iter(lines.map(|line| Paragraph::from(line).into()));
            let layout = lay_out(&document, font, &options, frame);
            let context = format!("{characters} by {line_count}, {options:?}");
            let first = layout.page(0).expect("a page");
            assert_eq!(first.lines(), 0..line_count as usize, "{context}");
            assert_eq!(layout.line_count(), line_count as usize + 3, "{context}");
            let last = layout.lines().last().expect("a line").range().start();
            assert_eq!(last.offset, line.len(), "{context}");
        }
    }
}

/// Returns the box of each character of `text`, which is that of `line`, and its offset in the text.
fn boxes(layout: &Layout, line: koton::Line<'_>, text: &str) -> Vec<(usize, Vec<Rect>)> {
    let TextPosition { block, offset, .. } = line.range().start();
    let boxes = text.char_indices().map(|(start, character)| {
        let position = |byte| TextPosition::new(block, offset + byte);
        let range = PositionRange::new(position(start), position(start + character.len_utf8()));
        let rects = layout.rects(range).into_iter();
        (start, rects.map(|found| found.rect).collect())
    });
    boxes.collect()
}

/// Returns whether `text`, which is that of `line`, is one character for a reader. Runs with
/// different decorations can divide it, and a font or a decoration can join what the segmentation does not.
fn is_one_character(layout: &Layout, line: koton::Line<'_>, text: &str) -> bool {
    let is_visible = |start: usize| {
        let character = text[start..].chars().next();
        character.is_some_and(|c| !c.is_whitespace() && !c.is_control())
    };
    let mut boxes = boxes(layout, line, text);
    boxes.retain(|(start, _)| is_visible(*start));
    let characters: Vec<usize> = GraphemeClusterSegmenter::new().segment_str(text).collect();
    let mut pairs = boxes.windows(2);
    pairs.all(|pair| pair[0].1 == pair[1].1 || characters.binary_search(&pair[1].0).is_err())
        || line.items().any(|item| match item {
            Item::Glyphs(run) => run.glyphs().any(|glyph| glyph.text() == Some(text)),
            _ => false,
        })
}

#[test]
fn a_page_has_the_marks_beyond_the_ends_of_its_lines() {
    let mut random = Random::new(17);
    let fonts = fonts();
    let mut hanging = 0;
    for index in 0..1000 {
        let options = random.options();
        let font_size = options.font_size();
        let document = random.document(font_size);
        let (name, font) = &fonts[index % 2];
        let characters = 1 + random.below(20) as u32;
        let grids = MODES.map(|mode| Frame::grid(mode, characters, 10));
        for frame in random.frames(font_size).into_iter().chain(grids) {
            let layout = lay_out(&document, font, &options, frame);
            let context = format!("document {index}, {name}, {options:?}, {frame:?}");
            let mode = frame.writing_mode();
            let along = |rect: Rect| match mode {
                WritingMode::HorizontalTb => rect.right,
                WritingMode::VerticalRl => rect.bottom,
            };
            let size = layout.page_size();
            let page_end = match mode {
                WritingMode::HorizontalTb => size.width,
                WritingMode::VerticalRl => size.height,
            };
            if page_end < font_size {
                continue;
            }
            for line in layout.lines() {
                let text = document.text(line.range());
                let end = along(line.rect());
                let scale = match &document.blocks()[line.block()] {
                    Block::Paragraph(paragraph) => paragraph.format().scale.max(1.0),
                    _ => 1.0,
                };
                // One character can be longer than the page. The length of the lines of the body and
                // that of the characters of another size are both rounded.
                assert!(
                    end <= page_end + 0.021 * scale * font_size
                        || is_one_character(&layout, line, &text),
                    "{context}: {text:?} ends at {end}"
                );
                let has_place =
                    options.hanging_punctuation() && options.alignment() == TextAlignment::Justify;
                let line_end = page_end - font_size / 2.0;
                if has_place && end > line_end + 0.1 * font_size && text.ends_with(['、', '。']) {
                    hanging += 1;
                }
            }
        }
    }
    assert!(hanging > 30, "{hanging} lines end with a hanging mark");
}

#[test]
fn a_page_of_the_size_of_a_grid_has_its_glyphs_at_the_same_places() {
    let mut random = Random::new(14);
    let font = serif();
    for index in 0..200 {
        let options = random.options();
        let font_size = options.font_size();
        let document = Document::from_iter(random.paragraphs().into_iter().map(Block::from));
        let (characters, line_count) = (1 + random.below(40), 1 + random.below(20));
        for mode in MODES {
            let frame = Frame::grid(mode, characters as u32, line_count as u32);
            let grid = lay_out(&document, &font, &options, frame);
            let size = grid.page_size();
            // Less than another line, and enough for the rounding of the size.
            let extra = options.line_height() * 0.25;
            let page = match mode {
                WritingMode::HorizontalTb => {
                    let height = size.height + options.line_height() - font_size + extra;
                    Frame::page(mode, size.width, height.max(size.height + extra))
                }
                WritingMode::VerticalRl => Frame::page(mode, size.width + extra, size.height),
            };
            let page = lay_out(&document, &font, &options, page);
            if page.page(0).map(|page| page.lines()) != grid.page(0).map(|page| page.lines()) {
                // A horizontal page has fewer lines when they are closer than a character.
                assert!(mode == WritingMode::HorizontalTb && options.line_height() < font_size);
                continue;
            }
            let shift = match mode {
                WritingMode::HorizontalTb => 0.0,
                WritingMode::VerticalRl => extra,
            };
            let (page, grid) = (lines(&page), lines(&grid));
            assert_eq!(page.len(), grid.len());
            for ((_, page), (_, grid)) in page.iter().zip(&grid) {
                assert_eq!(page.len(), grid.len());
                for ((page_id, page), (grid_id, grid)) in page.iter().zip(grid) {
                    assert_eq!(page_id, grid_id);
                    assert_eq!(page.y, grid.y, "document {index}, {mode:?}");
                    let distance = (page.x - grid.x - shift).abs();
                    assert!(distance <= size.width * 1e-5, "document {index}, {mode:?}");
                }
            }
        }
    }
}

/// Returns the blocks of the body or of the note that has `line`.
fn blocks_of<'a>(layout: &'a Layout, line: koton::Line<'_>) -> &'a [Block] {
    let document = layout.document();
    line.note()
        .map_or(document.blocks(), |note| document.notes()[note].blocks())
}

/// Returns the extent of the annotations beside the characters of the font size of the paragraph of
/// `line`. Those of larger characters are left out.
fn annotation_extent(layout: &Layout, line: koton::Line<'_>) -> f32 {
    let blocks = blocks_of(layout, line);
    let Block::Paragraph(paragraph) = &blocks[line.block()] else {
        return 0.0;
    };
    let mut runs = paragraph.runs().iter();
    if runs.any(|run| run.decoration.scale > 1.0) {
        return 0.0;
    }
    if paragraph.format().line_span.is_some() && figure_of(blocks, line.block()).is_none() {
        // The annotations reach into the band of the first of these lines at most.
        return layout.metrics().annotation_band;
    }
    let rect = line.rect();
    let across = match layout.frame().writing_mode() {
        WritingMode::HorizontalTb => rect.bottom - rect.top,
        WritingMode::VerticalRl => rect.right - rect.left,
    };
    let metrics = layout.metrics();
    metrics.annotation_band * across / metrics.character_band
}

/// A part of a page that has the characters of a line and its annotations, or an image.
struct Area {
    page: usize,
    line: usize,
    is_image: bool,
    is_in_notes_of_page: bool,
    rect: Rect,
}

fn areas(layout: &Layout) -> Vec<Area> {
    let is_at_page_end = layout.options().note_placement() == NotePlacement::PageEnd;
    let area = |line: koton::Line<'_>| {
        let is_image = matches!(blocks_of(layout, line)[line.block()], Block::Image(_));
        let mut rect = line.rect();
        if !is_image {
            let band = annotation_extent(layout, line);
            match layout.frame().writing_mode() {
                WritingMode::HorizontalTb => rect.top -= band,
                WritingMode::VerticalRl => rect.right += band,
            }
        }
        Area {
            page: line.page(),
            line: line.index(),
            is_image,
            is_in_notes_of_page: is_at_page_end && line.note().is_some(),
            rect,
        }
    };
    layout.lines().map(area).collect()
}

/// Checks that no image leaves its page, overlaps another image or a line with its annotations, or starts
/// in the first annotation band of the page. Returns the number of images.
fn assert_images_cover_nothing(layout: &Layout, context: &str) -> usize {
    let mut images = 0;
    let size = layout.page_size();
    let tolerance = size.width.max(size.height) * 1e-5;
    let areas = areas(layout);
    for image in areas.iter().filter(|area| area.is_image) {
        images += 1;
        let Rect {
            left,
            top,
            right,
            bottom,
        } = image.rect;
        assert!(
            left <= right && top <= bottom,
            "{context}: {:?}",
            image.rect
        );
        assert!(
            left >= -tolerance
                && top >= -tolerance
                && right <= size.width + tolerance
                && bottom <= size.height + tolerance,
            "{context}: {:?} is not on the page",
            image.rect
        );
        if !image.is_in_notes_of_page {
            let metrics = layout.metrics();
            let room = extent_of_page(layout) - metrics.character_band;
            let (start, _) = across(layout, image.rect);
            assert!(
                start >= metrics.annotation_band.min(room) - tolerance,
                "{context}: {:?} is in the first annotation band",
                image.rect
            );
        }
        for other in &areas {
            if other.page != image.page || other.line == image.line {
                continue;
            }
            let overlaps = left + tolerance < other.rect.right
                && other.rect.left + tolerance < right
                && top + tolerance < other.rect.bottom
                && other.rect.top + tolerance < bottom;
            assert!(
                !overlaps,
                "{context}: image {} covers line {}",
                image.line, other.line
            );
        }
    }
    images
}

#[test]
fn images_cover_no_other_line() {
    let mut random = Random::new(15);
    let (name, font) = &fonts()[0];
    let mut images = 0;
    for index in 0..1500 {
        let options = random.options();
        let document = random.document(options.font_size());
        let line_height = options.line_height().max(options.font_size());
        let options = options.with_line_height(line_height);
        for frame in random.frames(options.font_size()) {
            let layout = lay_out(&document, font, &options, frame);
            let context = format!("document {index}, {name}, {options:?}, {frame:?}");
            images += assert_images_cover_nothing(&layout, &context);
            let size = layout.page_size();
            let tolerance = size.width.max(size.height) * 1e-5;
            for image in layout.images() {
                let Some(known) = image.image.size else {
                    continue;
                };
                let (width, height) = (
                    image.rect.right - image.rect.left,
                    image.rect.bottom - image.rect.top,
                );
                assert!(
                    width <= known.width + tolerance && height <= known.height + tolerance,
                    "{context}: {:?} is larger than {known:?}",
                    image.rect
                );
            }
        }
    }
    assert!(images > 1000, "{images} images");
}

#[test]
fn images_in_notes_cover_no_other_line() {
    let mut random = Random::new(16);
    let mut images = 0;
    for index in 0..600 {
        let options = random.options();
        let document = random.document_with_notes(options.font_size());
        let line_height = options.line_height().max(options.font_size());
        let placement = [NotePlacement::PageEnd, NotePlacement::End][index % 2];
        let options = options
            .with_line_height(line_height)
            .with_note_placement(placement);
        for frame in random.frames(options.font_size()) {
            let layout = lay_out(&document, &serif(), &options, frame);
            let context = format!("document {index}, {options:?}, {frame:?}");
            images += assert_images_cover_nothing(&layout, &context);
        }
    }
    assert!(images > 1000, "{images} images");
}

/// Returns the extent of a page across the lines.
fn extent_of_page(layout: &Layout) -> f32 {
    let size = layout.page_size();
    match layout.frame().writing_mode() {
        WritingMode::HorizontalTb => size.height,
        WritingMode::VerticalRl => size.width,
    }
}

/// Returns a page with the extent `across` across lines of 20 characters.
fn page_of(mode: WritingMode, options: &LayoutOptions, across: f32) -> Frame {
    let along = 20.5 * options.font_size();
    match mode {
        WritingMode::HorizontalTb => Frame::page(mode, along, across),
        WritingMode::VerticalRl => Frame::page(mode, across, along),
    }
}

#[test]
fn a_page_has_the_most_lines_of_a_grid_that_fits_it() {
    let mut random = Random::new(91);
    let lines = Document::from_iter([Paragraph::from(&*vec!["山"; 120].join("\n")).into()]);
    let mut exact = 0;
    for index in 0..300 {
        let options = random.options();
        let (_, font) = &fonts()[index % 2];
        for mode in MODES {
            let lay_out = |frame| lay_out(&lines, font, &options, frame);
            let extents: Vec<f32> = (1..60)
                .map(|count| extent_of_page(&lay_out(Frame::grid(mode, 20, count))))
                .collect();
            let extent = match random.below(3) {
                0 => *random.pick(&extents),
                1 => random.pick(&extents).next_down(),
                _ => options.font_size() * (0.5 + 50.0 * random.fraction()),
            };
            let expected = extents.iter().filter(|&&of_grid| of_grid <= extent).count();
            if expected == extents.len() {
                continue;
            }
            let layout = lay_out(page_of(mode, &options, extent));
            let page = layout.page(0).expect("a page");
            assert_eq!(
                page.lines().len(),
                expected.max(1),
                "{mode:?} {extent} {options:?}"
            );
            exact += usize::from(extents.contains(&extent));
        }
    }
    assert!(exact > 100, "{exact}");
}

/// The ends of the lines and the curves of an outline.
#[derive(Default)]
struct Ends(Vec<(f32, f32)>);

impl PathSink for Ends {
    fn move_to(&mut self, x: f32, y: f32) {
        self.0.push((x, y));
    }

    fn line_to(&mut self, x: f32, y: f32) {
        self.0.push((x, y));
    }

    fn quad_to(&mut self, _: f32, _: f32, x: f32, y: f32) {
        self.0.push((x, y));
    }

    fn curve_to(&mut self, _: f32, _: f32, _: f32, _: f32, x: f32, y: f32) {
        self.0.push((x, y));
    }

    fn close(&mut self) {}
}

/// Returns the glyphs of `run` with the ends of their outlines around their origins, whose `y` is downward.
fn outlines_of<'a>(run: &GlyphRun<'a>) -> Vec<(koton::Glyph<'a>, Vec<Point>)> {
    let font = run.font();
    let face = read_fonts::model::Font::new(font.data().to_vec(), font.index());
    let face = face.expect("the font is valid");
    let outlines = face.outline_glyphs();
    let options = DrawOptions::new().with_ppem(Some(run.size()));
    let glyphs = run.glyphs().map(|glyph| {
        let mut ends = Ends::default();
        if let Some(outline) = outlines.get(GlyphId::new(glyph.id())) {
            let drawn = outline.draw(&options, DrawMemory::Scratch, &mut ends);
            drawn.expect("the glyph is drawn");
        }
        // The outline has `y` upward.
        let ends = ends.0.into_iter().map(|(x, y)| Point { x, y: -y });
        (glyph, ends.collect())
    });
    glyphs.collect()
}

/// Returns `point` of the outline of `glyph` on the page.
fn on_page(glyph: &koton::Glyph<'_>, point: Point) -> Point {
    let [a, b, c, d, e, f] = glyph.transform();
    Point {
        x: a * point.x + c * point.y + e,
        y: b * point.x + d * point.y + f,
    }
}

#[test]
fn only_the_descenders_of_the_last_line_leave_a_page_without_room_after_it() {
    let underlined = Decoration::new().with_underline(Underline::Solid);
    let text = "山川gjpqy（）「」、。";
    let lines = (0..30).map(|index| {
        let paragraph = Paragraph::new().decorated(text, underlined.clone());
        let paragraph = paragraph.ruby("山川", "gjpqy").emphasis("川");
        let has_note = index % 7 == 0;
        Block::from(if has_note {
            paragraph.note_mark("1", index / 7)
        } else {
            paragraph
        })
    });
    let mut document = Document::from_iter(lines);
    for _ in 0..5 {
        document.push_note(Paragraph::new().decorated(text, underlined.clone()));
    }
    let mut shape_count = 0;
    for (name, font) in fonts() {
        for line_height in [1.0, 1.7] {
            for placement in [NotePlacement::PageEnd, NotePlacement::End] {
                let options = LayoutOptions::new(16.0)
                    .with_line_height(16.0 * line_height)
                    .with_note_placement(placement);
                for mode in MODES {
                    let mut greatest: f32 = 0.0;
                    for count in 3..9 {
                        let lay_out = |frame| lay_out(&document, &font, &options, frame);
                        let extent = extent_of_page(&lay_out(Frame::grid(mode, 20, count)));
                        let layout = lay_out(page_of(mode, &options, extent));
                        let metrics = layout.metrics();
                        let context =
                            format!("{name} {line_height} {placement:?} {mode:?} {count}");
                        // The extent of what is between two coordinates across the lines beyond the
                        // edge before the first line and beyond that after the last one.
                        let beyond = |start: f32, end: f32| match mode {
                            WritingMode::HorizontalTb => (-start, end - extent),
                            WritingMode::VerticalRl => (end - extent, -start),
                        };
                        let assert_on_page = |rect: Rect, what: &dyn Debug| {
                            let (before, after) = match mode {
                                WritingMode::HorizontalTb => beyond(rect.top, rect.bottom),
                                WritingMode::VerticalRl => beyond(rect.left, rect.right),
                            };
                            assert!(before.max(after) <= 0.01, "{context}: {what:?} {rect:?}");
                        };
                        for line in layout.lines() {
                            assert_on_page(line.rect(), &"a line");
                        }
                        for shape in layout.shapes() {
                            assert_on_page(shape.rect, &shape.role);
                            shape_count += 1;
                        }
                        for run in layout.glyph_runs() {
                            for (glyph, outline) in outlines_of(&run) {
                                // The part below the frame of a character of the same size.
                                let lowest =
                                    outline.iter().map(|point| point.y).fold(0.0, f32::max);
                                let frame = metrics.character_band - metrics.character_ascent;
                                let frame = frame * run.size() / metrics.font_size;
                                let descender = (lowest - frame).max(0.0);
                                for point in outline {
                                    let point = on_page(&glyph, point);
                                    let across = match mode {
                                        WritingMode::HorizontalTb => point.y,
                                        WritingMode::VerticalRl => point.x,
                                    };
                                    let (before, after) = beyond(across, across);
                                    let what = run.role();
                                    assert!(before <= 0.01, "{context}: {what:?} {before}");
                                    assert!(
                                        after <= descender + 0.01,
                                        "{context}: {what:?} {after}"
                                    );
                                    greatest = greatest.max(after / metrics.font_size);
                                }
                            }
                        }
                    }
                    assert!(
                        (0.1..0.16).contains(&greatest),
                        "{name} {mode:?} {greatest}"
                    );
                }
            }
        }
    }
    assert!(shape_count > 1000, "{shape_count}");
}
