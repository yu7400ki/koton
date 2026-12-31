use harfrust::ShaperFont;
use read_fonts::types::GlyphId;

use super::*;
use crate::document::{Decoration, Paragraph, ParagraphFormat};
use crate::drawing::{GlyphOrientation, Role};
use crate::font_set::FontSet;
use crate::options::WritingMode;
use crate::typeset::test_support::*;
use crate::typeset::{Measure, compose_paragraph, line_segmenter};

/// Returns the number of lines on a page of `options`.
fn lines_per_page(font: &Font, options: &PageOptions) -> usize {
    let metrics = Metrics::new(font, &options.options()).expect("the lengths are valid");
    let lines = options.frame().places_per_page(&metrics);
    lines.expect("the frame has pages")
}

/// Lays `document` out on a surface that has the place of the hanging marks in addition to
/// `line_length`.
fn layout_continuous(font: &Font, document: &Document, line_length: f32) -> Layout {
    let options = LayoutOptions::new(TEST_FONT_SIZE).with_line_height(TEST_LINE_HEIGHT);
    let frame = Frame::continuous(line_length + TEST_FONT_SIZE / 2.0);
    Layout::new(document, font, &options, frame).expect("the layout succeeds")
}

/// Returns the ink of the glyphs of `layer` across the lines, from the edge
/// that faces the line before to the other one.
fn ink_across(font: &Font, layer: &RoleGlyphs, mode: WritingMode) -> Vec<(f32, f32)> {
    let ink = |glyph: &PageGlyph| {
        ShaperFont::new(font.face())
            .glyph_extents(GlyphId::new(glyph.glyph_id))
            .map(|_| glyph_ink(font, glyph.glyph_id, layer.font_size))
    };
    let upright = layer.upright.iter().filter_map(|glyph| {
        let [left, top, right, bottom] = ink(glyph)?;
        Some(match mode {
            WritingMode::HorizontalTb => (glyph.y + top, glyph.y + bottom),
            WritingMode::VerticalRl => (-glyph.x - right, -glyph.x - left),
        })
    });
    // A turned glyph has its upper side at the right.
    let sideways = layer.sideways.iter().filter_map(|glyph| {
        let [_, top, _, bottom] = ink(glyph)?;
        Some((-glyph.x + top, -glyph.x + bottom))
    });
    upright.chain(sideways).collect()
}

#[test]
fn hanging_punctuation_shows_less_than_half_a_character() {
    // A margin of this part of a character holds the mark.
    const PART: f32 = 0.42;
    for (name, font) in ["serif", "sans"].into_iter().zip(test_fonts()) {
        for mode in [WritingMode::VerticalRl, WritingMode::HorizontalTb] {
            let options = PageOptions {
                page_width: 20.0,
                page_height: 20.0,
                font_size: 1.0,
                line_height: 2.0,
                mode,
            };
            for mark in ["、", "。"] {
                let page = layout_pages(&font, &paragraph_document(&[mark]), &options).remove(0);
                let glyph = &page.body.upright[0];
                let [_, _, right, bottom] = glyph_ink(&font, glyph.glyph_id, 1.0);
                let end = match mode {
                    WritingMode::VerticalRl => glyph.y + bottom,
                    WritingMode::HorizontalTb => glyph.x + right,
                };
                assert!(end <= PART, "{mark}, {mode:?}, {name}: {end}");
            }
        }
    }
}

#[test]
fn annotations_do_not_overlap_the_line_before_with_the_narrowest_spacing() {
    // The line height as a multiple of the font size.
    const RATIO: f32 = 1.6;
    // The part of a character by which a Latin descender may reach a ruby.
    const DESCENDER: f32 = 0.05;
    let bodies = [
        ("鬱驚漢字あぐ12!?「」――…ABC、。", 0.0),
        ("gjpqyQ|()[]", DESCENDER),
    ];
    for (name, font) in ["serif", "sans"].into_iter().zip(test_fonts()) {
        for mode in [WritingMode::VerticalRl, WritingMode::HorizontalTb] {
            for font_size in [14.0_f32, 20.0, 32.0] {
                let options = PageOptions {
                    page_width: 1000.0,
                    page_height: 2000.0,
                    font_size,
                    line_height: font_size * RATIO,
                    mode,
                };
                // The marks and the ruby beside a line take half a character.
                assert!(
                    options.line_height
                        >= font.character_band(font_size) + font.annotation_extent(font_size)
                );
                let page = |paragraphs: &[&Paragraph]| {
                    let blocks = paragraphs.iter().map(|&paragraph| paragraph.clone().into());
                    layout_pages(&font, &blocks.collect(), &options).remove(0)
                };
                let annotated = [
                    Paragraph::new().ruby("漢字漢字漢字", "かぎょゔ灯鬱"),
                    Paragraph::new().ruby("漢字漢字漢字", "Abgjpq|(12)"),
                    Paragraph::new().emphasis("漢字12あ"),
                ];
                for (body, reach) in bodies {
                    let before = Paragraph::from(body);
                    let above_end = ink_across(&font, &page(&[&before]).body, mode)
                        .into_iter()
                        .map(|(_, end)| end)
                        .fold(f32::NEG_INFINITY, f32::max);
                    for paragraph in &annotated {
                        let page = page(&[&before, paragraph]);
                        let mut annotations = ink_across(&font, &page.ruby, mode);
                        annotations.extend(ink_across(&font, &page.emphasis, mode));
                        assert!(!annotations.is_empty(), "{paragraph:?}");
                        let start = annotations
                            .into_iter()
                            .map(|(start, _)| start)
                            .fold(f32::INFINITY, f32::min);
                        assert!(
                            start >= above_end - reach * font_size,
                            "{paragraph:?}, {mode:?}, {name} at {font_size}: {start} is before {above_end}"
                        );
                    }
                }
            }
        }
    }
}

#[test]
fn vertical_upright_glyph_positions_match_font_metrics() {
    let font = test_font();
    let font_size = 32.0;
    let line_height = 48.0;
    let page_width = 160.0;
    let options = PageOptions {
        page_width,
        page_height: 400.0,
        font_size,
        line_height,
        mode: WritingMode::VerticalRl,
    };
    let result = layout_pages(&font, &paragraph_document(&["あい"]), &options);
    let page = &result[0];
    let glyphs = &page.body.upright;
    assert_eq!(glyphs.len(), 2);
    assert!(page.body.sideways.is_empty());

    let shaper = ShaperFont::new(font.face());
    let scale = font_size / f32::from(font.face().units_per_em());
    let metrics = shaper.metrics();
    let line = metrics
        .typo_line
        .or(metrics.hhea_line)
        .expect("line metrics");
    let character_band = (line.ascender.to_f32() - line.descender.to_f32()) * scale;
    let line_origin_x = page_width - font_size - character_band / 2.0;
    let mut pen_y = 0.0_f32;
    for (index, placed) in glyphs.iter().enumerate() {
        let glyph = GlyphId::new(placed.glyph_id);
        let (origin_x, origin_y) = shaper.default_glyph_v_origin(glyph);
        let expected_x = line_origin_x - origin_x as f32 * scale;
        let expected_y = pen_y + origin_y as f32 * scale;
        assert!(
            (placed.x - expected_x).abs() < 0.01,
            "glyph {index} x {} != expected {expected_x}",
            placed.x
        );
        assert!(
            (placed.y - expected_y).abs() < 0.01,
            "glyph {index} y {} != expected {expected_y}",
            placed.y
        );
        pen_y -= shaper.default_glyph_v_advance(glyph) as f32 * scale;
    }
}

#[test]
fn vertical_wi_fi_column_fits_page_height_and_stays_below_top() {
    let font = test_font();
    let font_size = TEST_FONT_SIZE;
    let page_width = TEST_LINE_HEIGHT * 3.0;
    let page_height = font_size * 8.0;
    let result = layout_pages(
        &font,
        &paragraph_document(&["Wi-Fi"]),
        &vertical_options(page_width, page_height),
    );
    let page = &result[0];
    let sideways = &page.body.sideways;
    let advances = horizontal_advances(&font, "Wi-Fi", font_size);
    assert_eq!(
        sideways.len(),
        advances.len(),
        "Wi-Fi must fit in one column without wrapping"
    );
    assert!(page.body.upright.is_empty());
    let total_advance: f32 = advances.iter().sum();
    assert!(
        total_advance <= page_height + 0.01,
        "Wi-Fi column width {total_advance} exceeds page height {page_height}"
    );
    for (index, glyph) in sideways.iter().enumerate() {
        assert!(
            glyph.y >= 0.0,
            "glyph {index} y {} is above the page top",
            glyph.y
        );
        assert!(
            glyph.y <= page_height + 0.01,
            "glyph {index} y {} exceeds page height {page_height}",
            glyph.y
        );
    }
    let last = sideways.last().expect("Wi-Fi has glyphs");
    let last_advance = advances.last().expect("Wi-Fi has glyphs");
    assert!(
        last.y + last_advance <= page_height + 0.01,
        "Wi-Fi column ends at {}, page height is {page_height}",
        last.y + last_advance
    );
}

#[test]
fn vertical_columns_fit_within_page_width_for_tight_line_height() {
    let font = test_font();
    let font_size = 16.0;
    let line_height = font_size * 1.2;
    let page_width = font_size * 7.0;
    let page_height = font_size * 3.0;
    let text = "あいうえおWi-Fiかきくけこofficeさしすせそ2026たちつてと";
    let options = PageOptions {
        page_width,
        page_height,
        font_size,
        line_height,
        mode: WritingMode::VerticalRl,
    };
    let result = layout_pages(&font, &paragraph_document(&[text]), &options);
    assert!(
        result.len() > 1,
        "expected multiple pages, got {}",
        result.len()
    );

    let shaper = ShaperFont::new(font.face());
    let scale = font_size / f32::from(font.face().units_per_em());
    let metrics = shaper.metrics();
    let line = metrics
        .typo_line
        .or(metrics.hhea_line)
        .expect("line metrics");
    let ascender = line.ascender.to_f32() * scale;
    let descender = line.descender.to_f32() * scale;

    let mut upright_count = 0usize;
    let mut sideways_count = 0usize;
    for page in &result {
        for glyph in &page.body.upright {
            upright_count += 1;
            let advance =
                shaper.default_glyph_h_advance(GlyphId::new(glyph.glyph_id)) as f32 * scale;
            assert!(
                glyph.x >= -0.01,
                "upright glyph x {} is left of the page",
                glyph.x
            );
            assert!(
                glyph.x + advance <= page_width + 0.01,
                "upright glyph right edge {} exceeds page width {page_width}",
                glyph.x + advance
            );
        }
        for glyph in &page.body.sideways {
            sideways_count += 1;
            let left = glyph.x + descender;
            let right = glyph.x + ascender;
            assert!(
                left >= -0.01,
                "sideways glyph left edge {left} is left of the page"
            );
            assert!(
                right <= page_width + 0.01,
                "sideways glyph right edge {right} exceeds page width {page_width}"
            );
        }
    }
    assert!(upright_count > 0);
    assert!(sideways_count > 0);
}

#[test]
fn horizontal_layout_leaves_rotated_columns_empty() {
    let font = test_font();
    let result = layout_paragraphs(&font, &["Hello 2026 あ"], 300.0, 300.0);
    for page in &result {
        assert!(page.body.sideways.is_empty());
    }
}

#[test]
fn page_starts_match_first_lines_and_locate_every_line() {
    let font = test_font();
    let paragraphs = ["あいうえお", "", "かき", "くけこさしす"];
    let page_width = TEST_FONT_SIZE * 3.2;
    let page_height = TEST_LINE_HEIGHT * 4.0;
    let result = layout_paragraphs(&font, &paragraphs, page_width, page_height);

    let mut line_starts = Vec::new();
    let segmenter = line_segmenter();
    for (block, &text) in paragraphs.iter().enumerate() {
        let paragraph = Paragraph::from(text);
        for line in compose_paragraph(
            text_style(&font, TEST_FONT_SIZE, WritingMode::HorizontalTb),
            &paragraph,
            justified(Measure::new(page_width, TEST_FONT_SIZE)),
            segmenter,
        )
        .lines
        {
            line_starts.push((block, line.start_byte));
        }
    }

    let options = horizontal_options(page_width, page_height);
    let lines_per_page = lines_per_page(&font, &options);
    assert!(
        lines_per_page > 1,
        "expected multiple lines per page, got {lines_per_page}"
    );
    assert_eq!(result.len(), line_starts.len().div_ceil(lines_per_page));
    for (page_index, page) in result.iter().enumerate() {
        let expected = line_starts[page_index * lines_per_page];
        assert_eq!(
            (page.start.block, page.start.offset),
            expected,
            "page {page_index} must start at its first line"
        );
    }

    for (line_index, &line_start) in line_starts.iter().enumerate() {
        let containing_page = result
            .iter()
            .rposition(|page| (page.start.block, page.start.offset) <= line_start)
            .expect("some page starts at or before every line");
        assert_eq!(
            containing_page,
            line_index / lines_per_page,
            "line {line_index} at {line_start:?} must be found on its page"
        );
    }
}

#[test]
fn page_starts_begin_at_origin_and_strictly_ascend() {
    let font = test_font();
    let paragraphs = ["あいうえお", "", "", "", "かきくけこ"];
    let result = layout_paragraphs(
        &font,
        &paragraphs,
        TEST_FONT_SIZE * 2.2,
        TEST_LINE_HEIGHT * 2.0,
    );
    let starts = page_starts(&result);
    assert_eq!(starts.first().copied(), Some((0, 0)));
    for pair in starts.windows(2) {
        assert!(
            pair[0] < pair[1],
            "page starts must be strictly ascending: {pair:?}"
        );
    }
    assert!(
        result.iter().any(|page| page.body.upright.is_empty()),
        "expected a page containing only empty paragraphs"
    );
    assert!(
        starts.contains(&(4, 0)),
        "expected a page starting at the next paragraph, got {starts:?}"
    );
}

#[test]
fn page_starts_use_utf8_offsets_and_respect_long_characters() {
    let font = test_font();
    let paragraph = "𠮷あいうえお";
    let result = layout_paragraphs(&font, &[paragraph], TEST_FONT_SIZE * 1.1, TEST_LINE_HEIGHT);

    let mut previous = None;
    let mut starts = Vec::new();
    for page in &result {
        assert_eq!(page.start.block, 0);
        let start = page.start.offset;
        assert!(
            paragraph.is_char_boundary(start),
            "page start {start} is not a character boundary"
        );
        if let Some(previous) = previous {
            assert!(start > previous, "page starts must be strictly ascending");
        }
        starts.push(start);
        previous = Some(start);
    }
    assert!(
        starts.contains(&'𠮷'.len_utf8()),
        "a page must start after the character of four bytes, got {starts:?}"
    );
}

fn assert_line_glyphs_match(
    flow: &[PageGlyph],
    page: &[PageGlyph],
    flow_top: f32,
    page_top: f32,
    layer: &str,
    line_index: usize,
) {
    assert_eq!(
        flow.len(),
        page.len(),
        "{layer} layer glyph count differs on line {line_index}"
    );
    for (glyph_index, (flow_glyph, page_glyph)) in flow.iter().zip(page).enumerate() {
        assert_eq!(
            flow_glyph.glyph_id, page_glyph.glyph_id,
            "{layer} glyph ID differs on line {line_index} glyph {glyph_index}"
        );
        assert!(
            (flow_glyph.x - page_glyph.x).abs() < 0.01,
            "{layer} glyph x differs on line {line_index} glyph {glyph_index}: flow {} page {}",
            flow_glyph.x,
            page_glyph.x
        );
        let flow_relative = flow_glyph.y - flow_top;
        let page_relative = page_glyph.y - page_top;
        assert!(
            (flow_relative - page_relative).abs() < 0.01,
            "{layer} glyph y within line differs on line {line_index} glyph {glyph_index}: flow {flow_relative} page {page_relative}"
        );
    }
}

#[test]
fn flow_layout_reports_body_offset_line_extent_and_height() {
    let font = test_font();
    let document = paragraph_document(&["あいうえおかきくけこ", "さしすせそ"]);
    let layout = layout_continuous(&font, &document, TEST_FONT_SIZE * 2.0);
    let metrics = layout.metrics();
    let annotation_band = font.annotation_band(TEST_FONT_SIZE);
    let line_extent = annotation_band + font.character_band(TEST_FONT_SIZE);

    assert!(
        (metrics.annotation_band - annotation_band).abs() < 0.001,
        "annotation band {} != {annotation_band}",
        metrics.annotation_band
    );
    assert!(
        (metrics.annotation_band + metrics.character_band - line_extent).abs() < 0.001,
        "line extent {} != {line_extent}",
        metrics.annotation_band + metrics.character_band
    );
    let last_top = (layout.line_count() - 1) as f32 * TEST_LINE_HEIGHT;
    let size = layout.page_size();
    assert_eq!(size.width, TEST_FONT_SIZE * 2.5);
    assert!(
        (size.height - (last_top + line_extent)).abs() < 0.001,
        "height {} != {}",
        size.height,
        last_top + line_extent
    );
}

#[test]
fn horizontal_flow_matches_page_line_breaks_and_glyphs() {
    let font = test_font();
    let document: Document = [
        Paragraph::from("あいうえおかきくけこさしすせそ"),
        Paragraph::new(),
        Paragraph::new()
            .ruby("漢字かな交じり文。", "かんじ")
            .emphasis("あい"),
        Paragraph::from("Wi-Fiと2026年の物語、続きの文章です。"),
    ]
    .into_iter()
    .map(Block::from)
    .collect();
    let page_width = TEST_FONT_SIZE * 4.0;
    let page_height = TEST_ANNOTATION_BAND + TEST_LINE_HEIGHT * 3.0;
    let options = horizontal_options(page_width, page_height);
    let paged = Layout::new(&document, &font, &options.options(), options.frame())
        .expect("the layout succeeds");
    let flow = layout_continuous(&font, &document, page_width);
    let lines_per_page = lines_per_page(&font, &options);
    assert!(lines_per_page > 1);
    assert!(
        paged.page_count() > 1,
        "expected multiple pages, got {}",
        paged.page_count()
    );

    assert_eq!(flow.page_count(), 1);
    assert_eq!(flow.line_count(), paged.line_count());
    assert_eq!(
        paged.page_count(),
        flow.line_count().div_ceil(lines_per_page)
    );
    assert_eq!(flow.glyph_runs().len(), 3, "body, ruby, and emphasis marks");
    for run in flow.glyph_runs() {
        assert_eq!(run.orientation(), GlyphOrientation::Upright);
    }

    for (index, (flow_line, page_line)) in flow.lines().zip(paged.lines()).enumerate() {
        assert_eq!(flow_line.range(), page_line.range());
        assert_eq!(page_line.page(), index / lines_per_page);
        let flow_top = index as f32 * TEST_LINE_HEIGHT;
        let page_top = (index % lines_per_page) as f32 * TEST_LINE_HEIGHT;
        let [flow_items, page_items] =
            [flow_line, page_line].map(|line| line.items().collect::<Vec<_>>());
        assert_eq!(flow_items.len(), page_items.len());
        for items in flow_items.iter().zip(&page_items) {
            let (Item::Glyphs(flow_run), Item::Glyphs(page_run)) = items else {
                panic!("{items:?} are not runs of glyphs");
            };
            assert_eq!(flow_run.role(), page_run.role());
            assert_line_glyphs_match(
                &placed_glyphs(flow_run),
                &placed_glyphs(page_run),
                flow_top,
                page_top,
                &format!("{:?}", flow_run.role()),
                index,
            );
        }
        let top = flow_line.rect().top - flow.metrics().annotation_band;
        assert!(
            (top - flow_top).abs() < 0.01,
            "flow line {index} top {top} must continue at line height {TEST_LINE_HEIGHT}"
        );
    }
}

#[test]
fn page_reserves_annotation_band_without_annotations() {
    let font = test_font();
    let band = TEST_ANNOTATION_BAND;
    let horizontal = layout_runs(
        &font,
        Paragraph::from("あ"),
        horizontal_options(200.0, 200.0),
    );
    let horizontal_glyph = &horizontal[0].body.upright[0];
    assert!(
        (horizontal_glyph.y - (band + TEST_BODY_ASCENDER)).abs() < 0.01,
        "horizontal baseline {} != {}",
        horizontal_glyph.y,
        band + TEST_BODY_ASCENDER
    );

    let vertical = layout_runs(&font, Paragraph::from("あ"), vertical_options(200.0, 300.0));
    let vertical_glyph = &vertical[0].body.upright[0];
    let expected_x = 200.0 - band - TEST_CHARACTER_BAND;
    assert!(
        (vertical_glyph.x - expected_x).abs() < 0.01,
        "vertical first column origin {} != {expected_x}",
        vertical_glyph.x
    );
}

#[test]
fn plain_adjacent_runs_shape_together() {
    let font = test_font();
    for options in [
        horizontal_options(200.0, 200.0),
        vertical_options(200.0, 300.0),
    ] {
        for (whole, split) in [("fi", ["f", "i"]), ("AV", ["A", "V"])] {
            let single = layout_runs(&font, Paragraph::from(whole), options.clone());
            let paragraph = split.into_iter().fold(Paragraph::new(), Paragraph::text);
            let split = layout_runs(&font, paragraph, options.clone());
            assert_eq!(
                single[0].body, split[0].body,
                "{whole:?} split across runs must shape like one run"
            );
        }
    }
}

#[test]
fn layout_document_validates_layout_options() {
    let font = test_font();
    let document = paragraph_document(&["あ"]);
    for (width, height, line_height, font_size, expected) in [
        (0.0, 200.0, TEST_LINE_HEIGHT, TEST_FONT_SIZE, "width"),
        (100.0, 0.0, TEST_LINE_HEIGHT, TEST_FONT_SIZE, "height"),
        (100.0, 200.0, 0.0, TEST_FONT_SIZE, "line_height"),
        (-1.0, 200.0, TEST_LINE_HEIGHT, TEST_FONT_SIZE, "width"),
        (100.0, 200.0, TEST_LINE_HEIGHT, 0.0, "font_size"),
        (100.0, 200.0, TEST_LINE_HEIGHT, -1.0, "font_size"),
    ] {
        for mode in [WritingMode::HorizontalTb, WritingMode::VerticalRl] {
            let options = LayoutOptions::new(font_size).with_line_height(line_height);
            let frame = Frame::page(mode, width, height);
            let result = Layout::new(&document, &font, &options, frame);
            assert!(
                matches!(result, Err(LayoutError::InvalidOption { name, .. }) if name == expected),
                "expected an invalid {expected} for {options:?} in {frame:?}, got {result:?}"
            );
        }
    }
}

#[test]
fn layout_document_flow_validates_flow_layout_options() {
    let font = test_font();
    let document = paragraph_document(&["あ"]);
    let layout = |line_length, font_size, line_height| {
        let options = LayoutOptions::new(font_size).with_line_height(line_height);
        Layout::new(&document, &font, &options, Frame::continuous(line_length))
    };
    for (line_length, font_size, line_height, expected) in [
        (0.0, TEST_FONT_SIZE, TEST_LINE_HEIGHT, "line_length"),
        (-1.0, TEST_FONT_SIZE, TEST_LINE_HEIGHT, "line_length"),
        (100.0, 0.0, TEST_LINE_HEIGHT, "font_size"),
        (100.0, -1.0, TEST_LINE_HEIGHT, "font_size"),
        (100.0, TEST_FONT_SIZE, 0.0, "line_height"),
        (100.0, TEST_FONT_SIZE, -1.0, "line_height"),
        (
            f32::INFINITY,
            TEST_FONT_SIZE,
            TEST_LINE_HEIGHT,
            "line_length",
        ),
        (100.0, f32::NAN, TEST_LINE_HEIGHT, "font_size"),
    ] {
        let result = layout(line_length, font_size, line_height);
        assert!(
            matches!(result, Err(LayoutError::InvalidOption { name, .. }) if name == expected),
            "expected an invalid {expected} for line length {line_length}, font size {font_size}, line height {line_height}, got {result:?}"
        );
    }
    let valid = layout(100.0, TEST_FONT_SIZE, TEST_LINE_HEIGHT);
    assert!(valid.is_ok(), "valid options must succeed, got {valid:?}");
}

#[test]
fn an_error_says_which_value_is_wrong() {
    let font = test_font();
    let error = |document: &Document, frame| {
        let options = LayoutOptions::new(TEST_FONT_SIZE);
        Layout::new(document, &font, &options, frame).expect_err("a value is wrong")
    };
    let scale = |scale| Decoration::new().with_scale(scale);
    let indented = Paragraph::from("山").with_format(ParagraphFormat::new().with_indent(-1.0));
    let document = Document::from_iter([
        Image::new("image", None).into(),
        Paragraph::from("山")
            .decorated("川", scale(0.0))
            .decorated("田", scale(-1.0))
            .into(),
        indented.into(),
    ]);

    let grid = Frame::grid(WritingMode::VerticalRl, 10, 0);
    let expected = LayoutError::InvalidOption {
        name: "lines",
        value: 0.0,
    };
    // 1.7 is meant as a multiple of the font size.
    let options = LayoutOptions::new(TEST_FONT_SIZE).with_line_height(1.7);
    let expected_height = LayoutError::LineHeightTooSmall {
        line_height: 1.7,
        font_size: TEST_FONT_SIZE,
    };
    let result = Layout::new(&document, &font, &options, grid);
    assert_eq!(result.expect_err("a value is wrong"), expected_height);
    assert_eq!(Metrics::new(&font, &options), Err(expected_height.clone()));
    assert_eq!(
        expected_height.to_string(),
        "the line height 1.7 is less than the font size 16; it is a distance in layout units and not a \
         multiple of the font size"
    );
    let equal = LayoutOptions::new(TEST_FONT_SIZE).with_line_height(TEST_FONT_SIZE);
    assert!(Metrics::new(&font, &equal).is_ok());

    // The error of the frame is before those of the document.
    assert_eq!(error(&document, grid), expected);
    assert_eq!(expected.to_string(), "`lines` cannot be 0");

    let expected = LayoutError::InvalidDocument {
        position: TextPosition::new(1, 3),
        name: "scale",
        value: 0.0,
    };
    assert_eq!(error(&document, Frame::continuous(100.0)), expected);
    assert_eq!(
        expected.to_string(),
        "`scale` cannot be 0 at byte 3 of block 1"
    );
}

#[test]
fn a_document_without_text_has_only_the_lines_of_its_paragraphs() {
    let font = test_font();
    let empty = layout_continuous(&font, &Document::new(), 100.0);
    assert_eq!((empty.page_count(), empty.line_count()), (0, 0));
    assert_eq!(empty.page_size().height, 0.0);
    assert!(empty.is_blank());
    assert!(empty.page(0).is_none() && empty.line(0).is_none());

    let spaces = layout_continuous(&font, &paragraph_document(&["", "あ", ""]), 100.0);
    assert_eq!((spaces.page_count(), spaces.line_count()), (1, 3));
    assert!(!spaces.is_blank());
    let blank = layout_continuous(&font, &paragraph_document(&["", ""]), 100.0);
    assert_eq!((blank.page_count(), blank.line_count()), (1, 2));
    assert!(blank.is_blank());
    let image = Document::from_iter([Image::new("image", None).into()]);
    assert!(!layout_continuous(&font, &image, 100.0).is_blank());
    assert_eq!(blank.pages().flat_map(|page| page.items()).count(), 0);
}

#[test]
fn ranges_end_where_the_next_line_starts() {
    let font = test_font();
    let document = paragraph_document(&["あいう", "", "え"]);
    let layout = layout_continuous(&font, &document, TEST_FONT_SIZE * 2.0);
    let position = TextPosition::new;
    let ranges: Vec<_> = layout.lines().map(|line| line.range()).collect();
    assert_eq!(
        ranges,
        [
            PositionRange::new(position(0, 0), position(0, "あい".len())),
            PositionRange::new(position(0, "あい".len()), position(1, 0)),
            PositionRange::new(position(1, 0), position(2, 0)),
            PositionRange::new(position(2, 0), position(2, "え".len())),
        ]
    );
    let page = layout.page(0).expect("the only page");
    assert_eq!(
        page.range(),
        PositionRange::new(position(0, 0), document.end())
    );
}

#[test]
fn a_line_ends_with_its_last_character() {
    let font = test_font();
    let em = TEST_FONT_SIZE;
    let document = paragraph_document(&["あい", "あ　", "あ。", "", "　"]);
    let ends = [2.0 * em, em, 1.5 * em, 0.0, em];
    let mut options = horizontal_options(em * 5.0, em * 20.0);
    for mode in [WritingMode::HorizontalTb, WritingMode::VerticalRl] {
        options.mode = mode;
        let layout = Layout::new(&document, &font, &options.options(), options.frame())
            .expect("the layout succeeds");
        assert_eq!(layout.line_count(), ends.len());
        for (index, (line, end)) in layout.lines().zip(ends).enumerate() {
            let rect = line.rect();
            let across = TEST_ANNOTATION_BAND + line_offset(&layout, index);
            let expected = match mode {
                WritingMode::HorizontalTb => [0.0, across, end, across + TEST_CHARACTER_BAND],
                WritingMode::VerticalRl => {
                    let right = options.page_width - across;
                    [right - TEST_CHARACTER_BAND, 0.0, right, end]
                }
            };
            for (actual, expected) in [rect.left, rect.top, rect.right, rect.bottom]
                .into_iter()
                .zip(expected)
            {
                assert!(
                    (actual - expected).abs() < 0.01,
                    "line {index} {mode:?}: {rect:?} is not {expected:?}"
                );
            }
        }
    }
}

/// Returns the distance from the first line of its page to the line at `index`.
fn line_offset(layout: &Layout, index: usize) -> f32 {
    let page = layout.line(index).map(|line| line.page());
    let page = page.and_then(|page| layout.page(page)).expect("the page");
    (index - page.lines().start) as f32 * layout.metrics().line_height
}

#[test]
fn a_page_passes_its_items_to_the_painter() {
    #[derive(Debug, PartialEq)]
    enum Drawn {
        Glyphs(Role, GlyphOrientation, usize),
        Rectangle(Role),
        Ellipse(Role),
        Image(String),
    }

    #[derive(Default)]
    struct Recorder(Vec<Drawn>);

    impl Painter for Recorder {
        fn glyphs(&mut self, run: GlyphRun<'_>) {
            let glyphs = run.glyphs().len();
            self.0
                .push(Drawn::Glyphs(run.role(), run.orientation(), glyphs));
        }

        fn rectangle(&mut self, shape: Shape) {
            self.0.push(Drawn::Rectangle(shape.role));
        }

        fn ellipse(&mut self, shape: Shape) {
            self.0.push(Drawn::Ellipse(shape.role));
        }

        fn image(&mut self, image: PlacedImage<'_>) {
            self.0.push(Drawn::Image(image.image.key.to_string()));
        }
    }

    let minimal = |data: &'static [u8]| Font::from_data(data, 0).expect("the font loads");
    let no_marks = minimal(include_bytes!(
        "../../../../fixtures/fonts/minimal/no-emphasis-marks.ttf"
    ));
    let no_dashes = minimal(include_bytes!(
        "../../../../fixtures/fonts/minimal/no-dash-characters.ttf"
    ));
    let upright = |role, glyphs| Drawn::Glyphs(role, GlyphOrientation::Upright, glyphs);
    let sideways = |role, glyphs| Drawn::Glyphs(role, GlyphOrientation::Sideways, glyphs);
    let mark = || Drawn::Ellipse(Role::Emphasis);
    for (font, expected) in [
        (
            test_font(),
            vec![
                upright(Role::Body, 2),
                sideways(Role::Body, 3),
                upright(Role::Ruby, 2),
                upright(Role::Emphasis, 2),
            ],
        ),
        (
            no_marks,
            vec![
                upright(Role::Body, 2),
                sideways(Role::Body, 3),
                upright(Role::Ruby, 2),
                mark(),
                mark(),
            ],
        ),
        (
            no_dashes,
            vec![
                upright(Role::Body, 2),
                sideways(Role::Body, 2),
                upright(Role::Ruby, 2),
                upright(Role::Emphasis, 2),
                Drawn::Rectangle(Role::Body),
            ],
        ),
    ] {
        let paragraph = Paragraph::new()
            .ruby("山", "かき")
            .emphasis("aA")
            .text("川――");
        let image = Image::new(
            "photo",
            Some(Size {
                width: 5.0,
                height: 5.0,
            }),
        );
        let document = Document::from_iter([paragraph.into(), image.into()]);
        let options = vertical_options(100.0, 100.0);
        let layout = Layout::new(&document, &font, &options.options(), options.frame())
            .expect("the layout succeeds");
        let page = layout.page(0).expect("a page");
        let mut recorder = Recorder::default();
        page.draw(&mut recorder);
        let mut expected = expected;
        expected.push(Drawn::Image("photo".to_owned()));
        assert_eq!(recorder.0, expected);
        let mut other = Recorder::default();
        let painter: &mut dyn Painter = &mut other;
        page.draw(painter);
        assert_eq!(other.0, expected);
    }
}

#[test]
fn a_document_with_too_many_bytes_lines_or_glyphs_is_an_error() {
    let fonts = FontSet::new(test_font());
    let options = LayoutOptions::new(TEST_FONT_SIZE);
    let layout = |document: Document, limit: usize| {
        let frame = Frame::continuous(TEST_FONT_SIZE * 10.0);
        let limits = Limits {
            count: limit,
            ..Limits::default()
        };
        Layout::with_limits(&document, &fonts, &options, frame, limits)
    };
    let one = |paragraph: Paragraph| Document::from_iter([paragraph.into()]);
    for (name, document, count) in [
        // Six bytes make two glyphs on one line.
        ("text", one(Paragraph::from("あい")), 6),
        ("ruby", one(Paragraph::new().ruby("あ", "かき")), 9),
        ("lines", paragraph_document(&["", "", "", ""]), 4),
        // An emphasis mark stands beside each letter.
        ("glyphs", one(Paragraph::new().emphasis("abcd")), 8),
        (
            "places",
            // A square with the length of the lines, which are 1.7 characters apart.
            Document::from_iter([Image::new("image", None).into(), Paragraph::new().into()]),
            8,
        ),
    ] {
        assert!(layout(document.clone(), count).is_ok(), "{name}");
        let error = layout(document, count - 1).expect_err(name);
        assert_eq!(error, LayoutError::TooLarge, "{name}");
    }
}
