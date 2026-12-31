//! One line of clusters and its adjustment to the measure.

use std::ops::Range;

use super::annotation::{LineGlyph, LineShape, place_emphasis};
use super::character_class::CharacterClass;
use super::cluster::{ClusterKind, ClusteredParagraph};
use super::dash::DashPart;
use super::line_break::{LineCharacter, LineNoteMark, PlacedImageInText, TextLine};
use super::line_format::{Alignment, LineArea};
use super::ruby::{PlacedRuby, place_ruby};
use super::spacing::{Gap, SHRINK_STAGES, STRETCH_STAGES};
use super::style::TextStyle;
use crate::drawing::{Role, ShapeKind};
use crate::geometry::Rect;
use crate::options::LineAdjustment;

/// The part of an em that inexact sums of widths can differ by.
pub(super) const TOLERANCE: f32 = 0.01;

/// Returns the number of whole ems in `length`.
pub(crate) fn whole_ems(length: f32, font_size: f32) -> f32 {
    (length / font_size + TOLERANCE).floor()
}

/// Returns the least number of whole ems that hold `length`.
pub(crate) fn ems_for(length: f32, font_size: f32) -> f32 {
    (length / font_size - TOLERANCE).ceil()
}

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
        let ems = whole_ems(limit, font_size);
        Self {
            length: if ems < 1.0 { limit } else { ems * font_size },
            font_size,
        }
    }

    /// Returns the measure of lines that are `length` long.
    pub(crate) fn of_length(length: f32, font_size: f32) -> Self {
        Self { length, font_size }
    }

    /// Returns the measure that is `characters` ems long.
    pub(crate) fn of_characters(characters: u32, font_size: f32) -> Self {
        Self {
            length: characters as f32 * font_size,
            font_size,
        }
    }

    pub(crate) fn length(&self) -> f32 {
        self.length
    }

    pub(crate) fn holds(&self, length: f32) -> bool {
        length <= self.length + self.tolerance()
    }

    pub(super) fn tolerance(&self) -> f32 {
        TOLERANCE * self.font_size
    }
}

/// How the lines of a paragraph reach the end of the measure.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Justification {
    pub(crate) adjustment: LineAdjustment,
    /// Whether a comma or a full stop may stand outside the measure.
    pub(crate) hangs: bool,
}

#[cfg(test)]
impl Default for Justification {
    /// Returns the justification of the default options.
    fn default() -> Self {
        let options = crate::options::LayoutOptions::new(1.0);
        let room = crate::options::Frame::continuous(f32::MAX)
            .columns(&options)
            .line;
        let Alignment::Justify(justification) = options.line_alignment(None, room) else {
            panic!("the lines end at different places");
        };
        justification
    }
}

/// The way in which a line fits the measure.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Method {
    /// The line fits with its natural spaces, which can grow.
    Natural,
    /// The spaces shrink so that the whole line fits.
    Squeezed,
    /// The last comma or full stop stands outside the measure. The spaces shrink or grow so that
    /// the rest of the line reaches the end.
    Hanging,
}

/// A line that does not exceed the measure once its spaces change.
#[derive(Debug, Clone)]
pub(super) struct FittedLine {
    line: ComposedLine,
    method: Method,
    /// The change of the space before each visible cluster. It is empty when the spaces stay as
    /// they are.
    changes: Vec<f32>,
    /// The length by which the line ends before the end of the measure because its spaces cannot
    /// grow enough.
    unfilled: f32,
}

impl FittedLine {
    /// Returns the index of the cluster after the line.
    pub(super) fn end(&self) -> usize {
        self.line.end
    }

    /// Returns the index of the cluster after the last one that is not a space at the end of the line.
    pub(super) fn visible_end(&self) -> usize {
        self.line.visible_end
    }

    /// Returns the length with the natural spaces.
    pub(super) fn length(&self) -> f32 {
        self.line.length
    }

    pub(super) fn method(&self) -> Method {
        self.method
    }

    /// Returns whether the line reaches the end of the measure with its natural spaces, or is the
    /// last one of a paragraph.
    pub(super) fn is_full(&self) -> bool {
        self.method == Method::Natural && self.greatest_change() == 0.0
    }

    /// Returns the greatest change of a space of the line, or the length that the line lacks when
    /// its spaces cannot grow enough.
    pub(super) fn greatest_change(&self) -> f32 {
        let changes = self.changes.iter().map(|change| change.abs());
        changes.fold(self.unfilled, f32::max)
    }
}

/// What the text whose ruby must stay on the line follows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum TextStart {
    /// The place where the bases of all lines start.
    Line,
    /// Room for a ruby beyond its base.
    Room,
}

/// What follows the text whose ruby must stay on the line.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum TextEnd {
    Line,
    Paragraph,
    /// A mark that stands outside the measure.
    HangingMark,
    /// Room for a ruby beyond its base.
    Room,
}

/// The clusters from `start` to `end` as one line before it is adjusted.
///
/// `gaps[index]` is the space before the cluster at `start + index`. The
/// clusters from `visible_end` are spaces, which take no part in the length.
#[derive(Debug, Clone)]
pub(super) struct ComposedLine {
    pub(super) start: usize,
    pub(super) end: usize,
    pub(super) visible_end: usize,
    pub(super) gaps: Vec<Gap>,
    pub(super) rubies: Vec<PlacedRuby>,
    pub(super) length: f32,
    /// The length of the ruby in the room before the first base.
    pub(super) ruby_before: f32,
    /// The length of the ruby in the room after the last base.
    pub(super) ruby_after: f32,
    end_space: f32,
    hanging_extent: Option<f32>,
    /// The end of the last ruby from the start of the line.
    pub(super) ruby_end: f32,
}

fn can_hang(paragraph: &ClusteredParagraph, index: usize) -> bool {
    let cluster = &paragraph.clusters[index];
    let font_size = cluster.font_size;
    let is_half_width = (cluster.extent - font_size / 2.0).abs() < font_size * TOLERANCE;
    matches!(
        cluster.class,
        CharacterClass::Comma | CharacterClass::FullStop
    ) && is_half_width
        && font_size <= paragraph.body_size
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
            let visible = if can_hang(self, index) {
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

    /// Returns the ways to fit a line of the clusters from `start` to `end` into `measure`. The one
    /// with a hanging mark is the last. Lines that are not justified keep their natural spaces.
    pub(super) fn fitted_lines(
        &self,
        start: usize,
        end: usize,
        measure: Measure,
        alignment: Alignment,
    ) -> impl Iterator<Item = FittedLine> + use<> {
        let justification = alignment.justification();
        let line = self.compose(start, end, measure, alignment);
        let lines = if measure.holds(line.length) {
            let growth = if justification.is_none() || end == self.clusters.len() {
                0.0
            } else {
                line.rest(measure)
            };
            [Some(line.changed(Method::Natural, growth, measure)), None]
        } else if let Some(Justification { hangs, .. }) = justification {
            let hung = hangs.then(|| self.hung_line(&line, measure));
            [line.squeezed(measure), hung.flatten()]
        } else {
            [None, None]
        };
        lines.into_iter().flatten()
    }

    /// Returns `line` with its last comma or full stop outside `measure`, or `None` when it has no
    /// such mark or is still too long.
    fn hung_line(&self, line: &ComposedLine, measure: Measure) -> Option<FittedLine> {
        let extent = line.hanging_extent?;
        let line = if line.ruby_end > line.length - extent + measure.tolerance() {
            let end = TextEnd::HangingMark;
            self.compose_between(line.start, line.end, TextStart::Line, end, measure)
        } else {
            line.clone()
        };
        let growth = measure.length - (line.length - extent);
        line.can_change(growth, measure)
            .then(|| line.changed(Method::Hanging, growth, measure))
    }

    /// Returns the line of the clusters from `start` to `end`, which can be too long, with its
    /// natural spaces.
    pub(super) fn unadjusted_line(
        &self,
        start: usize,
        end: usize,
        measure: Measure,
        alignment: Alignment,
    ) -> FittedLine {
        let line = self.compose(start, end, measure, alignment);
        line.changed(Method::Natural, 0.0, measure)
    }

    /// Returns the clusters from `start` to `end` as a line with its natural spaces that other text
    /// follows.
    pub(super) fn row(&self, start: usize, end: usize, measure: Measure) -> FittedLine {
        let line = self.compose_between(start, end, TextStart::Line, TextEnd::Line, measure);
        line.changed(Method::Natural, 0.0, measure)
    }

    /// Returns the length of a line of the clusters from `start` to `end` with its natural spaces.
    pub(super) fn natural_length(&self, start: usize, end: usize, measure: Measure) -> f32 {
        let line = self.compose_between(start, end, TextStart::Line, TextEnd::Line, measure);
        line.length
    }

    /// Composes the line of the clusters from `start` to `end`. The end of a paragraph has the room that
    /// the last line leaves only when the lines start at the same place.
    fn compose(
        &self,
        start: usize,
        end: usize,
        measure: Measure,
        alignment: Alignment,
    ) -> ComposedLine {
        let text_end = match alignment {
            Alignment::Justify(_) | Alignment::Start if end == self.clusters.len() => {
                TextEnd::Paragraph
            }
            _ => TextEnd::Line,
        };
        self.compose_between(start, end, TextStart::Line, text_end, measure)
    }

    /// Returns `line` with the rubies at its ends where `alignment` puts them. At an end that does
    /// not align with those of other lines, a longer ruby is in the center of its base if the line
    /// has room for it.
    pub(super) fn with_aligned_ruby(
        &self,
        line: FittedLine,
        alignment: Alignment,
        measure: Measure,
    ) -> FittedLine {
        let text_end = match alignment {
            Alignment::Justify(_) | Alignment::Start => return line,
            Alignment::Center => TextEnd::Room,
            Alignment::End => TextEnd::Line,
        };
        let ComposedLine { start, end, .. } = line.line;
        let centered = self.compose_between(start, end, TextStart::Room, text_end, measure);
        let line = if measure.holds(centered.length_with_ruby()) {
            centered
        } else {
            self.compose(start, end, measure, alignment)
        };
        line.changed(Method::Natural, 0.0, measure)
    }

    fn compose_between(
        &self,
        start: usize,
        end: usize,
        text_start: TextStart,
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
            ruby_before: 0.0,
            ruby_after: 0.0,
            end_space: 0.0,
            hanging_extent: None,
            ruby_end: 0.0,
        };
        self.make_room_for_ruby(&mut line, text_start, text_end, measure);

        line.length = line.length.max(
            (start..visible_end)
                .map(|index| line.gaps[index - start].width + clusters[index].extent)
                .sum(),
        );
        let last = visible_end - 1;
        line.end_space = clusters[last].spacing().line_end_space() * clusters[last].font_size;
        if last > start && can_hang(self, last) {
            line.hanging_extent = Some(clusters[last].extent);
        }
        line
    }
}

/// Distributes `amount` over the gaps in the order of the stages, in
/// proportion to what each gap can take in a stage.
///
/// Returns `None` when more than `tolerance` of the amount is left after the stages.
fn distribute<const STAGES: usize>(
    gaps: &[Gap],
    amount: f32,
    tolerance: f32,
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
    (rest <= tolerance).then_some(changes)
}

impl ComposedLine {
    fn visible_gaps(&self) -> &[Gap] {
        &self.gaps[..self.visible_end - self.start]
    }

    /// Returns the length of the line with the ruby beyond its bases at both ends.
    fn length_with_ruby(&self) -> f32 {
        self.ruby_before + self.length + self.ruby_after
    }

    /// Returns the length that a line that fits `measure` lacks after the space of its last mark.
    fn rest(&self, measure: Measure) -> f32 {
        let rest = (measure.length - self.length).max(0.0);
        let end_space = if self.end_space <= rest + measure.tolerance() {
            self.end_space
        } else {
            0.0
        };
        (rest - end_space).max(0.0)
    }

    /// Returns the length by which the spaces of the line can shrink.
    fn capacity(&self) -> f32 {
        self.visible_gaps()
            .iter()
            .map(|gap| gap.width - gap.minimum())
            .sum()
    }

    /// Returns whether the line does not get too long when its spaces change by `growth`.
    fn can_change(&self, growth: f32, measure: Measure) -> bool {
        -growth <= self.capacity() + measure.tolerance()
    }

    /// Returns the line, which is too long, with spaces that shrink until it fits, or `None` when
    /// they cannot.
    fn squeezed(self, measure: Measure) -> Option<FittedLine> {
        let growth = measure.length - self.length;
        self.can_change(growth, measure)
            .then(|| self.changed(Method::Squeezed, growth, measure))
    }

    /// Returns the line with spaces that make it longer by `growth`, or with its natural ones when
    /// they cannot grow enough.
    fn changed(self, method: Method, growth: f32, measure: Measure) -> FittedLine {
        let gaps = self.visible_gaps();
        let tolerance = measure.tolerance();
        let changes = if growth.abs() <= tolerance {
            Some(Vec::new())
        } else if growth > 0.0 {
            distribute::<STRETCH_STAGES>(gaps, growth, tolerance, |gap| gap.stretch)
        } else {
            let amount = (-growth).min(self.capacity());
            distribute::<SHRINK_STAGES>(gaps, amount, tolerance, |gap| gap.shrink)
                .map(|changes| changes.into_iter().map(|change| -change).collect())
        };
        let unfilled = if changes.is_some() { 0.0 } else { growth };
        FittedLine {
            line: self,
            method,
            changes: changes.unwrap_or_default(),
            unfilled,
        }
    }
}

impl FittedLine {
    /// Returns the adjusted line in `area`.
    pub(super) fn place(
        self,
        style: TextStyle<'_>,
        paragraph: &ClusteredParagraph,
        text: &str,
        area: LineArea,
        alignment: Alignment,
    ) -> TextLine {
        let Self {
            mut line, changes, ..
        } = self;
        for (gap, change) in line.gaps.iter_mut().zip(changes) {
            gap.width += change;
        }
        line.place(style, paragraph, text, area, alignment)
    }
}

/// Adds the character at `start_byte` to `characters`. Returns the start of its box, which is `position`
/// or that of the character before it: glyphs with negative advances may bring the position back.
fn add_character(characters: &mut Vec<LineCharacter>, start_byte: usize, position: f32) -> f32 {
    let last = characters.last();
    let start = last.map_or(position, |last| last.start.max(position));
    characters.push(LineCharacter { start_byte, start });
    start
}

/// Neighboring clusters of a line that have one underline together.
struct UnderlinedPart<'a> {
    clusters: Range<usize>,
    /// The style of the largest cluster.
    style: TextStyle<'a>,
}

impl ComposedLine {
    /// Returns the visible clusters with underlines in a line with `style`.
    fn underlined_parts<'a>(
        &self,
        paragraph: &ClusteredParagraph,
        style: TextStyle<'a>,
    ) -> Vec<UnderlinedPart<'a>> {
        let visible = &paragraph.clusters[self.start..self.visible_end];
        let mut parts: Vec<UnderlinedPart<'a>> = Vec::new();
        for (index, cluster) in (self.start..).zip(visible) {
            if !cluster.has_underline {
                continue;
            }
            match parts.last_mut() {
                Some(part) if part.clusters.end == index => {
                    part.clusters.end = index + 1;
                    let font_size = part.style.font_size.max(cluster.font_size);
                    part.style = part.style.with_size(font_size);
                }
                _ => parts.push(UnderlinedPart {
                    clusters: index..index + 1,
                    style: style.with_size(cluster.font_size),
                }),
            }
        }
        parts
    }

    /// Returns the line in `area`.
    fn place(
        self,
        style: TextStyle<'_>,
        paragraph: &ClusteredParagraph,
        text: &str,
        area: LineArea,
        alignment: Alignment,
    ) -> TextLine {
        let measure = area.measure;
        let line_style = style;
        let mut line = TextLine {
            start_byte: paragraph.clusters[self.start].start,
            has_text: (self.start..self.end).any(|index| {
                let is_note = matches!(paragraph.clusters[index].kind, ClusterKind::Warichu(_));
                !is_note && !paragraph.is_blank(index)
            }),
            start: area.line_start(self.length_with_ruby(), alignment) + self.ruby_before,
            glyphs: Vec::with_capacity(self.end - self.start),
            ruby_before: self.ruby_before,
            ruby_after: (self.ruby_end - self.length).max(0.0),
            ..TextLine::new(style)
        };
        let mut position = 0.0_f32;
        let mut extent = 0.0_f32;
        let mut characters: Vec<LineCharacter> = Vec::with_capacity(self.end - self.start);
        let mut rubies = self.rubies.iter().peekable();
        // The clusters of the dash that the cluster is a part of.
        let mut dash_run = 0..0;
        let underlined = self.underlined_parts(paragraph, style);
        let mut underlined = underlined.iter().peekable();
        // Where the current underline starts along the line.
        let mut underline_start = 0.0_f32;
        for (gap, index) in self.gaps.iter().zip(self.start..) {
            let cluster = &paragraph.clusters[index];
            let style = line_style.with_size(cluster.font_size);
            let (first_glyph, first_shape) = (line.glyphs.len(), line.shapes.len());
            let first_image = line.images.len();
            position += gap.width;
            if let ClusterKind::Warichu(note) = cluster.kind {
                let note = &paragraph.warichu[note];
                let place = (position, cluster.extent);
                position += cluster.extent;
                let gap = self.gaps.get(index + 1 - self.start);
                let next = gap.map(|gap| position + gap.width);
                line.add_warichu(note, line_style, text, place, next, &mut characters);
                extent = extent.max(position);
                continue;
            }
            let part = underlined
                .peek()
                .filter(|part| part.clusters.contains(&index));
            let underline = part.map(|part| part.style);
            let to_annotations = style.distance_to_annotations(underline);
            let (dx, dy) = style.mode.advance(position);
            if let ClusterKind::Dash(dash) = cluster.kind {
                let dash = &paragraph.dashes[dash];
                if index >= dash_run.end {
                    let is_dash = |&next: &usize| {
                        let next_cluster = &paragraph.clusters[next];
                        let follows_heading = paragraph.heading_end == Some(next_cluster.start);
                        next_cluster.kind == cluster.kind && (next == index || !follows_heading)
                    };
                    dash_run = index..index + (index..self.end).take_while(is_dash).count();
                }
                match dash.at(index - dash_run.start, dash_run.len()) {
                    DashPart::Glyphs(glyphs, shift) => {
                        let (dx, dy) = style.mode.advance(position + shift);
                        line.glyphs.extend(glyphs.iter().map(|glyph| LineGlyph {
                            font: glyph.font,
                            glyph_id: glyph.glyph_id,
                            size: glyph.size,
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
                            rect: Rect::from_sides(style.mode, along, dash.sides),
                        });
                    }
                    DashPart::Nothing => {}
                }
            }
            let role = match cluster.kind {
                ClusterKind::NoteMark(_) => Role::NoteMark,
                ClusterKind::Plain
                | ClusterKind::Dash(_)
                | ClusterKind::UprightGroup
                | ClusterKind::Image(_)
                | ClusterKind::Warichu(_) => Role::Body,
            };
            if let ClusterKind::Image(image) = cluster.kind {
                let image = &paragraph.images[image];
                line.images.push(PlacedImageInText {
                    image: image.image.clone(),
                    start_byte: cluster.start,
                    rect: image.rect(style.mode, position),
                });
            }
            line.glyphs.extend(
                paragraph.glyphs[cluster.glyphs.clone()]
                    .iter()
                    .map(|glyph| LineGlyph {
                        font: glyph.font,
                        glyph_id: glyph.glyph_id,
                        size: glyph.size,
                        placement: glyph.placement.shifted(dx, dy),
                        role,
                        text: glyph.text.clone(),
                    }),
            );
            if let Some(emphasis) = cluster.emphasis {
                let mark = style.font.emphasis_mark(emphasis, style.mode);
                let cluster_text = &text[cluster.start..cluster.end];
                let has_ruby = paragraph.is_ruby_base(index);
                place_emphasis(
                    style,
                    mark,
                    cluster,
                    cluster_text,
                    style.band_center(to_annotations, has_ruby),
                    position,
                    &mut line,
                );
            }
            if let Some(placed) =
                rubies.next_if(|placed| paragraph.rubies[placed.ruby].first == index)
            {
                place_ruby(
                    style,
                    &paragraph.rubies[placed.ruby],
                    to_annotations,
                    position + placed.offset,
                    placed.space,
                    measure.length,
                    &mut line,
                );
            }
            if style.font_size != line_style.font_size {
                let (dx, dy) = style.offset_to_center(line_style);
                for glyph in &mut line.glyphs[first_glyph..] {
                    glyph.placement = glyph.placement.shifted(dx, dy);
                }
                for shape in &mut line.shapes[first_shape..] {
                    shape.rect = shape.rect.shifted((dx, dy));
                }
                for image in &mut line.images[first_image..] {
                    image.rect = image.rect.shifted((dx, dy));
                }
            }
            if let Some(mark) = cluster.note_mark() {
                let end = position + cluster.extent;
                match line.note_marks.last_mut() {
                    Some(last) if last.mark == mark => last.end = end,
                    _ => {
                        let start = add_character(&mut characters, cluster.start, position);
                        line.note_marks.push(LineNoteMark {
                            mark,
                            start,
                            end,
                            row: None,
                        });
                    }
                }
            }
            let starts = paragraph.character_starts(cluster);
            let is_visible = index < self.visible_end;
            if is_visible {
                let has_ruby = paragraph.is_ruby_base(index);
                line.reach.add(
                    style,
                    line_style,
                    cluster.emphasis.is_some(),
                    has_ruby,
                    underline,
                );
            }
            for (character, &start_byte) in starts.iter().enumerate() {
                let start = if is_visible {
                    position + cluster.extent * character as f32 / starts.len() as f32
                } else {
                    extent
                };
                extent = extent.max(add_character(&mut characters, start_byte, start));
            }
            if part.is_some_and(|part| part.clusters.start == index) {
                underline_start = position;
            }
            position += cluster.extent;
            if is_visible {
                extent = extent.max(position);
            }
            if let Some(part) = underlined.next_if(|part| part.clusters.end == index + 1)
                && position > underline_start
            {
                let along = (underline_start, position);
                line.shapes.push(LineShape {
                    kind: ShapeKind::Rectangle,
                    role: Role::Underline,
                    rect: Rect::from_sides(
                        style.mode,
                        along,
                        part.style.underline_sides(line_style),
                    ),
                });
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
    use super::{Justification, Measure, distribute};
    use crate::document::Paragraph;
    use crate::font::Font;
    use crate::options::LineAdjustment;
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
        compose_with(font, text, ems, mode, Some(Justification::default()))
    }

    fn compose_with(
        font: &Font,
        text: &str,
        ems: f32,
        mode: WritingMode,
        justification: Option<Justification>,
    ) -> Vec<Line> {
        let paragraph = Paragraph::from(text);
        let lines = break_paragraph(
            text_style(font, EM, mode),
            &paragraph,
            line_format(Measure::new(ems * EM, EM), justification),
            line_segmenter(),
            &[],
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
                    y - font.character_ascent(EM),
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
        assert_lines_with(Some(Justification::default()), text, ems, expected);
    }

    fn assert_lines_with(
        justification: Option<Justification>,
        text: &str,
        ems: f32,
        expected: &[(&str, &[f32])],
    ) {
        for font in test_fonts() {
            for mode in [HorizontalTb, VerticalRl] {
                let lines = compose_with(&font, text, ems, mode, justification);
                let texts: Vec<&str> = lines.iter().map(|line| line.text.as_str()).collect();
                let expected_texts: Vec<&str> = expected.iter().map(|&(text, _)| text).collect();
                assert_eq!(texts, expected_texts);
                for (line, (text, starts)) in lines.iter().zip(expected) {
                    assert_close(&line.starts(), starts, &format!("{text} {mode:?}"));
                }
            }
        }
    }

    /// JLREQ 2.5.3.
    #[test]
    fn a_measure_is_a_whole_number_of_characters_unless_it_is_shorter_than_one() {
        for (limit, length) in [
            (3.0 * EM, 3.0 * EM),
            (3.7 * EM, 3.0 * EM),
            (EM, EM),
            (0.7 * EM, 0.7 * EM),
        ] {
            assert_eq!(Measure::new(limit, EM).length, length, "{limit}");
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
    fn spaces_take_a_change_within_the_tolerance() {
        let gap = Gap {
            stretch: [0.0, 1.0, 1.0, 0.0],
            ..Gap::default()
        };
        let changes = |amount| distribute::<4>(&[gap; 5], amount, 0.25, |gap| gap.stretch);
        assert_eq!(changes(5.0), Some(vec![1.0; 5]));
        assert_eq!(changes(10.25), Some(vec![2.0; 5]));
        assert_eq!(changes(10.375), None);
    }

    /// JLREQ 3.1.11.
    #[test]
    fn a_dash_between_western_characters_stays_beside_them() {
        for font in test_fonts() {
            for mode in [HorizontalTb, VerticalRl] {
                for dash in ["—", "―", "─"] {
                    let text = format!("山Ab{dash}cd山");
                    // The starts from the first letter, on the last line and on a filled one.
                    let starts = |text: &str, ems| {
                        let line = compose(&font, text, ems, mode).swap_remove(0);
                        let starts = line.starts();
                        let word: Vec<f32> =
                            starts[1..6].iter().map(|start| start - starts[1]).collect();
                        (line.text, word)
                    };
                    let (_, natural) = starts(&text, 20.0);
                    let (line, filled) = starts(&format!("{text}「山」"), 6.0);
                    assert_eq!(line, text);
                    assert_close(&filled, &natural, &format!("{text} {mode:?}"));
                }
            }
        }
    }

    /// JLREQ 3.1.5.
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

    /// JLREQ 3.1.4.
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

    /// JLREQ 3.1.9.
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

    /// JLREQ 2.5.1.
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
                for justification in [Some(Justification::default()), SHRINK_FIRST] {
                    let lines = compose_with(&font, text, 17.0, mode, justification);
                    assert_eq!(lines[0].text, "が」と、がと、空は波、「と」と、船と");
                }
            }
        }
    }

    const SHRINK_FIRST: Option<Justification> = Some(Justification {
        adjustment: LineAdjustment::ShrinkFirst,
        hangs: true,
    });

    #[test]
    fn a_line_ends_where_no_space_changes_more_than_necessary() {
        // The bracket fits when the space after the comma shrinks by a quarter of an em. Without
        // the last letter and the bracket, seven spaces grow by less.
        assert_lines(
            "・あ、いうえおかきくけこ」さし",
            12.0,
            &[
                (
                    "・あ、いうえおかきくけ",
                    &[
                        -0.25, 0.75, 1.75, 2.75, 3.929, 5.107, 6.286, 7.464, 8.643, 9.821, 11.0,
                    ],
                ),
                ("こ」さし", &[0.0, 1.0, 2.0, 3.0]),
            ],
        );
    }

    #[test]
    fn a_mark_that_changes_the_spaces_as_much_inside_does_not_hang() {
        // Either two spaces after commas shrink by an eighth, or two between letters grow by one.
        assert_lines(
            "・あ、い、うえお、かきくけ",
            8.0,
            &[
                (
                    "・あ、い、うえお、",
                    &[-0.25, 0.75, 1.75, 2.625, 3.625, 4.5, 5.5, 6.5, 7.5],
                ),
                ("かきくけ", &[0.0, 1.0, 2.0, 3.0]),
            ],
        );
    }

    #[test]
    fn a_line_that_is_full_keeps_its_spaces() {
        // The next letter, which is half as wide, would fit if the spaces shrank.
        for justification in [Some(Justification::default()), SHRINK_FIRST] {
            assert_lines_with(
                justification,
                "あ、い、うｶえ",
                5.0,
                &[
                    ("あ、い、う", &[0.0, 1.0, 2.0, 3.0, 4.0]),
                    ("ｶえ", &[0.0, 0.5]),
                ],
            );
        }
    }

    #[test]
    fn spaces_can_shrink_before_others_grow_or_a_mark_hangs() {
        // JLREQ 3.8.2.
        assert_lines_with(
            SHRINK_FIRST,
            "・あ、いうえおかきくけこ」さし",
            12.0,
            &[
                (
                    "・あ、いうえおかきくけこ」",
                    &[
                        -0.25, 0.75, 1.75, 2.5, 3.5, 4.5, 5.5, 6.5, 7.5, 8.5, 9.5, 10.5, 11.5,
                    ],
                ),
                ("さし", &[0.0, 1.0]),
            ],
        );
        assert_lines_with(
            SHRINK_FIRST,
            "「あ、い、う、え、お、か",
            9.0,
            &[
                (
                    "「あ、い、う、え、お、",
                    &[-0.5, 0.5, 1.5, 2.25, 3.25, 4.0, 5.0, 5.75, 6.75, 7.5, 8.5],
                ),
                ("か", &[0.0]),
            ],
        );
        // The mark hangs only when it does not fit inside.
        assert_lines_with(
            SHRINK_FIRST,
            "あいう。えお",
            3.0,
            &[("あいう。", &[0.0, 1.0, 2.0, 3.0]), ("えお", &[0.0, 1.0])],
        );
    }

    #[test]
    fn marks_can_stay_inside_the_measure() {
        let inside = Some(Justification {
            hangs: false,
            ..Justification::default()
        });
        assert_lines_with(
            inside,
            "・あ、い、うえお。かきくけ",
            8.0,
            &[
                (
                    "・あ、い、うえお。",
                    &[-0.25, 0.75, 1.75, 2.625, 3.625, 4.5, 5.5, 6.5, 7.5],
                ),
                ("かきくけ", &[0.0, 1.0, 2.0, 3.0]),
            ],
        );
        assert_lines_with(
            inside,
            "あいうえおか、きく",
            6.0,
            &[
                ("あいうえお", &[0.0, 1.25, 2.5, 3.75, 5.0]),
                ("か、きく", &[0.0, 1.0, 2.0, 3.0]),
            ],
        );
    }

    #[test]
    fn lines_without_a_common_end_keep_their_natural_spaces() {
        assert_lines_with(
            None,
            "あ、い、う」えおっか「きく",
            5.0,
            &[
                ("あ、い、", &[0.0, 1.0, 2.0, 3.0]),
                ("う」えおっ", &[0.0, 1.0, 2.0, 3.0, 4.0]),
                ("か「きく", &[0.0, 1.0, 2.0, 3.0]),
            ],
        );
        // The mark that does not fit takes the letter before it along.
        assert_lines_with(
            None,
            "あいう。え",
            3.0,
            &[("あい", &[0.0, 1.0]), ("う。え", &[0.0, 1.0, 2.0])],
        );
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

    /// JLREQ 2.5.1.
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

    /// The note at JLREQ 3.8.3.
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

    /// JLREQ 3.8.3.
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

    /// JLREQ 3.8.4.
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
    fn a_line_whose_spaces_almost_reach_its_end_is_not_short() {
        // The greatest space between the number and the ideograph is 0.002 em too small in one font.
        for font in test_fonts() {
            let lines = compose(&font, "2,000山の国の川", 4.0, HorizontalTb);
            assert_eq!(lines[0].text, "2,000山");
            let last = lines[0].starts()[5];
            assert!((last - 3.0).abs() < 0.01, "{last}");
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

    /// JLREQ 3.2.6.
    #[test]
    fn quarter_em_separates_japanese_from_western() {
        for font in test_fonts() {
            for (mode, text) in [
                (HorizontalTb, "あabcい"),
                (HorizontalTb, "あ12い"),
                (VerticalRl, "あabcい"),
                (VerticalRl, "あ12345い"),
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
        super::super::test_support::shape_letters(
            font.face(),
            text,
            1.0,
            harfrust::Direction::LeftToRight,
        )
        .iter()
        .map(|glyph| glyph.advance)
        .sum()
    }

    /// JLREQ 3.2.5.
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

    /// JLREQ 3.2.3.
    #[test]
    fn longer_numbers_and_acronyms_stand_one_character_below_another() {
        for font in test_fonts() {
            for word in ["A", "312", "1969", "OECD", "ABCDEFG", "312!"] {
                let text = format!("あ{word}い");
                let line = compose(&font, &text, 20.0, VerticalRl).remove(0);
                assert_close(&line.starts(), &spread(0.0, word.len() + 2, 1.0), &text);
                assert!(line.glyphs.iter().all(|glyph| !glyph.sideways), "{text}");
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
    fn long_numbers_and_words_are_rotated() {
        let font = test_font();
        for text in ["あ12345い", "あWi-Fiい", "あ1,234い", "あ-5い"] {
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

    /// JLREQ 3.1.10 and 3.1.11.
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
                for number in ["-5", "12345", "3.5"] {
                    let text = format!("夜{number}{unit}の");
                    let line = compose(&font, &text, 9.0, VerticalRl).remove(0);
                    let last = line.glyphs.len() - 1;
                    let turned: Vec<bool> = line.glyphs[1..last]
                        .iter()
                        .map(|glyph| glyph.sideways)
                        .collect();
                    assert!(turned.iter().all(|&sideways| sideways), "{text} {turned:?}");
                }
                for text in ["25", "312", "５"].map(|number| format!("夜{number}{unit}の")) {
                    let line = compose(&font, &text, 9.0, VerticalRl).remove(0);
                    assert!(line.glyphs.iter().all(|glyph| !glyph.sideways), "{text}");
                }
            }
        }
    }

    #[test]
    fn numbers_stay_together_at_every_line_length() {
        let text = "あの1969年と312!と312㎏の１２３４を5㎏";
        for font in test_fonts() {
            for mode in [HorizontalTb, VerticalRl] {
                for ems in 3..=20_u8 {
                    let lines = compose(&font, text, f32::from(ems), mode);
                    let joined: String = lines.iter().map(|line| line.text.as_str()).collect();
                    assert_eq!(joined, text);
                    for line in &lines {
                        assert!(!line.text.starts_with(['㎏', '!']), "{ems}: {}", line.text);
                    }
                    if mode == HorizontalTb {
                        for word in ["1969", "312!", "312㎏", "１２３４"] {
                            let is_whole = lines.iter().any(|line| line.text.contains(word));
                            assert!(is_whole || ems == 3, "{ems}: {word}");
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn a_unit_is_not_spaced_from_its_number() {
        for font in test_fonts() {
            for unit in ["℃", "％"] {
                for mode in [HorizontalTb, VerticalRl] {
                    let text = format!("あ12345{unit}い");
                    let line = compose(&font, &text, 9.0, mode).remove(0);
                    let word = shape_width(&font, "12345");
                    assert_close(
                        &[line.glyphs[6].start, line.glyphs[7].start],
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

    /// JLREQ 3.2.4.
    #[test]
    fn full_width_words_are_divided_in_vertical_lines_only() {
        let text = "あいうＡＢＣか";
        for font in test_fonts() {
            for (mode, expected) in [
                (HorizontalTb, ["あいう", "ＡＢＣか"]),
                (VerticalRl, ["あいうＡＢ", "Ｃか"]),
            ] {
                let lines = compose(&font, text, 5.0, mode);
                let texts: Vec<&str> = lines.iter().map(|line| line.text.as_str()).collect();
                assert_eq!(texts, expected);
                for line in &lines {
                    let count = line.text.chars().count();
                    assert_close(&line.starts(), &spread(0.0, count, 1.0), &line.text);
                }
            }
        }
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
