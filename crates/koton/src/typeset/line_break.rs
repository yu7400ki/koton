//! The division of a paragraph into lines.

use std::collections::HashMap;

use icu_segmenter::options::{LineBreakOptions, LineBreakStrictness};
use icu_segmenter::{GraphemeClusterSegmenter, LineSegmenter, LineSegmenterBorrowed};

use super::annotation::{LineGlyph, LineShape};
use super::character_class::{
    CharacterClass, is_dash_character, is_ellipsis, is_japanese_width, is_western,
};
use super::cluster::{Cluster, ClusterKind, ClusteredParagraph, cluster_paragraph};
use super::line::{FittedLine, Measure};
use super::style::TextStyle;
use crate::document::Paragraph;
use crate::drawing::Role;

/// A paragraph that is divided into lines.
#[derive(Debug, Default)]
pub(crate) struct ComposedParagraph {
    pub(crate) lines: Vec<TextLine>,
    /// The texts of the rubies, one after another.
    pub(crate) ruby_text: String,
    /// The characters without a glyph and their offsets, in the order of the text. Those of a
    /// ruby have the offset of its base.
    pub(crate) missing_characters: Vec<(usize, char)>,
}

impl ComposedParagraph {
    /// Adds the lines of `next`, whose text starts at `start`.
    pub(super) fn append(&mut self, mut next: Self, start: usize) {
        let ruby_start = self.ruby_text.len();
        for line in &mut next.lines {
            line.start_byte += start;
            for character in &mut line.characters {
                character.start_byte += start;
            }
            for glyph in &mut line.glyphs {
                let shift = match glyph.role {
                    Role::Body => start,
                    Role::Ruby => ruby_start,
                    Role::Emphasis => 0,
                };
                glyph.text = glyph.text.start + shift..glyph.text.end + shift;
            }
        }
        self.lines.append(&mut next.lines);
        self.ruby_text.push_str(&next.ruby_text);
        let missing = next.missing_characters.into_iter();
        self.missing_characters
            .extend(missing.map(|(offset, character)| (offset + start, character)));
    }
}

/// A line of a paragraph.
#[derive(Debug, Default)]
pub(crate) struct TextLine {
    /// The offset in the text of the paragraph.
    pub(crate) start_byte: usize,
    pub(crate) glyphs: Vec<LineGlyph>,
    pub(crate) shapes: Vec<LineShape>,
    /// The characters in the order of the text. Each of them ends where the next one starts,
    /// and the last one at the end of the line.
    pub(crate) characters: Vec<LineCharacter>,
    /// The distance to the end of the last character, without the spaces that the line
    /// ends with.
    pub(crate) extent: f32,
}

/// The start of the box of a character.
#[derive(Debug, Clone, Copy)]
pub(crate) struct LineCharacter {
    /// The offset in the text of the paragraph.
    pub(crate) start_byte: usize,
    /// The distance from the start of the line.
    pub(crate) start: f32,
}

const LINE_HEAD_PROHIBITED: &str = "、。，．・：；？！）］｝」』）〕】〉》”’｠｣｡､･ー〜～‐－ゝゞヽヾ々‼⁇⁈⁉゠〙〗〟ぁぃぅぇぉっゃゅょゎゕゖァィゥェォッャュョヮヵヶ";
const LINE_END_PROHIBITED: &str = "「『（〔【〈《［｛“‘〝｟〘〖｢";
const INSEPARABLE: &str = "―…‥⋯";

fn is_line_head_prohibited(character: char) -> bool {
    LINE_HEAD_PROHIBITED.contains(character)
}

fn is_line_end_prohibited(character: char) -> bool {
    LINE_END_PROHIBITED.contains(character)
}

fn is_inseparable(character: char) -> bool {
    INSEPARABLE.contains(character)
}

/// Returns whether a rule for the start or the end of a line forbids a break at `byte_offset`.
fn is_forbidden_break(text: &str, byte_offset: usize) -> bool {
    let before = text[..byte_offset].chars().next_back();
    let after = text[byte_offset..].chars().next();
    let ends_with_open = before.is_some_and(is_line_end_prohibited);
    let starts_with_close = after.is_some_and(is_line_head_prohibited);
    let between_inseparable = matches!(
        (before, after),
        (Some(left), Some(right)) if left == right && is_inseparable(left)
    );
    ends_with_open || starts_with_close || between_inseparable
}

/// Returns the segmenter to pass to [`break_paragraph`].
pub(crate) fn line_segmenter() -> LineSegmenterBorrowed<'static> {
    let mut options = LineBreakOptions::default();
    options.strictness = Some(LineBreakStrictness::Strict);
    LineSegmenter::new_for_non_complex_scripts(options)
}

fn follows_japanese(text: &str, byte_offset: usize) -> bool {
    text[..byte_offset]
        .chars()
        .next_back()
        .is_some_and(is_japanese_width)
}

fn is_japanese_quote_break(text: &str, byte_offset: usize) -> bool {
    let before = text[..byte_offset].chars().next_back();
    let after = text[byte_offset..].chars().next();
    let opens = after == Some('\u{201C}') && before.is_some_and(is_japanese_width);
    let closes = before == Some('\u{201D}') && after.is_some_and(is_japanese_width);
    opens || closes
}

/// Returns the breaks that Japanese text allows in addition to UAX #14, which
/// does not break before an ellipsis or treat curly quotes as brackets.
fn japanese_breaks(text: &str) -> Vec<usize> {
    let grapheme_boundaries: Vec<usize> =
        GraphemeClusterSegmenter::new().segment_str(text).collect();
    let mut offsets = Vec::new();
    for (offset, character) in text.char_indices() {
        let break_offset = match character {
            '\u{201C}' => offset,
            '\u{201D}' => offset + character.len_utf8(),
            _ if is_ellipsis(character) => offset,
            _ => continue,
        };
        if grapheme_boundaries.binary_search(&break_offset).is_err() {
            continue;
        }
        if is_japanese_quote_break(text, break_offset)
            || (is_ellipsis(character) && follows_japanese(text, break_offset))
        {
            offsets.push(break_offset);
        }
    }
    offsets
}

/// The number of characters up to which a Western word is not divided.
const UNDIVIDED_WESTERN: usize = 12;

/// Marks after which a long Western word may be divided.
const WESTERN_DIVIDERS: &str = "_/.-:?&=@#";

/// The number of equal marks from which a run of them may be divided.
const DIVISIBLE_MARKS: usize = 4;

/// Returns whether a run of Western characters without spaces may be divided
/// before `index`.
fn divides_western(run: &[char], index: usize) -> bool {
    if run.len() <= UNDIVIDED_WESTERN || !WESTERN_DIVIDERS.contains(run[index - 1]) {
        return false;
    }
    let letters = |characters: &mut dyn Iterator<Item = &char>| {
        characters
            .take_while(|character| character.is_alphanumeric())
            .count()
    };
    let before = letters(&mut run[..index - 1].iter().rev());
    let after = letters(&mut run[index..].iter());
    let in_number = before > 0 && run[index - 2].is_ascii_digit() && run[index].is_ascii_digit();
    match run[index - 1] {
        '-' => before >= 3 && after >= 3,
        '.' | ':' if in_number => false,
        _ => before >= 1 && after >= 1 && index > 3 && run.len() - index >= 2,
    }
}

/// Returns whether a line may break at each byte offset inside a Western word
/// or a run of equal dashes or ellipses.
///
/// Long Western words break after marks such as slashes, and long runs of
/// dashes or ellipses break between pairs.
fn run_breaks(text: &str) -> HashMap<usize, bool> {
    let characters: Vec<(usize, char, bool)> = text
        .char_indices()
        .map(|(offset, character)| (offset, character, is_western(character)))
        .collect();
    let mut breaks = HashMap::new();
    let same_run = |left: &(usize, char, bool), right: &(usize, char, bool)| {
        (left.2 && right.2)
            || (left.1 == right.1 && (is_ellipsis(left.1) || is_dash_character(left.1)))
    };
    for run in characters.chunk_by(same_run) {
        if run.len() == 1 {
            continue;
        }
        let marks: Vec<char> = run.iter().map(|&(_, character, _)| character).collect();
        for (index, &(offset, _, western)) in run.iter().enumerate().skip(1) {
            let allowed = if western {
                divides_western(&marks, index)
            } else {
                marks.len() >= DIVISIBLE_MARKS && index % 2 == 0 && marks.len() - index >= 2
            };
            breaks.insert(offset, allowed);
        }
    }
    breaks
}

/// How strongly the rules oppose a break, in the order in which to use the breaks.
#[derive(Clone, Copy, PartialEq, Eq)]
enum BreakRank {
    /// The rules allow the break.
    Rule,
    /// The break divides a word or the base of a ruby, but keeps the characters that may
    /// not start or end a line in their places.
    Permissible,
    /// The break puts a character where the rules forbid it, or divides a dash.
    Forbidden,
    /// The break divides a character.
    Never,
}

/// Returns the rank of the break before each cluster and of the one after the last.
fn break_ranks(text: &str, clusters: &[Cluster], rule_breaks: &[usize]) -> Vec<BreakRank> {
    let grapheme_breaks: Vec<usize> = GraphemeClusterSegmenter::new().segment_str(text).collect();
    let run_breaks = run_breaks(text);
    let mut ranks: Vec<BreakRank> = clusters
        .iter()
        .enumerate()
        .map(|(index, cluster)| {
            let Some(previous) = index.checked_sub(1).map(|index| &clusters[index]) else {
                return BreakRank::Rule;
            };
            let offset = cluster.start;
            let in_ruby_base = cluster.ruby.is_some() && cluster.ruby == previous.ruby;
            let in_full_width_word = previous.class == CharacterClass::FullWidthWestern
                && cluster.class == CharacterClass::FullWidthWestern;
            let in_dash = previous.kind == ClusterKind::Dash && cluster.kind == ClusterKind::Dash;
            let run_break = run_breaks.get(&offset).copied();
            if grapheme_breaks.binary_search(&offset).is_err() {
                BreakRank::Never
            } else if run_break == Some(true) && !in_ruby_base {
                BreakRank::Rule
            } else if in_dash || is_forbidden_break(text, offset) {
                BreakRank::Forbidden
            } else if rule_breaks.binary_search(&offset).is_ok()
                && run_break.is_none()
                && !in_ruby_base
                && !in_full_width_word
            {
                BreakRank::Rule
            } else {
                BreakRank::Permissible
            }
        })
        .collect();
    ranks.push(BreakRank::Rule);
    ranks
}

/// Returns the lines from `start` that end at a break of `rank` and fit the measure, from the
/// longest one to the first that does not have to shrink.
fn fitted_lines(
    paragraph: &ClusteredParagraph,
    ranks: &[BreakRank],
    rank: BreakRank,
    start: usize,
    farthest: usize,
    measure: Measure,
) -> Vec<FittedLine> {
    let mut lines = Vec::new();
    for end in (start + 1..=farthest).rev() {
        if ranks[end] != rank {
            continue;
        }
        let Some(line) = paragraph.fitted_line(start, end, measure) else {
            continue;
        };
        let is_natural = line.is_natural();
        lines.push(line);
        if is_natural {
            break;
        }
    }
    lines
}

/// Returns the shortest of `lines` that fills the measure without growing, or the last one when
/// none does.
fn choose_line(mut lines: Vec<FittedLine>, measure: Measure) -> Option<FittedLine> {
    let shortest = lines.pop()?;
    if shortest.is_loose(measure) {
        lines.pop().or(Some(shortest))
    } else {
        Some(shortest)
    }
}

/// Composes `paragraph`, which has no line end in its text, into lines that fit `measure`.
pub(super) fn break_paragraph(
    style: TextStyle<'_>,
    paragraph: &Paragraph,
    measure: Measure,
    segmenter: LineSegmenterBorrowed<'static>,
) -> ComposedParagraph {
    let text = paragraph.as_str();
    if text.is_empty() {
        return ComposedParagraph {
            lines: vec![TextLine::default()],
            ruby_text: String::new(),
            missing_characters: Vec::new(),
        };
    }
    let clustered = cluster_paragraph(style, paragraph);
    let mut rule_breaks: Vec<usize> = segmenter.segment_str(text).collect();
    rule_breaks.extend(japanese_breaks(text));
    rule_breaks.sort_unstable();
    rule_breaks.dedup();
    let ranks = break_ranks(text, &clustered.clusters, &rule_breaks);

    let mut lines = Vec::new();
    let mut start = 0usize;
    while start < clustered.clusters.len() {
        let farthest = clustered.farthest_end(start, measure);
        let line = [
            BreakRank::Rule,
            BreakRank::Permissible,
            BreakRank::Forbidden,
        ]
        .into_iter()
        .find_map(|rank| {
            let lines = fitted_lines(&clustered, &ranks, rank, start, farthest, measure);
            choose_line(lines, measure)
        })
        .unwrap_or_else(|| {
            let end = (start + 1..ranks.len())
                .find(|&end| ranks[end] != BreakRank::Never)
                .unwrap_or(clustered.clusters.len());
            clustered.unadjusted_line(start, end, measure)
        });
        start = line.end();
        lines.push(line.place(style, &clustered, text, measure));
    }
    ComposedParagraph {
        lines,
        ruby_text: clustered.ruby_text,
        missing_characters: clustered.missing_characters,
    }
}

#[cfg(test)]
mod tests {
    use super::super::character_class::classify;
    use super::super::orientation::GlyphPlacement;
    use super::super::test_support::*;
    use super::*;
    use crate::options::WritingMode;

    #[test]
    fn lines_fit_within_page_width() {
        let font = test_font();
        let text = "あいうえおかきくけこ";
        let page_width = TEST_FONT_SIZE * 3.2;
        let paragraph = Paragraph::from(text);
        let lines = break_paragraph(
            text_style(&font, TEST_FONT_SIZE, WritingMode::HorizontalTb),
            &paragraph,
            Measure::new(page_width, TEST_FONT_SIZE),
            line_segmenter(),
        )
        .lines;
        assert!(
            lines.len() >= 4,
            "expected wrapped lines, got {}",
            lines.len()
        );
        for (index, _) in lines.iter().enumerate() {
            let text_of_line = line_text(text, &lines, index);
            assert!(
                text_of_line.chars().count() <= 3,
                "line exceeds three characters: {text_of_line:?}"
            );
        }
    }

    /// Returns the lines of `text` as the base of a ruby in lines of three characters.
    ///
    /// The rules of UAX #14 do not apply to the breaks in such a text.
    fn lines_of_ruby_base(text: &str) -> Vec<String> {
        let font = test_font();
        let lines = break_paragraph(
            text_style(&font, TEST_FONT_SIZE, WritingMode::HorizontalTb),
            &Paragraph::new().ruby(text, "か"),
            Measure::new(TEST_FONT_SIZE * 3.0, TEST_FONT_SIZE),
            line_segmenter(),
        )
        .lines;
        (0..lines.len())
            .map(|index| line_text(text, &lines, index).to_owned())
            .collect()
    }

    #[test]
    fn line_head_prohibited_characters_never_start_lines() {
        let starts_line = |character: char| {
            let lines = lines_of_ruby_base(&format!("あいう{character}えお"));
            lines.iter().any(|line| line.starts_with(character))
        };
        assert!(starts_line('か'), "other characters start lines");
        // The classes of JLREQ 3.1.7.
        for characters in [
            "」』）］｝〕】〉》〟〙〗｠”’｣",
            "‐－〜～゠",
            "！？‼⁇⁈⁉",
            "・：；･",
            "。．｡",
            "、，､",
            "ヽヾゝゞ々",
            "ー",
            "ぁぃぅぇぉっゃゅょゎゕゖァィゥェォッャュョヮヵヶ",
        ] {
            for character in characters.chars() {
                assert!(!starts_line(character), "a line starts with {character:?}");
            }
        }

        let font = test_font();
        let text = "あいう～えおかきく。さしすせそ」たちつてと！なにぬねのーはひふへほ？まみむめも…やゆよ、らりるれろ』わをん―";
        let paragraph = Paragraph::from(text);
        let lines = break_paragraph(
            text_style(&font, TEST_FONT_SIZE, WritingMode::HorizontalTb),
            &paragraph,
            Measure::new(TEST_FONT_SIZE * 3.2, TEST_FONT_SIZE),
            line_segmenter(),
        )
        .lines;
        assert!(
            lines.len() > 3,
            "expected several lines, got {}",
            lines.len()
        );
        let mut covered = 0usize;
        for (index, line) in lines.iter().enumerate() {
            assert_eq!(line.start_byte, covered);
            let text_of_line = line_text(text, &lines, index);
            if let Some(first) = text_of_line.chars().next() {
                assert!(
                    !is_line_head_prohibited(first),
                    "line starts with prohibited {first:?}: {text_of_line:?}"
                );
            }
            covered = line.start_byte + text_of_line.len();
        }
        assert_eq!(covered, text.len());
    }

    #[test]
    fn brackets_and_punctuation_are_prohibited_at_the_matching_line_edge() {
        use CharacterClass::*;
        let characters = ('\u{21}'..='\u{7E}')
            .chain('\u{2010}'..='\u{2049}')
            .chain('\u{3000}'..='\u{30FF}')
            .chain('\u{FF00}'..='\u{FF9F}');
        for character in characters {
            let class = classify(character, None, None, WritingMode::HorizontalTb);
            match class {
                Closing | Comma | FullStop | MiddleDot | Dividing => {
                    assert!(is_line_head_prohibited(character), "{character}");
                }
                Opening => assert!(is_line_end_prohibited(character), "{character}"),
                _ => {}
            }
        }
    }

    #[test]
    fn line_end_prohibited_characters_never_end_lines() {
        let ends_line = |character: char| {
            let lines = lines_of_ruby_base(&format!("あい{character}うえお"));
            lines.iter().any(|line| line.ends_with(character))
        };
        assert!(ends_line('か'), "other characters end lines");
        // The class of JLREQ 3.1.8.
        for character in "「『（［｛〔【〈《〝〘〖｟“‘｢".chars() {
            assert!(!ends_line(character), "a line ends with {character:?}");
        }

        let font = test_font();
        let text = "あいう「えおかきく『さしすせそ（たちつてと〔なにぬねの【はひふへほ〈まみむめも《やゆよらりるれろ」";
        let paragraph = Paragraph::from(text);
        let lines = break_paragraph(
            text_style(&font, TEST_FONT_SIZE, WritingMode::HorizontalTb),
            &paragraph,
            Measure::new(TEST_FONT_SIZE * 3.2, TEST_FONT_SIZE),
            line_segmenter(),
        )
        .lines;
        assert!(
            lines.len() > 3,
            "expected several lines, got {}",
            lines.len()
        );
        for index in 0..lines.len() - 1 {
            let text_of_line = line_text(text, &lines, index);
            let last = text_of_line.chars().next_back();
            assert!(
                !last.is_some_and(is_line_end_prohibited),
                "line ends with prohibited {last:?}: {text_of_line:?}"
            );
        }
    }

    #[test]
    fn kinsoku_prohibits_breaks_around_punctuation() {
        assert!(is_line_head_prohibited('。'));
        assert!(is_line_head_prohibited('～'));
        assert!(is_line_head_prohibited('ー'));
        assert!(!is_line_head_prohibited('―'));
        assert!(!is_line_head_prohibited('…'));
        assert!(is_line_end_prohibited('「'));
        assert!(is_forbidden_break("あ。い", 3));
        assert!(is_forbidden_break("あ「い", 6));
        assert!(!is_forbidden_break("あい。", 3));
        for character in "―…‥⋯".chars() {
            let text = format!("あ{character}{character}い");
            let between = "あ".len() + character.len_utf8();
            assert!(
                is_forbidden_break(&text, between),
                "break between consecutive {character:?} must be forbidden"
            );
        }
    }

    #[test]
    fn empty_paragraph_produces_one_empty_line() {
        let font = test_font();
        let empty = Paragraph::from("");
        let lines = break_paragraph(
            text_style(&font, TEST_FONT_SIZE, WritingMode::HorizontalTb),
            &empty,
            Measure::new(100.0, TEST_FONT_SIZE),
            line_segmenter(),
        )
        .lines;
        assert_eq!(lines.len(), 1);
        assert_eq!(lines[0].start_byte, 0);
        assert!(lines[0].glyphs.is_empty());

        let result = layout_paragraphs(
            &font,
            &["あ", "", "い"],
            TEST_FONT_SIZE * 3.2,
            TEST_LINE_HEIGHT,
        );
        assert_eq!(result.len(), 3);
        let empty_page = &result[1];
        assert_eq!((empty_page.start.block, empty_page.start.offset), (1, 0));
        assert!(empty_page.body.upright.is_empty());
    }

    #[test]
    fn inseparable_runs_wrap_within_page_width_and_cover_text() {
        let font = test_font();
        let page_width = TEST_FONT_SIZE * 2.5;
        for text in [
            "あ――――――――",
            "あ…………………",
            "わーーーーーーーー",
            "う。」』）！？",
        ] {
            let paragraph = Paragraph::from(text);
            let lines = break_paragraph(
                text_style(&font, TEST_FONT_SIZE, WritingMode::HorizontalTb),
                &paragraph,
                Measure::new(page_width, TEST_FONT_SIZE),
                line_segmenter(),
            )
            .lines;
            let mut covered = 0usize;
            for (index, line) in lines.iter().enumerate() {
                assert_eq!(
                    line.start_byte, covered,
                    "lines must cover {text:?} in order"
                );
                let text_of_line = line_text(text, &lines, index);
                let line_width = line
                    .glyphs
                    .iter()
                    .filter_map(|glyph| match glyph.placement {
                        GlyphPlacement::Upright { x, .. } => {
                            Some(x + glyph_ink(&font, glyph.glyph_id, TEST_FONT_SIZE)[2])
                        }
                        GlyphPlacement::Sideways { .. } => None,
                    })
                    .fold(0.0, f32::max);
                assert!(
                    line_width <= page_width + 0.01,
                    "line {text_of_line:?} of {text:?} has width {line_width}, page width is {page_width}"
                );
                covered = line.start_byte + text_of_line.len();
            }
            assert_eq!(covered, text.len(), "lines must cover all of {text:?}");
        }
    }

    #[test]
    fn ruby_base_characters_stay_on_one_line() {
        let font = test_font();
        let paragraph = Paragraph::new().text("あい").ruby("漢字", "か").text("う");
        let result = layout_runs(
            &font,
            paragraph,
            horizontal_options(TEST_FONT_SIZE * 3.0, TEST_LINE_HEIGHT),
        );
        assert_eq!(
            page_starts(&result),
            vec![(0, 0), (0, "あい".len())],
            "ruby base characters must stay on one line"
        );
        assert!(result[0].ruby.upright.is_empty());
        assert_eq!(result[1].ruby.upright.len(), 1);
    }

    #[test]
    fn a_character_divided_by_runs_stays_on_one_line() {
        let font = test_font();
        for mode in [WritingMode::HorizontalTb, WritingMode::VerticalRl] {
            let paragraph = Paragraph::new().text("あか").emphasis("\u{FF9E}い");
            let lines = break_paragraph(
                text_style(&font, TEST_FONT_SIZE, mode),
                &paragraph,
                Measure::new(TEST_FONT_SIZE, TEST_FONT_SIZE),
                line_segmenter(),
            )
            .lines;
            let starts: Vec<usize> = lines.iter().map(|line| line.start_byte).collect();
            assert_eq!(starts, [0, "あ".len(), "あか\u{FF9E}".len()]);
        }
    }

    #[test]
    fn ruby_run_boundaries_follow_kinsoku_rules() {
        let font = test_font();
        let paragraph = Paragraph::new().ruby("あい", "か").text("。い");
        let result = layout_runs(
            &font,
            paragraph,
            horizontal_options(TEST_FONT_SIZE * 3.0, TEST_LINE_HEIGHT),
        );
        assert_eq!(
            page_starts(&result),
            vec![(0, 0), (0, "あい。".len())],
            "a line must not end before a head-prohibited character at a run boundary"
        );
        assert_eq!(result[0].ruby.upright.len(), 1);
        assert!(result[1].ruby.upright.is_empty());
    }

    #[test]
    fn long_ruby_base_wraps_at_grapheme_boundaries() {
        let font = test_font();
        let result = layout_runs(
            &font,
            Paragraph::new().ruby("あ「いうえ", "かき"),
            horizontal_options(TEST_FONT_SIZE * 2.0, TEST_LINE_HEIGHT),
        );
        assert_eq!(
            page_starts(&result),
            vec![(0, 0), (0, "あ".len()), (0, "あ「い".len())]
        );
        let body_counts = result
            .iter()
            .map(|page| page.body.upright.len())
            .collect::<Vec<_>>();
        assert_eq!(body_counts, vec![1, 2, 2]);
        assert_eq!(result[0].ruby.upright.len(), "かき".chars().count());
        assert!(result[1].ruby.upright.is_empty());
        assert!(result[2].ruby.upright.is_empty());
    }

    #[test]
    fn curly_quotes_allow_breaks_in_japanese_context() {
        let text = "あ、“い”う";
        let opening = text.find('“').expect("opening quote");
        let closing_break = text.find('”').expect("closing quote") + '”'.len_utf8();
        assert_eq!(japanese_breaks(text), vec![opening, closing_break]);
        assert!(japanese_breaks("said “hello” to").is_empty());

        let font = test_font();
        let result = layout_runs(
            &font,
            Paragraph::from(text),
            horizontal_options(TEST_FONT_SIZE * 3.0, TEST_LINE_HEIGHT),
        );
        assert_eq!(
            page_starts(&result),
            vec![(0, 0), (0, opening), (0, closing_break)],
            "a line must break around quotes in Japanese context"
        );
    }

    #[test]
    fn quote_breaks_stay_on_grapheme_boundaries() {
        let text = "あ、“い”\u{3099}う";
        let opening = text.find('“').expect("opening quote");
        assert_eq!(japanese_breaks(text), vec![opening]);
    }

    fn allowed_run_breaks(text: &str) -> Vec<&str> {
        let mut offsets: Vec<usize> = run_breaks(text)
            .into_iter()
            .filter_map(|(offset, allowed)| allowed.then_some(offset))
            .collect();
        offsets.sort_unstable();
        offsets.iter().map(|&offset| &text[..offset]).collect()
    }

    #[test]
    fn long_western_words_are_divided_after_marks() {
        assert_eq!(allowed_run_breaks("Lighthouse_01"), ["Lighthouse_"]);
        assert_eq!(
            allowed_run_breaks("settings/network/advanced.json"),
            [
                "settings/",
                "settings/network/",
                "settings/network/advanced."
            ]
        );
        for mark in "_/.-:?&=@#".chars() {
            let word = format!("abcdefg{mark}hijklmn");
            assert_eq!(allowed_run_breaks(&word), [format!("abcdefg{mark}")]);
        }
        for word in [
            "abcdefg+hijklmn",
            "20260102:030405",
            "Wi-Fi",
            "well-known",
            "1,234/9,999",
            "internationalization",
            "3.14159265358979",
            "My_Wi-Fi",
        ] {
            assert!(allowed_run_breaks(word).is_empty(), "{word}");
        }
    }

    #[test]
    fn long_runs_of_marks_are_divided_between_pairs() {
        assert!(allowed_run_breaks("………").is_empty());
        assert_eq!(allowed_run_breaks("…………"), ["……"]);
        assert_eq!(allowed_run_breaks("―――――"), ["――"]);
        assert_eq!(allowed_run_breaks("………………"), ["……", "…………"]);
    }

    fn assert_candidates_on_grapheme_boundaries(text: &str) {
        let grapheme_boundaries: Vec<usize> =
            GraphemeClusterSegmenter::new().segment_str(text).collect();
        for offset in line_segmenter().segment_str(text) {
            assert!(
                grapheme_boundaries.binary_search(&offset).is_ok(),
                "line break offset {offset} of {text:?} is not a grapheme boundary"
            );
        }
        for offset in japanese_breaks(text) {
            assert!(
                grapheme_boundaries.binary_search(&offset).is_ok(),
                "quote break offset {offset} of {text:?} is not a grapheme boundary"
            );
        }
    }

    fn sample_paragraph_texts() -> Vec<String> {
        let json: serde_json::Value =
            serde_json::from_str(include_str!("../../../../fixtures/sample-document.json"))
                .expect("the sample is JSON");
        json["blocks"]
            .as_array()
            .expect("blocks must be an array")
            .iter()
            .map(|block| {
                assert_eq!(block["type"], "paragraph");
                block["runs"]
                    .as_array()
                    .expect("paragraph runs must be an array")
                    .iter()
                    .map(|run| run["text"].as_str().expect("run text must be a string"))
                    .collect()
            })
            .collect()
    }

    #[test]
    fn sample_document_breaks_fall_on_grapheme_boundaries() {
        for text in sample_paragraph_texts() {
            assert_candidates_on_grapheme_boundaries(&text);
        }
    }

    #[test]
    fn unicode_cluster_breaks_fall_on_grapheme_boundaries() {
        for text in [
            "か\u{3099}き\u{3099}く\u{3099}け\u{3099}こ\u{3099}あ、“い”\u{3099}う",
            "葛\u{E0100}の葉、\u{908A}\u{E0101}が揺れる。",
            "👨\u{200D}👩\u{200D}👧\u{200D}👦家族と\u{2764}\u{FE0F}\u{200D}\u{1F525}が歩く、“明日”へ。",
        ] {
            assert_candidates_on_grapheme_boundaries(text);
        }
    }
}
