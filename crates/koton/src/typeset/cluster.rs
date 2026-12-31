//! The division of a paragraph into clusters.

use std::ops::Range;

use icu_segmenter::GraphemeClusterSegmenter;

use super::annotation::takes_emphasis;
use super::character_class::{
    CharacterClass, Dash, classify, classify_upright, dashes, is_rotated, is_shared_quotation_mark,
    is_unit_of_number,
};
use super::combined::{CombinedGroup, combined_at, combined_groups};
use super::dash::DashGlyphs;
use super::fonts::{DrawingFont, TextFonts, TextUnit, is_sideways_cluster};
use super::measures::is_full_advance;
use super::orientation::{GlyphPlacement, place_combined, place_group, place_run};
use super::ruby::Ruby;
use super::script::ShapingScript;
use super::script_position::{Base, ScriptGroup, group_at, script_groups, with_letters};
use super::sized_image::SizedImage;
use super::spacing::{Gap, Spacing, gap_between};
use super::stand_in::STAND_IN;
use super::style::TextStyle;
use super::warichu::Warichu;
use super::word::{Orientation, OrientedPart, character_in_word, oriented_parts};
use crate::document::{
    Decoration, Emphasis, Image, ImageInText, NoteMark, Paragraph, ScriptPosition, TextOrientation,
};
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
    pub(super) font_size: f32,
    pub(super) extent: f32,
    /// Whether the cluster is a punctuation mark whose space is a part of its extent.
    pub(super) has_own_space: bool,
    /// Whether the cluster is the symbol of a unit and follows its number.
    pub(super) is_unit_of_number: bool,
    /// Whether the cluster is a bracket around the two rows of a note.
    pub(super) encloses_rows: bool,
    /// Whether the cluster and the text before it are a character and its superscript or subscript, or
    /// parts of these. No space is between them. A mark of a note between them is joined as well.
    pub(super) is_joined: bool,
    pub(super) glyphs: Range<usize>,
    pub(super) kind: ClusterKind,
    pub(super) emphasis: Option<Emphasis>,
    pub(super) has_underline: bool,
    pub(super) ruby: Option<usize>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum ClusterKind {
    Plain,
    /// One em of a Japanese dash, which joins those next to it with the same index in
    /// [`ClusteredParagraph::dashes`].
    Dash(usize),
    /// Characters set side by side in one em of a vertical line.
    UprightGroup,
    /// A part of the mark with this index in those of the paragraph. It has none of the text.
    NoteMark(usize),
    /// The image with this index in [`ClusteredParagraph::images`].
    Image(usize),
    /// The note with this index in [`ClusteredParagraph::warichu`].
    Warichu(usize),
}

/// A glyph and its place from the start of the extent of its cluster.
#[derive(Debug)]
pub(super) struct ClusterGlyph {
    /// The index of the font in those of the layout.
    pub(super) font: usize,
    pub(super) glyph_id: u32,
    pub(super) size: f32,
    pub(super) placement: GlyphPlacement,
    /// The bytes that the glyph stands for: of the paragraph, or of
    /// [`ClusteredParagraph::annotation_text`] for the mark of a note.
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
    /// The extent of the longest cluster that a ligature joins, or 0 without one.
    pub(super) longest_ligature: f32,
    /// The start of each part of the text that has a box of its own.
    pub(super) character_starts: Vec<usize>,
    /// The bounds of the grapheme clusters of the text.
    pub(super) grapheme_boundaries: Vec<usize>,
    pub(super) rubies: Vec<Ruby>,
    /// The words whose parts have rubies of their own, without the spaces that they start with.
    pub(super) words: Vec<Range<usize>>,
    /// The texts of the annotations, one after another.
    pub(super) annotation_text: String,
    /// The characters without a glyph and their offsets, in the order of the text. Those of a
    /// ruby have the offset of its base.
    pub(super) missing_characters: Vec<(usize, char)>,
    /// What draws the dashes of each font and size.
    pub(super) dashes: Vec<DashGlyphs>,
    pub(super) images: Vec<SizedImage>,
    /// The characters outside superscripts and subscripts that a decoration puts in one em.
    pub(super) combined: Vec<CombinedGroup>,
    /// The notes in two small lines in the order of the text.
    pub(super) warichu: Vec<Warichu>,
    /// The start of the text that follows a heading on the same line.
    pub(super) heading_end: Option<usize>,
    pub(super) font_size: f32,
    pub(super) body_size: f32,
    pub(super) mode: WritingMode,
}

impl Cluster {
    /// Returns the index of the mark that the cluster is a part of.
    pub(super) fn note_mark(&self) -> Option<usize> {
        match self.kind {
            ClusterKind::NoteMark(mark) => Some(mark),
            ClusterKind::Plain
            | ClusterKind::Dash(_)
            | ClusterKind::UprightGroup
            | ClusterKind::Image(_)
            | ClusterKind::Warichu(_) => None,
        }
    }

    /// Returns whether the cluster is one em of a Japanese dash.
    pub(super) fn is_dash(&self) -> bool {
        matches!(self.kind, ClusterKind::Dash(_))
    }

    /// Returns what the spaces beside the cluster depend on.
    pub(super) fn spacing(&self) -> Spacing {
        Spacing {
            class: self.class,
            has_own_space: self.has_own_space,
            is_unit_of_number: self.is_unit_of_number,
            encloses_rows: self.encloses_rows,
            font_size: self.font_size,
        }
    }
}

impl ClusteredParagraph {
    /// Changes the offsets in the text to those that `offset_of` returns, and the indexes of the marks to
    /// those that `mark_of` returns.
    pub(super) fn move_offsets(
        &mut self,
        offset_of: impl Fn(usize) -> usize,
        mark_of: impl Fn(usize) -> usize,
    ) {
        for cluster in &mut self.clusters {
            cluster.start = offset_of(cluster.start);
            cluster.end = offset_of(cluster.end);
            if let ClusterKind::NoteMark(mark) = &mut cluster.kind {
                // The glyphs stand for the text of the mark.
                *mark = mark_of(*mark);
                continue;
            }
            for glyph in &mut self.glyphs[cluster.glyphs.clone()] {
                glyph.text = offset_of(glyph.text.start)..offset_of(glyph.text.end);
            }
        }
        for start in &mut self.character_starts {
            *start = offset_of(*start);
        }
        for (offset, _) in &mut self.missing_characters {
            *offset = offset_of(*offset);
        }
        self.heading_end = self.heading_end.map(offset_of);
    }

    /// Shrinks the images that are longer than `length`.
    pub(super) fn shrink_images(&mut self, length: f32) {
        for cluster in &mut self.clusters {
            if let ClusterKind::Image(index) = cluster.kind {
                let image = &mut self.images[index];
                image.shrink_to(length);
                cluster.extent = image.length;
            }
        }
    }

    /// Returns the start of each part of `cluster` that has a box of its own.
    pub(super) fn character_starts(&self, cluster: &Cluster) -> &[usize] {
        let index_of = |byte| self.character_starts.partition_point(|&start| start < byte);
        &self.character_starts[index_of(cluster.start)..index_of(cluster.end)]
    }

    /// Returns whether the cluster at `index` is a part of the base of a ruby.
    pub(super) fn is_ruby_base(&self, index: usize) -> bool {
        let ruby = self.clusters[index].ruby;
        ruby.is_some_and(|ruby| self.rubies[ruby].first <= index)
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

/// A character that no word of half-width characters has.
const WORD_DIVIDER: char = '漢';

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
    /// Side by side in one em of a vertical line by a decoration.
    Combined,
    /// As one em of a Japanese dash.
    Dash,
    /// The image with this index in those of the paragraph.
    Image(usize),
    /// The note with this index.
    Warichu(usize),
}

/// A part of the text that becomes a cluster unless a ligature joins it with others.
struct Piece {
    start: usize,
    end: usize,
    first: char,
    before: Option<char>,
    after: Option<char>,
    setting: Setting,
    /// The class that determines the space around the piece.
    class: CharacterClass,
    /// Whether the piece is a dash that belongs to the Western character beside it.
    is_western_dash: bool,
    script: ShapingScript,
    font: DrawingFont,
}

impl Piece {
    /// Sets the class that the characters beside the piece and its setting give to it, and its
    /// script.
    fn classify(&mut self, mode: WritingMode) {
        let &mut Self {
            first,
            before,
            after,
            is_western_dash,
            ..
        } = self;
        self.class = match self.setting {
            Setting::Dash => CharacterClass::Inseparable,
            _ if is_western_dash => CharacterClass::WesternMark,
            Setting::Group | Setting::Combined | Setting::Upright => {
                classify_upright(first, before, after)
            }
            Setting::Horizontal | Setting::Sideways | Setting::Image(_) | Setting::Warichu(_) => {
                classify(first, before, after, mode)
            }
        };
        self.script = ShapingScript::of(first, self.class);
    }

    /// Draws a Japanese dash with the glyph of its character.
    fn replace_dash(&mut self, mode: WritingMode) {
        if self.setting == Setting::Dash {
            self.setting = match mode {
                WritingMode::HorizontalTb => Setting::Horizontal,
                WritingMode::VerticalRl => Setting::Upright,
            };
        }
    }

    fn unit(&self) -> TextUnit {
        TextUnit {
            start: self.start,
            end: self.end,
            class: self.class,
            is_unit_of_number: is_unit_of_number(self.before, self.first),
        }
    }
}

/// Returns the characters of `missing`, which can have one several times, in the order of the
/// text.
fn in_text_order(missing: impl Iterator<Item = (usize, char)>) -> Vec<(usize, char)> {
    let mut missing: Vec<_> = missing.collect();
    missing.sort_unstable();
    missing.dedup();
    missing
}

/// A run, or a part of one that has a ruby of its own or is beside a mark.
#[derive(Clone)]
pub(super) struct RunPart<'a> {
    pub(super) bytes: Range<usize>,
    pub(super) decoration: &'a Decoration,
    ruby: Option<&'a str>,
    /// Whether the part belongs to a word, and whether it is the last one of it.
    is_in_word: bool,
    ends_word: bool,
}

/// Divides the runs of `paragraph` at the ends of the parts that have rubies and at the marks of
/// notes.
fn run_parts(paragraph: &Paragraph) -> Vec<RunPart<'_>> {
    let run_parts = ruby_parts(paragraph);
    if paragraph.note_marks().is_empty() {
        return run_parts;
    }
    let marks = paragraph.note_marks().iter();
    let mut offsets = marks
        .filter(|mark| mark.is_visible())
        .map(|mark| mark.offset)
        .peekable();
    let mut divided = Vec::with_capacity(run_parts.len());
    for part in run_parts {
        let Range { mut start, end } = part.bytes;
        while let Some(offset) = offsets.next_if(|&offset| offset < end) {
            if start < offset {
                divided.push(RunPart {
                    bytes: start..offset,
                    ..part.clone()
                });
                start = offset;
            }
        }
        divided.push(RunPart {
            bytes: start..end,
            ..part
        });
    }
    divided
}

/// Divides the runs of `paragraph` at the ends of the parts that have rubies.
fn ruby_parts(paragraph: &Paragraph) -> Vec<RunPart<'_>> {
    let mut run_parts: Vec<RunPart<'_>> = Vec::with_capacity(paragraph.runs().len());
    for run in paragraph.runs() {
        let decoration = &run.decoration;
        let whole = |ruby| RunPart {
            bytes: run.bytes.clone(),
            decoration,
            ruby,
            is_in_word: false,
            ends_word: false,
        };
        let Some(ruby) = &decoration.ruby else {
            run_parts.push(whole(None));
            continue;
        };
        // The line ends in a ruby are left out.
        let visible = |text: &'_ str| text.contains(|character| !matches!(character, '\r' | '\n'));
        let text = ruby.as_str();
        if ruby.parts().is_empty() {
            run_parts.push(whole(Some(text).filter(|text| visible(text))));
            continue;
        }
        let first = run_parts.len();
        for part in ruby.parts() {
            let base = part.base_bytes();
            let bytes = run.bytes.start + base.start..run.bytes.start + base.end;
            let ruby = Some(&text[part.bytes.clone()]).filter(|text| visible(text));
            match run_parts[first..].last_mut() {
                // Neighbors without rubies are like one run.
                Some(previous) if previous.ruby.is_none() && ruby.is_none() => {
                    previous.bytes.end = bytes.end;
                }
                _ => run_parts.push(RunPart {
                    bytes,
                    is_in_word: true,
                    ..whole(ruby)
                }),
            }
        }
        if let Some(last) = run_parts.last_mut() {
            last.ends_word = true;
        }
    }
    run_parts
}

/// Returns the bounds of the grapheme clusters of `text`.
fn grapheme_boundaries(text: &str) -> Vec<usize> {
    GraphemeClusterSegmenter::new().segment_str(text).collect()
}

/// Splits the text of `paragraph`, which has the superscripts and subscripts `groups`, the characters
/// `combined` in one em each, the runs `runs`, and grapheme clusters with the bounds `graphemes`, into the
/// pieces that are set in one way each.
///
/// No piece crosses the end of a run. A heading and the text after it on the same line do not form words
/// together.
fn split_pieces(
    fonts: TextFonts<'_>,
    paragraph: &Paragraph,
    groups: &[ScriptGroup],
    combined: &[CombinedGroup],
    runs: &[RunPart<'_>],
    graphemes: &[usize],
    mode: WritingMode,
) -> Vec<Piece> {
    let text = paragraph.as_str();
    let run_ends: Vec<usize> = runs.iter().map(|run| run.bytes.end).collect();
    let mut boundaries = graphemes.to_vec();
    boundaries.extend(&run_ends);
    let images = paragraph.images().iter();
    boundaries.extend(images.flat_map(|image| [image.bytes.start, image.bytes.end]));
    boundaries.sort_unstable();
    boundaries.dedup();
    let end_of_heading = paragraph
        .run_in_heading_end()
        .and_then(|end| boundaries.binary_search(&end).ok());
    let rule_text = with_letters(text, groups);
    let splitter = Splitter {
        fonts,
        text: &rule_text,
        groups,
        combined,
        runs,
        run_ends: &run_ends,
        mode,
    };
    let mut pieces = match end_of_heading {
        Some(index) => {
            let mut pieces = splitter.split(&boundaries[..=index]);
            pieces.extend(splitter.split(&boundaries[index..]));
            pieces
        }
        None => splitter.split(&boundaries),
    };
    for group in groups {
        // Each character in a word stands like the word.
        let splitter = Splitter {
            text,
            groups: &[],
            mode: if group.is_in_word {
                WritingMode::HorizontalTb
            } else {
                mode
            },
            ..splitter
        };
        let index_of = |byte| boundaries.partition_point(|&boundary| boundary < byte);
        let mut of_group =
            splitter.split(&boundaries[index_of(group.bytes.start)..=index_of(group.bytes.end)]);
        let index_of = |byte| pieces.partition_point(|piece| piece.start < byte);
        let in_text = index_of(group.bytes.start)..index_of(group.bytes.end);
        for piece in &mut of_group {
            piece.replace_dash(splitter.mode);
        }
        if group.is_in_word {
            for (piece, in_word) in of_group.iter_mut().zip(&pieces[in_text.clone()]) {
                piece.setting = in_word.setting;
                piece.classify(mode);
            }
        }
        pieces.splice(in_text, of_group);
    }
    for (index, image) in paragraph.images().iter().enumerate() {
        let start = image.bytes.start;
        if let Ok(piece) = pieces.binary_search_by_key(&start, |piece| piece.start) {
            pieces[piece].setting = Setting::Image(index);
        }
    }
    let notes = paragraph.runs().iter().filter(|run| {
        run.decoration.is_warichu && &paragraph.as_str()[run.bytes.clone()] == STAND_IN
    });
    for (index, note) in notes.enumerate() {
        let start = note.bytes.start;
        if let Ok(piece) = pieces.binary_search_by_key(&start, |piece| piece.start) {
            pieces[piece].setting = Setting::Warichu(index);
        }
    }
    pieces
}

/// What the pieces of a text depend on.
#[derive(Clone, Copy)]
struct Splitter<'a> {
    fonts: TextFonts<'a>,
    text: &'a str,
    groups: &'a [ScriptGroup],
    combined: &'a [CombinedGroup],
    runs: &'a [RunPart<'a>],
    run_ends: &'a [usize],
    mode: WritingMode,
}

impl Splitter<'_> {
    /// Splits the text between the first and the last of `boundaries`, which a piece has at both ends.
    fn split(&self, boundaries: &[usize]) -> Vec<Piece> {
        let (Some(&part_start), Some(&part_end)) = (boundaries.first(), boundaries.last()) else {
            return Vec::new();
        };
        let text = &self.text[..part_end];
        let firsts: Vec<char> = boundaries[..boundaries.len() - 1]
            .iter()
            .filter_map(|&start| match self.combined_at(start) {
                Some(_) => Some(WORD_DIVIDER),
                None => text[start..].chars().next(),
            })
            .collect();
        let dashes = dashes(&firsts);
        let piece = |characters: Range<usize>, setting: Setting| {
            let (start, end) = (boundaries[characters.start], boundaries[characters.end]);
            let combined = self.combined_at(start);
            let first = combined.map_or(firsts[characters.start], CombinedGroup::character);
            let before = text[part_start..start].char_indices().next_back();
            let before = before.map(|(offset, character)| {
                let group = self.combined_at(part_start + offset);
                group.map_or(character, CombinedGroup::neighbor)
            });
            let after = text[end..].chars().next().map(|character| {
                let group = self.combined_at(end);
                group.map_or(character, CombinedGroup::neighbor)
            });
            let dash = dashes[characters.start];
            let is_dash = dash == Some(Dash::Japanese) && end - start == first.len_utf8();
            let mut piece = Piece {
                start,
                end,
                first,
                before,
                after,
                setting: match combined {
                    Some(_) => Setting::Combined,
                    None if is_dash => Setting::Dash,
                    None => setting,
                },
                class: CharacterClass::Symbol,
                is_western_dash: dash == Some(Dash::Western),
                script: ShapingScript::Japanese,
                font: self.fonts.body(),
            };
            piece.classify(self.mode);
            piece
        };
        if self.mode == WritingMode::HorizontalTb {
            return (0..firsts.len())
                .map(|index| piece(index..index + 1, Setting::Horizontal))
                .collect();
        }
        self.oriented_parts(boundaries, &firsts)
            .into_iter()
            .map(|part| {
                let setting = match part.orientation {
                    Orientation::Upright => Setting::Upright,
                    Orientation::Sideways => Setting::Sideways,
                    Orientation::Group => Setting::Group,
                };
                piece(part.characters, setting)
            })
            .collect()
    }

    /// Returns the characters in one em that the one at `offset` belongs to. Those in the superscripts and
    /// the subscripts of the text are divided on their own.
    fn combined_at(&self, offset: usize) -> Option<&CombinedGroup> {
        let combined = combined_at(self.combined, offset)?;
        group_at(self.groups, offset).is_none().then_some(combined)
    }

    /// Returns the parts of a vertical line that stand in one way each. `firsts` has the first character
    /// after each of `boundaries` except the last one.
    fn oriented_parts(&self, boundaries: &[usize], firsts: &[char]) -> Vec<OrientedPart> {
        let run_at = |start: usize| {
            let index = self.run_ends.partition_point(|&end| end <= start);
            &self.runs[index]
        };
        let mut is_sideways: Vec<bool> = boundaries
            .windows(2)
            .map(|bounds| {
                is_sideways_cluster(&self.text[bounds[0]..bounds[1]], || {
                    let name = run_at(bounds[0]).decoration.font.as_deref();
                    self.fonts.with_name(name)
                })
            })
            .collect();
        let is_divided = |characters: &Range<usize>| {
            let inner = &boundaries[characters.start + 1..characters.end];
            inner
                .iter()
                .any(|start| self.run_ends.binary_search(start).is_ok())
        };
        let setting = |(&first, &start): (&char, &usize)| {
            let run = run_at(start);
            // A space has the same width in each orientation.
            let is_set = is_rotated(first) && !first.is_whitespace();
            match run.decoration.orientation.filter(|_| is_set)? {
                TextOrientation::Upright => Some(Orientation::Upright),
                TextOrientation::Sideways => Some(Orientation::Sideways),
                TextOrientation::Combined => None,
            }
        };
        let mut settings: Vec<_> = firsts.iter().zip(boundaries).map(setting).collect();
        let clusters = boundaries.windows(2);
        let mut characters: Vec<char> = clusters
            .map(|bounds| character_in_word(&self.text[bounds[0]..bounds[1]]))
            .collect();
        for group in self.groups {
            let index_of = |byte| boundaries.partition_point(|&boundary| boundary < byte);
            let Range { start, end } = index_of(group.bytes.start)..index_of(group.bytes.end);
            if start == end || end > characters.len() {
                continue;
            }
            if group.is_in_word {
                // The setting of the base is that of the word.
                let base = match group.base {
                    Base::Next => settings.get(end),
                    Base::Previous | Base::None => {
                        start.checked_sub(1).map(|index| &settings[index])
                    }
                };
                let setting = base.copied().flatten();
                settings[start..end].fill(setting);
            } else {
                characters[start..end].fill(WORD_DIVIDER);
            }
        }
        let combined = |index: usize| self.combined_at(boundaries[index]);
        for index in 0..characters.len() {
            let before = index.checked_sub(1).and_then(combined);
            if combined(index).is_some() {
                characters[index] = WORD_DIVIDER;
                is_sideways[index] = false;
            } else if is_unit_of_number(before.map(CombinedGroup::neighbor), firsts[index]) {
                // The symbol of a unit stands like its number.
                characters[index] = WORD_DIVIDER;
                is_sideways[index] = false;
            }
        }
        let parts = oriented_parts(&characters, &is_sideways, &settings, is_divided);
        let mut joined: Vec<OrientedPart> = Vec::with_capacity(parts.len());
        for part in parts {
            let group = combined(part.characters.start).map(|group| group.bytes.start);
            match joined.last_mut() {
                Some(last)
                    if group.is_some_and(|start| start <= boundaries[last.characters.start]) =>
                {
                    last.characters.end = part.characters.end;
                }
                _ => joined.push(part),
            }
        }
        joined
    }
}

/// Shapes pieces and collects their clusters.
struct ClusterBuilder<'a> {
    style: TextStyle<'a>,
    text: &'a str,
    clusters: Vec<Cluster>,
    glyphs: Vec<ClusterGlyph>,
    longest_ligature: f32,
    missing_characters: Vec<(usize, char)>,
    dashes: Vec<DashGlyphs>,
    images: Vec<SizedImage>,
    annotation_text: String,
}

impl<'a> ClusterBuilder<'a> {
    fn new(style: TextStyle<'a>, text: &'a str, piece_count: usize) -> Self {
        Self {
            style,
            text,
            clusters: Vec::with_capacity(piece_count),
            glyphs: Vec::with_capacity(piece_count),
            longest_ligature: 0.0,
            missing_characters: Vec::new(),
            dashes: Vec::new(),
            images: Vec::new(),
            annotation_text: String::new(),
        }
    }

    /// Adds the clusters of `mark`, which is at `index` in those of its paragraph. It is beside the
    /// last cluster, or beside a character with the style `first` when there is none.
    fn push_note_mark(&mut self, index: usize, mark: &NoteMark, first: TextStyle<'_>) {
        let size = self.clusters.last().map(|cluster| cluster.font_size);
        let base = first.with_size(size.unwrap_or(first.font_size));
        let style = base.note_mark();
        let text = mark.characters();
        let paragraph = Paragraph::from(text.as_str());
        let mut pieces = split_pieces(
            style.fonts,
            &paragraph,
            &[],
            &[],
            &run_parts(&paragraph),
            &grapheme_boundaries(&text),
            style.mode,
        );
        for piece in &mut pieces {
            piece.replace_dash(style.mode);
        }
        let mut parts = ClusterBuilder::new(style, &text, pieces.len());
        parts.push_pieces(&mut pieces);

        let text_start = self.annotation_text.len();
        self.annotation_text.push_str(&text);
        let (dx, dy) = style.offset_to_annotation_side(base);
        let first_glyph = self.glyphs.len();
        let glyphs = parts.glyphs.into_iter().map(|glyph| ClusterGlyph {
            placement: glyph.placement.shifted(dx, dy),
            text: text_start + glyph.text.start..text_start + glyph.text.end,
            ..glyph
        });
        self.glyphs.extend(glyphs);
        let clusters = parts.clusters.into_iter().map(|cluster| Cluster {
            start: mark.offset,
            end: mark.offset,
            class: CharacterClass::NoteMark,
            font_size: base.font_size,
            has_own_space: false,
            is_unit_of_number: false,
            glyphs: first_glyph + cluster.glyphs.start..first_glyph + cluster.glyphs.end,
            kind: ClusterKind::NoteMark(index),
            ..cluster
        });
        self.clusters.extend(clusters);
        let missing = parts.missing_characters.into_iter();
        self.missing_characters
            .extend(missing.map(|(_, character)| (mark.offset, character)));
    }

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
            class: piece.class,
            font_size: self.style.font_size,
            extent,
            has_own_space,
            is_unit_of_number: is_unit_of_number(piece.before, piece.first),
            encloses_rows: false,
            is_joined: false,
            glyphs: first_glyph..self.glyphs.len(),
            kind,
            emphasis: None,
            has_underline: false,
            ruby: None,
        });
    }

    /// Notes the characters that no font has a glyph for in a text that starts at `start`.
    fn note_missing(&mut self, start: usize, missing: impl Iterator<Item = (usize, char)>) {
        let fonts = self.style.fonts;
        self.missing_characters.extend(
            in_text_order(missing)
                .into_iter()
                .filter(|&(_, character)| !fonts.have_glyph(character))
                .map(|(offset, character)| (start + offset, character)),
        );
    }

    /// Adds a cluster for `piece`, one em of a Japanese dash.
    fn push_dash(&mut self, piece: &Piece) {
        let style = self.style;
        let is_wanted = |dash: &DashGlyphs| {
            dash.font == style.fonts.body().index && dash.font_size == style.font_size
        };
        let index = self.dashes.iter().position(is_wanted);
        let index = index.unwrap_or_else(|| {
            self.dashes.push(DashGlyphs::shape(style));
            self.dashes.len() - 1
        });
        let kind = ClusterKind::Dash(index);
        self.push(piece, kind, style.font_size, false, std::iter::empty());
    }

    /// Adds a cluster for `piece`, whose characters share one em of a vertical line.
    fn push_group(&mut self, piece: &Piece) {
        let text = &self.text[piece.start..piece.end];
        let font_size = self.style.font_size;
        let glyphs = if piece.setting == Setting::Combined {
            place_combined(self.style, text, piece.class)
        } else {
            place_group(self.style, piece.font, text, piece.class)
        };
        self.note_missing(piece.start, glyphs.iter().filter_map(|glyph| glyph.missing));
        self.push(
            piece,
            ClusterKind::UprightGroup,
            font_size,
            false,
            glyphs
                .iter()
                .filter(|glyph| !glyph.is_hidden)
                .map(|glyph| ClusterGlyph {
                    font: glyph.font,
                    glyph_id: glyph.glyph_id,
                    size: glyph.size,
                    placement: glyph.placement,
                    text: piece.start + glyph.text.start..piece.start + glyph.text.end,
                }),
        );
    }

    /// Adds the clusters of `pieces`, which are a run, with `images` and notes in the place of some of
    /// them.
    fn push_run(&mut self, mut pieces: &mut [Piece], images: &[ImageInText]) {
        let is_stand_in =
            |piece: &Piece| matches!(piece.setting, Setting::Image(_) | Setting::Warichu(_));
        while let Some(place) = pieces.iter().position(is_stand_in) {
            let (before, from_stand_in) = pieces.split_at_mut(place);
            self.push_pieces(before);
            let (stand_in, after) = from_stand_in.split_at_mut(1);
            let stand_in = &stand_in[0];
            match stand_in.setting {
                Setting::Image(image) => self.push_image(stand_in, &images[image].image),
                Setting::Warichu(note) => {
                    let kind = ClusterKind::Warichu(note);
                    self.push(stand_in, kind, 0.0, false, std::iter::empty());
                }
                _ => {}
            }
            pieces = after;
        }
        self.push_pieces(pieces);
    }

    /// Adds a cluster for `piece`, which `image` is in the place of.
    fn push_image(&mut self, piece: &Piece, image: &Image) {
        let kind = ClusterKind::Image(self.images.len());
        let image = SizedImage::new(image, self.style);
        let length = image.length;
        self.images.push(image);
        self.push(piece, kind, length, false, std::iter::empty());
    }

    /// Adds the clusters of `pieces`, which are a run of the superscripts or subscripts `group` with
    /// `style`. The character that they belong to has the style `base`.
    fn push_script(
        &mut self,
        pieces: &mut [Piece],
        images: &[ImageInText],
        group: &ScriptGroup,
        position: ScriptPosition,
        style: TextStyle<'a>,
        base: TextStyle<'a>,
    ) {
        let first_cluster = self.clusters.len();
        let (first_glyph, first_image) = (self.glyphs.len(), self.images.len());
        self.style = style;
        self.push_run(pieces, images);
        let (dx, dy) = style.offset_to_script(base, position);
        for glyph in &mut self.glyphs[first_glyph..] {
            glyph.placement = glyph.placement.shifted(dx, dy);
        }
        for image in &mut self.images[first_image..] {
            image.shift(style.mode, (dx, dy));
        }
        for cluster in &mut self.clusters[first_cluster..] {
            cluster.class = group.class();
            cluster.font_size = base.font_size;
            cluster.has_own_space = false;
            cluster.is_joined = group.joins(cluster.start);
        }
    }

    /// Adds the clusters of `pieces`, which are a run or a part of one, with the fonts for them.
    fn push_pieces(&mut self, pieces: &mut [Piece]) {
        let units = pieces.iter().map(Piece::unit);
        if let Some(fonts) = self.style.fonts.of_units(self.text, units) {
            for (piece, font) in pieces.iter_mut().zip(fonts) {
                piece.font = font;
                piece.script = font.script_of(piece.class, piece.script);
            }
        }
        let mut pieces = &*pieces;
        while let Some(first) = pieces.first() {
            let length = match first.setting {
                Setting::Dash | Setting::Group | Setting::Combined => 1,
                setting => pieces
                    .iter()
                    .position(|piece| {
                        (piece.setting, piece.script, piece.font)
                            != (setting, first.script, first.font)
                    })
                    .unwrap_or(pieces.len()),
            };
            let (segment, rest) = pieces.split_at(length);
            match first.setting {
                Setting::Dash => self.push_dash(first),
                Setting::Group | Setting::Combined => self.push_group(first),
                _ => self.push_shaped(segment),
            }
            pieces = rest;
        }
    }

    /// Shapes `pieces`, which share a setting, a script, and a font, together and adds a cluster for
    /// each of them, or one for those that a ligature joins.
    fn push_shaped(&mut self, pieces: &[Piece]) {
        let (Some(first), Some(last)) = (pieces.first(), pieces.last()) else {
            return;
        };
        let text = &self.text[first.start..last.end];
        let sideways = first.setting == Setting::Sideways;
        let (extent, glyphs) = place_run(self.style, first.font, text, first.script, sideways);
        self.note_missing(first.start, glyphs.iter().filter_map(|glyph| glyph.missing));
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
            let mut piece = Piece {
                end: pieces[end_index - 1].end,
                after: pieces[end_index - 1].after,
                ..pieces[index]
            };
            if end_index - index > 1 {
                piece.classify(self.style.mode);
                self.longest_ligature = self.longest_ligature.max(advance);
            }
            let class = piece.class;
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
                        font: glyph.font,
                        glyph_id: glyph.glyph_id,
                        size: glyph.size,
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
    let text = paragraph.as_str();
    let runs = run_parts(paragraph);
    let mut combined = match style.mode {
        WritingMode::HorizontalTb => Vec::new(),
        WritingMode::VerticalRl => combined_groups(paragraph, &runs),
    };
    let groups = script_groups(paragraph, &combined);
    let script_at = |group: &CombinedGroup| group_at(&groups, group.bytes.start);
    // A word stands in one way with its superscripts and subscripts.
    combined.retain(|group| script_at(group).is_none_or(|script| !script.is_in_word));
    let grapheme_boundaries = grapheme_boundaries(text);
    let mut pieces = split_pieces(
        style.fonts,
        paragraph,
        &groups,
        &combined,
        &runs,
        &grapheme_boundaries,
        style.mode,
    );
    combined.retain(|group| script_at(group).is_none());
    let mut builder = ClusterBuilder::new(style, text, pieces.len());
    let character_starts = pieces.iter().map(|piece| piece.start).collect();
    let mut rubies: Vec<Ruby> = Vec::new();
    let mut words: Vec<Range<usize>> = Vec::new();
    // The start of the current word and its first ruby.
    let mut word_start: Option<(usize, usize)> = None;
    let marks = paragraph.note_marks().iter().enumerate();
    let mut marks = marks.filter(|(_, mark)| mark.is_visible()).peekable();
    let size_of = |run: &RunPart<'_>| style.sizes.scaled(style.font_size, run.decoration.scale);
    // The size of the box that the annotations of a run are beside. That of a superscript or a subscript
    // is the box of its base.
    let box_size = |run: &RunPart<'_>| {
        let size = size_of(run);
        if run.decoration.script_position.is_none() {
            return size;
        }
        let base = group_at(&groups, run.bytes.start).and_then(|group| {
            let index = match group.base {
                Base::Previous => runs.partition_point(|run| run.bytes.end < group.bytes.start),
                Base::Next => runs.partition_point(|run| run.bytes.end <= group.bytes.end),
                Base::None => return None,
            };
            runs.get(index)
        });
        let of_script = style.with_size(size).script().font_size;
        base.map_or(style.font_size, size_of).max(of_script)
    };
    // The marks at the start of a paragraph are beside the character after them.
    let first_run = runs.iter().find(|run| !run.bytes.is_empty());
    let first_style = style.with_size(first_run.map_or(style.font_size, box_size));
    let mut remaining = pieces.as_mut_slice();
    for run in &runs {
        while let Some((index, mark)) = marks.next_if(|(_, mark)| mark.offset <= run.bytes.start) {
            builder.push_note_mark(index, mark, first_style);
        }
        let run_style = style
            .with_font_name(run.decoration.font.as_deref())
            .with_size(size_of(run));
        let style = run_style.with_size(box_size(run));
        builder.style = style;
        let first_cluster = builder.clusters.len();
        let end = remaining.partition_point(|piece| piece.start < run.bytes.end);
        let (pieces, rest) = remaining.split_at_mut(end);
        remaining = rest;
        let group = group_at(&groups, run.bytes.start);
        match run.decoration.script_position.zip(group) {
            Some((position, group)) => builder.push_script(
                pieces,
                paragraph.images(),
                group,
                position,
                run_style.script(),
                style,
            ),
            None => builder.push_run(pieces, paragraph.images()),
        }
        let end_cluster = builder.clusters.len();
        let run_clusters = &mut builder.clusters[first_cluster..];
        if run.decoration.is_warichu {
            // The spaces outside the brackets of a note are those beside an ideograph.
            for cluster in run_clusters.iter_mut() {
                cluster.class = CharacterClass::Ideograph;
                cluster.encloses_rows = !matches!(cluster.kind, ClusterKind::Warichu(_));
            }
        }
        if run.decoration.underline.is_some() {
            for cluster in run_clusters.iter_mut() {
                cluster.has_underline = true;
            }
        }
        if let Some(emphasis) = run.decoration.emphasis {
            for cluster in run_clusters.iter_mut() {
                let text = &text[cluster.start..cluster.end];
                cluster.emphasis = takes_emphasis(cluster.kind, text).then_some(emphasis);
            }
        }
        if run.is_in_word {
            word_start.get_or_insert((first_cluster, rubies.len()));
        }
        if let Some(ruby) = run.ruby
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
            let start = builder.annotation_text.len();
            builder.annotation_text.extend(ruby.split(['\r', '\n']));
            let ruby = Ruby::shape(style, &builder.annotation_text, start, clusters);
            let missing = in_text_order(ruby.glyphs.iter().filter_map(|glyph| glyph.missing));
            builder.missing_characters.extend(
                missing
                    .into_iter()
                    .filter(|&(_, character)| !style.fonts.have_glyph(character))
                    .map(|(_, character)| (run.bytes.start, character)),
            );
            rubies.push(ruby);
        }
        if run.ends_word
            && let Some((start, first_ruby)) = word_start.take()
            && let Some(first) = rubies.get(first_ruby).map(|ruby| ruby.first)
        {
            let clusters = &builder.clusters;
            let start = (start..first)
                .find(|&index| !clusters[index].class.is_space())
                .unwrap_or(first);
            for ruby in &mut rubies[first_ruby..] {
                ruby.word = Some(words.len());
            }
            words.push(start..clusters.len());
        }
    }
    for (index, mark) in marks {
        builder.push_note_mark(index, mark, first_style);
    }
    let mut clusters = builder.clusters;
    let is_mark = |cluster: &Cluster| cluster.note_mark().is_some();
    for group in groups.iter().filter(|group| group.base == Base::Next) {
        let base = clusters.partition_point(|cluster| cluster.start < group.bytes.end);
        if let Some(base) = clusters[base..]
            .iter_mut()
            .find(|cluster| !is_mark(cluster))
        {
            base.is_joined = true;
        }
    }
    if !groups.is_empty() {
        let mut is_before_joined = false;
        for cluster in clusters.iter_mut().rev() {
            if is_mark(cluster) {
                cluster.is_joined = is_before_joined;
            }
            is_before_joined = cluster.is_joined;
        }
    }
    let heading_end = paragraph.run_in_heading_end();
    let mut gaps: Vec<Gap> = clusters
        .iter()
        .enumerate()
        .map(|(index, cluster)| {
            let Some(previous) = index.checked_sub(1).map(|index| &clusters[index]) else {
                return Gap::default();
            };
            if let Some(mark) = cluster.note_mark() {
                return match previous.note_mark() {
                    Some(previous) if previous != mark => {
                        Gap::fixed(style.with_size(cluster.font_size).space_between_marks())
                    }
                    _ => Gap::default(),
                };
            }
            if Some(cluster.start) == heading_end && !cluster.class.is_space() {
                return Gap::fixed(style.font_size);
            }
            if cluster.is_joined {
                return Gap::default();
            }
            let gap = gap_between(previous.spacing(), cluster.spacing());
            if cluster.ruby.is_some() && cluster.ruby == previous.ruby {
                gap.rigid()
            } else {
                gap
            }
        })
        .collect();
    for word in &words {
        for gap in &mut gaps[word.start + 1..word.end] {
            *gap = gap.rigid();
        }
    }
    let mut missing_characters = builder.missing_characters;
    // The characters of a base and its ruby have the same offset in this order.
    missing_characters.sort_by_key(|&(offset, _)| offset);
    ClusteredParagraph {
        clusters,
        gaps,
        glyphs: builder.glyphs,
        longest_ligature: builder.longest_ligature,
        character_starts,
        grapheme_boundaries,
        rubies,
        words,
        annotation_text: builder.annotation_text,
        missing_characters,
        dashes: builder.dashes,
        images: builder.images,
        combined,
        warichu: Vec::new(),
        heading_end,
        font_size: style.font_size,
        body_size: style.sizes.body,
        mode: style.mode,
    }
}

#[cfg(test)]
mod tests {
    use super::super::orientation::GlyphPlacement;
    use super::super::test_support::*;
    use super::*;
    use crate::document::Decoration;
    use harfrust::Direction;

    /// Returns the text and the class of each cluster of `text`.
    fn classes(text: &str, mode: WritingMode) -> Vec<(&str, CharacterClass)> {
        let font = test_font();
        let style = text_style(&font, TEST_FONT_SIZE, mode);
        let clustered = cluster_paragraph(style, &Paragraph::from(text));
        let clusters = clustered.clusters.iter();
        clusters
            .map(|cluster| (&text[cluster.start..cluster.end], cluster.class))
            .collect()
    }

    #[test]
    fn a_setting_has_the_rules_of_the_orientation_that_it_sets() {
        use CharacterClass::*;
        let font = test_font();
        let style = text_style(&font, TEST_FONT_SIZE, WritingMode::VerticalRl);
        let upright = Decoration::new().with_orientation(TextOrientation::Upright);
        let sideways = Decoration::new().with_orientation(TextOrientation::Sideways);
        let paragraph = Paragraph::new()
            .decorated("a1-! ――山", upright)
            .decorated("OK12川", sideways);
        let clustered = cluster_paragraph(style, &paragraph);
        let classes: Vec<_> = clustered.clusters.iter().map(|c| c.class).collect();
        let expected = [
            UprightWestern,
            UprightWestern,
            WesternMark,
            Dividing,
            WesternSpace,
            Inseparable,
            Inseparable,
            Ideograph,
            Western,
            Western,
            Western,
            Western,
            Ideograph,
        ];
        assert_eq!(classes, expected);
        for (cluster, is_sideways) in [(0, false), (7, false), (8, true), (12, false)] {
            let glyph = &clustered.glyphs[clustered.clusters[cluster].glyphs.start];
            let placement = glyph.placement;
            assert_eq!(
                matches!(placement, GlyphPlacement::Sideways { .. }),
                is_sideways
            );
        }
        let space = &clustered.clusters[4];
        let width = shape_letters(font.face(), " ", TEST_FONT_SIZE, Direction::LeftToRight);
        assert_eq!(space.extent, width[0].advance);
    }

    #[test]
    fn characters_look_the_same_after_letters_of_another_script() {
        for font in test_fonts() {
            for mode in [WritingMode::HorizontalTb, WritingMode::VerticalRl] {
                let style = text_style(&font, TEST_FONT_SIZE, mode);
                // Returns the extent and the glyphs of each cluster of the text after `before`.
                let clusters = |before: &str, text: &str| -> Vec<(f32, Vec<u32>)> {
                    let paragraph = Paragraph::new().text(&format!("{before}{text}"));
                    let paragraph = cluster_paragraph(style, &paragraph);
                    let clusters = paragraph.clusters.iter();
                    clusters
                        .filter(|cluster| cluster.start >= before.len())
                        .map(|cluster| {
                            let glyphs = paragraph.glyphs[cluster.glyphs.clone()].iter();
                            (cluster.extent, glyphs.map(|glyph| glyph.glyph_id).collect())
                        })
                        .collect()
                };
                for text in ["……は", "⋯⋯", "〜Z", "、", "「山", "100", "A4の……", "abc…"]
                {
                    let [japanese, western] = ["Aの", "のαの"].map(|before| clusters(before, text));
                    assert_eq!(japanese, western, "{text} {mode:?}");
                }
                for text in ["……は", "⋯⋯", "〜Z", "、は"] {
                    let [japanese, western] = ["の", "AI"].map(|before| clusters(before, text));
                    assert_eq!(japanese, western, "{text} {mode:?}");
                    let extent = western[0].0;
                    let expected = if text == "、は" { 0.5 } else { 1.0 };
                    assert_eq!(extent, expected * TEST_FONT_SIZE, "{text} {mode:?}");
                }
            }
        }
    }

    #[test]
    fn half_width_characters_have_the_class_of_their_orientation() {
        use CharacterClass::*;
        assert_eq!(
            classes("Ａ１山A12!?", WritingMode::HorizontalTb),
            [
                ("Ａ", FullWidthWestern),
                ("１", FullWidthWestern),
                ("山", Ideograph),
                ("A", Western),
                ("1", Western),
                ("2", Western),
                ("!", WesternClosing),
                ("?", WesternClosing),
            ]
        );
        for (text, expected) in [
            ("12!?", vec![("12", UprightWestern), ("!?", Dividing)]),
            ("5!", vec![("5", UprightWestern), ("!", Dividing)]),
            ("OK", vec![("O", UprightWestern), ("K", UprightWestern)]),
            ("Ａ１", vec![("Ａ", Ideograph), ("１", Ideograph)]),
            ("-5", vec![("-", WesternMark), ("5", Western)]),
        ] {
            assert_eq!(classes(text, WritingMode::VerticalRl), expected);
        }
    }
}
