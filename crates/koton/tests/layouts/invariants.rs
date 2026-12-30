//! What holds for the pages and the lines of the sample document.

use crate::fixtures::{fonts, minimal_fonts, sample_document, serif};
use crate::support::lay_out;
use koton::{
    Document, Frame, GlyphOrientation, GlyphRun, Item, Layout, LayoutOptions, Paragraph, Role,
    TextPosition, WritingMode,
};

const FONT_SIZE: f32 = 16.0;
const LINE_HEIGHT: f32 = 24.0;
const PAGE_WIDTH: f32 = 132.0;
const PAGE_HEIGHT: f32 = 150.0;

fn options() -> LayoutOptions {
    LayoutOptions::new(FONT_SIZE).with_line_height(LINE_HEIGHT)
}

fn assert_valid_run(run: &GlyphRun<'_>) {
    match run.role() {
        Role::Body => assert_eq!(run.size(), FONT_SIZE),
        Role::Ruby => assert_eq!(run.size(), FONT_SIZE / 2.0),
        // It depends on the ink of the glyph.
        _ => assert!(run.size() > 0.0 && run.size() < 2.0 * FONT_SIZE),
    }
    assert_eq!(run.font_index(), 0);
    for glyph in run.glyphs() {
        let origin = glyph.origin();
        assert!(
            origin.x.is_finite() && origin.y.is_finite(),
            "{origin:?} is not finite"
        );
        let [a, b, c, d, x, y] = glyph.transform();
        assert_eq!([x, y], [origin.x, origin.y]);
        let turn = match run.orientation() {
            GlyphOrientation::Upright => [1.0, 0.0, 0.0, 1.0],
            GlyphOrientation::Sideways => [0.0, 1.0, -1.0, 0.0],
        };
        assert_eq!([a, b, c, d], turn);
    }
    let counted = run.lines().fold(0, |start, line| {
        let glyphs = run.glyphs_of_line(line);
        assert_eq!(glyphs.start, start, "the lines cover the run in order");
        glyphs.end
    });
    assert_eq!(counted, run.glyphs().len());
}

/// Returns the number of the glyphs of the body, of the annotations, and of
/// those that are turned.
fn count<'a>(items: impl Iterator<Item = Item<'a>>) -> [usize; 3] {
    let mut counts = [0; 3];
    for item in items {
        let Item::Glyphs(run) = item else {
            panic!("{item:?} is not a run of glyphs");
        };
        assert_valid_run(&run);
        let glyphs = run.glyphs().len();
        assert!(glyphs > 0, "an item has a glyph");
        counts[usize::from(run.role() != Role::Body)] += glyphs;
        if run.orientation() == GlyphOrientation::Sideways {
            counts[2] += glyphs;
        }
    }
    counts
}

fn assert_valid_position(document: &Document, position: TextPosition) {
    let koton::Block::Paragraph(paragraph) = &document.blocks()[position.block] else {
        panic!("{position:?} is not in a paragraph");
    };
    assert!(
        paragraph.as_str().is_char_boundary(position.offset),
        "{position:?} is not a character boundary"
    );
}

/// Checks the starts of the pages and the lines, and that their ranges meet.
fn assert_valid_ranges(document: &Document, layout: &Layout) {
    let first = TextPosition::new(0, 0);
    let pages: Vec<_> = layout.pages().map(|page| page.range()).collect();
    let lines: Vec<_> = layout.lines().map(|line| line.range()).collect();
    for ranges in [pages, lines] {
        assert_eq!(ranges[0].start(), first);
        assert_eq!(ranges[ranges.len() - 1].end(), document.end());
        for range in &ranges {
            assert_valid_position(document, range.start());
        }
        for pair in ranges.windows(2) {
            assert!(pair[0].start() < pair[1].start(), "{pair:?} do not ascend");
            assert_eq!(pair[0].end(), pair[1].start());
        }
    }
}

fn assert_valid_paged_layout(document: &Document, layout: &Layout, mode: WritingMode) {
    assert!(layout.page_count() > 1, "the sample has multiple pages");
    assert_valid_ranges(document, layout);
    let last = layout.pages().last().expect("a page");
    assert!(last.range().start().block > 0);

    let mut next_line = 0;
    for page in layout.pages() {
        assert_eq!(page.lines().start, next_line);
        next_line = page.lines().end;
        for line in page.lines() {
            let line = layout.line(line).expect("the page has the line");
            assert_eq!(line.page(), page.index());
            assert_eq!(line.block(), line.range().start().block);
        }
    }
    assert_eq!(next_line, layout.line_count());

    let [body, annotations, turned] = count(layout.pages().flat_map(|page| page.items()));
    assert!(body > 0, "expected body glyphs");
    assert!(annotations > 0, "expected annotation glyphs");
    assert_eq!(turned > 0, mode == WritingMode::VerticalRl);
    let of_runs = count(layout.glyph_runs().map(Item::Glyphs));
    assert_eq!(of_runs, [body, annotations, turned]);
}

fn assert_valid_continuous_layout(document: &Document, layout: &Layout) {
    let size = layout.page_size();
    let metrics = layout.metrics();
    assert_eq!(size.width, PAGE_WIDTH);
    assert!(size.height.is_finite() && size.height > 0.0);
    assert!(metrics.annotation_band.is_finite() && metrics.annotation_band > 0.0);
    assert!(metrics.character_band.is_finite() && metrics.character_band > 0.0);
    assert!(layout.line_count() > 1, "the sample has multiple lines");
    assert_eq!(layout.page_count(), 1);
    assert_valid_ranges(document, layout);

    let mut previous_top = f32::NEG_INFINITY;
    for line in layout.lines() {
        let rect = line.rect();
        assert!(rect.top > previous_top, "the lines go down");
        assert!(rect.top >= metrics.annotation_band && rect.bottom <= size.height + 0.01);
        assert!(rect.left == 0.0 && (0.0..=PAGE_WIDTH).contains(&rect.right));
        previous_top = rect.top;
    }

    let of_lines = count(layout.lines().flat_map(|line| line.items()));
    assert_eq!(of_lines, count(layout.glyph_runs().map(Item::Glyphs)));
    let [body, annotations, _] = of_lines;
    assert!(body > 0, "expected body glyphs");
    assert!(annotations > 0, "expected annotation glyphs");
}

#[test]
fn sample_document_satisfies_layout_invariants() {
    let document = sample_document();
    for (_, font) in fonts() {
        for mode in [WritingMode::HorizontalTb, WritingMode::VerticalRl] {
            let frame = Frame::page(mode, PAGE_WIDTH, PAGE_HEIGHT);
            let layout = Layout::new(&document, &font, &options(), frame).expect("a layout");
            assert_valid_paged_layout(&document, &layout, mode);
        }
        let frame = Frame::continuous(PAGE_WIDTH);
        let layout = Layout::new(&document, &font, &options(), frame).expect("a layout");
        assert_valid_continuous_layout(&document, &layout);
    }
}

#[test]
fn narrow_page_lays_out_all_characters_without_failing() {
    let document = Document::from_iter([Paragraph::from("あいう").into()]);
    let frame = Frame::page(WritingMode::HorizontalTb, 10.0, PAGE_HEIGHT);
    let layout = Layout::new(&document, serif(), &options(), frame).expect("a layout");
    let first = layout.page(0).expect("a page");
    let start = first.range().start();
    assert_eq!((start.block, start.offset), (0, 0));
    let [body, ..] = count(layout.pages().flat_map(|page| page.items()));
    assert_eq!(body, 3);
}

#[test]
fn a_paragraph_can_be_made_again_from_its_runs() {
    let document = sample_document();
    for block in document.blocks() {
        let koton::Block::Paragraph(paragraph) = block else {
            continue;
        };
        let runs = paragraph.runs().iter();
        let copy = runs.fold(Paragraph::new(), |copy, run| {
            let text = &paragraph.as_str()[run.bytes.clone()];
            copy.decorated(text, run.decoration.clone())
        });
        assert_eq!(copy, *paragraph);
    }
}

/// Every length must give a layout or an error, whatever the font lacks.
#[test]
fn every_font_and_length_has_a_result() {
    let document = sample_document();
    let decorated = Paragraph::new()
        .ruby("山", "やまかわ")
        .ruby("aA", "あ")
        .emphasis("――12。")
        .ruby("川", "か")
        .text("AA")
        .ruby("山", "やまかわ")
        .text("！\u{3099}\u{200D}\u{E0100}🙂\r\n\t\0");
    let decorated = Document::from_iter([decorated.into()]);
    let sizes = [f32::MIN_POSITIVE, 1e-30, 0.1, 16.0, 1e30, f32::MAX];
    for (_, font) in fonts().into_iter().chain(minimal_fonts()) {
        for (document, sizes) in [(&document, &[16.0][..]), (&decorated, &sizes[..])] {
            for &font_size in sizes {
                for &length in sizes {
                    let options = LayoutOptions::new(font_size);
                    for frame in [
                        Frame::page(WritingMode::HorizontalTb, length, length),
                        Frame::page(WritingMode::VerticalRl, length, length),
                        Frame::continuous(length),
                    ] {
                        let result = Layout::new(document, &font, &options, frame);
                        if let Ok(layout) = result {
                            assert!(layout.line_count() > 0);
                        }
                    }
                }
            }
        }
    }
}

/// A letter and its accent can be one character or two.
#[test]
fn an_accent_of_its_own_does_not_turn_a_letter() {
    let words = [
        ("é", "e\u{301}"),
        ("É", "E\u{301}"),
        ("OÉCD", "OE\u{301}CD"),
    ];
    for role in [Role::Body, Role::Ruby] {
        let orientations = |text: &str| {
            let paragraph = match role {
                Role::Body => Paragraph::from("山").text(text).text("川"),
                _ => Paragraph::new().ruby("山川山川", text),
            };
            let layout = lay_out([paragraph], Frame::grid(WritingMode::VerticalRl, 20, 5));
            let runs = layout.glyph_runs().filter(|run| run.role() == role);
            let glyphs = runs.flat_map(|run| {
                let orientation = run.orientation();
                run.glyphs()
                    .map(move |glyph| (orientation, glyph))
                    .collect::<Vec<_>>()
            });
            let mut letters: Vec<_> = glyphs
                .filter_map(|(orientation, glyph)| {
                    let letter = glyph.text()?.chars().next()?;
                    let is_letter = matches!(letter, 'A'..='Z' | 'e' | 'é' | 'É');
                    is_letter.then_some((glyph.origin().y, orientation))
                })
                .collect();
            letters.sort_by(|a, b| a.0.total_cmp(&b.0));
            letters.into_iter().map(|(_, orientation)| orientation)
        };
        for (composed, decomposed) in words {
            let expected = vec![GlyphOrientation::Sideways; composed.chars().count()];
            for text in [composed, decomposed] {
                assert_eq!(orientations(text).collect::<Vec<_>>(), expected, "{text}");
            }
        }
        // The marks of kana are not accents.
        for text in ["E", "E\u{3099}"] {
            assert_eq!(orientations(text).next(), Some(GlyphOrientation::Upright));
        }
    }
}
