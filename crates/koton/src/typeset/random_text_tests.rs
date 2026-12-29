//! Tests of what holds for every line, on text from a fixed random sequence.

use icu_segmenter::GraphemeClusterSegmenter;

use super::annotation::LineGlyph;
use super::character_class::CharacterClass;
use super::cluster::{ClusteredParagraph, cluster_paragraph};
use super::line::Measure;
use super::line_break::{TextLine, break_paragraph, line_segmenter};
use super::orientation::GlyphPlacement;
use super::test_support::*;
use crate::document::{Decoration, Emphasis, Paragraph};
use crate::drawing::Role;
use crate::font::Font;
use crate::options::WritingMode;

const EM: f32 = 20.0;
const RUBY_EM: f32 = EM / 2.0;
const TOLERANCE: f32 = EM * 0.015;

struct Random(u64);

impl Random {
    fn below(&mut self, limit: usize) -> usize {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        (self.0 >> 33) as usize % limit
    }

    fn pick<'a>(&mut self, items: &[&'a str]) -> &'a str {
        items[self.below(items.len())]
    }
}

const LETTERS: &[&str] = &[
    "あ",
    "い",
    "ん",
    "っ",
    "ー",
    "カ",
    "山",
    "光",
    "漢",
    "𠮷",
    "葛\u{E0100}",
    "か\u{3099}",
];
const MARKS: &[&str] = &[
    "、", "。", "，", "「", "」", "（", "）", "『", "』", "・", "！", "？", "…", "……", "――", "—",
    "━", "　", " ", "〜", "“", "”", "］", "‼",
];
const WESTERN: &[&str] = &[
    "a",
    "Wi-Fi",
    "12",
    "3",
    "2026",
    "!?",
    "~",
    "/",
    "\"",
    "settings/network_advanced.json",
    "Ａ",
    "１２",
    "ﬁnd",
    "(",
    ")",
    "é",
];

struct TestRun {
    text: String,
    ruby: String,
    emphasis: bool,
}

fn random_runs(random: &mut Random) -> Vec<TestRun> {
    (0..=random.below(14))
        .map(|_| {
            let has_ruby = random.below(3) == 0;
            let length = 1 + random.below(if has_ruby { 3 } else { 6 });
            let text = (0..length)
                .map(|_| match random.below(10) {
                    0..=5 => random.pick(LETTERS),
                    6..=8 => random.pick(MARKS),
                    _ => random.pick(WESTERN),
                })
                .collect();
            let ruby_length = if has_ruby { 1 + random.below(5) } else { 0 };
            TestRun {
                text,
                ruby: "かきくけこ".chars().take(ruby_length).collect(),
                emphasis: random.below(6) == 0,
            }
        })
        .collect()
}

fn paragraph(runs: &[TestRun]) -> Paragraph {
    runs.iter().fold(Paragraph::new(), |paragraph, run| {
        let mut decoration = Decoration::new();
        if !run.ruby.is_empty() {
            decoration = decoration.with_ruby(&run.ruby);
        }
        if run.emphasis {
            decoration = decoration.with_emphasis(Emphasis::Standard);
        }
        paragraph.decorated(&run.text, decoration)
    })
}

/// Returns the start of the em box of `glyph` along the line.
fn start(font: &Font, glyph: &LineGlyph, em: f32, mode: WritingMode) -> f32 {
    match (glyph.placement, mode) {
        (GlyphPlacement::Upright { x, .. }, WritingMode::HorizontalTb) => x,
        (GlyphPlacement::Upright { y, .. }, WritingMode::VerticalRl) => y - font.column_ascent(em),
        (GlyphPlacement::Sideways { y, .. }, _) => y,
    }
}

/// Returns the end of the ink of `glyph` along the line.
fn ink_end(font: &Font, glyph: &LineGlyph, mode: WritingMode) -> Option<f32> {
    let (_, end) = font
        .horizontal_ink(glyph.glyph_id, EM)
        .filter(|(start, end)| end > start)?;
    Some(match (glyph.placement, mode) {
        (GlyphPlacement::Upright { x, .. }, WritingMode::HorizontalTb) => x + end,
        (GlyphPlacement::Upright { y, .. }, WritingMode::VerticalRl) => {
            y + glyph_ink(font, glyph.glyph_id, EM)[3]
        }
        (GlyphPlacement::Sideways { y, .. }, _) => y + end,
    })
}

/// Checks that the rubies of `runs` are drawn in order, inside the measure of
/// `length`, and apart from each other.
fn check_rubies(
    font: &Font,
    runs: &[TestRun],
    lines: &[TextLine],
    length: f32,
    mode: WritingMode,
    context: &str,
) {
    let is_ruby = |glyph: &&LineGlyph| glyph.role == Role::Ruby;
    let mut line_starts = lines.iter().map(|line| {
        line.glyphs
            .iter()
            .filter(is_ruby)
            .map(|glyph| start(font, glyph, RUBY_EM, mode))
            .collect::<Vec<f32>>()
    });
    let mut starts = line_starts.next().expect("a paragraph has a line");
    let mut previous: Option<(usize, f32, bool)> = None;
    let with_ruby = runs.iter().enumerate();
    for (index, run) in with_ruby.filter(|(_, run)| !run.ruby.is_empty()) {
        while starts.is_empty() {
            starts = line_starts
                .next()
                .unwrap_or_else(|| panic!("{context}: ruby is missing"));
            previous = None;
        }
        let count = run.ruby.chars().count();
        assert!(starts.len() >= count, "{context}: ruby is divided");
        let ruby: Vec<f32> = starts.drain(..count).collect();
        for pair in ruby.windows(2) {
            let step = pair[1] - pair[0];
            assert!((step - ruby[1] + ruby[0]).abs() < TOLERANCE, "{context}");
            assert!(
                (RUBY_EM - TOLERANCE..3.0 * RUBY_EM + TOLERANCE).contains(&step),
                "{context}: ruby characters are {step} apart"
            );
        }
        let (first, end) = (ruby[0], ruby[count - 1] + RUBY_EM);
        assert!(
            first >= -TOLERANCE && end <= length + TOLERANCE,
            "{context}: ruby from {first} to {end} leaves the line"
        );
        // Marks and Western letters are narrower than one em, so that their
        // ruby may be long without counting as such here.
        let base = match run.text.trim_start() {
            "" => run.text.as_str(),
            letters => letters,
        };
        let characters = GraphemeClusterSegmenter::new().segment_str(base).count() - 1;
        let long = count > 2 * characters;
        if let Some((previous_index, previous_end, previous_long)) = previous {
            let letters = run.text.trim_start();
            let indented = !letters.is_empty() && letters != run.text;
            let adjacent = index == previous_index + 1 && !indented;
            let space = match (long || previous_long, adjacent) {
                (false, _) => 0.0,
                (true, true) => RUBY_EM / 2.0,
                (true, false) => RUBY_EM,
            };
            assert!(
                first >= previous_end + space - TOLERANCE,
                "{context}: ruby starts at {first} after one that ends at {previous_end}"
            );
        }
        previous = Some((index, end, long));
    }
    assert!(
        starts.is_empty() && line_starts.all(|starts| starts.is_empty()),
        "{context}: ruby is repeated"
    );
}

/// Checks that ruby that fits its base leaves the same space at both ends.
///
/// Bases that a line divides or that end with a space or a mark that may hang
/// are left out.
fn check_ruby_ends(
    font: &Font,
    clustered: &ClusteredParagraph,
    lines: &[TextLine],
    mode: WritingMode,
    context: &str,
) {
    let along = |placement: GlyphPlacement| match (placement, mode) {
        (GlyphPlacement::Upright { x, .. }, WritingMode::HorizontalTb) => x,
        (GlyphPlacement::Upright { y, .. } | GlyphPlacement::Sideways { y, .. }, _) => y,
    };
    let glyphs = || {
        let numbered = lines.iter().enumerate();
        numbered.flat_map(|(line, range)| range.glyphs.iter().map(move |glyph| (line, glyph)))
    };
    let body: Vec<_> = glyphs()
        .filter(|(_, glyph)| glyph.role == Role::Body)
        .collect();
    let cluster_start = |index: usize| {
        let glyph = clustered.clusters[index].glyphs.start;
        let (line, placed) = body[glyph];
        (
            line,
            along(placed.placement) - along(clustered.glyphs[glyph].placement),
        )
    };
    let mut ruby_starts = glyphs()
        .filter(|(_, glyph)| glyph.role == Role::Ruby)
        .map(|(_, glyph)| start(font, glyph, RUBY_EM, mode));
    for ruby in &clustered.rubies {
        let starts: Vec<f32> = ruby_starts.by_ref().take(ruby.glyphs.len()).collect();
        let last = &clustered.clusters[ruby.end - 1];
        let (first_line, base_start) = cluster_start(ruby.first);
        let (last_line, last_start) = cluster_start(ruby.end - 1);
        let base_end = last_start + last.extent;
        if first_line != last_line
            || last.class.is_space()
            || matches!(last.class, CharacterClass::Comma | CharacterClass::FullStop)
            || ruby.extent > base_end - base_start
        {
            continue;
        }
        let before = starts[0] - base_start;
        let after = base_end - starts[starts.len() - 1] - RUBY_EM;
        assert!(
            (before - after).abs() < TOLERANCE,
            "{context}: ruby leaves {before} before it and {after} after it"
        );
    }
}

fn check(font: &Font, runs: &[TestRun], limit: f32, mode: WritingMode) {
    let paragraph = paragraph(runs);
    let text = paragraph.as_str();
    let described: Vec<String> = runs
        .iter()
        .map(|run| match (run.ruby.as_str(), run.emphasis) {
            ("", false) => run.text.clone(),
            ("", true) => format!("*{}*", run.text),
            (ruby, _) => format!("{{{}|{ruby}}}", run.text),
        })
        .collect();
    let context = format!("{} at {limit} {mode:?}", described.concat());
    let lines = break_paragraph(
        text_style(font, EM, mode),
        &paragraph,
        Measure::new(limit, EM),
        line_segmenter(),
    )
    .lines;

    let graphemes: Vec<usize> = GraphemeClusterSegmenter::new().segment_str(text).collect();
    assert_eq!(lines[0].start_byte, 0, "{context}");
    for pair in lines.windows(2) {
        assert!(pair[0].start_byte < pair[1].start_byte, "{context}");
    }
    for line in &lines {
        assert!(
            graphemes.binary_search(&line.start_byte).is_ok(),
            "{context}: a line starts inside a character"
        );
    }

    let clustered = cluster_paragraph(text_style(font, EM, mode), &paragraph);
    let mut expected: Vec<u32> = clustered
        .glyphs
        .iter()
        .map(|glyph| glyph.glyph_id)
        .collect();
    let mut actual: Vec<u32> = lines
        .iter()
        .flat_map(|line| &line.glyphs)
        .filter(|glyph| glyph.role == Role::Body)
        .map(|glyph| glyph.glyph_id)
        .collect();
    // Dashes are drawn with glyphs that depend on the length on each line.
    if clustered.dash.is_none() {
        expected.sort_unstable();
        actual.sort_unstable();
        assert_eq!(actual, expected, "{context}: the glyphs differ");
        check_ruby_ends(font, &clustered, &lines, mode, &context);
    } else {
        assert!(actual.len() >= expected.len(), "{context}: glyphs are lost");
    }

    let length = (limit / EM).floor() * EM;
    for line in &lines {
        for glyph in line.glyphs.iter().filter(|glyph| glyph.role == Role::Body) {
            if let Some(end) = ink_end(font, glyph, mode) {
                assert!(
                    end <= length + EM * 0.42,
                    "{context}: ink reaches {end} beyond {length}"
                );
            }
        }
    }
    check_rubies(font, runs, &lines, length, mode, &context);
}

#[test]
fn every_line_is_complete_and_keeps_its_ruby_apart() {
    let mut random = Random(20);
    let fonts = test_fonts();
    for _ in 0..600 {
        let runs = random_runs(&mut random);
        let limit = EM * (3 + random.below(12)) as f32 + random.below(20) as f32;
        let font = &fonts[usize::from(random.below(4) == 0)];
        for mode in [WritingMode::HorizontalTb, WritingMode::VerticalRl] {
            check(font, &runs, limit, mode);
        }
    }
}

#[test]
fn spaces_between_bases_do_not_bring_rubies_together() {
    let run = |text: &str, ruby: &str| TestRun {
        text: text.to_owned(),
        ruby: ruby.to_owned(),
        emphasis: false,
    };
    let runs = [
        run("山 ", ""),
        run("光", "ひかり"),
        run("魔", "ちから"),
        run("山", ""),
    ];
    for font in test_fonts() {
        for ems in 3..12 {
            for mode in [WritingMode::HorizontalTb, WritingMode::VerticalRl] {
                check(&font, &runs, EM * ems as f32, mode);
            }
        }
    }
}
