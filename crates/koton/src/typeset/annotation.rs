//! Glyphs on a line and the marks beside its characters.

use std::ops::Range;

use icu_properties::CodePointMapData;
use icu_properties::props::GeneralCategory;
use icu_segmenter::GraphemeClusterSegmenter;

use super::cluster::{Cluster, ClusterKind};
use super::line_break::TextLine;
use super::measures::EmphasisMark;
use super::orientation::GlyphPlacement;
use super::style::TextStyle;
use crate::drawing::{Role, ShapeKind};
use crate::geometry::Rect;
use crate::options::WritingMode;

/// A glyph and its place from the start of a line.
#[derive(Debug, Clone)]
pub(crate) struct LineGlyph {
    /// The index of the font in those of the layout.
    pub(crate) font: usize,
    pub(crate) glyph_id: u32,
    pub(crate) size: f32,
    pub(crate) placement: GlyphPlacement,
    pub(crate) role: Role,
    /// The bytes that the glyph stands for: of the paragraph for the body, and of
    /// [`ComposedParagraph::annotation_text`] for ruby and the marks of notes.
    ///
    /// [`ComposedParagraph::annotation_text`]: super::line_break::ComposedParagraph::annotation_text
    pub(crate) text: Range<usize>,
}

/// A figure in place of glyphs, whose rectangle is relative to the origin of a line.
#[derive(Debug, Clone)]
pub(crate) struct LineShape {
    pub(crate) kind: ShapeKind,
    pub(crate) role: Role,
    pub(crate) rect: Rect,
}

/// The extent in ems of the place of an underline, which touches the boxes of its characters.
const UNDERLINE_PLACE: f32 = 0.1;

/// The thickness in ems of an underline, which is in the middle of its place.
pub(crate) const UNDERLINE_THICKNESS: f32 = 0.04;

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
}

impl TextStyle<'_> {
    /// Returns the distance from the center of the characters to the far side of the place of their
    /// underline.
    pub(super) fn underline_reach(self) -> f32 {
        self.font.character_band(self.font_size) / 2.0 + UNDERLINE_PLACE * self.font_size
    }

    /// Returns the sides across a line with the style `line` of the underline of characters with this
    /// style.
    pub(super) fn underline_sides(self, line: Self) -> (f32, f32) {
        let distance = self.underline_reach() - UNDERLINE_PLACE * self.font_size / 2.0;
        let middle = match self.mode {
            WritingMode::HorizontalTb => distance - line.font.character_center(line.font_size),
            WritingMode::VerticalRl => distance,
        };
        let half = UNDERLINE_THICKNESS * self.font_size / 2.0;
        (middle - half, middle + half)
    }

    /// Returns the distance from the characters to their annotations, between which a vertical line
    /// has the place of the underline. The largest character with it has the style `underline`.
    pub(super) fn distance_to_annotations(self, underline: Option<Self>) -> f32 {
        match (underline, self.mode) {
            (Some(underline), WritingMode::VerticalRl) => {
                underline.underline_reach() - self.font.character_band(self.font_size) / 2.0
            }
            _ => 0.0,
        }
    }

    /// Returns the center of the band for annotations at `distance` from the body, or of the one
    /// beyond it when `outer`.
    pub(super) fn band_center(self, distance: f32, outer: bool) -> (f32, f32) {
        let Self {
            font, font_size, ..
        } = self;
        let bands = if outer { 1.5 } else { 0.5 };
        let distance = distance + font.annotation_extent(font_size) * bands;
        match self.mode {
            WritingMode::HorizontalTb => (0.0, -font.character_ascent(font_size) - distance),
            WritingMode::VerticalRl => (font.character_band(font_size) / 2.0 + distance, 0.0),
        }
    }

    /// Returns the offset that puts the boxes of characters with this style in the center of a line
    /// with the style `line`.
    pub(super) fn offset_to_center(self, line: Self) -> (f32, f32) {
        let center = |style: Self| style.font.character_center(style.font_size);
        match self.mode {
            WritingMode::HorizontalTb => (0.0, center(self) - center(line)),
            WritingMode::VerticalRl => (0.0, 0.0),
        }
    }

    /// Returns the offset of ruby glyphs, which are at `distance` from the body.
    pub(super) fn ruby_offset(self, distance: f32) -> (f32, f32) {
        let (x, y) = self.band_center(distance, false);
        match self.mode {
            WritingMode::HorizontalTb => {
                let baseline = self.font.character_center(self.annotation().font_size);
                (x, y + baseline)
            }
            WritingMode::VerticalRl => (x, y),
        }
    }
}

/// Returns the bounds of the parts of `text`, the characters of a cluster, that take one emphasis
/// mark each at most.
fn emphasis_bounds(kind: ClusterKind, text: &str) -> Vec<usize> {
    match kind {
        ClusterKind::Plain => GraphemeClusterSegmenter::new().segment_str(text).collect(),
        ClusterKind::Dash(_)
        | ClusterKind::UprightGroup
        | ClusterKind::NoteMark(_)
        | ClusterKind::Warichu(_)
        | ClusterKind::Image(_) => vec![0, text.len()],
    }
}

/// Returns whether `text`, a part of a cluster of `kind` that takes one emphasis mark at most, takes it.
fn takes_mark(kind: ClusterKind, text: &str) -> bool {
    match kind {
        ClusterKind::UprightGroup => {
            let characters = emphasis_bounds(ClusterKind::Plain, text);
            let mut characters = characters.windows(2);
            characters.any(|bounds| is_emphasis_target(&text[bounds[0]..bounds[1]]))
        }
        _ => is_emphasis_target(text),
    }
}

/// Returns whether a cluster of `kind` with the characters of `text` takes emphasis marks.
pub(super) fn takes_emphasis(kind: ClusterKind, text: &str) -> bool {
    let bounds = emphasis_bounds(kind, text);
    let mut parts = bounds.windows(2);
    parts.any(|bounds| takes_mark(kind, &text[bounds[0]..bounds[1]]))
}

/// Adds `mark` to `line` at the center of each character of `cluster`, which
/// starts at `position` and has the characters of `text`. `band` is the center of the band of the
/// marks.
pub(super) fn place_emphasis(
    style: TextStyle<'_>,
    mark: EmphasisMark,
    cluster: &Cluster,
    text: &str,
    band: (f32, f32),
    position: f32,
    line: &mut TextLine,
) {
    let font_size = style.font_size;
    let boundaries = emphasis_bounds(cluster.kind, text);
    let (band_x, band_y) = band;
    let step = cluster.extent / (boundaries.len() - 1) as f32;
    for (index, bounds) in boundaries.windows(2).enumerate() {
        if !takes_mark(cluster.kind, &text[bounds[0]..bounds[1]]) {
            continue;
        }
        let (dx, dy) = style.mode.advance(position + step * (index as f32 + 0.5));
        match mark {
            EmphasisMark::Glyph {
                glyph_id,
                center: (center_x, center_y),
                scale,
            } => {
                let size = scale * font_size;
                let units = style.font.font_scale(size);
                line.glyphs.push(LineGlyph {
                    font: 0,
                    glyph_id,
                    size,
                    placement: GlyphPlacement::Upright {
                        x: band_x + -center_x * units + dx,
                        y: band_y + center_y * units + dy,
                    },
                    role: Role::Emphasis,
                    text: 0..0,
                });
            }
            EmphasisMark::Dot { diameter } => {
                let (x, y) = (band_x + dx, band_y + dy);
                let radius = diameter * font_size / 2.0;
                line.shapes.push(LineShape {
                    kind: ShapeKind::Ellipse,
                    role: Role::Emphasis,
                    rect: Rect {
                        left: x - radius,
                        top: y - radius,
                        right: x + radius,
                        bottom: y + radius,
                    },
                });
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::test_support::*;
    use crate::document::{Decoration, Emphasis, Paragraph};
    use crate::font::Font;
    use crate::options::WritingMode;

    const MODES: [WritingMode; 2] = [WritingMode::HorizontalTb, WritingMode::VerticalRl];

    fn mark_id(font: &Font, mode: WritingMode) -> u32 {
        let character = match mode {
            WritingMode::HorizontalTb => '•',
            WritingMode::VerticalRl => '﹅',
        };
        font.face().ink_of(character).expect("a mark").0
    }

    /// Returns the ink of an emphasis mark of `page` whose origin is at 0.
    fn mark_ink(font: &Font, page: &PageGlyphs) -> [f32; 4] {
        let marks = &page.emphasis;
        glyph_ink(font, marks.upright[0].glyph_id, marks.font_size)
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
                let [left, top, right, bottom] = mark_ink(&font, &pages[0]);
                for (mark, [x, y]) in marks.iter().zip(expected) {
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
            for text in ["2026", "11", "illicit", "jij", "AVATAR"] {
                let page = &layout_runs(
                    &font,
                    Paragraph::new().emphasis(text),
                    horizontal_options(200.0, 200.0),
                )[0];
                let (body, marks) = (&page.body.upright, &page.emphasis.upright);
                let [left, _, right, _] = mark_ink(&font, page);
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

    /// JLREQ-D 7.6.1 of its rules for ruby.
    #[test]
    fn emphasis_marks_have_the_same_size_in_every_font() {
        for font in test_fonts() {
            for (mode, extent) in MODES.into_iter().zip([0.22, 0.25]) {
                let options = PageOptions {
                    mode,
                    ..horizontal_options(200.0, 200.0)
                };
                let page = &layout_runs(&font, Paragraph::new().emphasis("あ"), options)[0];
                assert_eq!(page.emphasis.upright[0].glyph_id, mark_id(&font, mode));
                let [left, top, right, bottom] = mark_ink(&font, page);
                let actual = (right - left).max(bottom - top) / TEST_FONT_SIZE;
                assert!((actual - extent).abs() < 1e-4, "{mode:?}: {actual}");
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

    /// JLREQ 3.3.9.
    #[test]
    fn emphasis_skips_punctuation_graphemes() {
        let font = test_font();
        let text = "あ、い。う「え」お“か”き―く・け";
        for options in [
            horizontal_options(400.0, 300.0),
            vertical_options(200.0, 400.0),
        ] {
            let mark = mark_id(&font, options.mode);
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
    fn emphasis_sits_outside_ruby_when_both_are_present() {
        let font = test_font();
        let decoration = Decoration::new()
            .with_ruby("い")
            .with_emphasis(Emphasis::Standard);
        let runs = Paragraph::new().decorated("あ", decoration);

        let horizontal = layout_runs(&font, runs.clone(), horizontal_options(200.0, 200.0));
        let page = &horizontal[0];
        let ([ruby], [mark]) = (&page.ruby.upright[..], &page.emphasis.upright[..]) else {
            panic!("{page:?} must have one ruby character and one mark");
        };
        assert_eq!(mark.glyph_id, mark_id(&font, WritingMode::HorizontalTb));
        assert!(
            mark.y < ruby.y,
            "horizontal ruby must be closer to the body than emphasis"
        );

        let vertical = layout_runs(&font, runs, vertical_options(200.0, 300.0));
        let page = &vertical[0];
        let ([ruby], [mark]) = (&page.ruby.upright[..], &page.emphasis.upright[..]) else {
            panic!("{page:?} must have one ruby character and one mark");
        };
        assert_eq!(mark.glyph_id, mark_id(&font, WritingMode::VerticalRl));
        assert!(
            mark.x > ruby.x,
            "vertical ruby must be closer to the body than emphasis"
        );
    }

    /// JLREQ-D 7.6.2 of its rules for ruby.
    #[test]
    fn only_characters_with_ruby_have_their_marks_beyond_it() {
        let font = test_font();
        let emphasis = Decoration::new().with_emphasis(Emphasis::Standard);
        let runs = Paragraph::new()
            .decorated("あ、", emphasis.clone())
            .decorated("山川", emphasis.clone().with_ruby("か"))
            .decorated("い", emphasis);
        let page = &layout_runs(&font, runs.clone(), vertical_options(200.0, 300.0))[0];
        let marks: Vec<f32> = page.emphasis.upright.iter().map(|mark| mark.x).collect();
        let [first, second, third, last] = marks[..] else {
            panic!("{marks:?} must be four marks");
        };
        assert_eq!((first, second), (last, third));
        assert!((second - first - TEST_ANNOTATION_EXTENT).abs() < 0.01);

        let page = &layout_runs(&font, runs, horizontal_options(200.0, 300.0))[0];
        let marks: Vec<f32> = page.emphasis.upright.iter().map(|mark| mark.y).collect();
        assert_eq!((marks[0], marks[1]), (marks[3], marks[2]));
        assert!((marks[0] - marks[1] - TEST_ANNOTATION_EXTENT).abs() < 0.01);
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
                .with_emphasis(Emphasis::Standard),
        );

        let horizontal = layout_runs(&font, runs.clone(), horizontal_options(200.0, 300.0));
        let page = &horizontal[0];
        assert_eq!(page.ruby.upright.len(), 2);
        for glyph in &page.ruby.upright {
            let top = glyph.y - TEST_ANNOTATION_ASCENDER;
            assert!((top - annotation_extent).abs() < 0.01, "ruby at {top}");
            let advance = glyph_h_advance(&font, glyph.glyph_id, annotation_font_size);
            let (left, right) = (glyph.x, glyph.x + advance);
            assert!(left >= -0.01 && right <= 200.01, "ruby at {left}");
        }
        let [_, top, _, bottom] = mark_ink(&font, page);
        let center = page.emphasis.upright[0].y + (top + bottom) / 2.0;
        assert!(
            (center - annotation_extent / 2.0).abs() < 0.01,
            "outer annotation band must start at the page top, got a mark at {center}"
        );

        let vertical = layout_runs(&font, runs, vertical_options(100.0, 300.0));
        let page = &vertical[0];
        assert_eq!(page.ruby.upright.len(), 2);
        for glyph in &page.ruby.upright {
            let right = glyph.x + annotation_extent;
            assert!(
                (right - (100.0 - annotation_extent)).abs() < 0.01,
                "ruby at {right}"
            );
        }
        let [left, _, right, _] = mark_ink(&font, page);
        let center = page.emphasis.upright[0].x + (left + right) / 2.0;
        assert!(
            (center - (100.0 - annotation_extent / 2.0)).abs() < 0.01,
            "outer annotation band must end at the page edge, got a mark at {center}"
        );

        let sideways = layout_runs(
            &font,
            Paragraph::new().ruby("あ", "ab"),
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
        let body_right = body.x + TEST_CHARACTER_BAND;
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
                        .with_emphasis(Emphasis::Standard),
                ),
                options,
            );
            let plain_page = &plain[0];
            let annotated_page = &annotated[0];
            assert_eq!(plain_page.body.upright, annotated_page.body.upright);
        }
    }
}
