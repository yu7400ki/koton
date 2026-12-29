use super::annotation::{LineGlyph, place_emphasis, place_ruby};
use super::character_class::CharacterClass;
use super::cluster::{ClusterKind, ClusteredParagraph, Ruby};
use super::spacing::{Gap, SHRINK_STAGES, STRETCH_STAGES};
use crate::drawing::Role;
use crate::font::Font;
use crate::options::WritingMode;

/// The part of an em that inexact sums of widths can differ by.
const TOLERANCE: f32 = 0.01;

/// The number of ruby characters by which ruby at an edge of the line may
/// cover the kana next to its base.
const EDGE_RUBY_OVERHANG: f32 = 1.5;

/// The length that lines are composed to.
#[derive(Debug, Clone, Copy)]
pub(super) struct Measure {
    pub(super) length: f32,
    pub(super) font_size: f32,
}

impl Measure {
    /// Returns the measure for `limit`, which is a whole number of ems when at
    /// least one fits.
    pub(super) fn new(limit: f32, font_size: f32) -> Self {
        let ems = (limit / font_size + TOLERANCE).floor();
        Self {
            length: if ems < 1.0 { limit } else { ems * font_size },
            font_size,
        }
    }

    pub(super) fn holds(&self, length: f32) -> bool {
        length <= self.length + self.tolerance()
    }

    pub(super) fn tolerance(&self) -> f32 {
        TOLERANCE * self.font_size
    }
}

/// How a composed line meets the end of the measure, from the smallest change
/// of its spaces to the largest.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum Fit {
    /// The line fits and leaves `rest` empty.
    Natural { rest: f32 },
    /// The last comma or full stop stands outside the measure. The spaces
    /// before it grow by `growth`, or shrink when it is negative.
    Hanging { growth: f32 },
    /// The spaces shrink by `amount`.
    Squeezed { amount: f32 },
}

/// The start of ruby relative to its first base cluster on the line.
#[derive(Debug, Clone, Copy)]
struct PlacedRuby {
    ruby: usize,
    offset: f32,
    /// The space at each opening of the ruby.
    space: f32,
}

/// What follows the text whose ruby must stay on the line.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum TextEnd {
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
    start: usize,
    pub(super) end: usize,
    visible_end: usize,
    gaps: Vec<Gap>,
    rubies: Vec<PlacedRuby>,
    length: f32,
    end_space: f32,
    hanging_extent: Option<f32>,
    /// The end of the last ruby from the start of the line.
    ruby_end: f32,
}

fn can_hang(paragraph: &ClusteredParagraph, index: usize, font_size: f32) -> bool {
    let cluster = &paragraph.clusters[index];
    // Only the glyphs of full-width cells have a body of half an em.
    matches!(
        cluster.class,
        CharacterClass::Comma | CharacterClass::FullStop
    ) && (cluster.extent - font_size / 2.0).abs() < font_size * TOLERANCE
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

    /// Returns the line of the clusters from `start` to `end` and how it fits
    /// `measure`, or `None` when it is too long.
    pub(super) fn fitted_line(
        &self,
        start: usize,
        end: usize,
        measure: Measure,
    ) -> Option<(ComposedLine, Fit)> {
        let line = self.compose(start, end, measure);
        let fit = line.fit(measure)?;
        if !matches!(fit, Fit::Hanging { .. }) || !line.ruby_covers_hanging_mark(measure) {
            return Some((line, fit));
        }
        let hung = self.compose_until(start, end, TextEnd::HangingMark, measure);
        if let Some(fit) = hung.fit(measure) {
            return Some((hung, fit));
        }
        line.squeezed(measure).map(|fit| (line, fit))
    }

    /// Composes the line of the clusters from `start` to `end`.
    pub(super) fn compose(&self, start: usize, end: usize, measure: Measure) -> ComposedLine {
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
                .map(|index| line.gaps[index - start].natural + clusters[index].extent)
                .sum(),
        );
        let last = visible_end - 1;
        line.end_space = clusters[last].class.line_end_space() * measure.font_size;
        if last > start && can_hang(self, last, measure.font_size) {
            line.hanging_extent = Some(clusters[last].extent);
        }
        line
    }

    /// Returns how far `ruby` may reach over `gap` and the cluster at `index`,
    /// which stands before the base when `before`.
    ///
    /// Ruby whose base stands at the other edge of the line reaches farther
    /// over a kana.
    fn ruby_room(
        &self,
        ruby: &Ruby,
        gap: f32,
        index: usize,
        before: bool,
        at_edge: bool,
        font_size: f32,
    ) -> f32 {
        let cluster = &self.clusters[index];
        let ruby_em = Font::annotation_font_size(font_size);
        let limit = if at_edge && cluster.class == CharacterClass::Kana {
            EDGE_RUBY_OVERHANG * ruby_em
        } else {
            ruby_em
        };
        let overhang = if cluster.emphasis && !self.clusters[ruby.first].emphasis {
            0.0
        } else if at_edge && cluster.class == CharacterClass::Kana {
            limit
        } else {
            cluster.class.ruby_overhang(before) * font_size
        };
        (gap + overhang.min(cluster.extent)).min(limit)
    }

    /// Places the ruby of `line` and widens the gaps beside bases whose ruby
    /// is longer than they and their neighbors can hold.
    ///
    /// Ruby that is longer than its base stays apart from the rubies next to it.
    fn make_room_for_ruby(&self, line: &mut ComposedLine, text_end: TextEnd, measure: Measure) {
        struct Previous {
            base_end: usize,
            end: f32,
            is_long: bool,
        }
        let ruby_em = Font::annotation_font_size(measure.font_size);
        let start = line.start;
        let bases_end = match text_end {
            TextEnd::HangingMark => line.visible_end - 1,
            TextEnd::Line | TextEnd::Paragraph => line.visible_end,
        };
        let mut previous: Option<Previous> = None;
        // The end of the clusters before `next`.
        let (mut next, mut pen) = (start, 0.0_f32);
        let first_ruby = self.rubies.partition_point(|ruby| ruby.first < start);
        for (id, ruby) in self.rubies.iter().enumerate().skip(first_ruby) {
            let first = ruby.first;
            if first >= bases_end {
                break;
            }
            let base_end = ruby.end.min(bases_end);
            for index in next..first {
                pen += line.gaps[index - start].natural + self.clusters[index].extent;
            }
            let base: f32 = (first..base_end)
                .map(|index| {
                    let gap = if index == first {
                        0.0
                    } else {
                        line.gaps[index - start].natural
                    };
                    gap + self.clusters[index].extent
                })
                .sum();
            let space = ruby.space_over(base, ruby_em);
            let extent = ruby.extent.min(measure.length) + ruby.spread(space);
            let excess = extent - base;
            let is_long = excess > 0.0;

            let original_gap = if first == start {
                0.0
            } else {
                self.gaps[first].natural
            };
            let at_end = base_end == bases_end;
            let font_size = measure.font_size;
            let room_before = |at_edge: bool| {
                if first == start {
                    return 0.0;
                }
                self.ruby_room(ruby, original_gap, first - 1, true, at_edge, font_size)
            };
            let room_after = if at_end {
                0.0
            } else {
                let gap = line.gaps[base_end - start].natural;
                self.ruby_room(ruby, gap, base_end, false, first == start, font_size)
            };
            let nearest_start = previous.as_ref().map(|previous| {
                let distance = match previous {
                    previous if !is_long && !previous.is_long => 0.0,
                    previous if previous.base_end == first => ruby_em / 2.0,
                    _ => ruby_em,
                };
                previous.end + distance
            });
            let current_gap = line.gaps[first - start].natural;
            let gap_with = |before: f32, room: f32| {
                let apart = nearest_start.map_or(0.0, |nearest| nearest + before - pen);
                current_gap
                    .max(original_gap + (before - room).max(0.0))
                    .max(apart)
            };

            let half = excess / 2.0;
            let room = room_before(false);
            let (before, room) = if !is_long {
                (half, room)
            } else if first == start {
                (0.0, 0.0)
            } else if !at_end {
                // The space that is free without moving the base.
                let free = nearest_start.map_or(room, |nearest| {
                    (pen + current_gap - nearest).clamp(0.0, room)
                });
                (
                    ((excess + free - room_after) / 2.0).clamp(0.0, excess),
                    room,
                )
            } else if text_end == TextEnd::Paragraph
                && measure.holds(pen + gap_with(half, room) + base + half)
            {
                (half, room)
            } else {
                (excess, room_before(true))
            };
            let after = excess - before;
            line.rubies.push(PlacedRuby {
                ruby: id,
                offset: -before,
                space,
            });

            if first > start {
                let gap = &mut line.gaps[first - start];
                let natural = gap_with(before, room);
                gap.natural = natural;
                gap.keep(original_gap.min(before) + (before - room).max(0.0));
                pen += natural;
            }
            if let (Some(previous), Some(nearest)) = (&previous, nearest_start) {
                let mut slack = (pen - before - nearest).max(0.0);
                for gap in &mut line.gaps[previous.base_end - start..=first - start] {
                    gap.keep(gap.natural - slack);
                    slack -= gap.natural - gap.minimum();
                }
            }
            line.ruby_end = pen - before + extent;
            previous = Some(Previous {
                base_end,
                end: line.ruby_end,
                is_long,
            });
            pen += base;
            next = base_end;

            if at_end {
                if first == start {
                    line.length = extent.max(base);
                }
            } else if is_long {
                let gap = &mut line.gaps[base_end - start];
                let gap_after = gap.natural;
                let used = after.min(room_after);
                gap.keep(gap_after.min(used));
                gap.natural += after - used;
            }
        }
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
    pub(super) fn fit(&self, measure: Measure) -> Option<Fit> {
        if measure.holds(self.length) {
            let rest = (measure.length - self.length).max(0.0);
            let end_space = if self.end_space <= rest + measure.tolerance() {
                self.end_space
            } else {
                0.0
            };
            return Some(Fit::Natural {
                rest: (rest - end_space).max(0.0),
            });
        }
        self.hanging_extent
            .map(|extent| measure.length - (self.length - extent))
            .filter(|&growth| -growth <= self.capacity() + measure.tolerance())
            .map(|growth| Fit::Hanging { growth })
            .or_else(|| self.squeezed(measure))
    }

    /// Returns the length by which the spaces of the line can shrink.
    fn capacity(&self) -> f32 {
        self.visible_gaps()
            .iter()
            .map(|gap| gap.natural - gap.minimum())
            .sum()
    }

    /// Returns the fit of a line that is too long and whose spaces can shrink
    /// enough.
    fn squeezed(&self, measure: Measure) -> Option<Fit> {
        let amount = self.length - measure.length;
        (amount <= self.capacity() + measure.tolerance()).then_some(Fit::Squeezed { amount })
    }

    fn ruby_covers_hanging_mark(&self, measure: Measure) -> bool {
        self.hanging_extent
            .is_some_and(|extent| self.ruby_end > self.length - extent + measure.tolerance())
    }

    /// Changes the spaces of the line by `growth`. A line without enough
    /// spaces to fill keeps its natural ones.
    fn adjust(&mut self, growth: f32, measure: Measure) {
        if growth.abs() <= measure.tolerance() {
            return;
        }
        let gaps = self.visible_gaps();
        let changes = if growth > 0.0 {
            distribute::<STRETCH_STAGES>(gaps, growth, |gap| gap.stretch)
        } else {
            distribute::<SHRINK_STAGES>(gaps, (-growth).min(self.capacity()), |gap| gap.shrink)
        };
        for (gap, change) in self.gaps.iter_mut().zip(changes.into_iter().flatten()) {
            gap.natural += change * growth.signum();
        }
    }

    /// Adjusts the line as `fit` describes and returns its glyphs, measured
    /// from the start of the line, and the end of its last visible cluster.
    pub(super) fn place(
        mut self,
        font: &Font,
        paragraph: &ClusteredParagraph,
        text: &str,
        fit: Fit,
        measure: Measure,
        direction: WritingMode,
    ) -> (Vec<LineGlyph>, f32) {
        let ends_paragraph = self.end == paragraph.clusters.len();
        match fit {
            Fit::Natural { .. } if ends_paragraph => {}
            Fit::Natural { rest } => self.adjust(rest, measure),
            Fit::Hanging { growth } => self.adjust(growth, measure),
            Fit::Squeezed { amount } => self.adjust(-amount, measure),
        }

        let mut glyphs = Vec::with_capacity(self.end - self.start);
        let mut position = 0.0_f32;
        let mut extent = 0.0_f32;
        let mut rubies = self.rubies.iter().peekable();
        for (gap, index) in self.gaps.iter().zip(self.start..) {
            let cluster = &paragraph.clusters[index];
            position += gap.natural;
            let (dx, dy) = direction.advance(position);
            if cluster.kind == ClusterKind::Dash
                && let Some(dash) = &paragraph.dash
            {
                let is_dash = |index: &usize| paragraph.clusters[*index].kind == ClusterKind::Dash;
                let before = (self.start..index).rev().take_while(is_dash).count();
                let after = (index + 1..self.end).take_while(is_dash).count();
                let (dash_glyphs, shift) = dash.at(before, before + 1 + after, measure.font_size);
                let (dx, dy) = direction.advance(position + shift);
                glyphs.extend(dash_glyphs.iter().map(|glyph| LineGlyph {
                    glyph_id: glyph.glyph_id,
                    placement: glyph.placement.shifted(dx, dy),
                    role: Role::Body,
                }));
            }
            glyphs.extend(paragraph.glyphs[cluster.glyphs.clone()].iter().map(
                |&(glyph_id, placement)| LineGlyph {
                    glyph_id,
                    placement: placement.shifted(dx, dy),
                    role: Role::Body,
                },
            ));
            if cluster.emphasis {
                let cluster_text = &text[cluster.start..cluster.end];
                place_emphasis(
                    font,
                    measure.font_size,
                    direction,
                    cluster,
                    cluster_text,
                    position,
                    &mut glyphs,
                );
            }
            if let Some(placed) =
                rubies.next_if(|placed| paragraph.rubies[placed.ruby].first == index)
            {
                place_ruby(
                    font,
                    measure.font_size,
                    direction,
                    &paragraph.rubies[placed.ruby],
                    cluster.emphasis,
                    position + placed.offset,
                    placed.space,
                    measure.length,
                    &mut glyphs,
                );
            }
            position += cluster.extent;
            if index < self.visible_end {
                extent = position;
            }
        }
        (glyphs, extent)
    }
}

#[cfg(test)]
mod tests {
    use super::super::line_break::{break_paragraph, line_segmenter};
    use super::super::orientation::GlyphPlacement;
    use super::super::test_support::*;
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
        rotated: bool,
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

    fn compose(font: &Font, text: &str, ems: f32, direction: WritingMode) -> Vec<Line> {
        let paragraph = Paragraph::from(text);
        let lines = break_paragraph(font, &paragraph, EM, ems * EM, line_segmenter(), direction);
        let place = |glyph: &super::LineGlyph| {
            let [left, top, right, bottom] = glyph_ink(font, glyph.glyph_id, EM);
            let (rotated, start, ink, across) = match glyph.placement {
                GlyphPlacement::Upright { x, y } if direction == HorizontalTb => {
                    (false, x, [x + left, x + right], [y + top, y + bottom])
                }
                GlyphPlacement::Upright { x, y } => (
                    false,
                    y - font.column_ascent(EM),
                    [y + top, y + bottom],
                    [x + left, x + right],
                ),
                GlyphPlacement::Rotated { x, y } => {
                    (true, y, [y + left, y + right], [x - bottom, x - top])
                }
            };
            Glyph {
                id: glyph.glyph_id,
                rotated,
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
            for direction in [HorizontalTb, VerticalRl] {
                let lines = compose(&font, text, ems, direction);
                let texts: Vec<&str> = lines.iter().map(|line| line.text.as_str()).collect();
                let expected_texts: Vec<&str> = expected.iter().map(|&(text, _)| text).collect();
                assert_eq!(texts, expected_texts);
                for (line, (text, starts)) in lines.iter().zip(expected) {
                    assert_close(&line.starts(), starts, &format!("{text} {direction:?}"));
                }
            }
        }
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
            for direction in [HorizontalTb, VerticalRl] {
                let text = "が」と、がと、空は波、「と」と、船と波、は海海灯";
                let line = compose(&font, text, 17.0, direction).remove(0);
                assert_eq!(line.text, "が」と、がと、空は波、「と」と、船と");
            }
        }
    }

    #[test]
    fn hanging_marks_reach_no_farther_than_the_margin() {
        for font in test_fonts() {
            for direction in [HorizontalTb, VerticalRl] {
                for mark in ["、", "。", "，", "．"] {
                    let lines = compose(&font, &format!("あいう{mark}えお"), 3.0, direction);
                    let ink = lines[0].glyphs[3].ink;
                    assert!(
                        ink[0] >= 3.0 && ink[1] <= 3.41,
                        "{mark} {direction:?} {ink:?}"
                    );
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
            for (direction, text) in [
                (HorizontalTb, "あabcい"),
                (HorizontalTb, "あ12い"),
                (VerticalRl, "あabcい"),
                (VerticalRl, "あ123い"),
            ] {
                let line = compose(&font, text, 9.0, direction).remove(0);
                let word = shape_width(&font, text.trim_matches(['あ', 'い']));
                let last = line.glyphs.len() - 1;
                assert!((line.glyphs[1].start - 1.25).abs() < 0.03, "{text}");
                assert!(
                    (line.glyphs[last].start - (1.5 + word)).abs() < 0.002,
                    "{text}"
                );
                assert_eq!(line.glyphs[1].rotated, direction == VerticalRl);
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
                assert!(digits.iter().all(|glyph| !glyph.rotated));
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
                    assert!(!glyph.rotated);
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
                line.glyphs[1..last].iter().all(|glyph| glyph.rotated),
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
            for direction in [HorizontalTb, VerticalRl] {
                for character in ["—", "―"] {
                    for length in 2..=9_usize {
                        let text = format!("あ{}い", character.repeat(length));
                        let line = compose(&font, &text, 20.0, direction).remove(0);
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
                for direction in [HorizontalTb, VerticalRl] {
                    let lines = compose(&font, &text, 4.0, direction);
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
                for direction in [HorizontalTb, VerticalRl] {
                    let lines = compose(&font, &text, 8.0, direction);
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
                for direction in [HorizontalTb, VerticalRl] {
                    let line = compose(&font, &text, 13.0, direction).remove(0);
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
                        .map(|glyph| glyph.rotated)
                        .collect();
                    assert!(turned.iter().all(|&rotated| rotated), "{text} {turned:?}");
                }
                for text in [format!("夜25{unit}の"), format!("夜５{unit}の")] {
                    let line = compose(&font, &text, 9.0, VerticalRl).remove(0);
                    assert!(line.glyphs.iter().all(|glyph| !glyph.rotated), "{text}");
                }
            }
        }
    }

    #[test]
    fn a_unit_is_not_spaced_from_its_number() {
        for font in test_fonts() {
            for unit in ["℃", "％"] {
                for direction in [HorizontalTb, VerticalRl] {
                    let text = format!("あ100{unit}い");
                    let line = compose(&font, &text, 9.0, direction).remove(0);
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
            &font,
            &Paragraph::from(&*text),
            EM,
            HorizontalTb,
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
            for direction in [HorizontalTb, VerticalRl] {
                let mark = compose(&font, "山\u{3099}", 9.0, direction)[0].glyphs[1].id;
                let line = compose(&font, "あ――\u{3099}い", 9.0, direction).remove(0);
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
            for direction in [HorizontalTb, VerticalRl] {
                for left in marks.chars() {
                    for right in marks.chars().chain("あ・！".chars()) {
                        let text = format!("あ{left}{right}あ");
                        let line = compose(&font, &text, 9.0, direction).remove(0);
                        for pair in line.glyphs.windows(2) {
                            assert!(
                                pair[0].ink[1] <= pair[1].ink[0] + 0.02,
                                "{text} {direction:?}: {} and {} overlap",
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
