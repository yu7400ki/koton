//! One line of clusters and its adjustment to the measure.

use super::annotation::{LineGlyph, LineShape, place_emphasis};
use super::character_class::CharacterClass;
use super::cluster::{ClusterKind, ClusteredParagraph};
use super::dash::DashPart;
use super::line_break::{LineCharacter, TextLine};
use super::ruby::{PlacedRuby, place_ruby};
use super::spacing::{Gap, SHRINK_STAGES, STRETCH_STAGES};
use super::style::TextStyle;
use crate::drawing::{Role, ShapeKind};
use crate::geometry::Rect;

/// The part of an em that inexact sums of widths can differ by.
const TOLERANCE: f32 = 0.01;

/// The length that lines are composed to.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Measure {
    pub(super) length: f32,
    pub(super) font_size: f32,
}

impl Measure {
    /// Returns the measure for `limit`, which is a whole number of ems when at
    /// least one fits.
    pub(crate) fn new(limit: f32, font_size: f32) -> Self {
        let ems = (limit / font_size + TOLERANCE).floor();
        Self {
            length: if ems < 1.0 { limit } else { ems * font_size },
            font_size,
        }
    }

    /// Returns the measure that is `characters` ems long.
    pub(crate) fn of_characters(characters: u32, font_size: f32) -> Self {
        Self {
            length: characters as f32 * font_size,
            font_size,
        }
    }

    pub(crate) fn holds(&self, length: f32) -> bool {
        length <= self.length + self.tolerance()
    }

    pub(super) fn tolerance(&self) -> f32 {
        TOLERANCE * self.font_size
    }
}

/// How a composed line meets the end of the measure.
#[derive(Debug, Clone, Copy, Default)]
struct Fit {
    /// The length by which the spaces have to grow, or to shrink when it is negative.
    growth: f32,
    /// Whether the last comma or full stop stands outside the measure.
    hangs: bool,
}

/// The change of the spaces of a line that makes it meet the end of the measure.
#[derive(Debug, Default)]
struct Adjustment {
    fit: Fit,
    /// The change of the space before each visible cluster. It is empty when the spaces stay as
    /// they are, as in a line without enough spaces to fill.
    changes: Vec<f32>,
}

/// A line that does not exceed the measure once it is adjusted.
#[derive(Debug)]
pub(super) struct FittedLine {
    line: ComposedLine,
    adjustment: Adjustment,
}

impl FittedLine {
    /// Returns the index of the cluster after the line.
    pub(super) fn end(&self) -> usize {
        self.line.end
    }

    /// Returns whether the line fits without shrinking and without a mark outside the measure.
    pub(super) fn is_natural(&self) -> bool {
        let Fit { growth, hangs } = self.adjustment.fit;
        !hangs && growth >= 0.0
    }

    /// Returns whether the spaces of the line have to grow although no mark hangs.
    pub(super) fn is_loose(&self, measure: Measure) -> bool {
        let Fit { growth, hangs } = self.adjustment.fit;
        !hangs && growth > measure.tolerance()
    }
}

/// What follows the text whose ruby must stay on the line.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum TextEnd {
    Line,
    Paragraph,
    /// A mark that stands outside the measure.
    HangingMark,
}

/// The clusters from `start` to `end` as one line before it is adjusted.
///
/// `gaps[index]` is the space before the cluster at `start + index`. The
/// clusters from `visible_end` are spaces, which take no part in the length.
#[derive(Debug)]
pub(super) struct ComposedLine {
    pub(super) start: usize,
    pub(super) end: usize,
    pub(super) visible_end: usize,
    pub(super) gaps: Vec<Gap>,
    pub(super) rubies: Vec<PlacedRuby>,
    pub(super) length: f32,
    end_space: f32,
    hanging_extent: Option<f32>,
    /// The end of the last ruby from the start of the line.
    pub(super) ruby_end: f32,
}

fn can_hang(paragraph: &ClusteredParagraph, index: usize, font_size: f32) -> bool {
    let cluster = &paragraph.clusters[index];
    let is_half_width = (cluster.extent - font_size / 2.0).abs() < font_size * TOLERANCE;
    matches!(
        cluster.class,
        CharacterClass::Comma | CharacterClass::FullStop
    ) && is_half_width
        && !cluster.has_own_space
        && cluster
            .ruby
            .is_none_or(|ruby| paragraph.rubies[ruby].first < index)
}

impl ClusteredParagraph {
    /// Returns the end of the longest line from `start` whose spaces can shrink
    /// enough to fit `measure`, or that a hanging mark or spaces may end.
    pub(super) fn farthest_end(&self, start: usize, measure: Measure) -> usize {
        let mut length = 0.0_f32;
        let mut spaces = 0.0_f32;
        let mut indented = true;
        for (index, cluster) in self.clusters.iter().enumerate().skip(start) {
            let gap = if index == start {
                0.0
            } else {
                self.gaps[index].minimum()
            };
            indented &= self.is_blank(index);
            if !indented && self.is_blank(index) {
                spaces += gap + cluster.extent;
                continue;
            }
            let before = length + spaces + gap;
            length = before + cluster.extent;
            spaces = 0.0;
            let visible = if can_hang(self, index, measure.font_size) {
                before
            } else {
                length
            };
            if !measure.holds(visible) {
                return index;
            }
        }
        self.clusters.len()
    }

    /// Returns the line of the clusters from `start` to `end` with its adjustment to `measure`,
    /// or `None` when it is too long.
    pub(super) fn fitted_line(
        &self,
        start: usize,
        end: usize,
        measure: Measure,
    ) -> Option<FittedLine> {
        let (line, mut fit) = self.fit(start, end, measure)?;
        if end == self.clusters.len() && !fit.hangs {
            fit.growth = fit.growth.min(0.0);
        }
        let changes = line.changes(fit.growth, measure);
        Some(FittedLine {
            line,
            adjustment: Adjustment { fit, changes },
        })
    }

    /// Returns the line of the clusters from `start` to `end`, which can be too long, without an
    /// adjustment.
    pub(super) fn unadjusted_line(&self, start: usize, end: usize, measure: Measure) -> FittedLine {
        FittedLine {
            line: self.compose(start, end, measure),
            adjustment: Adjustment::default(),
        }
    }

    fn fit(&self, start: usize, end: usize, measure: Measure) -> Option<(ComposedLine, Fit)> {
        let line = self.compose(start, end, measure);
        let fit = line.fit(measure)?;
        if !fit.hangs || !line.ruby_covers_hanging_mark(measure) {
            return Some((line, fit));
        }
        let hung = self.compose_until(start, end, TextEnd::HangingMark, measure);
        if let Some(fit) = hung.fit(measure) {
            return Some((hung, fit));
        }
        line.squeezed(measure).map(|fit| (line, fit))
    }

    /// Composes the line of the clusters from `start` to `end`.
    fn compose(&self, start: usize, end: usize, measure: Measure) -> ComposedLine {
        let text_end = if end == self.clusters.len() {
            TextEnd::Paragraph
        } else {
            TextEnd::Line
        };
        self.compose_until(start, end, text_end, measure)
    }

    fn compose_until(
        &self,
        start: usize,
        end: usize,
        text_end: TextEnd,
        measure: Measure,
    ) -> ComposedLine {
        let clusters = &self.clusters;
        let blanks = |indexes: &mut dyn Iterator<Item = usize>| {
            indexes.take_while(|&index| self.is_blank(index)).count()
        };
        let trailing = blanks(&mut (start..end).rev());
        let visible_end = if start + trailing == end {
            end
        } else {
            end - trailing
        };
        let mut gaps = self.gaps[start..end].to_vec();
        gaps[0] = Gap::default();
        let indent = blanks(&mut (start..end));
        for gap in gaps.iter_mut().take(indent + 1) {
            *gap = gap.rigid();
        }

        let mut line = ComposedLine {
            start,
            end,
            visible_end,
            gaps,
            rubies: Vec::new(),
            length: 0.0,
            end_space: 0.0,
            hanging_extent: None,
            ruby_end: 0.0,
        };
        self.make_room_for_ruby(&mut line, text_end, measure);

        line.length = line.length.max(
            (start..visible_end)
                .map(|index| line.gaps[index - start].width + clusters[index].extent)
                .sum(),
        );
        let last = visible_end - 1;
        line.end_space = clusters[last].spacing().line_end_space() * measure.font_size;
        if last > start && can_hang(self, last, measure.font_size) {
            line.hanging_extent = Some(clusters[last].extent);
        }
        line
    }
}

/// Distributes `amount` over the gaps in the order of the stages, in
/// proportion to what each gap can take in a stage.
///
/// Returns `None` when the stages cannot take the whole amount.
fn distribute<const STAGES: usize>(
    gaps: &[Gap],
    amount: f32,
    capacity: impl Fn(&Gap) -> [f32; STAGES],
) -> Option<Vec<f32>> {
    let mut changes = vec![0.0_f32; gaps.len()];
    let mut rest = amount;
    for stage in 0..STAGES {
        if rest <= 0.0 {
            break;
        }
        let total: f32 = gaps.iter().map(|gap| capacity(gap)[stage]).sum();
        if total <= 0.0 {
            continue;
        }
        let ratio = (rest / total).min(1.0);
        for (change, gap) in changes.iter_mut().zip(gaps) {
            *change += capacity(gap)[stage] * ratio;
        }
        rest -= total * ratio;
    }
    (rest <= amount * 1e-3).then_some(changes)
}

impl ComposedLine {
    fn visible_gaps(&self) -> &[Gap] {
        &self.gaps[..self.visible_end - self.start]
    }

    /// Returns how the line fits `measure`, or `None` when it is too long.
    fn fit(&self, measure: Measure) -> Option<Fit> {
        if measure.holds(self.length) {
            let rest = (measure.length - self.length).max(0.0);
            let end_space = if self.end_space <= rest + measure.tolerance() {
                self.end_space
            } else {
                0.0
            };
            return Some(Fit {
                growth: (rest - end_space).max(0.0),
                hangs: false,
            });
        }
        self.hanging_extent
            .map(|extent| measure.length - (self.length - extent))
            .filter(|&growth| -growth <= self.capacity() + measure.tolerance())
            .map(|growth| Fit {
                growth,
                hangs: true,
            })
            .or_else(|| self.squeezed(measure))
    }

    /// Returns the length by which the spaces of the line can shrink.
    fn capacity(&self) -> f32 {
        self.visible_gaps()
            .iter()
            .map(|gap| gap.width - gap.minimum())
            .sum()
    }

    /// Returns the fit of a line that is too long and whose spaces can shrink
    /// enough.
    fn squeezed(&self, measure: Measure) -> Option<Fit> {
        let amount = self.length - measure.length;
        (amount <= self.capacity() + measure.tolerance()).then_some(Fit {
            growth: -amount,
            hangs: false,
        })
    }

    fn ruby_covers_hanging_mark(&self, measure: Measure) -> bool {
        self.hanging_extent
            .is_some_and(|extent| self.ruby_end > self.length - extent + measure.tolerance())
    }

    /// Returns the changes of the spaces that make the line longer by `growth`, or nothing when
    /// they cannot.
    fn changes(&self, growth: f32, measure: Measure) -> Vec<f32> {
        if growth.abs() <= measure.tolerance() {
            return Vec::new();
        }
        let gaps = self.visible_gaps();
        let changes = if growth > 0.0 {
            distribute::<STRETCH_STAGES>(gaps, growth, |gap| gap.stretch)
        } else {
            distribute::<SHRINK_STAGES>(gaps, (-growth).min(self.capacity()), |gap| gap.shrink)
        };
        let mut changes = changes.unwrap_or_default();
        for change in &mut changes {
            *change *= growth.signum();
        }
        changes
    }
}

impl FittedLine {
    /// Returns the adjusted line, measured from its start.
    pub(super) fn place(
        self,
        style: TextStyle<'_>,
        paragraph: &ClusteredParagraph,
        text: &str,
        measure: Measure,
    ) -> TextLine {
        let Self {
            mut line,
            adjustment,
        } = self;
        for (gap, change) in line.gaps.iter_mut().zip(adjustment.changes) {
            gap.width += change;
        }
        line.place(style, paragraph, text, measure)
    }
}

impl ComposedLine {
    /// Returns the line, measured from its start.
    fn place(
        self,
        style: TextStyle<'_>,
        paragraph: &ClusteredParagraph,
        text: &str,
        measure: Measure,
    ) -> TextLine {
        let mut line = TextLine {
            start_byte: paragraph.clusters[self.start].start,
            glyphs: Vec::with_capacity(self.end - self.start),
            ..TextLine::default()
        };
        let mut position = 0.0_f32;
        let mut extent = 0.0_f32;
        let mut characters: Vec<LineCharacter> = Vec::with_capacity(self.end - self.start);
        let mut add_character = |start_byte, position: f32| {
            // Glyphs with negative advances may bring the position back.
            let start = characters
                .last()
                .map_or(position, |last| last.start.max(position));
            characters.push(LineCharacter { start_byte, start });
            start
        };
        let mut rubies = self.rubies.iter().peekable();
        // The clusters of the dash that the cluster is a part of.
        let mut dash_run = 0..0;
        for (gap, index) in self.gaps.iter().zip(self.start..) {
            let cluster = &paragraph.clusters[index];
            position += gap.width;
            let (dx, dy) = style.mode.advance(position);
            if cluster.kind == ClusterKind::Dash
                && let Some(dash) = &paragraph.dash
            {
                if index >= dash_run.end {
                    let is_dash =
                        |index: &usize| paragraph.clusters[*index].kind == ClusterKind::Dash;
                    dash_run = index..index + (index..self.end).take_while(is_dash).count();
                }
                match dash.at(index - dash_run.start, dash_run.len(), measure.font_size) {
                    DashPart::Glyphs(glyphs, shift) => {
                        let (dx, dy) = style.mode.advance(position + shift);
                        line.glyphs.extend(glyphs.iter().map(|glyph| LineGlyph {
                            glyph_id: glyph.glyph_id,
                            size: style.font_size,
                            placement: glyph.placement.shifted(dx, dy),
                            role: Role::Body,
                            text: cluster.start + glyph.text.start..cluster.start + glyph.text.end,
                        }));
                    }
                    DashPart::Rectangle => {
                        let rest: f32 = (index + 1..dash_run.end)
                            .map(|next| {
                                self.gaps[next - self.start].width + paragraph.clusters[next].extent
                            })
                            .sum();
                        let along = (position, position + cluster.extent + rest);
                        line.shapes.push(LineShape {
                            kind: ShapeKind::Rectangle,
                            role: Role::Body,
                            rect: Rect::from_sides(style.mode, along, style.dash_sides()),
                        });
                    }
                    DashPart::Nothing => {}
                }
            }
            line.glyphs.extend(
                paragraph.glyphs[cluster.glyphs.clone()]
                    .iter()
                    .map(|glyph| LineGlyph {
                        glyph_id: glyph.glyph_id,
                        size: glyph.size,
                        placement: glyph.placement.shifted(dx, dy),
                        role: Role::Body,
                        text: glyph.text.clone(),
                    }),
            );
            if cluster.emphasis {
                let cluster_text = &text[cluster.start..cluster.end];
                place_emphasis(style, cluster, cluster_text, position, &mut line);
            }
            if let Some(placed) =
                rubies.next_if(|placed| paragraph.rubies[placed.ruby].first == index)
            {
                place_ruby(
                    style,
                    &paragraph.rubies[placed.ruby],
                    cluster.emphasis,
                    position + placed.offset,
                    placed.space,
                    measure.length,
                    &mut line,
                );
            }
            let starts = paragraph.character_starts(cluster);
            let is_visible = index < self.visible_end;
            for (character, &start_byte) in starts.iter().enumerate() {
                let start = if is_visible {
                    position + cluster.extent * character as f32 / starts.len() as f32
                } else {
                    extent
                };
                extent = extent.max(add_character(start_byte, start));
            }
            position += cluster.extent;
            if is_visible {
                extent = extent.max(position);
            }
        }
        TextLine {
            characters,
            extent,
            ..line
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::line_break::{break_paragraph, line_segmenter};
    use super::super::orientation::GlyphPlacement;
    use super::super::spacing::Gap;
    use super::super::test_support::*;
    use super::{Measure, distribute};
    use crate::document::Paragraph;
    use crate::font::Font;
    use crate::options::WritingMode::{self, HorizontalTb, VerticalRl};

    const EM: f32 = 20.0;

    /// One line with the glyphs that have ink. Positions are in ems.
    struct Line {
        text: String,
        glyphs: Vec<Glyph>,
    }

    struct Glyph {
        id: u32,
        sideways: bool,
        /// The start of the full-width cell from the start of the line.
        start: f32,
        /// The start and the end of the ink from the start of the line.
        ink: [f32; 2],
        /// The start and the end of the ink across the line.
        across: [f32; 2],
    }

    impl Line {
        fn starts(&self) -> Vec<f32> {
            self.glyphs.iter().map(|glyph| glyph.start).collect()
        }
    }

    fn compose(font: &Font, text: &str, ems: f32, mode: WritingMode) -> Vec<Line> {
        let paragraph = Paragraph::from(text);
        let lines = break_paragraph(
            text_style(font, EM, mode),
            &paragraph,
            Measure::new(ems * EM, EM),
            line_segmenter(),
        )
        .lines;
        let place = |glyph: &super::LineGlyph| {
            let [left, top, right, bottom] = glyph_ink(font, glyph.glyph_id, EM);
            let (sideways, start, ink, across) = match glyph.placement {
                GlyphPlacement::Upright { x, y } if mode == HorizontalTb => {
                    (false, x, [x + left, x + right], [y + top, y + bottom])
                }
                GlyphPlacement::Upright { x, y } => (
                    false,
                    y - font.column_ascent(EM),
                    [y + top, y + bottom],
                    [x + left, x + right],
                ),
                GlyphPlacement::Sideways { x, y } => {
                    (true, y, [y + left, y + right], [x - bottom, x - top])
                }
            };
            Glyph {
                id: glyph.glyph_id,
                sideways,
                start: start / EM,
                ink: ink.map(|value| value / EM),
                across: across.map(|value| value / EM),
            }
        };
        lines
            .iter()
            .enumerate()
            .map(|(index, line)| Line {
                text: line_text(text, &lines, index).to_owned(),
                glyphs: line
                    .glyphs
                    .iter()
                    .filter(|glyph| {
                        font.horizontal_ink(glyph.glyph_id, EM)
                            .is_some_and(|(start, end)| end > start)
                    })
                    .map(place)
                    .collect(),
            })
            .collect()
    }

    fn spread(start: f32, count: usize, step: f32) -> Vec<f32> {
        (0..count)
            .map(|index| start + step * index as f32)
            .collect()
    }

    fn assert_close(actual: &[f32], expected: &[f32], context: &str) {
        assert_eq!(actual.len(), expected.len(), "{context}: {actual:?}");
        for (left, right) in actual.iter().zip(expected) {
            assert!(
                (left - right).abs() < 0.015,
                "{context}: {actual:?} != {expected:?}"
            );
        }
    }

    /// Checks the lines of `text` in both fonts and directions.
    fn assert_lines(text: &str, ems: f32, expected: &[(&str, &[f32])]) {
        for font in test_fonts() {
            for mode in [HorizontalTb, VerticalRl] {
                let lines = compose(&font, text, ems, mode);
                let texts: Vec<&str> = lines.iter().map(|line| line.text.as_str()).collect();
                let expected_texts: Vec<&str> = expected.iter().map(|&(text, _)| text).collect();
                assert_eq!(texts, expected_texts);
                for (line, (text, starts)) in lines.iter().zip(expected) {
                    assert_close(&line.starts(), starts, &format!("{text} {mode:?}"));
                }
            }
        }
    }

    #[test]
    fn a_line_exceeds_the_measure_by_a_hundredth_of_an_em_at_most() {
        let measure = Measure::new(10.0 * EM, EM);
        assert!(measure.holds((10.0 + 0.0095) * EM));
        assert!(!measure.holds((10.0 + 0.0105) * EM));
        assert_eq!(Measure::new((10.0 - 0.0095) * EM, EM).length, 10.0 * EM);
        assert_eq!(Measure::new((10.0 - 0.0105) * EM, EM).length, 9.0 * EM);
    }

    #[test]
    fn spaces_take_a_change_within_a_thousandth_of_it() {
        let gap = Gap {
            stretch: [0.0, 1.0, 1.0, 0.0],
            ..Gap::default()
        };
        let changes = |amount| distribute::<4>(&[gap; 5], amount, |gap| gap.stretch);
        assert_eq!(changes(5.0), Some(vec![1.0; 5]));
        assert_eq!(changes(10.009), Some(vec![2.0; 5]));
        assert_eq!(changes(10.011), None);
    }

    #[test]
    fn opening_brackets_are_flush_with_the_line_head() {
        assert_lines("「あい」", 9.0, &[("「あい」", &[-0.5, 0.5, 1.5, 2.5])]);
        assert_lines("　「あい", 9.0, &[("　「あい", &[0.5, 1.5, 2.5])]);
        assert_lines(
            "あいう「えお",
            3.0,
            &[("あいう", &[0.0, 1.0, 2.0]), ("「えお", &[-0.5, 0.5, 1.5])],
        );
    }

    #[test]
    fn consecutive_punctuation_is_tightened() {
        assert_lines("あ」「い", 9.0, &[("あ」「い", &[0.0, 1.0, 1.5, 2.5])]);
        assert_lines("あ。」い", 9.0, &[("あ。」い", &[0.0, 1.0, 1.5, 2.5])]);
        assert_lines("あ、（い", 9.0, &[("あ、（い", &[0.0, 1.0, 1.5, 2.5])]);
        assert_lines(
            "「『あ』」",
            9.0,
            &[("「『あ』」", &[-0.5, 0.0, 1.0, 2.0, 2.5])],
        );
        assert_lines(
            "あ」・「い",
            9.0,
            &[("あ」・「い", &[0.0, 1.0, 1.5, 2.0, 3.0])],
        );
        assert_lines(
            "あ！？」い",
            9.0,
            &[("あ！？」い", &[0.0, 1.0, 2.0, 3.0, 4.0])],
        );
        assert_lines("あ・い", 9.0, &[("あ・い", &[0.0, 1.0, 2.0])]);
    }

    #[test]
    fn full_line_ends_with_punctuation_of_half_an_em() {
        assert_lines(
            "あ「い」うえお",
            4.0,
            &[
                ("あ「い」", &[0.0, 1.0, 2.0, 3.0]),
                ("うえお", &[0.0, 1.0, 2.0]),
            ],
        );
    }

    #[test]
    fn punctuation_at_the_line_end_keeps_its_space() {
        for mark in ["、", "。", "」"] {
            assert_lines(
                &format!("あいうえおかきく{mark}けこ"),
                9.0,
                &[
                    (&format!("あいうえおかきく{mark}"), &spread(0.0, 9, 1.0)),
                    ("けこ", &[0.0, 1.0]),
                ],
            );
        }
    }

    #[test]
    fn a_stop_that_does_not_fit_hangs() {
        for mark in ["、", "。"] {
            let text = format!("あいう{mark}えお");
            assert_lines(
                &text,
                3.0,
                &[
                    (&format!("あいう{mark}"), &[0.0, 1.0, 2.0, 3.0]),
                    ("えお", &[0.0, 1.0]),
                ],
            );
        }
    }

    #[test]
    fn spaces_shrink_less_before_a_hanging_mark() {
        // The mark would also fit inside if the spaces shrank to a quarter.
        assert_lines(
            "「あ、い、う、え、お、か",
            9.0,
            &[
                (
                    "「あ、い、う、え、お、",
                    &[
                        -0.5, 0.5, 1.5, 2.375, 3.375, 4.25, 5.25, 6.125, 7.125, 8.0, 9.0,
                    ],
                ),
                ("か", &[0.0]),
            ],
        );
    }

    #[test]
    fn a_line_ends_where_its_spaces_shrink_the_least() {
        // The mark after the next letter could hang if the spaces shrank more.
        for font in test_fonts() {
            for mode in [HorizontalTb, VerticalRl] {
                let text = "が」と、がと、空は波、「と」と、船と波、は海海灯";
                let line = compose(&font, text, 17.0, mode).remove(0);
                assert_eq!(line.text, "が」と、がと、空は波、「と」と、船と");
            }
        }
    }

    #[test]
    fn hanging_marks_reach_no_farther_than_the_margin() {
        for font in test_fonts() {
            for mode in [HorizontalTb, VerticalRl] {
                for mark in ["、", "。", "，", "．"] {
                    let lines = compose(&font, &format!("あいう{mark}えお"), 3.0, mode);
                    let ink = lines[0].glyphs[3].ink;
                    assert!(ink[0] >= 3.0 && ink[1] <= 3.41, "{mark} {mode:?} {ink:?}");
                }
            }
        }
    }

    #[test]
    fn closing_brackets_do_not_hang() {
        assert_lines(
            "あいうえおかきくけ」こ",
            9.0,
            &[
                ("あいうえおかきく", &spread(0.0, 8, 8.0 / 7.0)),
                ("け」こ", &[0.0, 1.0, 2.0]),
            ],
        );
    }

    #[test]
    fn spaces_of_punctuation_shrink_to_a_quarter_of_an_em() {
        assert_lines(
            "あ、い「うえおか",
            5.0,
            &[
                ("あ、い「う", &[0.0, 1.0, 2.0, 3.0, 4.0]),
                ("えおか", &[0.0, 1.0, 2.0]),
            ],
        );
        assert_lines(
            "あ、い」うえおか",
            5.0,
            &[
                ("あ、い」う", &[0.0, 1.0, 2.0, 3.0, 4.0]),
                ("えおか", &[0.0, 1.0, 2.0]),
            ],
        );
        assert_lines(
            "あ、い、う」えお",
            5.0,
            &[
                ("あ、い、う」", &[0.0, 1.0, 1.75, 2.75, 3.5, 4.5]),
                ("えお", &[0.0, 1.0]),
            ],
        );
    }

    #[test]
    fn middle_dots_keep_their_space() {
        assert_lines(
            "あ・いう・え」か",
            6.0,
            &[
                ("あ・いう・", &[0.0, 1.0, 2.0, 3.0, 4.0]),
                ("え」か", &[0.0, 1.0, 2.0]),
            ],
        );
    }

    #[test]
    fn full_stops_keep_their_space() {
        assert_lines(
            "あ。い。う」えお",
            5.0,
            &[
                ("あ。い。", &[0.0, 1.0, 2.0, 3.0]),
                ("う」えお", &[0.0, 1.0, 2.0, 3.0]),
            ],
        );
    }

    #[test]
    fn lines_that_cannot_shrink_spread_their_letters() {
        assert_lines(
            "あいうえおかきくけっこ",
            9.0,
            &[
                ("あいうえおかきく", &spread(0.0, 8, 8.0 / 7.0)),
                ("けっこ", &[0.0, 1.0, 2.0]),
            ],
        );
    }

    #[test]
    fn spaces_of_punctuation_grow_after_those_of_letters() {
        assert_lines(
            "あ、いうえおかきくっこ",
            9.0,
            &[
                (
                    "あ、いうえおかき",
                    &[0.0, 1.0, 2.0, 3.2, 4.4, 5.6, 6.8, 8.0],
                ),
                ("くっこ", &[0.0, 1.0, 2.0]),
            ],
        );
        assert_lines(
            "あ、いうえおかっこ",
            7.0,
            &[
                ("あ、いうえお", &[0.0, 1.0, 2.25, 3.5, 4.75, 6.0]),
                ("かっこ", &[0.0, 1.0, 2.0]),
            ],
        );
    }

    #[test]
    fn lines_that_need_wide_spaces_keep_their_natural_ones() {
        assert_lines(
            "あいうえおっか",
            5.0,
            &[
                ("あいうえ", &[0.0, 1.0, 2.0, 3.0]),
                ("おっか", &[0.0, 1.0, 2.0]),
            ],
        );
    }

    #[test]
    fn the_last_line_keeps_its_spaces() {
        assert_lines("あ、い", 9.0, &[("あ、い", &[0.0, 1.0, 2.0])]);
    }

    #[test]
    fn lines_with_few_spaces_stay_short() {
        for font in test_fonts() {
            let lines = compose(&font, "あいabcdefghijklmnopq", 9.0, HorizontalTb);
            assert_eq!(lines[0].text, "あい");
            assert_close(&lines[0].starts(), &[0.0, 1.0], "short line");
        }
    }

    #[test]
    fn indents_do_not_change_when_the_line_does() {
        assert_lines(
            "　あいうえおかきくけっこ",
            10.0,
            &[
                ("　あいうえおかきく", &spread(1.0, 8, 8.0 / 7.0)),
                ("けっこ", &[0.0, 1.0, 2.0]),
            ],
        );
    }

    #[test]
    fn spaces_at_the_line_end_take_no_part_in_the_length() {
        assert_lines(
            "あいう　えお",
            3.0,
            &[("あいう　", &[0.0, 1.0, 2.0]), ("えお", &[0.0, 1.0])],
        );
    }

    #[test]
    fn quarter_em_separates_japanese_from_western() {
        for font in test_fonts() {
            for (mode, text) in [
                (HorizontalTb, "あabcい"),
                (HorizontalTb, "あ12い"),
                (VerticalRl, "あabcい"),
                (VerticalRl, "あ123い"),
            ] {
                let line = compose(&font, text, 9.0, mode).remove(0);
                let word = shape_width(&font, text.trim_matches(['あ', 'い']));
                let last = line.glyphs.len() - 1;
                assert!((line.glyphs[1].start - 1.25).abs() < 0.03, "{text}");
                assert!(
                    (line.glyphs[last].start - (1.5 + word)).abs() < 0.002,
                    "{text}"
                );
                assert_eq!(line.glyphs[1].sideways, mode == VerticalRl);
            }
        }
    }

    fn shape_width(font: &Font, text: &str) -> f32 {
        super::super::shape::shape_with_direction(
            font.face(),
            text,
            1.0,
            harfrust::Direction::LeftToRight,
        )
        .iter()
        .map(|glyph| glyph.advance)
        .sum()
    }

    #[test]
    fn one_or_two_digits_take_one_upright_em() {
        for font in test_fonts() {
            for digits in ["6", "12", "24", "00"] {
                let line = compose(&font, &format!("月{digits}日"), 9.0, VerticalRl).remove(0);
                let last = line.glyphs.len() - 1;
                assert_eq!(last, digits.len() + 1);
                assert_close(&[line.glyphs[last].start], &[2.0], digits);
                let digits = &line.glyphs[1..last];
                assert!(digits.iter().all(|glyph| !glyph.sideways));
                let left = digits
                    .iter()
                    .map(|glyph| glyph.across[0])
                    .fold(1.0, f32::min);
                let right = digits
                    .iter()
                    .map(|glyph| glyph.across[1])
                    .fold(-1.0, f32::max);
                assert!(left >= -0.5 && right <= 0.5, "{left} {right}");
                assert!((left + right).abs() < 0.12, "{left} {right}");
                for glyph in digits {
                    assert!(glyph.ink[0] >= 1.0 && glyph.ink[1] <= 2.0);
                }
            }
        }
    }

    #[test]
    fn two_exclamation_or_question_marks_take_one_upright_em() {
        for font in test_fonts() {
            for marks in ["!?", "!!", "??", "?!"] {
                let line = compose(&font, &format!("え{marks}」"), 9.0, VerticalRl).remove(0);
                assert_close(&[line.glyphs[3].start], &[2.0], marks);
                for glyph in &line.glyphs[1..3] {
                    assert!(!glyph.sideways);
                    assert!(glyph.across[0] >= -0.5 && glyph.across[1] <= 0.5);
                }
            }
        }
    }

    #[test]
    fn three_digits_and_words_are_rotated() {
        let font = test_font();
        for text in ["あ100い", "あWi-Fiい", "あ1,234い", "あ-5い"] {
            let line = compose(&font, text, 9.0, VerticalRl).remove(0);
            let last = line.glyphs.len() - 1;
            assert!(
                line.glyphs[1..last].iter().all(|glyph| glyph.sideways),
                "{text}"
            );
        }
    }

    #[test]
    fn full_width_digits_and_marks_stand_one_to_an_em() {
        assert_lines("１２３号", 9.0, &[("１２３号", &[0.0, 1.0, 2.0, 3.0])]);
        assert_lines("え！？　あ", 9.0, &[("え！？　あ", &[0.0, 1.0, 2.0, 4.0])]);
    }

    #[test]
    fn dashes_are_drawn_without_seams() {
        for font in test_fonts() {
            for mode in [HorizontalTb, VerticalRl] {
                for character in ["—", "―"] {
                    for length in 2..=9_usize {
                        let text = format!("あ{}い", character.repeat(length));
                        let line = compose(&font, &text, 20.0, mode).remove(0);
                        let last = line.glyphs.len() - 1;
                        let end = 1.0 + length as f32;
                        assert_close(&[line.glyphs[last].start], &[end], &text);
                        let mut reached = line.glyphs[1].ink[1];
                        assert!((1.0..1.1).contains(&line.glyphs[1].ink[0]), "{text}");
                        for glyph in &line.glyphs[2..last] {
                            assert!(glyph.ink[0] <= reached - 0.02, "{text} has a seam");
                            assert_close(&glyph.across, &line.glyphs[1].across, &text);
                            reached = reached.max(glyph.ink[1]);
                        }
                        assert!(reached <= end && reached > end - 0.35, "{text} {reached}");
                    }
                }
            }
        }
    }

    #[test]
    fn dashes_and_ellipses_are_neither_divided_nor_spaced() {
        for mark in ["——", "……"] {
            let text = format!("あいう{mark}えおかき");
            for font in test_fonts() {
                for mode in [HorizontalTb, VerticalRl] {
                    let lines = compose(&font, &text, 4.0, mode);
                    assert_eq!(lines[0].text, "あいう");
                    assert_eq!(lines[1].text, format!("{mark}えお"));
                }
            }
        }
        let mut starts = vec![0.0, 8.0 / 7.0];
        starts.extend(spread(15.0 / 7.0, 7, 8.0 / 7.0));
        assert_lines(
            "あ……いうえおかきくっけ",
            10.0,
            &[("あ……いうえおかき", &starts), ("くっけ", &[0.0, 1.0, 2.0])],
        );
    }

    #[test]
    fn long_dashes_and_ellipses_are_divided_between_pairs() {
        for mark in ["—", "…"] {
            let text = format!("あいう{}え", mark.repeat(6));
            for font in test_fonts() {
                for mode in [HorizontalTb, VerticalRl] {
                    let lines = compose(&font, &text, 8.0, mode);
                    let texts: Vec<&str> = lines.iter().map(|line| line.text.as_str()).collect();
                    let first = format!("あいう{}", mark.repeat(4));
                    let second = format!("{}え", mark.repeat(2));
                    assert_eq!(texts, [first.as_str(), second.as_str()]);
                }
            }
        }
    }

    #[test]
    fn ruled_lines_are_not_spaced_apart() {
        for rule in ["━", "═", "█"] {
            let text = format!("これはまたもや{}です「あ", rule.repeat(3));
            for font in test_fonts() {
                for mode in [HorizontalTb, VerticalRl] {
                    let line = compose(&font, &text, 13.0, mode).remove(0);
                    assert_eq!(line.glyphs.len(), 12, "{text}");
                    let rules = &line.starts()[7..10];
                    assert!(rules[0] > 7.5, "{text} is spread");
                    assert_close(rules, &spread(rules[0], 3, 1.0), &text);
                }
            }
        }
    }

    #[test]
    fn a_line_before_a_wide_space_fills_the_measure() {
        assert_lines(
            "あいうえおかきくけ　こさ",
            10.0,
            &[
                ("あいうえおかきくけ　", &spread(0.0, 9, 9.0 / 8.0)),
                ("こさ", &[0.0, 1.0]),
            ],
        );
        assert_lines(
            "あいう！　えおかき",
            5.0,
            &[
                ("あいう！　", &[0.0, 1.0, 2.0, 3.0]),
                ("えおかき", &[0.0, 1.0, 2.0, 3.0]),
            ],
        );
    }

    #[test]
    fn a_unit_has_the_direction_of_its_number() {
        for font in test_fonts() {
            for unit in ["℃", "％", "‰", "㎏"] {
                for number in ["-5", "100", "3.5"] {
                    let text = format!("夜{number}{unit}の");
                    let line = compose(&font, &text, 9.0, VerticalRl).remove(0);
                    let last = line.glyphs.len() - 1;
                    let turned: Vec<bool> = line.glyphs[1..last]
                        .iter()
                        .map(|glyph| glyph.sideways)
                        .collect();
                    assert!(turned.iter().all(|&sideways| sideways), "{text} {turned:?}");
                }
                for text in [format!("夜25{unit}の"), format!("夜５{unit}の")] {
                    let line = compose(&font, &text, 9.0, VerticalRl).remove(0);
                    assert!(line.glyphs.iter().all(|glyph| !glyph.sideways), "{text}");
                }
            }
        }
    }

    #[test]
    fn a_unit_is_not_spaced_from_its_number() {
        for font in test_fonts() {
            for unit in ["℃", "％"] {
                for mode in [HorizontalTb, VerticalRl] {
                    let text = format!("あ100{unit}い");
                    let line = compose(&font, &text, 9.0, mode).remove(0);
                    let word = shape_width(&font, "100");
                    assert_close(
                        &[line.glyphs[4].start, line.glyphs[5].start],
                        &[1.25 + word, 2.25 + word],
                        &text,
                    );
                }
            }
        }
    }

    #[test]
    fn spaces_at_the_line_head_count_against_the_measure() {
        let font = test_font();
        let text = "　".repeat(100);
        let paragraph = super::super::cluster::cluster_paragraph(
            text_style(&font, EM, HorizontalTb),
            &Paragraph::from(&*text),
        );
        assert_eq!(
            paragraph.farthest_end(0, super::Measure::new(5.0 * EM, EM)),
            5
        );
    }

    #[test]
    fn full_width_words_are_not_divided() {
        assert_lines(
            "あいうＡＢＣか",
            5.0,
            &[
                ("あいう", &[0.0, 1.0, 2.0]),
                ("ＡＢＣか", &[0.0, 1.0, 2.0, 3.0]),
            ],
        );
    }

    #[test]
    fn dashes_keep_the_marks_combined_with_them() {
        for font in test_fonts() {
            for mode in [HorizontalTb, VerticalRl] {
                let mark = compose(&font, "山\u{3099}", 9.0, mode)[0].glyphs[1].id;
                let line = compose(&font, "あ――\u{3099}い", 9.0, mode).remove(0);
                assert!(line.glyphs.iter().any(|glyph| glyph.id == mark));
            }
        }
    }

    #[test]
    fn characters_of_several_code_units_take_one_em() {
        assert_lines("𠮷野家", 9.0, &[("𠮷野家", &[0.0, 1.0, 2.0])]);
        assert_lines(
            "葛\u{E0100}の葉",
            9.0,
            &[("葛\u{E0100}の葉", &[0.0, 1.0, 2.0])],
        );
        assert_lines(
            "𠮷𠮷𠮷葛\u{E0100}葛",
            2.0,
            &[
                ("𠮷𠮷", &[0.0, 1.0]),
                ("𠮷葛\u{E0100}", &[0.0, 1.0]),
                ("葛", &[0.0]),
            ],
        );
    }

    #[test]
    fn tightened_marks_do_not_touch() {
        let marks = "「」『』（）〔〕【】〈〉《》、。，．";
        for font in test_fonts() {
            for mode in [HorizontalTb, VerticalRl] {
                for left in marks.chars() {
                    for right in marks.chars().chain("あ・！".chars()) {
                        let text = format!("あ{left}{right}あ");
                        let line = compose(&font, &text, 9.0, mode).remove(0);
                        for pair in line.glyphs.windows(2) {
                            assert!(
                                pair[0].ink[1] <= pair[1].ink[0] + 0.02,
                                "{text} {mode:?}: {} and {} overlap",
                                pair[0].id,
                                pair[1].id
                            );
                        }
                    }
                }
            }
        }
    }
}
