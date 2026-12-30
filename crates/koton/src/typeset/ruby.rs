//! Ruby and the space that it takes on a line.

mod word;

use std::ops::Range;

use super::annotation::LineGlyph;
use super::character_class::CharacterClass;
use super::cluster::ClusteredParagraph;
use super::line::{ComposedLine, Measure, TextEnd, TextStart};
use super::line_break::TextLine;
use super::orientation::{ShapedGlyph, ShapedText, shape_text};
use super::spacing::Gap;
use super::style::TextStyle;
use crate::drawing::Role;
use crate::font::Font;
use crate::options::WritingMode;
use word::{PlacedWord, WordEdge, WordPart, place_word};

/// Ruby text over the clusters from `first` to `end`, which leave out the
/// spaces that the base starts with unless it has only spaces.
#[derive(Debug)]
pub(super) struct Ruby {
    pub(super) first: usize,
    pub(super) end: usize,
    /// The index in [`ClusteredParagraph::words`] of the word that the base is a part of.
    pub(super) word: Option<usize>,
    /// The font size of the base.
    pub(super) base_size: f32,
    pub(super) extent: f32,
    pub(super) glyphs: Vec<ShapedGlyph>,
    /// The start of the text in [`ClusteredParagraph::annotation_text`].
    text_start: usize,
    /// The indexes of the glyphs before which spaces spread the ruby.
    openings: Vec<usize>,
}

/// The greatest space in ruby characters at each end of ruby whose characters stand apart.
const RUBY_EDGE_LIMIT: f32 = 1.0;

/// Returns `value`, or the nearer of 0 and `max` when it is not between them.
///
/// Unlike [`f32::clamp`], it takes a negative `max`, which comes from fonts whose glyphs
/// have negative advances.
fn between_zero_and(max: f32, value: f32) -> f32 {
    if value < 0.0 {
        0.0
    } else if value > max {
        max
    } else {
        value
    }
}

impl Ruby {
    /// Shapes the text at the end of `ruby_text` from `text_start` as the ruby of `clusters`,
    /// whose characters have `style`.
    pub(super) fn shape(
        style: TextStyle<'_>,
        ruby_text: &str,
        text_start: usize,
        clusters: Range<usize>,
    ) -> Self {
        let text = &ruby_text[text_start..];
        let shaped = shape_text(style.annotation(), text);
        Self {
            first: clusters.start,
            end: clusters.end,
            word: None,
            base_size: style.font_size,
            extent: shaped.extent,
            openings: ruby_openings(&shaped),
            glyphs: shaped.glyphs,
            text_start,
        }
    }

    /// Returns the font size of the ruby.
    fn em(&self) -> f32 {
        Font::annotation_font_size(self.base_size)
    }

    /// Returns the space at each opening that spreads the ruby over a base of
    /// the length `base`. The space at both ends is half as wide, up to a limit.
    pub(super) fn space_over(&self, base: f32) -> f32 {
        let rest = base - self.extent;
        let openings = self.openings.len() as f32;
        let space = rest / (openings + 1.0);
        let edge = RUBY_EDGE_LIMIT * self.em();
        if space / 2.0 > edge && !self.openings.is_empty() {
            (rest - 2.0 * edge) / openings
        } else {
            space.max(0.0)
        }
    }

    /// Returns the length that `space` at each opening adds to the ruby.
    pub(super) fn spread(&self, space: f32) -> f32 {
        space * self.openings.len() as f32
    }

    /// Returns the glyphs with the number of openings up to each of them.
    pub(super) fn spread_glyphs(&self) -> impl Iterator<Item = (&ShapedGlyph, usize)> {
        self.glyphs.iter().enumerate().map(|(index, glyph)| {
            let openings = self.openings.partition_point(|&opening| opening <= index);
            (glyph, openings)
        })
    }
}

/// Returns whether ruby characters of these classes are read or drawn as one,
/// as in Western words, numbers with their symbols, ellipses and dashes.
fn stay_together(previous: CharacterClass, next: CharacterClass) -> bool {
    use CharacterClass::*;
    let is_letter = |class| {
        matches!(
            class,
            Western | WesternMark | WesternOpening | WesternClosing
        )
    };
    let is_western = |class| is_letter(class) || class == WesternSpace;
    match (previous, next) {
        (Inseparable, Inseparable) => true,
        // The symbol of a unit after an upright number.
        (UprightWestern, WesternMark) => true,
        (Symbol | Inseparable, other) | (other, Symbol | Inseparable) => is_letter(other),
        _ => is_western(previous) && is_western(next),
    }
}

/// Returns the indexes of the glyphs that start a part of the ruby `text`, except between two parts
/// that stay together.
fn ruby_openings(ShapedText { glyphs, parts, .. }: &ShapedText) -> Vec<usize> {
    let part_of =
        |glyph: &ShapedGlyph| parts.partition_point(|part| part.start <= glyph.text.start) - 1;
    (1..glyphs.len())
        .filter(|&index| {
            let (previous, part) = (part_of(&glyphs[index - 1]), part_of(&glyphs[index]));
            previous != part && !stay_together(parts[previous].class, parts[part].class)
        })
        .collect()
}

/// The place of a base on its line, on which the part of a longer ruby before it depends.
#[derive(Debug, Clone, Copy)]
enum BasePlace {
    LineStart,
    /// Between other clusters. The ruby can take `before` and `after` without moving them.
    Inside {
        before: f32,
        after: f32,
    },
    LineEnd,
    /// At an end of a line that has room for the ruby beyond the base.
    BesideRoom,
}

impl BasePlace {
    /// Returns the part before the base of the length `excess` by which the ruby is longer.
    ///
    /// Inside a line, the ruby is in the center of the base when it adds at most `tolerance` to a
    /// space beside the base. Otherwise, the spaces that it adds on both sides are equal.
    fn excess_before(self, excess: f32, tolerance: f32) -> f32 {
        match self {
            Self::LineStart => 0.0,
            Self::Inside { before, after } if excess / 2.0 <= before.min(after) + tolerance => {
                excess / 2.0
            }
            Self::Inside { before, after } => {
                between_zero_and(excess, (excess + before - after) / 2.0)
            }
            Self::LineEnd => excess,
            Self::BesideRoom => excess / 2.0,
        }
    }
}

/// The greatest space in ems between the characters of a base whose ruby is longer.
const BASE_SPACE_LIMIT: f32 = 0.25;

/// The start of ruby relative to its first base cluster on the line.
#[derive(Debug, Clone, Copy)]
pub(super) struct PlacedRuby {
    /// The index in [`ClusteredParagraph::rubies`].
    pub(super) ruby: usize,
    pub(super) offset: f32,
    /// The space at each opening of the ruby.
    pub(super) space: f32,
}

impl ClusteredParagraph {
    /// Returns how far `ruby` may reach over `gap` and the cluster at `index`,
    /// which stands before the base when `before`.
    fn ruby_room(&self, ruby: &Ruby, gap: f32, index: usize, before: bool) -> f32 {
        let cluster = &self.clusters[index];
        // The box of a larger character is in the band next to the base. A space has nothing there.
        let is_in_band =
            cluster.font_size > ruby.base_size && cluster.class != CharacterClass::IdeographicSpace;
        // The ruby of a base with an underline is beyond that of the cluster.
        let is_over_line = self.mode == WritingMode::VerticalRl
            && cluster.has_underline
            && !self.clusters[ruby.first].has_underline;
        // The band next to the body has the ruby or the mark of the cluster.
        let is_annotated = cluster.emphasis.is_some() || self.is_ruby_base(index);
        let overhang = if is_in_band || is_over_line || is_annotated {
            0.0
        } else {
            cluster.class.ruby_overhang(before) * cluster.font_size
        };
        (gap + overhang.min(cluster.extent)).min(ruby.em())
    }

    /// Returns the space of up to `share` that a longer `ruby` puts between the clusters of its base.
    fn base_space(&self, ruby: &Ruby, share: f32) -> f32 {
        let mut base = self.clusters[ruby.first..ruby.end].iter();
        if base.all(|cluster| cluster.class.can_stand_apart() && !cluster.is_joined) {
            share.min(BASE_SPACE_LIMIT * ruby.base_size)
        } else {
            0.0
        }
    }

    /// Places the ruby of `line` and widens the gaps beside bases whose ruby
    /// is longer than they and their neighbors can hold.
    ///
    /// Ruby that is longer than its base stays apart from the rubies next to it.
    pub(super) fn make_room_for_ruby(
        &self,
        line: &mut ComposedLine,
        text_start: TextStart,
        text_end: TextEnd,
        measure: Measure,
    ) {
        let bases_end = match text_end {
            TextEnd::HangingMark => line.visible_end - 1,
            TextEnd::Line | TextEnd::Paragraph | TextEnd::Room => line.visible_end,
        };
        let first_ruby = self.rubies.partition_point(|ruby| ruby.first < line.start);
        let end_ruby = self.rubies.partition_point(|ruby| ruby.first < bases_end);
        let mut placer = RubyPlacer {
            paragraph: self,
            next: line.start,
            line,
            text_start,
            text_end,
            measure,
            bases_end,
            previous: None,
            pen: 0.0,
        };
        let mut id = first_ruby;
        for rubies in self.rubies[first_ruby..end_ruby]
            .chunk_by(|previous, next| previous.word.is_some() && previous.word == next.word)
        {
            let ids = id..id + rubies.len();
            id = ids.end;
            let parts = placer.word_parts(ids.clone());
            if parts.len() > 1 && placer.has_longer_ruby(&parts) {
                placer.place_word(&parts);
            } else {
                for id in ids {
                    placer.place(id);
                }
            }
        }
    }
}

/// The clusters of a part of a word on a line, and the index of its ruby.
struct PartOnLine {
    clusters: Range<usize>,
    ruby: Option<usize>,
}

/// The last ruby that a [`RubyPlacer`] placed.
struct PreviousRuby {
    base_end: usize,
    end: f32,
    em: f32,
    is_long: bool,
}

impl PreviousRuby {
    /// Returns the first place for the start of `ruby`.
    fn nearest_start(&self, ruby: &Ruby, is_long: bool) -> f32 {
        let em = self.em.max(ruby.em());
        let distance = if !is_long && !self.is_long {
            0.0
        } else if self.base_end == ruby.first {
            em / 2.0
        } else {
            em
        };
        self.end + distance
    }
}

/// The places of the rubies of a word on a line, from the start of its first part.
struct WordOnLine {
    placed: PlacedWord,
    /// The gap before the word.
    gap: f32,
    length: f32,
    ruby_start: f32,
    ruby_end: f32,
}

/// Places the rubies of a line in order.
struct RubyPlacer<'a> {
    paragraph: &'a ClusteredParagraph,
    line: &'a mut ComposedLine,
    text_start: TextStart,
    text_end: TextEnd,
    measure: Measure,
    /// The end of the clusters whose rubies must stay on the line.
    bases_end: usize,
    previous: Option<PreviousRuby>,
    /// The first cluster after those whose places are known.
    next: usize,
    /// The end of the clusters before `next`.
    pen: f32,
}

impl RubyPlacer<'_> {
    fn gap(&mut self, index: usize) -> &mut Gap {
        &mut self.line.gaps[index - self.line.start]
    }

    /// Returns the length of the clusters in `range`, without the gap before the first one.
    fn extent(&self, range: Range<usize>) -> f32 {
        let first = range.start;
        range
            .map(|index| {
                let gap = if index == first {
                    0.0
                } else {
                    self.line.gaps[index - self.line.start].width
                };
                gap + self.paragraph.clusters[index].extent
            })
            .sum()
    }

    /// Moves the pen to the end of the cluster before the one at `index`.
    fn advance_to(&mut self, index: usize) {
        for index in self.next..index {
            self.pen += self.gap(index).width + self.paragraph.clusters[index].extent;
        }
        self.next = index;
    }

    /// Returns how far `ruby` may reach over the gap and the cluster before the one at `first`.
    fn room_before(&self, ruby: &Ruby, first: usize) -> f32 {
        if first == self.line.start {
            return 0.0;
        }
        let gap = self.line.gaps[first - self.line.start].natural;
        self.paragraph.ruby_room(ruby, gap, first - 1, true)
    }

    /// Returns how far `ruby` may reach over the gap and the cluster at `end`.
    fn room_after(&self, ruby: &Ruby, end: usize) -> f32 {
        if end == self.bases_end {
            return 0.0;
        }
        let gap = self.line.gaps[end - self.line.start].width;
        self.paragraph.ruby_room(ruby, gap, end, false)
    }

    /// Keeps the rubies on both sides of the gaps up to the one before `first` apart when the gaps
    /// shrink. They are `slack` farther apart than they must be.
    fn keep_apart(&mut self, first: usize, mut slack: f32) {
        let Some(previous) = &self.previous else {
            return;
        };
        let start = self.line.start;
        for gap in &mut self.line.gaps[previous.base_end - start..=first - start] {
            gap.keep(gap.width - slack);
            slack -= gap.width - gap.minimum();
        }
    }

    /// Returns the parts on the line of the word whose rubies on the line are `ids`, or none for a
    /// ruby that does not belong to a word.
    fn word_parts(&self, ids: Range<usize>) -> Vec<PartOnLine> {
        let paragraph = self.paragraph;
        let mut parts = Vec::new();
        let first = &paragraph.rubies[ids.start];
        let Some(word) = first.word.map(|word| &paragraph.words[word]) else {
            return parts;
        };
        // A line does not start with a part of the word that has only spaces.
        let mut end = (word.start.max(self.line.start)..first.first)
            .find(|&index| !paragraph.is_blank(index))
            .unwrap_or(first.first);
        for id in ids {
            let ruby = &paragraph.rubies[id];
            if end < ruby.first {
                parts.push(PartOnLine {
                    clusters: end..ruby.first,
                    ruby: None,
                });
            }
            end = ruby.end.min(self.bases_end);
            parts.push(PartOnLine {
                clusters: ruby.first..end,
                ruby: Some(id),
            });
        }
        let word_end = word.end.min(self.bases_end);
        if end < word_end {
            parts.push(PartOnLine {
                clusters: end..word_end,
                ruby: None,
            });
        }
        parts
    }

    /// Returns the length of `ruby` over a base of the length `base`, and the space at each opening
    /// that spreads it.
    fn spread_ruby(&self, ruby: &Ruby, base: f32) -> (f32, f32) {
        let space = ruby.space_over(base);
        let extent = ruby.extent.min(self.measure.length) + ruby.spread(space);
        (extent, space)
    }

    /// Returns whether a ruby of `parts` is longer than its base.
    fn has_longer_ruby(&self, parts: &[PartOnLine]) -> bool {
        parts.iter().any(|part| {
            let base = self.extent(part.clusters.clone());
            part.ruby
                .is_some_and(|id| self.spread_ruby(&self.paragraph.rubies[id], base).0 > base)
        })
    }

    /// Places the rubies of a word, one of which is longer than its base, over `parts`.
    fn place_word(&mut self, parts: &[PartOnLine]) {
        let paragraph = self.paragraph;
        let (first, end) = (parts[0].clusters.start, parts[parts.len() - 1].clusters.end);
        self.advance_to(first);
        let mut rubies = parts.iter().filter_map(|part| part.ruby);
        let Some(first_id) = rubies.next() else {
            return;
        };
        let first_ruby = &paragraph.rubies[first_id];
        let word: Vec<WordPart> = parts
            .iter()
            .map(|part| {
                let base = self.extent(part.clusters.clone());
                WordPart {
                    gap: self.line.gaps[part.clusters.start - self.line.start].width,
                    base,
                    ruby: part
                        .ruby
                        .map(|id| self.spread_ruby(&paragraph.rubies[id], base).0),
                }
            })
            .collect();
        let is_long = |part: &WordPart| part.ruby.is_some_and(|ruby| ruby > part.base);
        let nearest_start = self.previous.as_ref().map(|previous| {
            let first_part = word.iter().find(|part| part.ruby.is_some());
            previous.nearest_start(first_ruby, first_part.is_some_and(is_long))
        });
        let pen = self.pen;
        let Gap {
            natural: original_gap,
            width: current_gap,
            ..
        } = *self.gap(first);

        let (at_start, at_end) = (first == self.line.start, end == self.bases_end);
        let before = if at_start {
            match self.text_start {
                TextStart::Line => WordEdge::LineEnd,
                TextStart::Room => WordEdge::Free,
            }
        } else {
            let room = self.room_before(first_ruby, first);
            let room = match nearest_start {
                Some(nearest) => between_zero_and(room, pen + current_gap - nearest),
                None => room,
            };
            WordEdge::Neighbor(room)
        };
        let room_after = self.room_after(first_ruby, end);
        let place = |after: WordEdge| {
            let (overhang, tolerance) = (first_ruby.em(), self.measure.tolerance());
            let placed = place_word(&word, before, after, overhang, tolerance);
            // The places of the parts and the rubies from the start of the first part.
            let mut starts = Vec::with_capacity(word.len());
            let mut length = 0.0_f32;
            let (mut ruby_start, mut ruby_end) = (None, 0.0_f32);
            for (index, part) in word.iter().enumerate() {
                if index > 0 {
                    length += part.gap + placed.spaces[index];
                }
                starts.push(length);
                if let Some(ruby) = part.ruby {
                    let start = length + placed.offsets[index];
                    ruby_start.get_or_insert(start);
                    ruby_end = start + ruby;
                }
                length += part.base;
            }
            let ruby_start = ruby_start.unwrap_or(0.0);
            let apart = nearest_start.map_or(0.0, |nearest| nearest - ruby_start - pen);
            let gap = current_gap.max(original_gap + placed.spaces[0]).max(apart);
            WordOnLine {
                placed,
                gap: if at_start { 0.0 } else { gap },
                length,
                ruby_start,
                ruby_end,
            }
        };
        let after = match self.text_end {
            _ if !at_end => WordEdge::Neighbor(room_after),
            TextEnd::Room | TextEnd::Paragraph => WordEdge::Free,
            TextEnd::Line | TextEnd::HangingMark => WordEdge::LineEnd,
        };
        let mut on_line = place(after);
        if at_end && self.text_end == TextEnd::Paragraph {
            let end = pen + on_line.gap + on_line.length.max(on_line.ruby_end);
            if !self.measure.holds(end) {
                on_line = place(WordEdge::LineEnd);
            }
        }

        let WordOnLine {
            placed,
            gap: gap_before,
            length,
            ruby_start,
            ruby_end,
        } = on_line;
        if !at_start {
            let space = placed.spaces[0];
            let gap = self.gap(first);
            gap.width = gap_before;
            gap.keep(space + original_gap.min((-ruby_start - space).max(0.0)));
            self.pen += gap_before;
        }
        if let Some(nearest) = nearest_start {
            self.keep_apart(first, (self.pen + ruby_start - nearest).max(0.0));
        }
        for (index, (part, of_word)) in parts.iter().zip(&word).enumerate() {
            if index > 0 {
                self.gap(part.clusters.start).width += placed.spaces[index];
            }
            let Some(id) = part.ruby else { continue };
            let ruby = &paragraph.rubies[id];
            self.line.rubies.push(PlacedRuby {
                ruby: id,
                offset: placed.offsets[index],
                space: self.spread_ruby(ruby, of_word.base).1,
            });
            self.previous = Some(PreviousRuby {
                base_end: part.clusters.end,
                end: self.pen + ruby_end,
                em: ruby.em(),
                is_long: is_long(of_word),
            });
        }
        self.line.ruby_end = self.pen + ruby_end;
        self.pen += length;
        self.next = end;

        if at_start && self.text_start == TextStart::Room {
            self.line.ruby_before = (-ruby_start).max(0.0);
        }
        if !at_end {
            let space = placed.spaces[word.len()];
            let gap = self.gap(end);
            let gap_after = gap.width;
            gap.keep(gap_after.min((ruby_end - length - space).max(0.0)));
            gap.width += space;
        } else if self.text_end == TextEnd::Room {
            self.line.ruby_after = (ruby_end - length).max(0.0);
        }
    }

    /// Places the ruby with the index `id` over the whole of its base.
    fn place(&mut self, id: usize) {
        let paragraph = self.paragraph;
        let ruby = &paragraph.rubies[id];
        let (start, first) = (self.line.start, ruby.first);
        let base_end = ruby.end.min(self.bases_end);
        self.advance_to(first);
        let mut base = self.extent(first..base_end);
        let (extent, space) = self.spread_ruby(ruby, base);
        let mut excess = extent - base;
        let is_long = excess > 0.0;
        if is_long {
            let step = paragraph.base_space(ruby, excess / (base_end - first) as f32);
            for gap in &mut self.line.gaps[first + 1 - start..base_end - start] {
                gap.width += step;
                base += step;
                excess -= step;
            }
        }

        let at_end = base_end == self.bases_end;
        let room_before = self.room_before(ruby, first);
        let room_after = self.room_after(ruby, base_end);
        let nearest_start = self
            .previous
            .as_ref()
            .map(|previous| previous.nearest_start(ruby, is_long));
        let pen = self.pen;
        let Gap {
            natural: original_gap,
            width: current_gap,
            ..
        } = *self.gap(first);
        let gap_with = |before: f32| {
            let apart = nearest_start.map_or(0.0, |nearest| nearest + before - pen);
            current_gap
                .max(original_gap + (before - room_before).max(0.0))
                .max(apart)
        };

        let half = excess / 2.0;
        let before = if is_long {
            let has_room = match self.text_end {
                TextEnd::Room => true,
                TextEnd::Paragraph => self.measure.holds(pen + gap_with(half) + base + half),
                TextEnd::Line | TextEnd::HangingMark => false,
            };
            let place = if first == start && self.text_start == TextStart::Line {
                BasePlace::LineStart
            } else if at_end && !has_room {
                BasePlace::LineEnd
            } else if at_end || first == start {
                BasePlace::BesideRoom
            } else {
                BasePlace::Inside {
                    before: nearest_start.map_or(room_before, |nearest| {
                        between_zero_and(room_before, pen + current_gap - nearest)
                    }),
                    after: room_after,
                }
            };
            place.excess_before(excess, self.measure.tolerance())
        } else {
            half
        };
        let after = excess - before;
        self.line.rubies.push(PlacedRuby {
            ruby: id,
            offset: -before,
            space,
        });

        if first == start && self.text_start == TextStart::Room {
            self.line.ruby_before = before.max(0.0);
        }
        if first > start {
            let gap = self.gap(first);
            gap.width = gap_with(before);
            gap.keep(original_gap.min(before) + (before - room_before).max(0.0));
            self.pen += self.gap(first).width;
        }
        if let Some(nearest) = nearest_start {
            self.keep_apart(first, (self.pen - before - nearest).max(0.0));
        }
        self.line.ruby_end = self.pen - before + extent;
        self.previous = Some(PreviousRuby {
            base_end,
            end: self.line.ruby_end,
            em: ruby.em(),
            is_long,
        });
        self.pen += base;
        self.next = base_end;

        if at_end {
            if first == start && self.text_start == TextStart::Line {
                self.line.length = extent.max(base);
            }
            if self.text_end == TextEnd::Room {
                self.line.ruby_after = after.max(0.0);
            }
        } else if is_long {
            let gap = self.gap(base_end);
            let gap_after = gap.width;
            let used = after.min(room_after);
            gap.keep(gap_after.min(used));
            gap.width += after - used;
        }
    }
}

/// Adds the glyphs of `ruby` to `line` from `position` with `space` at each opening, at `distance`
/// from the characters. They are compressed to `limit` when they are longer.
pub(super) fn place_ruby(
    style: TextStyle<'_>,
    ruby: &Ruby,
    distance: f32,
    position: f32,
    space: f32,
    limit: f32,
    line: &mut TextLine,
) {
    let compression = ruby_compression(ruby.extent, limit, &ruby.glyphs);
    let (band_dx, band_dy) = style.ruby_offset(distance);
    for (glyph, openings) in ruby.spread_glyphs() {
        if glyph.is_hidden {
            continue;
        }
        let spread = space * openings as f32;
        let (dx, dy) = style
            .mode
            .advance(position - glyph.pen + glyph.pen * compression + spread);
        line.glyphs.push(LineGlyph {
            font: glyph.font,
            glyph_id: glyph.glyph_id,
            size: glyph.size,
            placement: glyph.placement.shifted(dx + band_dx, dy + band_dy),
            role: Role::Ruby,
            text: ruby.text_start + glyph.text.start..ruby.text_start + glyph.text.end,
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
    use super::super::test_support::*;
    use super::{BasePlace, Ruby, between_zero_and};
    use crate::document::{Decoration, Paragraph, ParagraphFormat};
    use crate::font::Font;
    use crate::options::{TextAlignment, WritingMode};
    use harfrust::Direction;

    #[test]
    fn a_limited_value_is_that_of_clamp() {
        let values = [
            f32::NEG_INFINITY,
            -1.0,
            -0.0,
            0.0,
            0.5,
            1.0,
            2.0,
            f32::INFINITY,
            f32::NAN,
        ];
        for value in values {
            for max in [0.0, 0.5, 1.0, f32::INFINITY] {
                let expected = value.clamp(0.0, max);
                let actual = between_zero_and(max, value);
                assert_eq!(actual.to_bits(), expected.to_bits(), "{value} up to {max}");
            }
        }
    }

    #[test]
    fn ruby_beyond_its_base_adds_equal_spaces_inside_a_line() {
        for (before, after, expected) in [
            (0.0, 0.0, 1.5),
            (1.0, 1.0, 1.5),
            (1.0, 0.0, 2.0),
            (0.0, 0.5, 1.25),
            (1.75, 4.0, 1.5),
            (4.0, 1.5, 1.5),
            (1.375, 4.0, 1.5),
            (1.25, 4.0, 0.125),
            (4.0, 0.0, 3.0),
            (0.0, 4.0, 0.0),
        ] {
            let place = BasePlace::Inside { before, after };
            assert_eq!(
                place.excess_before(3.0, 0.125),
                expected,
                "{before} {after}"
            );
        }
        assert_eq!(BasePlace::LineStart.excess_before(3.0, 0.0), 0.0);
        assert_eq!(BasePlace::LineEnd.excess_before(3.0, 0.0), 3.0);
        assert_eq!(BasePlace::BesideRoom.excess_before(3.0, 0.0), 1.5);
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
        let character_band = TEST_CHARACTER_BAND;
        assert!(
            ruby[0].x >= body[0].x + character_band - 0.01,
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

    /// JLREQ 3.3.8.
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

    /// JLREQ 3.3.6.
    #[test]
    fn long_ruby_spaces_its_base_in_the_ratio_of_its_ends() {
        let step = 8.0 / 3.0;
        assert_starts(
            Paragraph::new()
                .text("山")
                .ruby("三文字", "かきくけこさし")
                .text("山"),
            &[
                0.0,
                16.0 + step / 2.0,
                32.0 + step * 1.5,
                48.0 + step * 2.5,
                72.0,
            ],
            &[16.0, 24.0, 32.0, 40.0, 48.0, 56.0, 64.0],
        );
    }

    #[test]
    fn long_ruby_spaces_its_base_by_a_quarter_of_an_em_at_most() {
        let ruby = "かきくけこさ";
        let starts = [16.0, 24.0, 32.0, 40.0, 48.0, 56.0];
        assert_starts(
            Paragraph::new().text("山").ruby("漢字", ruby).text("山"),
            &[0.0, 22.0, 42.0, 64.0],
            &starts,
        );
        // The rest covers the kana.
        assert_starts(
            Paragraph::new().text("あ").ruby("漢字", ruby).text("い"),
            &[0.0, 16.0, 36.0, 52.0],
            &starts.map(|start| start - 6.0),
        );
        assert_starts(
            Paragraph::new().ruby("漢字", ruby).text("山"),
            &[0.0, 20.0, 48.0],
            &starts.map(|start| start - 16.0),
        );
        // At the end of a paragraph, the ruby is centered if the line has room for it.
        assert_starts(
            Paragraph::new().text("山").ruby("漢字", ruby),
            &[0.0, 22.0, 42.0],
            &starts,
        );
        assert_starts(
            Paragraph::new().text("山川山川山川山").ruby("漢字", ruby),
            &[0.0, 16.0, 32.0, 48.0, 64.0, 80.0, 96.0, 118.0, 138.0],
            &starts.map(|start| start + 96.0),
        );
    }

    #[test]
    fn rubies_after_a_spaced_base_keep_their_distance() {
        assert_starts(
            Paragraph::new()
                .ruby("漢字", "かきくけこさ")
                .ruby("山", "やまか")
                .text("川"),
            &[0.0, 20.0, 56.0, 76.0],
            &[0.0, 8.0, 16.0, 24.0, 32.0, 40.0, 52.0, 60.0, 68.0],
        );
        // The spaces of the first base are a part of the line before the second one.
        assert_starts(
            Paragraph::new()
                .ruby("漢字", "かきくけこ")
                .text("山川")
                .ruby("山", "や"),
            &[0.0, 20.0, 40.0, 56.0, 72.0],
            &[0.0, 8.0, 16.0, 24.0, 32.0, 76.0],
        );
    }

    #[test]
    fn long_ruby_puts_no_space_beside_punctuation_and_words_of_its_base() {
        for font in test_fonts() {
            for (base, vertical) in [("山、川", true), ("山、川", false), ("山AB", false)] {
                let long = Paragraph::new().ruby(base, "かきくけこさしすせそ");
                let [long, plain] = [long, Paragraph::from(base)]
                    .map(|runs| starts_along_line(&font, &runs, vertical));
                let steps = |starts: &[f32]| -> Vec<f32> {
                    starts.windows(2).map(|pair| pair[1] - pair[0]).collect()
                };
                for (long, plain) in steps(&long[0]).into_iter().zip(steps(&plain[0])) {
                    assert!((long - plain).abs() < 0.01, "{base}: {long} != {plain}");
                }
            }
        }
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

    /// JLREQ 3.3.8.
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
    fn long_ruby_covers_one_ruby_character_of_a_space_and_a_kana_together() {
        for font in test_fonts() {
            let runs = Paragraph::new()
                .text("の")
                .ruby("A", "かきくけこ")
                .text("の");
            let page = &layout_runs(&font, runs, horizontal_options(160.0, 200.0))[0];
            let body = &page.body.upright;
            let width = glyph_h_advance(&font, body[1].glyph_id, TEST_FONT_SIZE);
            // A quarter of an em is between the scripts, and the ruby takes it.
            let expected = 16.0 + 4.0 + ((40.0 - width) / 2.0 - 8.0);
            assert!((body[1].x - expected).abs() < 0.01, "{body:?}");
            assert!((body[2].x - expected - width - expected + 16.0).abs() < 0.01);
        }
    }

    #[test]
    fn long_ruby_does_not_cover_a_character_with_ruby() {
        assert_starts(
            Paragraph::new()
                .ruby("あの", "か")
                .ruby("掌", "かきく")
                .text("山"),
            &[0.0, 16.0, 36.0, 56.0],
            &[12.0, 32.0, 40.0, 48.0],
        );
        // The space before a base is not a part of it.
        assert_starts(
            Paragraph::new().ruby("掌", "かきくけ").ruby("　山", "や"),
            &[0.0, 24.0, 40.0],
            &[0.0, 8.0, 16.0, 24.0, 44.0],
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

    /// JLREQ 3.3.6.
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

    /// The note at JLREQ 3.3.6.
    #[test]
    fn short_ruby_starts_one_ruby_character_after_its_base_at_most() {
        assert_starts(
            Paragraph::new().ruby("漢字漢字漢", "かき"),
            &[0.0, 16.0, 32.0, 48.0, 64.0],
            &[8.0, 64.0],
        );
        assert_starts(
            Paragraph::new().ruby("漢字漢字漢字漢", "かきく"),
            &[0.0, 16.0, 32.0, 48.0, 64.0, 80.0, 96.0],
            &[8.0, 52.0, 96.0],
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
                let mut words = vec!["Sky", "Red Sky", "Don’t", "20260", "1–2", "……", "――"];
                if !vertical {
                    words.extend(["2026", "AB"]);
                }
                for word in words {
                    let origins = ruby_origins(&font, "漢字漢字", word, vertical);
                    let shaped = shape_letters(font.face(), word, 8.0, Direction::LeftToRight);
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
        let width: f32 = shape_letters(font.face(), "AB", 8.0, Direction::LeftToRight)
            .iter()
            .map(|glyph| glyph.advance)
            .sum();
        let origins = ruby_origins(&font, "漢字漢字", "ABかき", false);
        let space = (64.0 - width - 16.0) / 3.0;
        let first = glyph_h_advance(
            &font,
            shape_letters(font.face(), "A", 8.0, Direction::LeftToRight)[0].glyph_id,
            8.0,
        );
        assert!((origins[0] - space / 2.0).abs() < 0.01, "{origins:?}");
        assert!((origins[1] - origins[0] - first).abs() < 0.5, "{origins:?}");
        assert!((origins[2] - origins[0] - width - space).abs() < 0.01);
        assert!((origins[3] - origins[2] - 8.0 - space).abs() < 0.01);
    }

    #[test]
    fn marks_in_ruby_look_the_same_after_western_letters() {
        for font in test_fonts() {
            for mode in [WritingMode::HorizontalTb, WritingMode::VerticalRl] {
                let last_glyph = |ruby: &str| {
                    let style = text_style(&font, 16.0, mode);
                    let ruby = Ruby::shape(style, ruby, 0, 0..1);
                    let glyph = ruby.glyphs.last().expect("a glyph");
                    (glyph.glyph_id, glyph.advance)
                };
                for mark in ["…", "〜", "、"] {
                    let [japanese, western] =
                        ["か", "ABか12"].map(|before| last_glyph(&format!("{before}{mark}")));
                    assert_eq!(japanese, western, "{mark} {mode:?}");
                    assert_eq!(
                        japanese,
                        last_glyph(&format!("AB{mark}")),
                        "{mark} {mode:?}"
                    );
                }
            }
        }
    }

    #[test]
    fn symbols_beside_western_letters_and_joined_bars_in_ruby_are_not_spread() {
        let words = [
            "Wi\u{2010}Fi",
            "Wi\u{2011}Fi",
            "a·b",
            "ab·cd",
            "f′(x)",
            "Love♡",
            "€100",
            "\u{2212}5",
            "1–2",
            "━━",
            "——",
        ];
        let short_words = ["3×4", "C♯"];
        for font in test_fonts() {
            for vertical in [false, true] {
                let short_words = short_words.iter().filter(|_| !vertical);
                for word in words.iter().chain(short_words) {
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

    /// JLREQ-D 7.4.4 of its rules for ruby.
    #[test]
    fn upright_letters_and_digits_in_ruby_are_spread_like_kana() {
        for font in test_fonts() {
            // Both digits of a pair stand at the same place along the line.
            for (word, places) in [
                ("2026", &[0, 1, 2, 3][..]),
                ("AB", &[0, 1]),
                ("3×4", &[0, 1, 2]),
                ("12か", &[0, 0, 1]),
                ("!!か!", &[0, 0, 1, 2]),
            ] {
                let origins = ruby_origins(&font, "漢字漢字", word, true);
                assert_eq!(origins.len(), places.len(), "{word}");
                let kana = "か".repeat(places[places.len() - 1] + 1);
                let expected = ruby_origins(&font, "漢字漢字", &kana, true);
                for (origin, &place) in origins.iter().zip(places) {
                    let expected = expected[place];
                    // The glyphs of pairs and of others stand on different baselines.
                    assert!((origin - expected).abs() < 1.0, "{word}: {origins:?}");
                }
            }
            // A unit stays beside its number.
            let origins = ruby_origins(&font, "漢字漢字", "5㎏か", true);
            assert!(origins[1] - origins[0] < 9.0, "{origins:?}");
            assert!(origins[2] - origins[1] > 16.0, "{origins:?}");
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
                    ("●●", 32.0),
                    ("○○○", 40.0 / 3.0),
                    ("××", 32.0),
                    ("・・", 32.0),
                    ("﹅﹅", 32.0),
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
    fn long_ruby_covers_emphasized_punctuation_which_has_no_mark() {
        for font in test_fonts() {
            for vertical in [false, true] {
                let runs = Paragraph::new()
                    .emphasis("あ、")
                    .ruby("掌", "かきくけ")
                    .emphasis("、い");
                let [body, _] = starts_along_line(&font, &runs, vertical);
                let [plain, _] = starts_along_line(&font, &Paragraph::from("あ、掌、い"), vertical);
                assert_eq!(body, plain);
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

    /// JLREQ 3.3.8.
    #[test]
    fn long_ruby_at_a_line_edge_covers_one_ruby_character_of_a_kana() {
        assert_starts(
            Paragraph::new().ruby("掌", "てのひら").text("の山"),
            &[0.0, 24.0, 40.0],
            &[0.0, 8.0, 16.0, 24.0],
        );
        assert_starts(
            Paragraph::new()
                .text("あ、い、うえおかの")
                .ruby("掌", "てのひら")
                .text("山"),
            &[
                0.0, 16.0, 28.0, 44.0, 56.0, 72.0, 88.0, 104.0, 120.0, 144.0, 0.0,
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
    fn long_ruby_that_adds_no_space_is_centered_over_its_base() {
        // The space beside the word has less room for the ruby than the kana.
        for (before, after) in [("iPhone", "の"), ("の", "iPhone")] {
            let ruby = Paragraph::new()
                .text(before)
                .ruby("形", "かたち")
                .text(after);
            let plain = Paragraph::new().text(before).text("形").text(after);
            for font in test_fonts() {
                for vertical in [false, true] {
                    let [body, annotation] = starts_along_line(&font, &ruby, vertical);
                    let [expected, _] = starts_along_line(&font, &plain, vertical);
                    let context = format!("{before} vertical {vertical}");
                    for (start, expected) in body.iter().zip(&expected) {
                        assert!((start - expected).abs() < 0.01, "{context}: {body:?}");
                    }
                    let base = if after == "の" { body.len() - 2 } else { 1 };
                    for (start, distance) in annotation.iter().zip([-4.0, 4.0, 12.0]) {
                        let distance = distance - (start - body[base]);
                        assert!(distance.abs() < 0.01, "{context}: {annotation:?}");
                    }
                }
            }
        }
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
    fn long_rubies_stay_apart_when_the_spaces_on_both_sides_of_a_character_shrink() {
        let font = test_font();
        // The rubies are longer than their bases and have characters of 16.
        let large = || Decoration::new().with_scale(2.0).with_ruby("かきi");
        let last_character = horizontal_advances(&font, "i", 16.0)[0];
        for tail in ["", "iii", "iiii", "V", "1ii", "1V"] {
            let text = format!("{tail}山山山山山山山山");
            let start = Paragraph::new().decorated("掌", large()).text("1");
            let word = Decoration::new()
                .with_scale(2.0)
                .with_ruby_parts([("掌", "かきi"), ("山", "")]);
            for paragraph in [
                start.clone().decorated("掌", large()),
                start.decorated("掌山", word),
            ] {
                let paragraph = paragraph.text(&text);
                let [_, ruby] = starts_along_line(&font, &paragraph, false);
                let end = ruby[2] + last_character;
                assert!(ruby[3] - end > 16.0 - 0.01, "{tail}: {ruby:?}");
            }
        }
    }

    #[test]
    fn spaces_that_hold_the_readings_of_a_word_do_not_shrink() {
        let ruby = "かきくけ";
        for (separate, word) in [
            (
                Paragraph::new()
                    .text("「あ、い、")
                    .ruby("掌", ruby)
                    .text("い「お」かきく"),
                Paragraph::new()
                    .text("「あ、い、")
                    .ruby_parts([("掌", ruby), ("い", "")])
                    .text("「お」かきく"),
            ),
            (
                Paragraph::new()
                    .text("「あ、い、い")
                    .ruby("掌", ruby)
                    .text("「お、かきく"),
                Paragraph::new()
                    .text("「あ、い、")
                    .ruby_parts([("い", ""), ("掌", ruby)])
                    .text("「お、かきく"),
            ),
        ] {
            let [separate, word] =
                [separate, word].map(|text| starts_along_line(&test_font(), &text, false));
            // The spaces of the line shrink.
            assert!(separate[0][3] < 40.0 - 0.01, "{separate:?}");
            for (separate, word) in separate.iter().zip(&word) {
                let mut pairs = separate.iter().zip(word);
                let is_equal = pairs.all(|(separate, word)| (separate - word).abs() < 0.01);
                assert!(is_equal, "{separate:?} are not {word:?}");
            }
        }
    }

    #[test]
    fn a_word_is_centered_with_the_readings_that_reach_beyond_it() {
        let format = ParagraphFormat::new().with_alignment(TextAlignment::Center);
        for (first, second) in [("かきくけ", "か"), ("か", "かきくけ")] {
            let word = Paragraph::new()
                .ruby_parts([("東", first), ("京", second)])
                .with_format(format.clone());
            let [body, ruby] = starts_along_line(&test_font(), &word, false);
            let (start, end) = (body[0], body[1] + 16.0);
            let (ruby_start, ruby_end) = (ruby[0], ruby[4] + 8.0);
            let beyond = (start - ruby_start).max(ruby_end - end);
            assert!(beyond > 7.0, "{ruby:?} over {body:?}");
            let center = f32::midpoint(start.min(ruby_start), end.max(ruby_end));
            assert!((center - 80.0).abs() < 0.01, "{ruby:?} over {body:?}");
        }
    }

    #[test]
    fn a_ruby_can_touch_the_last_reading_of_a_word_that_is_not_longer_than_its_part() {
        // The first reading is longer than its part, and the last one is as long as its part.
        let [body, ruby] = starts_along_line(
            &test_font(),
            &Paragraph::new()
                .ruby_parts([("東", "かきく"), ("の", ""), ("京", "かき")])
                .ruby("山", "かき"),
            false,
        );
        assert!((body[3] - body[2] - 16.0).abs() < 0.01, "{body:?}");
        assert!((ruby[5] - ruby[3] - 16.0).abs() < 0.01, "{ruby:?}");
    }

    #[test]
    fn neighboring_parts_without_a_reading_are_like_one() {
        // The two digits share one em of a vertical line.
        let [divided, whole] = [&[("1", ""), ("2", "")][..], &[("12", "")]].map(|digits| {
            let parts = digits.iter().copied().chain([("東", "ひがし")]);
            let paragraph = Paragraph::new().ruby_parts(parts).text("山");
            starts_along_line(&test_font(), &paragraph, true)
        });
        assert!(whole[0][0] == whole[0][1], "{whole:?}");
        assert_eq!(divided, whole);
    }

    #[test]
    fn a_space_at_the_start_of_a_word_is_like_one_before_it() {
        for space in ["　", " "] {
            for tail in ["山。山山」山山", "山山山山山山", "、「山山、山山"] {
                let reading = ("東", "ひがし");
                let last = ("京", "きょう");
                let word = Paragraph::new()
                    .text("あい")
                    .ruby_parts([(space, ""), reading, last]);
                let separate = Paragraph::new()
                    .text("あい")
                    .text(space)
                    .ruby_parts([reading, last]);
                let [word, separate] = [word, separate]
                    .map(|start| starts_along_line(&test_font(), &start.text(tail), false));
                assert_eq!(word, separate);
            }
        }
    }

    #[test]
    fn a_part_that_a_line_end_divides_leaves_the_other_readings_in_their_places() {
        let word = Paragraph::new().ruby_parts([("東\n京", "とう"), ("駅", "えき")]);
        let [body, ruby] = starts_along_line(&test_font(), &word, false);
        assert_eq!(body, [0.0, 0.0, 16.0]);
        assert_eq!(ruby, [0.0, 8.0, 16.0, 24.0]);
    }

    #[test]
    fn a_line_from_a_space_within_a_word_is_like_one_with_separate_rubies() {
        // A line can be divided before the space, but not between it and the bracket.
        let word = Paragraph::new().ruby_parts([("東", "とう"), (" ", ""), ("）", "きょう")]);
        let separate = Paragraph::new()
            .ruby("東", "とう")
            .text(" ")
            .ruby("）", "きょう");
        for width in [16.0, 24.0, 32.0] {
            let pages = [&word, &separate].map(|paragraph| {
                let options = horizontal_options(width, 200.0);
                let page = &layout_runs(&test_font(), paragraph.clone(), options)[0];
                let glyphs = page.body.upright.iter().chain(&page.ruby.upright);
                glyphs.map(|glyph| (glyph.x, glyph.y)).collect::<Vec<_>>()
            });
            assert_eq!(pages[0], pages[1], "{width}");
        }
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

        // The ruby fills the space of the opening bracket after its base, so that those of the
        // three commas shrink.
        assert_starts(
            Paragraph::new()
                .ruby("掌", "かきく")
                .text("「い、う、え、おか」きく"),
            &[
                0.0,
                16.0,
                32.0,
                48.0,
                64.0 - shrunk,
                80.0 - shrunk,
                96.0 - 2.0 * shrunk,
                112.0 - 2.0 * shrunk,
                128.0 - 3.0 * shrunk,
                144.0 - 3.0 * shrunk,
                160.0 - 3.0 * shrunk,
                0.0,
                16.0,
            ],
            &[0.0, 8.0, 16.0],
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

    /// JLREQ 3.3.8.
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

    /// JLREQ 3.3.8.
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
    fn compressed_ruby_keeps_the_order_of_its_words() {
        // Eight characters of 8 share a line of 32, so that they start 24 / 7 apart.
        for font in test_fonts() {
            let runs = Paragraph::new().ruby("字", "か12か!?か12か!?");
            let ruby = &layout_runs(&font, runs, vertical_options(100.0, 40.0))[0].ruby;
            let mut origins: Vec<f32> = ruby.upright.iter().map(|glyph| glyph.y).collect();
            // Both characters of a pair stand at the same place along the line.
            origins.dedup_by(|next, last| (*next - *last).abs() < 0.01);
            assert_eq!(origins.len(), 8, "{origins:?}");
            for (index, origin) in origins.iter().enumerate() {
                let expected = origins[0] + index as f32 * 24.0 / 7.0;
                assert!((origin - expected).abs() < 1.0, "{origins:?}");
            }
        }
    }

    #[test]
    fn vertical_ruby_uses_body_cluster_orientation_rules() {
        let font = test_font();
        let annotation_font_size = TEST_FONT_SIZE / 2.0;
        let expected = shape_letters(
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
}
