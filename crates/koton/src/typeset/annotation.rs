use icu_properties::CodePointMapData;
use icu_properties::props::GeneralCategory;
use icu_segmenter::GraphemeClusterSegmenter;

use super::cluster::{Cluster, ClusterKind, Ruby};
use super::orientation::{GlyphPlacement, ShapedGlyph};
use crate::drawing::Role;
use crate::font::Font;
use crate::options::WritingMode;

/// A glyph and its place from the start of a line.
#[derive(Debug)]
pub(crate) struct LineGlyph {
    pub(crate) glyph_id: u32,
    pub(crate) placement: GlyphPlacement,
    pub(crate) role: Role,
}

fn is_punctuation(character: char) -> bool {
    let category = CodePointMapData::<GeneralCategory>::new().get(character);
    matches!(
        category,
        GeneralCategory::DashPunctuation
            | GeneralCategory::OpenPunctuation
            | GeneralCategory::ClosePunctuation
            | GeneralCategory::ConnectorPunctuation
            | GeneralCategory::OtherPunctuation
            | GeneralCategory::InitialPunctuation
            | GeneralCategory::FinalPunctuation
    )
}

/// Returns whether the character `cluster` takes an emphasis mark.
fn is_emphasis_target(cluster: &str) -> bool {
    let Some(first) = cluster.chars().next() else {
        return false;
    };
    !first.is_whitespace() && !is_punctuation(first)
}

impl WritingMode {
    /// Returns the offset that is `distance` along a line.
    pub(super) fn advance(self, distance: f32) -> (f32, f32) {
        match self {
            Self::HorizontalTb => (distance, 0.0),
            Self::VerticalRl => (0.0, distance),
        }
    }

    /// Returns the center of the band for annotations next to the body.
    fn inner_band_center(self, font: &Font, font_size: f32) -> (f32, f32) {
        let half_band = font.annotation_extent(font_size) / 2.0;
        match self {
            Self::HorizontalTb => (0.0, -font.column_ascent(font_size) - half_band),
            Self::VerticalRl => (font.column_width(font_size) / 2.0 + half_band, 0.0),
        }
    }

    /// Returns the offset of ruby glyphs, which are farther from the body than
    /// emphasis marks when `outer`.
    fn ruby_offset(self, font: &Font, font_size: f32, outer: bool) -> (f32, f32) {
        let (x, y) = self.inner_band_center(font, font_size);
        let shift = if outer {
            font.annotation_extent(font_size)
        } else {
            0.0
        };
        match self {
            Self::HorizontalTb => {
                let baseline = font.column_center(Font::annotation_font_size(font_size));
                (x, y - shift + baseline)
            }
            Self::VerticalRl => (x + shift, y),
        }
    }
}

/// Adds an emphasis mark at the center of each character of `cluster`, which
/// starts at `position` and has the characters of `text`.
pub(super) fn place_emphasis(
    font: &Font,
    font_size: f32,
    mode: WritingMode,
    cluster: &Cluster,
    text: &str,
    position: f32,
    glyphs: &mut Vec<LineGlyph>,
) {
    let Some((glyph_id, (origin_x, origin_y))) = font.emphasis_mark(font_size) else {
        return;
    };
    let boundaries: Vec<usize> = match cluster.kind {
        ClusterKind::Plain => GraphemeClusterSegmenter::new().segment_str(text).collect(),
        ClusterKind::Dash | ClusterKind::UprightGroup => vec![0, text.len()],
    };
    let (band_x, band_y) = mode.inner_band_center(font, font_size);
    let step = cluster.extent / (boundaries.len() - 1) as f32;
    for (index, bounds) in boundaries.windows(2).enumerate() {
        if !is_emphasis_target(&text[bounds[0]..bounds[1]]) {
            continue;
        }
        let (dx, dy) = mode.advance(position + step * (index as f32 + 0.5));
        glyphs.push(LineGlyph {
            glyph_id,
            placement: GlyphPlacement::Upright {
                x: band_x + origin_x + dx,
                y: band_y + origin_y + dy,
            },
            role: Role::Emphasis,
        });
    }
}

/// Adds the glyphs of `ruby` from `position` with `space` at each opening,
/// compressed to `limit` when they are longer. `outer` places them outside
/// emphasis marks.
#[expect(clippy::too_many_arguments)]
pub(super) fn place_ruby(
    font: &Font,
    font_size: f32,
    mode: WritingMode,
    ruby: &Ruby,
    outer: bool,
    position: f32,
    space: f32,
    limit: f32,
    glyphs: &mut Vec<LineGlyph>,
) {
    let compression = ruby_compression(ruby.extent, limit, &ruby.glyphs);
    let (band_dx, band_dy) = mode.ruby_offset(font, font_size, outer);
    for (glyph, openings) in ruby.spread_glyphs() {
        let spread = space * openings as f32;
        let (dx, dy) = mode.advance(position - glyph.pen + glyph.pen * compression + spread);
        glyphs.push(LineGlyph {
            glyph_id: glyph.glyph_id,
            placement: glyph.placement.shifted(dx + band_dx, dy + band_dy),
            role: Role::Ruby,
        });
    }
}

/// Returns the ratio of the distances between `ruby_glyphs` at which they fit `span`.
fn ruby_compression(ruby_extent: f32, span: f32, ruby_glyphs: &[ShapedGlyph]) -> f32 {
    if ruby_extent <= span {
        return 1.0;
    }
    let max_advance = ruby_glyphs
        .iter()
        .map(|glyph| glyph.advance)
        .fold(0.0_f32, f32::max);
    let target = (span - max_advance).max(0.0);
    let original = ruby_extent - max_advance;
    if original <= 0.0 {
        0.0
    } else {
        (target / original).min(1.0)
    }
}

#[cfg(test)]
mod tests {
    use super::super::shape::shape_with_direction;
    use super::super::test_support::*;
    use crate::document::{Decoration, Emphasis, Paragraph};
    use crate::font::Font;
    use harfrust::Direction;

    fn mark_id(font: &Font) -> u32 {
        let (glyph_id, _) = font.emphasis_mark(TEST_FONT_SIZE).expect("a mark");
        glyph_id
    }

    #[test]
    fn ruby_is_centered_over_base_text_in_both_directions() {
        let font = test_font();
        let runs = Paragraph::new().ruby("あい", "か");
        let annotation_font_size = TEST_FONT_SIZE / 2.0;

        let horizontal = layout_runs(&font, runs.clone(), horizontal_options(200.0, 200.0));
        let page = &horizontal[0];
        let body = &page.body.upright;
        let body_start = body
            .iter()
            .map(|glyph| glyph.x)
            .fold(f32::INFINITY, f32::min);
        let body_end = body
            .iter()
            .map(|glyph| glyph.x + glyph_h_advance(&font, glyph.glyph_id, TEST_FONT_SIZE))
            .fold(f32::NEG_INFINITY, f32::max);
        let body_center = (body_start + body_end) / 2.0;
        let ruby = &page.ruby.upright;
        assert_eq!(ruby.len(), 1);
        let ruby_center =
            ruby[0].x + glyph_h_advance(&font, ruby[0].glyph_id, annotation_font_size) / 2.0;
        assert!(
            (ruby_center - body_center).abs() < 0.01,
            "horizontal ruby center {ruby_center} != base center {body_center}"
        );
        assert!(ruby[0].y < body[0].y);

        let vertical = layout_runs(&font, runs, vertical_options(200.0, 300.0));
        let page = &vertical[0];
        let body = &page.body.upright;
        let body_top = body
            .iter()
            .map(|glyph| glyph.y - TEST_BODY_ASCENDER)
            .fold(f32::INFINITY, f32::min);
        let body_bottom = body
            .iter()
            .map(|glyph| glyph.y - TEST_BODY_DESCENDER)
            .fold(f32::NEG_INFINITY, f32::max);
        let body_center = (body_top + body_bottom) / 2.0;
        let ruby = &page.ruby.upright;
        assert_eq!(ruby.len(), 1);
        let ruby_top = ruby[0].y - TEST_ANNOTATION_ASCENDER;
        let ruby_bottom = ruby[0].y - TEST_ANNOTATION_DESCENDER;
        let ruby_center = (ruby_top + ruby_bottom) / 2.0;
        assert!(
            (ruby_center - body_center).abs() < 0.01,
            "vertical ruby center {ruby_center} != base center {body_center}"
        );
        let column_width = TEST_COLUMN_WIDTH;
        assert!(
            ruby[0].x >= body[0].x + column_width - 0.01,
            "vertical ruby x {} must be right of the base column",
            ruby[0].x
        );
    }

    /// Returns the positions along the line of the body and the annotation
    /// glyphs of the first page, measured from the start of their em boxes.
    fn starts_along_line(font: &Font, runs: &Paragraph, vertical: bool) -> [Vec<f32>; 2] {
        let options = if vertical {
            vertical_options(200.0, 160.0)
        } else {
            horizontal_options(160.0, 200.0)
        };
        let page = &layout_runs(font, runs.clone(), options)[0];
        [
            (&page.body.upright, TEST_BODY_ASCENDER),
            (&page.ruby.upright, TEST_ANNOTATION_ASCENDER),
        ]
        .map(|(glyphs, ascender)| {
            glyphs
                .iter()
                .map(|glyph| {
                    if vertical {
                        glyph.y - ascender
                    } else {
                        glyph.x
                    }
                })
                .collect()
        })
    }

    fn assert_starts(runs: Paragraph, body: &[f32], annotation: &[f32]) {
        for font in test_fonts() {
            for vertical in [false, true] {
                let actual = starts_along_line(&font, &runs, vertical);
                for (actual, expected) in actual.iter().zip([body, annotation]) {
                    assert_eq!(actual.len(), expected.len(), "{runs:?}");
                    for (actual, expected) in actual.iter().zip(expected) {
                        assert!(
                            (actual - expected).abs() < 0.01,
                            "{runs:?} vertical {vertical}: {actual} != {expected}"
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn long_ruby_hangs_over_kana_without_widening_the_line() {
        assert_starts(
            Paragraph::new().text("い").ruby("掌", "かきく").text("う"),
            &[0.0, 16.0, 32.0],
            &[12.0, 20.0, 28.0],
        );
    }

    #[test]
    fn ruby_hangs_over_kana_by_one_ruby_character_at_most() {
        assert_starts(
            Paragraph::new()
                .text("い")
                .ruby("掌", "かきくけこさ")
                .text("う"),
            &[0.0, 24.0, 48.0],
            &[8.0, 16.0, 24.0, 32.0, 40.0, 48.0],
        );
    }

    #[test]
    fn long_ruby_widens_the_line_beside_kanji() {
        assert_starts(
            Paragraph::new().text("山").ruby("掌", "かきく").text("川"),
            &[0.0, 20.0, 40.0],
            &[16.0, 24.0, 32.0],
        );
    }

    #[test]
    fn long_ruby_covers_the_space_of_punctuation() {
        assert_starts(
            Paragraph::new()
                .text("い、")
                .ruby("掌", "かきく")
                .text("「川"),
            &[0.0, 16.0, 32.0, 48.0, 64.0],
            &[28.0, 36.0, 44.0],
        );
    }

    #[test]
    fn rubies_on_both_sides_of_a_kana_do_not_meet() {
        assert_starts(
            Paragraph::new()
                .text("山")
                .ruby("掌", "かきくけ")
                .text("と")
                .ruby("理", "かきくけ")
                .text("は"),
            &[0.0, 20.0, 40.0, 60.0, 80.0],
            &[16.0, 24.0, 32.0, 40.0, 56.0, 64.0, 72.0, 80.0],
        );
    }

    #[test]
    fn rubies_of_adjacent_bases_do_not_meet() {
        assert_starts(
            Paragraph::new()
                .ruby("漢", "かきくけ")
                .ruby("字", "さしすせ"),
            &[0.0, 44.0],
            &[0.0, 8.0, 16.0, 24.0, 36.0, 44.0, 52.0, 60.0],
        );
        assert_starts(
            Paragraph::new()
                .ruby("漢", "かきくけ")
                .ruby("あ", "さしすせ"),
            &[0.0, 44.0],
            &[0.0, 8.0, 16.0, 24.0, 36.0, 44.0, 52.0, 60.0],
        );
        assert_starts(
            Paragraph::new().ruby("あ", "かきく").ruby("あ", "か"),
            &[0.0, 24.0],
            &[0.0, 8.0, 16.0, 28.0],
        );
        assert_starts(
            Paragraph::new()
                .text("山")
                .ruby("光", "ひかり")
                .ruby("魔", "ちから")
                .text("山"),
            &[0.0, 20.0, 48.0, 68.0],
            &[16.0, 24.0, 32.0, 44.0, 52.0, 60.0],
        );
    }

    #[test]
    fn long_ruby_does_not_reach_the_ruby_of_a_neighbor() {
        assert_starts(
            Paragraph::new()
                .ruby("あ", "か")
                .ruby("掌", "かきく")
                .text("山"),
            &[0.0, 20.0, 40.0],
            &[4.0, 16.0, 24.0, 32.0],
        );
    }

    #[test]
    fn rubies_that_fit_their_bases_keep_the_line_solid() {
        assert_starts(
            Paragraph::new()
                .ruby("漢", "かん")
                .ruby("方", "ほう")
                .ruby("薬", "や"),
            &[0.0, 16.0, 32.0],
            &[0.0, 8.0, 16.0, 24.0, 36.0],
        );
    }

    #[test]
    fn short_ruby_is_spread_over_its_base() {
        // The spaces between the characters are twice those at the ends.
        assert_starts(
            Paragraph::new().ruby("漢字", "かじ"),
            &[0.0, 16.0],
            &[4.0, 20.0],
        );
        assert_starts(
            Paragraph::new().ruby("三文字", "かきくけ"),
            &[0.0, 16.0, 32.0],
            &[2.0, 14.0, 26.0, 38.0],
        );
        assert_starts(
            Paragraph::new().ruby("三文字", "かき"),
            &[0.0, 16.0, 32.0],
            &[8.0, 32.0],
        );
    }

    #[test]
    fn ruby_of_one_character_or_the_length_of_its_base_is_solid() {
        assert_starts(
            Paragraph::new().ruby("三文字", "か"),
            &[0.0, 16.0, 32.0],
            &[20.0],
        );
        assert_starts(
            Paragraph::new().ruby("漢字", "かきくけ"),
            &[0.0, 16.0],
            &[0.0, 8.0, 16.0, 24.0],
        );
    }

    #[test]
    fn spread_ruby_characters_are_two_ruby_characters_apart_at_most() {
        assert_starts(
            Paragraph::new().ruby("漢字漢字漢", "かき"),
            &[0.0, 16.0, 32.0, 48.0, 64.0],
            &[24.0, 48.0],
        );
        assert_starts(
            Paragraph::new().ruby("漢字漢字漢字漢", "かきく"),
            &[0.0, 16.0, 32.0, 48.0, 64.0, 80.0, 96.0],
            &[28.0, 52.0, 76.0],
        );
    }

    #[test]
    fn short_ruby_is_spread_at_the_edges_of_a_line() {
        assert_starts(
            Paragraph::new()
                .ruby("漢字", "かじ")
                .text("あいうえおか")
                .ruby("山川", "やか")
                .ruby("山川", "かわ")
                .text("あ"),
            &[
                0.0, 16.0, 32.0, 48.0, 64.0, 80.0, 96.0, 112.0, 128.0, 144.0, 0.0, 16.0, 32.0,
            ],
            &[4.0, 20.0, 132.0, 148.0, 4.0, 20.0],
        );
    }

    #[test]
    fn long_ruby_stays_apart_from_spread_ruby() {
        assert_starts(
            Paragraph::new()
                .ruby("漢字", "かじ")
                .ruby("掌", "かきくけ")
                .ruby("漢字", "かじ"),
            &[0.0, 16.0, 40.0, 64.0, 80.0],
            &[4.0, 20.0, 32.0, 40.0, 48.0, 56.0, 68.0, 84.0],
        );
    }

    /// Returns the positions along the line of the glyphs of `ruby` over `base`.
    fn ruby_origins(font: &Font, base: &str, ruby: &str, vertical: bool) -> Vec<f32> {
        let options = if vertical {
            vertical_options(200.0, 160.0)
        } else {
            horizontal_options(160.0, 200.0)
        };
        let runs = Paragraph::new().ruby(base, ruby);
        let ruby = &layout_runs(font, runs, options)[0].ruby;
        let mut origins: Vec<f32> = ruby
            .upright
            .iter()
            .map(|glyph| if vertical { glyph.y } else { glyph.x })
            .chain(ruby.sideways.iter().map(|glyph| glyph.y))
            .collect();
        origins.sort_by(f32::total_cmp);
        origins
    }

    #[test]
    fn western_words_and_joined_marks_in_ruby_are_not_spread() {
        for font in test_fonts() {
            for vertical in [false, true] {
                for word in ["Sky", "Red Sky", "Don’t", "1–2", "2026", "……", "――"] {
                    let origins = ruby_origins(&font, "漢字漢字", word, vertical);
                    let shaped =
                        shape_with_direction(font.face(), word, 8.0, Direction::LeftToRight);
                    let length: f32 = shaped.iter().map(|glyph| glyph.advance).sum();
                    assert_eq!(origins.len(), shaped.len());
                    for (origin, glyph) in origins.iter().zip(&shaped) {
                        let expected = 32.0 - length / 2.0 + glyph.x;
                        assert!(
                            (origin - expected).abs() < 0.01,
                            "{word} vertical {vertical}: {origin} != {expected}"
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn western_words_beside_kana_are_spread_as_one_character() {
        let font = test_font();
        let width: f32 = shape_with_direction(font.face(), "AB", 8.0, Direction::LeftToRight)
            .iter()
            .map(|glyph| glyph.advance)
            .sum();
        let origins = ruby_origins(&font, "漢字漢字", "ABかき", false);
        let space = (64.0 - width - 16.0) / 3.0;
        let first = glyph_h_advance(
            &font,
            shape_with_direction(font.face(), "A", 8.0, Direction::LeftToRight)[0].glyph_id,
            8.0,
        );
        assert!((origins[0] - space / 2.0).abs() < 0.01, "{origins:?}");
        assert!((origins[1] - origins[0] - first).abs() < 0.5, "{origins:?}");
        assert!((origins[2] - origins[0] - width - space).abs() < 0.01);
        assert!((origins[3] - origins[2] - 8.0 - space).abs() < 0.01);
    }

    #[test]
    fn symbols_beside_western_letters_and_joined_bars_in_ruby_are_not_spread() {
        let words = [
            "Wi\u{2010}Fi",
            "Wi\u{2011}Fi",
            "a·b",
            "3×4",
            "€100",
            "\u{2212}5",
            "C♯",
            "1–2",
            "Love♡",
            "━━",
            "——",
        ];
        for font in test_fonts() {
            for vertical in [false, true] {
                for word in words {
                    // A base of one character leaves less space to spread over.
                    let [wide, narrow] = ["漢字漢字", "漢"].map(|base| {
                        let origins = ruby_origins(&font, base, word, vertical);
                        origins
                            .windows(2)
                            .map(|pair| pair[1] - pair[0])
                            .collect::<Vec<f32>>()
                    });
                    assert_eq!(wide.len(), narrow.len());
                    for (wide, narrow) in wide.iter().zip(&narrow) {
                        assert!(
                            (wide - narrow).abs() < 0.01,
                            "{word} vertical {vertical}: {wide} != {narrow}"
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn symbols_between_kana_in_ruby_are_spread() {
        for font in test_fonts() {
            for vertical in [false, true] {
                let origins = ruby_origins(&font, "漢字漢字", "か×き", vertical);
                for pair in origins.windows(2) {
                    let expected = 8.0 + 40.0 / 3.0;
                    assert!(
                        (pair[1] - pair[0] - expected).abs() < 0.01,
                        "vertical {vertical}: {origins:?}"
                    );
                }
            }
        }
    }

    #[test]
    fn symbols_in_ruby_are_spread() {
        // The base of four characters is as long as eight ruby characters.
        for font in test_fonts() {
            for vertical in [false, true] {
                for (ruby, space) in [
                    ("●●", 16.0),
                    ("○○○", 40.0 / 3.0),
                    ("××", 16.0),
                    ("・・", 16.0),
                    ("﹅﹅", 16.0),
                ] {
                    let origins = ruby_origins(&font, "漢字漢字", ruby, vertical);
                    assert_eq!(origins.len(), ruby.chars().count(), "{ruby}");
                    for pair in origins.windows(2) {
                        assert!(
                            (pair[1] - pair[0] - 8.0 - space).abs() < 0.01,
                            "{ruby} vertical {vertical}: {origins:?}"
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn combining_marks_stay_on_their_characters_in_spread_ruby() {
        for font in test_fonts() {
            for vertical in [false, true] {
                for marked in ["か\u{301}", "ｶﾞ"] {
                    let origins = ruby_origins(&font, "漢字漢字", &format!("{marked}き"), vertical);
                    assert_eq!(origins.len(), 3, "{marked} has a glyph for its mark");
                    // The mark starts at most one ruby character of 8 away, and the
                    // next character is farther.
                    assert!(
                        (origins[1] - origins[0]).abs() < 8.01 && origins[2] - origins[0] > 16.0,
                        "{marked} vertical {vertical}: {origins:?}"
                    );
                }
            }
        }
    }

    #[test]
    fn long_ruby_stays_away_from_emphasis_marks() {
        let mark = [1.0, 2.0].map(|center| center * TEST_FONT_SIZE);
        for font in test_fonts() {
            for vertical in [false, true] {
                let runs = Paragraph::new()
                    .emphasis("あ")
                    .ruby("掌", "かきくけ")
                    .emphasis("い");
                let [body, _] = starts_along_line(&font, &runs, vertical);
                assert_eq!(body.len(), 3);
                assert!((body[1] - mark[0] - 8.0).abs() < 0.01, "{body:?}");
                assert!((body[2] - body[1] - mark[0] - 8.0).abs() < 0.01, "{body:?}");
            }
        }
    }

    #[test]
    fn long_ruby_at_the_paragraph_end_is_centered() {
        assert_starts(
            Paragraph::new().text("い").ruby("掌", "かきく"),
            &[0.0, 16.0],
            &[12.0, 20.0, 28.0],
        );
        assert_starts(
            Paragraph::new()
                .text("あいうえおかきくけ")
                .ruby("掌", "かきく"),
            &[0.0, 16.0, 32.0, 48.0, 64.0, 80.0, 96.0, 112.0, 128.0, 144.0],
            &[136.0, 144.0, 152.0],
        );
    }

    #[test]
    fn long_ruby_at_a_line_edge_covers_more_of_a_kana() {
        assert_starts(
            Paragraph::new().ruby("掌", "てのひら").text("の山"),
            &[0.0, 20.0, 36.0],
            &[0.0, 8.0, 16.0, 24.0],
        );
        assert_starts(
            Paragraph::new()
                .text("あいうえおかき、の")
                .ruby("掌", "てのひら")
                .text("山"),
            &[
                0.0, 16.0, 32.0, 48.0, 64.0, 80.0, 96.0, 112.0, 124.0, 144.0, 0.0,
            ],
            &[128.0, 136.0, 144.0, 152.0],
        );
    }

    #[test]
    fn long_ruby_leaves_equal_spaces_on_both_sides() {
        assert_starts(
            Paragraph::new()
                .text("の")
                .ruby("掌", "てのひら")
                .text("山"),
            &[0.0, 20.0, 40.0],
            &[8.0, 16.0, 24.0, 32.0],
        );
        assert_starts(
            Paragraph::new()
                .text("山")
                .ruby("掌", "てのひら")
                .text("の"),
            &[0.0, 20.0, 40.0],
            &[16.0, 24.0, 32.0, 40.0],
        );
    }

    #[test]
    fn rubies_around_a_mark_stay_apart_when_its_space_shrinks() {
        assert_starts(
            Paragraph::new()
                .text("い、う、え")
                .ruby("掌", "かきくけ")
                .text("、")
                .ruby("掌", "かきくけ")
                .text("おかきく"),
            &[
                0.0, 16.0, 28.0, 44.0, 56.0, 72.0, 88.0, 108.0, 128.0, 144.0, 0.0, 16.0,
            ],
            &[64.0, 72.0, 80.0, 88.0, 104.0, 112.0, 120.0, 128.0],
        );
    }

    #[test]
    fn long_ruby_covers_an_opening_bracket_before_its_base() {
        assert_starts(
            Paragraph::new()
                .text("山「")
                .ruby("掌", "かきくけ")
                .text("山"),
            &[0.0, 16.0, 36.0, 56.0],
            &[24.0, 32.0, 40.0, 48.0],
        );
        assert_starts(
            Paragraph::new().ruby("掌", "かきくけこさ").text("「山"),
            &[0.0, 40.0, 56.0],
            &[0.0, 8.0, 16.0, 24.0, 32.0, 40.0],
        );
    }

    #[test]
    fn spaces_that_hold_ruby_do_not_shrink() {
        // The line is half an em too long. The ruby fills the space of the
        // second comma, so that the other three spaces shrink by a sixth.
        let shrunk = TEST_FONT_SIZE / 6.0;
        assert_starts(
            Paragraph::new()
                .text("「あ、い、")
                .ruby("掌", "かきくけ")
                .text("い「お」かきく"),
            &[
                -8.0,
                8.0,
                24.0,
                40.0 - shrunk,
                56.0 - shrunk,
                72.0 - shrunk,
                88.0 - shrunk,
                104.0 - 2.0 * shrunk,
                120.0 - 2.0 * shrunk,
                136.0 - 2.0 * shrunk,
                152.0 - 3.0 * shrunk,
                0.0,
                16.0,
            ],
            &[64.0, 72.0, 80.0, 88.0].map(|start| start - shrunk),
        );
    }

    #[test]
    fn ruby_beside_a_hanging_mark_ends_with_the_line() {
        assert_starts(
            Paragraph::new()
                .text("あいうえおかきくけ")
                .ruby("掌", "かきく")
                .text("。川"),
            &[
                0.0, 16.0, 32.0, 48.0, 64.0, 80.0, 96.0, 112.0, 128.0, 144.0, 160.0, 0.0,
            ],
            &[136.0, 144.0, 152.0],
        );
    }

    #[test]
    fn ruby_of_a_base_that_starts_with_a_space_is_drawn_over_its_letters() {
        let font = test_font();
        let pages = layout_runs(
            &font,
            Paragraph::new().ruby("　掌", "て"),
            horizontal_options(TEST_FONT_SIZE, 400.0),
        );
        let ruby = &pages[0].ruby.upright;
        assert_eq!(ruby.len(), 1);
        assert!((ruby[0].x - 4.0).abs() < 0.01);
        assert!(ruby[0].y > TEST_LINE_HEIGHT);
        assert_starts(
            Paragraph::new().text("あ").ruby("　", "か"),
            &[0.0, 16.0],
            &[20.0],
        );
        assert_starts(
            Paragraph::new().text("あ").ruby("　掌", "かき"),
            &[0.0, 16.0, 32.0],
            &[32.0, 40.0],
        );
    }

    #[test]
    fn base_with_long_ruby_is_flush_with_the_line_head() {
        assert_starts(
            Paragraph::new().ruby("掌", "かきく").text("い"),
            &[0.0, 16.0],
            &[0.0, 8.0, 16.0],
        );
        assert_starts(
            Paragraph::new().ruby("掌", "かきく").text("川"),
            &[0.0, 24.0],
            &[0.0, 8.0, 16.0],
        );
    }

    #[test]
    fn base_with_long_ruby_is_flush_with_the_line_end() {
        assert_starts(
            Paragraph::new()
                .text("あいうえおかきくけ")
                .ruby("掌", "かきく")
                .text("川川"),
            &[
                0.0, 16.0, 32.0, 48.0, 64.0, 80.0, 96.0, 112.0, 128.0, 144.0, 0.0, 16.0,
            ],
            &[136.0, 144.0, 152.0],
        );
    }

    #[test]
    fn long_ruby_is_compressed_to_fit_the_line() {
        let font = test_font();
        let runs = Paragraph::new()
            .text("あ")
            .ruby("字", "かきくけこさしすせそ");
        let ruby_text = "かきくけこさしすせそ";

        let horizontal = layout_runs(
            &font,
            runs.clone(),
            horizontal_options(40.0, TEST_LINE_HEIGHT),
        );
        assert_eq!(page_starts(&horizontal), vec![(0, 0), (0, "あ".len())]);
        let page = &horizontal[1];
        let body = &page.body.upright;
        assert!(body[0].x.abs() < 0.01, "base x {} != 0", body[0].x);
        let ruby = &page.ruby.upright;
        assert_eq!(ruby.len(), ruby_text.chars().count());
        let last = ruby[ruby.len() - 1];
        let last_advance = glyph_h_advance(&font, last.glyph_id, 8.0);
        assert!(
            (last.x - 24.0).abs() < 0.01,
            "compressed ruby must end its spacing at 24, got {}",
            last.x
        );
        assert!(
            last.x + last_advance <= 40.0 + 0.01,
            "compressed ruby right edge {} exceeds page width 40",
            last.x + last_advance
        );
        let spacing = ruby[1].x - ruby[0].x;
        assert!(
            spacing < 8.0,
            "ruby glyph spacing {spacing} must be compressed"
        );

        let vertical = layout_runs(&font, runs, vertical_options(100.0, 40.0));
        let page = &vertical[0];
        let body = &page.body.upright;
        assert_eq!(body.len(), 2);
        assert!(
            (body[1].y - 14.08).abs() < 0.01,
            "vertical base y {} != 14.08",
            body[1].y
        );
        let ruby = &page.ruby.upright;
        assert_eq!(ruby.len(), ruby_text.chars().count());
        let last = ruby[ruby.len() - 1];
        assert!(
            (last.y - 31.04).abs() < 0.01,
            "compressed vertical ruby must end its spacing at 31.04, got {}",
            last.y
        );
        assert!(
            last.y - TEST_ANNOTATION_DESCENDER <= 40.0 + 0.01,
            "compressed vertical ruby bottom {} exceeds column height 40",
            last.y - TEST_ANNOTATION_DESCENDER
        );
        let spacing = ruby[1].y - ruby[0].y;
        assert!(
            spacing < 8.0,
            "vertical ruby glyph spacing {spacing} must be compressed"
        );
    }

    #[test]
    fn vertical_ruby_uses_body_cluster_orientation_rules() {
        let font = test_font();
        let annotation_font_size = TEST_FONT_SIZE / 2.0;
        let expected = shape_with_direction(
            font.face(),
            "A‘",
            annotation_font_size,
            Direction::LeftToRight,
        )
        .iter()
        .map(|glyph| glyph.glyph_id)
        .collect::<Vec<_>>();
        let result = layout_runs(
            &font,
            Paragraph::new().ruby("あ", "A‘"),
            vertical_options(200.0, 300.0),
        );
        let page = &result[0];
        assert!(page.ruby.upright.is_empty());
        assert_eq!(
            page.ruby
                .sideways
                .iter()
                .map(|glyph| glyph.glyph_id)
                .collect::<Vec<_>>(),
            expected
        );
    }

    #[test]
    fn emphasis_marks_are_centered_on_each_character_except_spaces() {
        // The em boxes of the first line start at y = 16 and those of the
        // first column end at x = 84, so the bands are centered 4 beyond them.
        for font in test_fonts() {
            for (options, expected) in [
                (
                    horizontal_options(200.0, 200.0),
                    [[8.0, 12.0], [40.0, 12.0]],
                ),
                (vertical_options(100.0, 300.0), [[88.0, 8.0], [88.0, 40.0]]),
            ] {
                let pages =
                    layout_runs(&font, Paragraph::new().emphasis("か\u{3099}　い"), options);
                let marks = &pages[0].emphasis.upright;
                assert_eq!(marks.len(), 2, "expected one mark per character");
                for (mark, [x, y]) in marks.iter().zip(expected) {
                    let [left, top, right, bottom] = glyph_ink(&font, mark.glyph_id, 8.0);
                    let center = [mark.x + (left + right) / 2.0, mark.y + (top + bottom) / 2.0];
                    assert!(
                        (center[0] - x).abs() < 0.01 && (center[1] - y).abs() < 0.01,
                        "ink center {center:?} != {:?}",
                        [x, y]
                    );
                }
            }
        }
    }

    #[test]
    fn emphasis_marks_on_half_width_characters_are_apart() {
        for font in test_fonts() {
            let [left, _, right, _] = glyph_ink(&font, mark_id(&font), 8.0);
            for text in ["2026", "11", "illicit", "jij", "AVATAR"] {
                let page = &layout_runs(
                    &font,
                    Paragraph::new().emphasis(text),
                    horizontal_options(200.0, 200.0),
                )[0];
                let (body, marks) = (&page.body.upright, &page.emphasis.upright);
                assert_eq!(marks.len(), text.len());
                for pair in marks.windows(2) {
                    let space = pair[1].x + left - (pair[0].x + right);
                    assert!(space > 0.5, "{text}: marks are {space} apart");
                }
                for (glyph, mark) in body.iter().zip(marks) {
                    let ink = glyph_ink(&font, glyph.glyph_id, TEST_FONT_SIZE);
                    let distance =
                        mark.x + (left + right) / 2.0 - glyph.x - (ink[0] + ink[2]) / 2.0;
                    assert!(distance.abs() < 1.5, "{text}: {distance} from the center");
                }
            }
        }
    }

    #[test]
    fn emphasis_marks_are_smaller_than_ruby() {
        for font in test_fonts() {
            let [left, top, right, bottom] = glyph_ink(&font, mark_id(&font), 8.0);
            for size in [right - left, bottom - top] {
                assert!((2.0..5.0).contains(&size), "ink size {size}");
            }
        }
    }

    #[test]
    fn emphasis_marks_upright_digits_as_one_character() {
        let font = test_font();
        let pages = layout_runs(
            &font,
            Paragraph::new().emphasis("12月"),
            vertical_options(100.0, 300.0),
        );
        assert_eq!(pages[0].emphasis.upright.len(), 2);
    }

    #[test]
    fn digits_of_different_runs_do_not_share_an_em() {
        let font = test_font();
        let glyphs = |runs| {
            let page = &layout_runs(&font, runs, vertical_options(100.0, 300.0))[0];
            (page.body.upright.len(), page.body.sideways.len())
        };
        assert_eq!(glyphs(Paragraph::from("月12日")), (4, 0));
        assert_eq!(glyphs(Paragraph::new().text("月1").emphasis("2日")), (2, 2));
    }

    #[test]
    fn emphasis_skips_punctuation_graphemes() {
        let font = test_font();
        let text = "あ、い。う「え」お“か”き―く・け";
        let mark = mark_id(&font);
        for options in [
            horizontal_options(400.0, 300.0),
            vertical_options(200.0, 400.0),
        ] {
            let result = layout_runs(&font, Paragraph::new().emphasis(text), options);
            let dot_ids = result
                .iter()
                .flat_map(|page| page.emphasis.upright.iter().map(|glyph| glyph.glyph_id))
                .collect::<Vec<_>>();
            assert_eq!(dot_ids.len(), 9, "emphasis must skip punctuation graphemes");
            assert!(dot_ids.iter().all(|&id| id == mark));
        }
    }

    #[test]
    fn emphasis_sits_inside_ruby_when_both_are_present() {
        let font = test_font();
        let decoration = Decoration::new()
            .with_ruby("い")
            .with_emphasis(Emphasis::Sesame);
        let runs = Paragraph::new().decorated("あ", decoration);

        let horizontal = layout_runs(&font, runs.clone(), horizontal_options(200.0, 200.0));
        let page = &horizontal[0];
        let ([ruby], [mark]) = (&page.ruby.upright[..], &page.emphasis.upright[..]) else {
            panic!("{page:?} must have one ruby character and one mark");
        };
        assert_eq!(mark.glyph_id, mark_id(&font));
        assert!(
            mark.y > ruby.y,
            "horizontal emphasis must be closer to the body than ruby"
        );

        let vertical = layout_runs(&font, runs, vertical_options(200.0, 300.0));
        let page = &vertical[0];
        let ([ruby], [mark]) = (&page.ruby.upright[..], &page.emphasis.upright[..]) else {
            panic!("{page:?} must have one ruby character and one mark");
        };
        assert_eq!(mark.glyph_id, mark_id(&font));
        assert!(
            mark.x < ruby.x,
            "vertical emphasis must be closer to the body than ruby"
        );
    }

    #[test]
    fn annotations_stay_inside_the_page_on_the_first_line_and_column() {
        let font = test_font();
        let annotation_font_size = TEST_FONT_SIZE / 2.0;
        let annotation_extent = TEST_ANNOTATION_EXTENT;
        let runs = Paragraph::new().decorated(
            "あ",
            Decoration::new()
                .with_ruby("かい")
                .with_emphasis(Emphasis::Sesame),
        );

        let horizontal = layout_runs(&font, runs.clone(), horizontal_options(200.0, 300.0));
        let page = &horizontal[0];
        let glyphs: Vec<_> = page
            .ruby
            .upright
            .iter()
            .chain(&page.emphasis.upright)
            .collect();
        assert_eq!(glyphs.len(), 3);
        let ascender = TEST_ANNOTATION_ASCENDER;
        let mut min_top = f32::INFINITY;
        for glyph in glyphs {
            let top = glyph.y - ascender;
            min_top = min_top.min(top);
            assert!(
                top >= -0.01,
                "horizontal annotation top {top} is outside the page"
            );
            let advance = glyph_h_advance(&font, glyph.glyph_id, annotation_font_size);
            assert!(
                glyph.x >= -0.01,
                "annotation x {} is left of the page",
                glyph.x
            );
            assert!(
                glyph.x + advance <= 200.0 + 0.01,
                "annotation right edge {} exceeds page width",
                glyph.x + advance
            );
        }
        assert!(
            min_top.abs() < 0.01,
            "outer annotation band must start at the page top, got {min_top}"
        );

        let vertical = layout_runs(&font, runs, vertical_options(100.0, 300.0));
        let page = &vertical[0];
        let glyphs: Vec<_> = page
            .ruby
            .upright
            .iter()
            .chain(&page.emphasis.upright)
            .collect();
        assert_eq!(glyphs.len(), 3);
        for glyph in glyphs {
            let x = glyph.x;
            assert!(x >= -0.01, "vertical annotation x {x} is left of the page");
            assert!(
                x + annotation_extent <= 100.0 + 0.01,
                "vertical annotation right edge {} exceeds page width",
                x + annotation_extent
            );
        }

        let sideways = layout_runs(
            &font,
            Paragraph::new().ruby("あ", "AB"),
            vertical_options(100.0, 300.0),
        );
        let page = &sideways[0];
        let sideways_glyphs = &page.ruby.sideways;
        assert!(!sideways_glyphs.is_empty());
        let ascender = TEST_ANNOTATION_ASCENDER;
        let descender = TEST_ANNOTATION_DESCENDER;
        for glyph in sideways_glyphs {
            let left = glyph.x + descender;
            let right = glyph.x + ascender;
            assert!(
                left >= -0.01,
                "sideways annotation left {left} is outside the page"
            );
            assert!(
                right <= 100.0 + 0.01,
                "sideways annotation right {right} exceeds page width"
            );
        }
    }

    #[test]
    fn annotation_bands_touch_body_em_box_edges() {
        let font = test_font();
        let horizontal = layout_runs(
            &font,
            Paragraph::new().ruby("あ", "か"),
            horizontal_options(200.0, 200.0),
        );
        let page = &horizontal[0];
        let body = &page.body.upright[0];
        let ruby = &page.ruby.upright[0];
        let body_top = body.y - TEST_BODY_ASCENDER;
        let ruby_bottom = ruby.y - TEST_ANNOTATION_DESCENDER;
        assert!(
            (body_top - ruby_bottom).abs() < 0.01,
            "horizontal body em top {body_top} != annotation band bottom {ruby_bottom}"
        );

        let vertical = layout_runs(
            &font,
            Paragraph::new().ruby("あ", "か"),
            vertical_options(200.0, 300.0),
        );
        let page = &vertical[0];
        let body = &page.body.upright[0];
        let ruby = &page.ruby.upright[0];
        let body_right = body.x + TEST_COLUMN_WIDTH;
        assert!(
            (body_right - ruby.x).abs() < 0.01,
            "vertical body em right edge {body_right} != annotation band left edge {}",
            ruby.x
        );
    }

    #[test]
    fn body_glyph_positions_do_not_depend_on_annotations() {
        let font = test_font();
        for options in [
            horizontal_options(200.0, 300.0),
            vertical_options(200.0, 300.0),
        ] {
            let plain = layout_runs(&font, Paragraph::from("あい"), options.clone());
            let annotated = layout_runs(
                &font,
                Paragraph::new().decorated(
                    "あい",
                    Decoration::new()
                        .with_ruby("か")
                        .with_emphasis(Emphasis::Sesame),
                ),
                options,
            );
            let plain_page = &plain[0];
            let annotated_page = &annotated[0];
            assert_eq!(plain_page.body.upright, annotated_page.body.upright);
        }
    }
}
