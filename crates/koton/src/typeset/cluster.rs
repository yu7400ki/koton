use harfrust::{Direction, Feature};
use icu_segmenter::GraphemeClusterSegmenter;
use read_fonts::types::Tag;

use super::character_class::{
    CharacterClass, classify, is_dash_character, is_unit, japanese_dashes,
    upright_half_width_ranges,
};
use super::orientation::{GlyphPlacement, ShapedGlyph, place_run, shape_text};
use super::shape::shape_with_features;
use super::spacing::{Gap, gap_between};
use crate::document::Paragraph;
use crate::font::Font;
use crate::options::WritingMode;

/// The glyphs of characters that a line never divides or spaces apart.
///
/// `extent` is the length on the line without the blank half of full-width
/// punctuation. The placements in `glyphs` are relative to the start of the
/// extent.
#[derive(Debug)]
pub(super) struct Cluster {
    pub(super) start: usize,
    pub(super) end: usize,
    pub(super) class: CharacterClass,
    pub(super) extent: f32,
    pub(super) glyphs: std::ops::Range<usize>,
    pub(super) kind: ClusterKind,
    pub(super) emphasis: bool,
    pub(super) ruby: Option<usize>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum ClusterKind {
    Plain,
    /// One em of a Japanese dash, which joins the dashes next to it.
    Dash,
    /// Characters set side by side in one em of a vertical line.
    UprightGroup,
}

/// Ruby text over the clusters from `first` to `end`, which leave out the
/// spaces that the base starts with unless it has only spaces.
#[derive(Debug)]
pub(super) struct Ruby {
    pub(super) first: usize,
    pub(super) end: usize,
    pub(super) extent: f32,
    pub(super) glyphs: Vec<ShapedGlyph>,
    /// The indexes of the glyphs before which spaces spread the ruby.
    openings: Vec<usize>,
}

/// The number of ruby characters by which the characters of ruby may stand
/// apart.
const MAX_RUBY_SPACE: f32 = 2.0;

impl Ruby {
    /// Returns the space at each opening that spreads the ruby over a base of
    /// the length `base`, with at least half of it left at both ends.
    pub(super) fn space_over(&self, base: f32, ruby_em: f32) -> f32 {
        let space = (base - self.extent) / (self.openings.len() + 1) as f32;
        space.clamp(0.0, MAX_RUBY_SPACE * ruby_em)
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

/// Returns the class of the character at `start` of the ruby `text`.
fn ruby_class(text: &str, start: usize) -> CharacterClass {
    let mut following = text[start..].chars();
    let character = following.next().unwrap_or_default();
    if is_dash_character(character) {
        return CharacterClass::Inseparable;
    }
    let before = text[..start].chars().next_back();
    classify(
        character,
        before,
        following.next(),
        WritingMode::HorizontalTb,
    )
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
        (Symbol | Inseparable, other) | (other, Symbol | Inseparable) => is_letter(other),
        _ => is_western(previous) && is_western(next),
    }
}

/// Returns the indexes of `glyphs` that start a character of the ruby `text`,
/// except between two characters that stay together.
fn ruby_openings(text: &str, glyphs: &[ShapedGlyph]) -> Vec<usize> {
    let class = |glyph: &ShapedGlyph| ruby_class(text, glyph.cluster);
    (1..glyphs.len())
        .filter(|&index| {
            let (previous, glyph) = (&glyphs[index - 1], &glyphs[index]);
            previous.cluster != glyph.cluster && !stay_together(class(previous), class(glyph))
        })
        .collect()
}

/// A paragraph as clusters with the space between them.
///
/// `gaps[index]` is the space before the cluster at `index`, and the first one
/// is empty.
pub(super) struct ClusteredParagraph {
    pub(super) clusters: Vec<Cluster>,
    pub(super) gaps: Vec<Gap>,
    pub(super) glyphs: Vec<(u32, GlyphPlacement)>,
    pub(super) rubies: Vec<Ruby>,
    pub(super) dash: Option<DashGlyphs>,
}

impl ClusteredParagraph {
    /// Returns whether the cluster at `index` is a space without ruby of its own.
    pub(super) fn is_blank(&self, index: usize) -> bool {
        let cluster = &self.clusters[index];
        let ruby_over_spaces = || {
            cluster
                .ruby
                .is_some_and(|ruby| self.clusters[self.rubies[ruby].first].class.is_space())
        };
        cluster.class.is_space() && !ruby_over_spaces()
    }
}

/// The glyphs that draw a Japanese dash of any length as one line.
pub(super) struct DashGlyphs {
    single: Vec<ShapedGlyph>,
    double: Vec<ShapedGlyph>,
    /// A bar without margins that lengthens a dash of two ems, relative to the
    /// start of the third em.
    extension: Vec<ShapedGlyph>,
}

/// The character whose glyphs draw every Japanese dash.
///
/// The Noto CJK fonts give it the width of one em and join two of them into one
/// glyph, unlike U+2014.
const DASH: &str = "\u{2015}";

/// The bar whose ink fills its em box from side to side.
const BAR: &str = "\u{2500}";

/// The part of an em by which the bars of a dash overlap. Bars that only touch
/// leave a pale pixel between them.
const BAR_OVERLAP: f32 = 0.03;

impl DashGlyphs {
    fn shape(font: &Font, font_size: f32, mode: WritingMode) -> Self {
        let shape = |text: &str| place_run(font, text, font_size, mode, true).1;
        let double = shape(&DASH.repeat(2));
        let mut extension = shape(BAR);
        let ink = |glyphs: &[ShapedGlyph]| {
            glyphs
                .last()
                .and_then(|glyph| font.horizontal_ink(glyph.glyph_id, font_size))
                .unwrap_or((0.0, 0.0))
        };
        let double_pen = double.last().map_or(0.0, |glyph| glyph.pen);
        let shift = double_pen + ink(&double).1 - 2.0 * font_size - ink(&extension).0;
        let (dx, dy) = mode.advance(shift);
        for glyph in &mut extension {
            glyph.placement = glyph.placement.shifted(dx, dy);
        }
        Self {
            single: shape(DASH),
            double,
            extension,
        }
    }

    /// Returns the glyphs to draw at the start of the em at `index` in a dash
    /// that is `length` ems long, and the distance to move them by.
    pub(super) fn at(&self, index: usize, length: usize, font_size: f32) -> (&[ShapedGlyph], f32) {
        match index {
            0 if length == 1 => (&self.single, 0.0),
            0 => (&self.double, 0.0),
            1 => (&[], 0.0),
            _ => (
                &self.extension,
                -BAR_OVERLAP * font_size * (index - 1) as f32,
            ),
        }
    }
}

/// How the glyphs of a piece are shaped and placed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Setting {
    /// In a horizontal line.
    Horizontal,
    /// Upright in a vertical line.
    Upright,
    /// Turned in a vertical line.
    Sideways,
    /// Side by side in one em of a vertical line.
    Group,
    /// As one em of a Japanese dash.
    Dash,
}

/// A part of the text that becomes a cluster unless a ligature joins it with others.
struct Piece {
    start: usize,
    end: usize,
    first: char,
    before: Option<char>,
    after: Option<char>,
    setting: Setting,
}

/// Returns the features that set a text of digits alone in narrow glyphs.
fn half_width_digits(text: &str) -> Vec<Feature> {
    if text.chars().all(|character| character.is_ascii_digit()) {
        vec![Feature::new(Tag::new(b"hwid"), 1, ..)]
    } else {
        Vec::new()
    }
}

/// Splits `text` into the pieces that are set in one way each.
///
/// `run_ends` holds the byte offsets at which the runs of the paragraph end.
/// No piece crosses them.
fn split_pieces(font: &Font, text: &str, run_ends: &[usize], mode: WritingMode) -> Vec<Piece> {
    let mut boundaries: Vec<usize> = GraphemeClusterSegmenter::new().segment_str(text).collect();
    boundaries.extend(run_ends);
    boundaries.sort_unstable();
    boundaries.dedup();
    let firsts: Vec<char> = boundaries[..boundaries.len() - 1]
        .iter()
        .filter_map(|&start| text[start..].chars().next())
        .collect();
    let dashes = japanese_dashes(&firsts);
    let mut pieces: Vec<Piece> = firsts
        .iter()
        .enumerate()
        .map(|(index, &first)| {
            let (start, end) = (boundaries[index], boundaries[index + 1]);
            let setting = if dashes[index] && end - start == first.len_utf8() {
                Setting::Dash
            } else if mode == WritingMode::HorizontalTb {
                Setting::Horizontal
            } else if font.is_sideways_cluster(&text[start..end]) {
                Setting::Sideways
            } else {
                Setting::Upright
            };
            Piece {
                start,
                end,
                first,
                before: text[..start].chars().next_back(),
                after: text[end..].chars().next(),
                setting,
            }
        })
        .collect();
    if mode == WritingMode::HorizontalTb {
        return pieces;
    }
    let mut grouped = vec![false; pieces.len()];
    for (first, end) in upright_half_width_ranges(&firsts) {
        let (start_byte, end_byte) = (pieces[first].start, pieces[end - 1].end);
        let run_end = run_ends.partition_point(|&run_end| run_end <= start_byte);
        if end - first == 1 {
            pieces[first].setting = Setting::Upright;
        } else if run_ends[run_end] >= end_byte {
            pieces[first].end = end_byte;
            pieces[first].after = pieces[end - 1].after;
            pieces[first].setting = Setting::Group;
            grouped[first + 1..end].fill(true);
        }
    }
    for index in 1..pieces.len() {
        let number = &pieces[index - 1];
        if !grouped[index - 1]
            && number.setting == Setting::Sideways
            && number.first.is_ascii_digit()
            && is_unit(pieces[index].first)
        {
            pieces[index].setting = Setting::Sideways;
        }
    }
    pieces
        .into_iter()
        .zip(grouped)
        .filter_map(|(piece, grouped)| (!grouped).then_some(piece))
        .collect()
}

/// Returns the class that determines the space around `piece`.
fn piece_class(piece: &Piece, mode: WritingMode) -> CharacterClass {
    match piece.setting {
        Setting::Dash => CharacterClass::Inseparable,
        Setting::Group | Setting::Upright if matches!(piece.first, '!' | '?') => {
            CharacterClass::Dividing
        }
        Setting::Group | Setting::Upright if piece.first.is_ascii_digit() => {
            CharacterClass::UprightDigits
        }
        _ => classify(piece.first, piece.before, piece.after, mode),
    }
}

/// Shapes pieces and collects their clusters.
struct ClusterBuilder<'a> {
    font: &'a Font,
    text: &'a str,
    font_size: f32,
    mode: WritingMode,
    clusters: Vec<Cluster>,
    glyphs: Vec<(u32, GlyphPlacement)>,
}

impl ClusterBuilder<'_> {
    /// Adds a cluster for `piece`. `glyphs` are relative to the start of its extent.
    fn push(
        &mut self,
        piece: &Piece,
        kind: ClusterKind,
        extent: f32,
        glyphs: impl Iterator<Item = (u32, GlyphPlacement)>,
    ) {
        let first_glyph = self.glyphs.len();
        self.glyphs.extend(glyphs);
        self.clusters.push(Cluster {
            start: piece.start,
            end: piece.end,
            class: piece_class(piece, self.mode),
            extent,
            glyphs: first_glyph..self.glyphs.len(),
            kind,
            emphasis: false,
            ruby: None,
        });
    }

    /// Adds a cluster for `piece`, whose characters share one em of a vertical line.
    fn push_group(&mut self, piece: &Piece) {
        let text = &self.text[piece.start..piece.end];
        let shaped = shape_with_features(
            self.font.face(),
            text,
            self.font_size,
            Direction::LeftToRight,
            &half_width_digits(text),
        );
        let width: f32 = shaped.iter().map(|glyph| glyph.advance).sum();
        let baseline = self.font.column_ascent(self.font_size);
        self.push(
            piece,
            ClusterKind::UprightGroup,
            self.font_size,
            shaped.iter().map(|glyph| {
                (
                    glyph.glyph_id,
                    GlyphPlacement::Upright {
                        x: glyph.x - width / 2.0,
                        y: glyph.y + baseline,
                    },
                )
            }),
        );
    }

    /// Shapes `pieces`, which share a setting, together and adds a cluster for
    /// each of them, or one for those that a ligature joins.
    fn push_shaped(&mut self, pieces: &[Piece]) {
        let (Some(first), Some(last)) = (pieces.first(), pieces.last()) else {
            return;
        };
        let text = &self.text[first.start..last.end];
        let (extent, glyphs) = place_run(
            self.font,
            text,
            self.font_size,
            self.mode,
            first.setting == Setting::Sideways,
        );
        let mut next_glyph = 0usize;
        let mut index = 0usize;
        while index < pieces.len() {
            let mut end_index = index + 1;
            let mut end_glyph = next_glyph;
            loop {
                let end_byte = pieces[end_index - 1].end - first.start;
                while end_glyph < glyphs.len() && glyphs[end_glyph].cluster < end_byte {
                    end_glyph += 1;
                }
                let joined = pieces.get(end_index).is_some_and(|next| {
                    glyphs
                        .get(end_glyph)
                        .is_none_or(|glyph| glyph.cluster >= next.end - first.start)
                });
                if !joined {
                    break;
                }
                end_index += 1;
            }
            let pen_at = |glyph: usize| glyphs.get(glyph).map_or(extent, |glyph| glyph.pen);
            let start_pen = pen_at(next_glyph);
            let advance = pen_at(end_glyph) - start_pen;
            let piece = Piece {
                end: pieces[end_index - 1].end,
                after: pieces[end_index - 1].after,
                ..pieces[index]
            };
            let class = piece_class(&piece, self.mode);
            let trimmed =
                class.is_half_body() && (advance - self.font_size).abs() < self.font_size * 0.01;
            let (offset, body) = if trimmed {
                (class.body_offset() * self.font_size, advance / 2.0)
            } else {
                (0.0, advance)
            };
            let (dx, dy) = self.mode.advance(-(start_pen + offset));
            self.push(
                &piece,
                ClusterKind::Plain,
                body,
                glyphs[next_glyph..end_glyph]
                    .iter()
                    .map(|glyph| (glyph.glyph_id, glyph.placement.shifted(dx, dy))),
            );
            next_glyph = end_glyph;
            index = end_index;
        }
    }
}

/// Shapes `paragraph` and determines the space between its clusters.
pub(super) fn cluster_paragraph(
    font: &Font,
    paragraph: &Paragraph,
    font_size: f32,
    mode: WritingMode,
) -> ClusteredParagraph {
    let text = paragraph.as_str();
    let run_ends: Vec<usize> = paragraph.runs().iter().map(|run| run.bytes.end).collect();
    let pieces = split_pieces(font, text, &run_ends, mode);
    let mut builder = ClusterBuilder {
        font,
        text,
        font_size,
        mode,
        clusters: Vec::with_capacity(pieces.len()),
        glyphs: Vec::with_capacity(pieces.len()),
    };
    let mut rubies = Vec::new();
    let mut remaining = pieces.as_slice();
    for (run, &run_end) in paragraph.runs().iter().zip(&run_ends) {
        let first_cluster = builder.clusters.len();
        let (mut pieces, rest) =
            remaining.split_at(remaining.partition_point(|piece| piece.start < run_end));
        remaining = rest;
        while let Some(first) = pieces.first() {
            let length = match first.setting {
                Setting::Dash | Setting::Group => 1,
                setting => pieces
                    .iter()
                    .position(|piece| piece.setting != setting)
                    .unwrap_or(pieces.len()),
            };
            let (segment, rest) = pieces.split_at(length);
            match first.setting {
                Setting::Dash => {
                    builder.push(first, ClusterKind::Dash, font_size, std::iter::empty());
                }
                Setting::Group => builder.push_group(first),
                _ => builder.push_shaped(segment),
            }
            pieces = rest;
        }
        let end_cluster = builder.clusters.len();
        let run_clusters = &mut builder.clusters[first_cluster..];
        if run.decoration.emphasis.is_some() {
            for cluster in run_clusters.iter_mut() {
                cluster.emphasis = true;
            }
        }
        if let Some(ruby_text) = run.decoration.ruby.as_deref()
            && first_cluster < end_cluster
        {
            let indent = run_clusters
                .iter()
                .position(|cluster| !cluster.class.is_space())
                .unwrap_or(0);
            for cluster in run_clusters {
                cluster.ruby = Some(rubies.len());
            }
            let ruby_size = Font::annotation_font_size(font_size);
            let (extent, glyphs) = shape_text(font, ruby_text, ruby_size, mode);
            rubies.push(Ruby {
                first: first_cluster + indent,
                end: end_cluster,
                extent,
                openings: ruby_openings(ruby_text, &glyphs),
                glyphs,
            });
        }
    }
    let clusters = builder.clusters;
    let gaps = clusters
        .iter()
        .enumerate()
        .map(|(index, cluster)| {
            let Some(previous) = index.checked_sub(1).map(|index| &clusters[index]) else {
                return Gap::default();
            };
            let gap = gap_between(previous.class, cluster.class).scaled(font_size);
            if cluster.ruby.is_some() && cluster.ruby == previous.ruby {
                gap.rigid()
            } else {
                gap
            }
        })
        .collect();
    let dash = clusters
        .iter()
        .any(|cluster| cluster.kind == ClusterKind::Dash)
        .then(|| DashGlyphs::shape(font, font_size, mode));
    ClusteredParagraph {
        clusters,
        gaps,
        glyphs: builder.glyphs,
        rubies,
        dash,
    }
}
