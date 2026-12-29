//! The division of a paragraph into clusters.

use std::ops::Range;

use icu_segmenter::GraphemeClusterSegmenter;

use super::character_class::{
    CharacterClass, classify, is_invisible, is_shared_quotation_mark, is_unit, japanese_dashes,
    upright_half_width_ranges,
};
use super::dash::DashGlyphs;
use super::measures::is_full_advance;
use super::orientation::{GlyphPlacement, place_run};
use super::ruby::Ruby;
use super::shape::shape_group;
use super::spacing::{Gap, Spacing, gap_between};
use super::style::TextStyle;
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
    /// Whether the cluster is a punctuation mark whose space is a part of its extent.
    pub(super) has_own_space: bool,
    pub(super) glyphs: Range<usize>,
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

/// A glyph and its place from the start of the extent of its cluster.
#[derive(Debug)]
pub(super) struct ClusterGlyph {
    pub(super) glyph_id: u32,
    pub(super) size: f32,
    pub(super) placement: GlyphPlacement,
    /// The bytes of the paragraph that the glyph stands for.
    pub(super) text: Range<usize>,
}

/// A paragraph as clusters with the space between them.
///
/// `gaps[index]` is the space before the cluster at `index`, and the first one
/// is empty.
pub(super) struct ClusteredParagraph {
    pub(super) clusters: Vec<Cluster>,
    pub(super) gaps: Vec<Gap>,
    pub(super) glyphs: Vec<ClusterGlyph>,
    /// The start of each part of the text that has a box of its own.
    pub(super) character_starts: Vec<usize>,
    pub(super) rubies: Vec<Ruby>,
    /// The texts of the rubies, one after another.
    pub(super) ruby_text: String,
    /// The characters without a glyph and their offsets, in the order of the text. Those of a
    /// ruby have the offset of its base.
    pub(super) missing_characters: Vec<(usize, char)>,
    pub(super) dash: Option<DashGlyphs>,
}

impl Cluster {
    /// Returns what the spaces beside the cluster depend on.
    pub(super) fn spacing(&self) -> Spacing {
        Spacing {
            class: self.class,
            has_own_space: self.has_own_space,
        }
    }
}

/// The part of a length by which rounding can change it.
const ROUNDING: f32 = 1e-4;

impl ClusteredParagraph {
    /// Returns the start of each part of `cluster` that has a box of its own.
    pub(super) fn character_starts(&self, cluster: &Cluster) -> &[usize] {
        let index_of = |byte| self.character_starts.partition_point(|&start| start < byte);
        &self.character_starts[index_of(cluster.start)..index_of(cluster.end)]
    }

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

/// Returns the visible characters of `text` that `glyphs`, which are drawn, do not show, with
/// their offsets. Each glyph has its number and the range that it stands for.
fn missing_characters<'a>(
    font: &Font,
    text: &str,
    glyphs: impl Iterator<Item = (u32, &'a Range<usize>)>,
) -> Vec<(usize, char)> {
    let mut missing = Vec::new();
    // The characters of the current glyph, until they are searched.
    let mut unsearched = 0..0;
    for (glyph_id, range) in glyphs {
        if !range.is_empty() {
            unsearched = range.clone();
        }
        if glyph_id == 0 {
            let start = unsearched.start;
            let characters = text.get(unsearched).unwrap_or_default().char_indices();
            missing.extend(
                characters
                    .filter(|&(_, character)| {
                        !font.has_glyph(character) && !is_invisible(character)
                    })
                    .map(|(offset, character)| (start + offset, character)),
            );
            unsearched = 0..0;
        }
    }
    missing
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
    style: TextStyle<'a>,
    text: &'a str,
    clusters: Vec<Cluster>,
    glyphs: Vec<ClusterGlyph>,
    missing_characters: Vec<(usize, char)>,
}

impl ClusterBuilder<'_> {
    /// Adds a cluster for `piece`. `glyphs` are relative to the start of its extent.
    fn push(
        &mut self,
        piece: &Piece,
        kind: ClusterKind,
        extent: f32,
        has_own_space: bool,
        glyphs: impl Iterator<Item = ClusterGlyph>,
    ) {
        let first_glyph = self.glyphs.len();
        self.glyphs.extend(glyphs);
        self.clusters.push(Cluster {
            start: piece.start,
            end: piece.end,
            class: piece_class(piece, self.style.mode),
            extent,
            has_own_space,
            glyphs: first_glyph..self.glyphs.len(),
            kind,
            emphasis: false,
            ruby: None,
        });
    }

    /// Notes the characters of `text`, which starts at `start`, that `glyphs` do not show.
    fn note_missing<'t>(
        &mut self,
        start: usize,
        text: &str,
        glyphs: impl Iterator<Item = (u32, &'t Range<usize>)>,
    ) {
        let missing = missing_characters(self.style.font, text, glyphs);
        self.missing_characters.extend(
            missing
                .into_iter()
                .map(|(offset, character)| (start + offset, character)),
        );
    }

    /// Adds a cluster for `piece`, whose characters share one em of a vertical line.
    fn push_group(&mut self, piece: &Piece) {
        let text = &self.text[piece.start..piece.end];
        let TextStyle {
            font, font_size, ..
        } = self.style;
        let mut size = font_size;
        let (mut width, mut shaped) = shape_group(font.face(), text, size);
        if width > font_size * (1.0 + ROUNDING) {
            size = font.group_font_size(font_size);
            (width, shaped) = shape_group(font.face(), text, size);
        }
        let glyph_texts = shaped
            .iter()
            .filter(|glyph| !glyph.is_hidden)
            .map(|glyph| (glyph.glyph_id, &glyph.text));
        self.note_missing(piece.start, text, glyph_texts);
        let baseline = font.column_center(size) + font.column_width(font_size) / 2.0;
        self.push(
            piece,
            ClusterKind::UprightGroup,
            font_size,
            false,
            shaped
                .iter()
                .filter(|glyph| !glyph.is_hidden)
                .map(|glyph| ClusterGlyph {
                    glyph_id: glyph.glyph_id,
                    size,
                    placement: GlyphPlacement::Upright {
                        x: glyph.x - width / 2.0,
                        y: glyph.y + baseline,
                    },
                    text: piece.start + glyph.text.start..piece.start + glyph.text.end,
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
        let sideways = first.setting == Setting::Sideways;
        let (extent, glyphs) = place_run(self.style, text, sideways);
        let glyph_texts = glyphs
            .iter()
            .filter(|glyph| !glyph.is_hidden)
            .map(|glyph| (glyph.glyph_id, &glyph.text));
        self.note_missing(first.start, text, glyph_texts);
        let font_size = self.style.font_size;
        let mut next_glyph = 0usize;
        let mut index = 0usize;
        while index < pieces.len() {
            let mut end_index = index + 1;
            let mut end_glyph = next_glyph;
            loop {
                let end_byte = pieces[end_index - 1].end - first.start;
                while end_glyph < glyphs.len() && glyphs[end_glyph].text.start < end_byte {
                    end_glyph += 1;
                }
                let joined = pieces.get(end_index).is_some_and(|next| {
                    glyphs
                        .get(end_glyph)
                        .is_none_or(|glyph| glyph.text.start >= next.end - first.start)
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
            let class = piece_class(&piece, self.style.mode);
            let trimmed = class.is_half_body() && is_full_advance(advance, font_size);
            let (offset, body) = if trimmed {
                (class.body_offset() * font_size, advance / 2.0)
            } else {
                (0.0, advance)
            };
            // A combining mark stands before or after the glyph of its character. The box that a
            // font without the mark has for it can add to the advance of the cluster, and an
            // invisible character has a glyph without a width.
            let widest = glyphs[next_glyph..end_glyph]
                .iter()
                .filter(|glyph| glyph.glyph_id != 0 && glyph.advance > 0.0)
                .map(|glyph| glyph.advance)
                .reduce(f32::max);
            let is_full_width = widest.is_none_or(|advance| is_full_advance(advance, font_size));
            let has_own_space =
                class.is_half_body() && !is_full_width && !is_shared_quotation_mark(piece.first);
            let (dx, dy) = self.style.mode.advance(-(start_pen + offset));
            self.push(
                &piece,
                ClusterKind::Plain,
                body,
                has_own_space,
                glyphs[next_glyph..end_glyph]
                    .iter()
                    .filter(|glyph| !glyph.is_hidden)
                    .map(|glyph| ClusterGlyph {
                        glyph_id: glyph.glyph_id,
                        size: font_size,
                        placement: glyph.placement.shifted(dx, dy),
                        text: first.start + glyph.text.start..first.start + glyph.text.end,
                    }),
            );
            next_glyph = end_glyph;
            index = end_index;
        }
    }
}

/// Shapes `paragraph` and determines the space between its clusters.
pub(super) fn cluster_paragraph(style: TextStyle<'_>, paragraph: &Paragraph) -> ClusteredParagraph {
    let font_size = style.font_size;
    let text = paragraph.as_str();
    let run_ends: Vec<usize> = paragraph.runs().iter().map(|run| run.bytes.end).collect();
    let pieces = split_pieces(style.font, text, &run_ends, style.mode);
    let mut builder = ClusterBuilder {
        style,
        text,
        clusters: Vec::with_capacity(pieces.len()),
        glyphs: Vec::with_capacity(pieces.len()),
        missing_characters: Vec::new(),
    };
    let character_starts = pieces.iter().map(|piece| piece.start).collect();
    let mut ruby_text = String::new();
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
                    builder.push(
                        first,
                        ClusterKind::Dash,
                        font_size,
                        false,
                        std::iter::empty(),
                    );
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
        if let Some(ruby) = run.decoration.ruby.as_deref()
            && ruby.contains(|character| !matches!(character, '\r' | '\n'))
            && first_cluster < end_cluster
        {
            let indent = run_clusters
                .iter()
                .position(|cluster| !cluster.class.is_space())
                .unwrap_or(0);
            for cluster in run_clusters {
                cluster.ruby = Some(rubies.len());
            }
            let clusters = first_cluster + indent..end_cluster;
            let start = ruby_text.len();
            ruby_text.extend(ruby.split(['\r', '\n']));
            let ruby = Ruby::shape(style, &ruby_text, start, clusters);
            let glyph_texts = ruby
                .glyphs
                .iter()
                .filter(|glyph| !glyph.is_hidden)
                .map(|glyph| (glyph.glyph_id, &glyph.text));
            let missing = missing_characters(style.font, &ruby_text[start..], glyph_texts);
            builder.missing_characters.extend(
                missing
                    .into_iter()
                    .map(|(_, character)| (run.bytes.start, character)),
            );
            rubies.push(ruby);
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
            let gap = gap_between(previous.spacing(), cluster.spacing()).scaled(font_size);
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
        .then(|| DashGlyphs::shape(style));
    let mut missing_characters = builder.missing_characters;
    // The characters of a base and its ruby have the same offset in this order.
    missing_characters.sort_by_key(|&(offset, _)| offset);
    ClusteredParagraph {
        clusters,
        gaps,
        glyphs: builder.glyphs,
        character_starts,
        rubies,
        ruby_text,
        missing_characters,
        dash,
    }
}
