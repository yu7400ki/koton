//! Tests of what holds for every line, on text from a fixed random sequence.

use icu_segmenter::GraphemeClusterSegmenter;

use super::annotation::LineGlyph;
use super::character_class::CharacterClass;
use super::cluster::{ClusteredParagraph, cluster_paragraph};
use super::line::{Justification, Measure};
use super::line_break::{TextLine, break_paragraph, line_segmenter};
use super::orientation::GlyphPlacement;
use super::ruby::Ruby;
use super::spacing::Gap;
use super::test_support::*;
use crate::document::{Decoration, Emphasis, Paragraph, Underline};
use crate::drawing::Role;
use crate::font::Font;
use crate::options::{LineAdjustment, WritingMode};

const EM: f32 = 20.0;
const RUBY_EM: f32 = EM / 2.0;
const TOLERANCE: f32 = EM * 0.015;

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
    /// Whether the run is a part of a word with the one before it, whose decoration it has.
    continues_word: bool,
    emphasis: bool,
    underline: bool,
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
            let ruby_length = if has_ruby { 1 + random.below(6) } else { 0 };
            TestRun {
                text,
                ruby: "かきくけこさ".chars().take(ruby_length).collect(),
                continues_word: false,
                emphasis: random.below(6) == 0,
                underline: random.below(6) == 0,
            }
        })
        .collect()
}

/// Returns runs some of which are words of several parts with rubies.
fn random_words(random: &mut Random) -> Vec<TestRun> {
    let mut runs: Vec<TestRun> = Vec::new();
    for mut run in random_runs(random) {
        if let Some(previous) = runs.last()
            && random.below(2) == 0
        {
            run.continues_word = true;
            run.emphasis = previous.emphasis;
            run.underline = previous.underline;
        }
        runs.push(run);
    }
    runs
}

fn paragraph(runs: &[TestRun]) -> Paragraph {
    let words = runs.chunk_by(|_, next| next.continues_word);
    words.fold(Paragraph::new(), |paragraph, word| {
        let run = &word[0];
        let text: String = word.iter().map(|run| run.text.as_str()).collect();
        let parts = word
            .iter()
            .map(|run| (run.text.as_str(), run.ruby.as_str()));
        let mut decoration = Decoration::new().with_ruby_parts(parts);
        if run.emphasis {
            decoration = decoration.with_emphasis(Emphasis::Standard);
        }
        if run.underline {
            decoration = decoration.with_underline(Underline::Solid);
        }
        paragraph.decorated(&text, decoration)
    })
}

/// Returns the start of the em box of `glyph` along the line.
fn start(font: &Font, glyph: &LineGlyph, em: f32, mode: WritingMode) -> f32 {
    match (glyph.placement, mode) {
        (GlyphPlacement::Upright { x, .. }, WritingMode::HorizontalTb) => x,
        (GlyphPlacement::Upright { y, .. }, WritingMode::VerticalRl) => {
            y - font.character_ascent(em)
        }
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
                step >= RUBY_EM - TOLERANCE,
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
            let in_word = runs[previous_index + 1..=index]
                .iter()
                .all(|run| run.continues_word);
            let space = match (!in_word && (long || previous_long), adjacent) {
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

/// Checks that the clusters of the base of `ruby` stand apart by the same length, which is a
/// quarter of an em at most.
fn check_base(
    clustered: &ClusteredParagraph,
    ruby: &Ruby,
    start: impl Fn(usize) -> f32,
    context: &str,
) {
    let clusters = &clustered.clusters[ruby.first..ruby.end];
    let spaces: Vec<f32> = (ruby.first + 1..ruby.end)
        .map(|index| {
            let end = start(index - 1) + clustered.clusters[index - 1].extent;
            start(index) - end - clustered.gaps[index].natural
        })
        .collect();
    let limit = if clusters
        .iter()
        .all(|cluster| cluster.class.can_stand_apart())
    {
        EM / 4.0
    } else {
        0.0
    };
    for space in &spaces {
        assert!(
            (space - spaces[0]).abs() < TOLERANCE
                && (-TOLERANCE..=limit + TOLERANCE).contains(space),
            "{context}: the characters of a base are {spaces:?} apart"
        );
    }
}

/// Checks that ruby that fits its base leaves the same space at both ends, which is half of the
/// one between its characters or one ruby character at most.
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
    // Whether the cluster at `index` belongs to the word of `ruby`, whose rubies cover it.
    let is_in_word = |ruby: &Ruby, index: usize| {
        let word = ruby.word.map(|word| &clustered.words[word]);
        word.is_some_and(|word| word.contains(&index))
    };
    // Whether the cluster at `index` has something where the ruby would cover it.
    let is_annotated = |ruby: &Ruby, index: usize| {
        let (cluster, base) = (&clustered.clusters[index], &clustered.clusters[ruby.first]);
        let is_vertical = mode == WritingMode::VerticalRl;
        let is_beside_line = is_vertical && cluster.has_underline && !base.has_underline;
        cluster.emphasis.is_some() || clustered.is_ruby_base(index) || is_beside_line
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
        if first_line == last_line {
            check_base(clustered, ruby, |index| cluster_start(index).1, context);
            // Ruby can cover all of the spaces at the end of a line.
            let mut following = ruby.end..clustered.clusters.len();
            let next_visible = following.find(|&index| !clustered.is_blank(index));
            if next_visible.is_some_and(|index| cluster_start(index).0 == last_line) {
                let (line, start) = cluster_start(ruby.end);
                let neighbor = &clustered.clusters[ruby.end];
                let covered = starts[starts.len() - 1] + RUBY_EM - start;
                let limit = if is_in_word(ruby, ruby.end) {
                    RUBY_EM
                } else if is_annotated(ruby, ruby.end) {
                    0.0
                } else {
                    neighbor.class.ruby_overhang(false) * EM
                };
                assert!(
                    line != last_line || covered <= limit + TOLERANCE,
                    "{context}: ruby covers {covered} of the character after its base"
                );
            }
            if ruby.first > 0 {
                let (line, start) = cluster_start(ruby.first - 1);
                let neighbor = &clustered.clusters[ruby.first - 1];
                let covered = start + neighbor.extent - starts[0];
                let limit = if is_in_word(ruby, ruby.first - 1) {
                    RUBY_EM
                } else if is_annotated(ruby, ruby.first - 1) {
                    0.0
                } else {
                    neighbor.class.ruby_overhang(true) * EM
                };
                assert!(
                    line != first_line || covered <= limit + TOLERANCE,
                    "{context}: ruby covers {covered} of the character before its base"
                );
            }
        }
        // A ruby that is longer than the part of its base on its line moves the others of its word.
        let word = clustered.rubies.iter();
        let mut word = word.filter(|other| ruby.word.is_some() && other.word == ruby.word);
        let is_moved = word.any(|other| {
            let (line, start) = cluster_start(other.first);
            let (end_line, last_start) = cluster_start(other.end - 1);
            let base = last_start + clustered.clusters[other.end - 1].extent - start;
            line != end_line || other.extent > base - TOLERANCE
        });
        if first_line != last_line
            || is_moved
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
        if starts.len() > 1 {
            // The ratio of JLREQ 3.3.6.
            let half = (base_end - base_start - ruby.extent) / (2 * starts.len()) as f32;
            let expected = half.min(RUBY_EM);
            assert!(
                (before - expected).abs() < TOLERANCE,
                "{context}: ruby leaves {before} before it instead of {expected}"
            );
        }
    }
}

fn check(font: &Font, runs: &[TestRun], limit: f32, mode: WritingMode) {
    let paragraph = paragraph(runs);
    let text = paragraph.as_str();
    let described: Vec<String> = runs
        .iter()
        .map(|run| {
            let line = if run.underline { "_" } else { "" };
            let described = match (run.ruby.as_str(), run.emphasis) {
                ("", false) => format!("{line}{}{line}", run.text),
                ("", true) => format!("{line}*{}*{line}", run.text),
                (ruby, _) => format!("{line}{{{}|{ruby}}}{line}", run.text),
            };
            if run.continues_word {
                format!("+{described}")
            } else {
                described
            }
        })
        .collect();
    let context = format!("{} at {limit} {mode:?}", described.concat());
    let lines = break_paragraph(
        text_style(font, EM, mode),
        &paragraph,
        justified(Measure::new(limit, EM)),
        line_segmenter(),
        &[],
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
    if clustered.dashes.is_empty() {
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

/// Checks that no space takes a change of a stage while another can still take one of an earlier
/// stage.
fn check_stages<const STAGES: usize>(
    changes: impl Iterator<Item = (f32, [f32; STAGES])> + Clone,
    context: &str,
) {
    let until = |stages: [f32; STAGES], end: usize| stages[..end].iter().sum::<f32>();
    let is_in_stage = |end: &usize| {
        let mut changes = changes.clone();
        changes.any(|(change, stages)| change > until(stages, *end) + TOLERANCE)
    };
    let last = (1..STAGES).rev().find(is_in_stage).unwrap_or(0);
    for (change, stages) in changes {
        assert!(
            change > until(stages, last) - TOLERANCE,
            "{context}: a space changes by {change} before stage {last} of {stages:?}"
        );
    }
}

/// Checks the changes of the spaces of `lines`, which have no ruby, and the places where the lines
/// end.
fn check_spaces(
    clustered: &ClusteredParagraph,
    lines: &[TextLine],
    measure: Measure,
    justification: Option<Justification>,
    text: &str,
) {
    let clusters = &clustered.clusters;
    let index_of = |byte: usize| clusters.partition_point(|cluster| cluster.start < byte);
    for (number, line) in lines.iter().enumerate() {
        let context = format!("{text:?} at {measure:?} {justification:?}, line {number}");
        let start = index_of(line.start_byte);
        let next = lines.get(number + 1);
        let end = next.map_or(clusters.len(), |next| index_of(next.start_byte));
        let is_blank = |index: &usize| clusters[*index].class.is_space();
        let indent = (start..end).take_while(is_blank).count();
        let trailing = (start..end).rev().take_while(is_blank).count();
        let visible_end = if indent == end - start {
            end
        } else {
            end - trailing
        };
        let position = |index: usize| {
            let mut characters = line.characters.iter();
            let character =
                characters.find(|character| character.start_byte == clusters[index].start);
            character.expect("a character of the line").start
        };
        let changes: Vec<(f32, &Gap)> = (start + 1..visible_end)
            .map(|index| {
                let before = position(index - 1) + clusters[index - 1].extent;
                let gap = &clustered.gaps[index];
                (position(index) - before - gap.natural, gap)
            })
            .collect();
        let grows = changes.iter().any(|&(change, _)| change > TOLERANCE);
        let shrinks = changes.iter().any(|&(change, _)| change < -TOLERANCE);
        assert!(!grows || !shrinks, "{context}: {changes:?}");
        for (index, &(change, gap)) in changes.iter().enumerate() {
            let limits = if index < indent {
                (0.0, 0.0)
            } else {
                (
                    gap.shrink.iter().sum::<f32>(),
                    gap.stretch.iter().sum::<f32>(),
                )
            };
            assert!(
                (-limits.0 - TOLERANCE..=limits.1 + TOLERANCE).contains(&change),
                "{context}: a space changes by {change}"
            );
        }

        let inner = changes.iter().skip(indent);
        if grows {
            check_stages(inner.map(|&(change, gap)| (change, gap.stretch)), &context);
        } else if shrinks {
            check_stages(inner.map(|&(change, gap)| (-change, gap.shrink)), &context);
        }

        let last = &clusters[visible_end - 1];
        let line_end = position(visible_end - 1) + last.extent;
        let end_space = last.spacing().line_end_space() * EM;
        let is_mark = matches!(last.class, CharacterClass::Comma | CharacterClass::FullStop);
        let holds = |place: f32| place < measure.length + TOLERANCE;
        let hangs = justification.is_some_and(|justification| justification.hangs)
            && is_mark
            && !holds(line_end)
            && holds(line_end - last.extent);
        // The end of what is inside the measure.
        let inner_end = if hangs {
            line_end - last.extent
        } else {
            line_end
        };
        if !holds(inner_end) {
            let characters = &text[clusters[start].start..clusters[visible_end - 1].end];
            let count = GraphemeClusterSegmenter::new()
                .segment_str(characters)
                .count()
                - 1;
            assert_eq!(count, 1, "{context}: {characters:?} is outside the measure");
            continue;
        }
        if justification.is_none() {
            assert!(!grows && !shrinks, "{context}: {changes:?}");
            continue;
        }
        let ends_at = |place: f32| (place - measure.length).abs() < TOLERANCE;
        let is_full = ends_at(inner_end) || (!hangs && ends_at(line_end + end_space));
        if is_full || next.is_none() {
            continue;
        }
        // A short line has its natural spaces, because they cannot grow enough.
        assert!(!grows && !shrinks, "{context}: {changes:?}");
        let room: f32 = changes
            .iter()
            .skip(indent)
            .flat_map(|(_, gap)| gap.stretch)
            .sum();
        assert!(
            holds(inner_end + room),
            "{context}: a line ends at {inner_end} although its spaces can grow"
        );
    }
}

#[test]
fn spaces_change_within_their_limits_to_reach_the_line_end() {
    let mut random = Random(41);
    let fonts = test_fonts();
    for _ in 0..1500 {
        let mut runs = random_runs(&mut random);
        for run in &mut runs {
            run.ruby.clear();
        }
        let characters = 1 + random.below(24);
        let measure = Measure::of_characters(characters as u32, EM);
        let font = &fonts[random.below(2)];
        let paragraph = paragraph(&runs);
        for mode in [WritingMode::HorizontalTb, WritingMode::VerticalRl] {
            let mut style = text_style(font, EM, mode);
            let mut clustered = cluster_paragraph(style, &paragraph);
            if clustered.longest_ligature > measure.length {
                // The lines do not have ligatures either.
                style = style.without_ligatures();
                clustered = cluster_paragraph(style, &paragraph);
            }
            let hangs = random.below(2) == 0;
            let adjustments = [LineAdjustment::LeastChange, LineAdjustment::ShrinkFirst];
            let justifications =
                adjustments.map(|adjustment| Some(Justification { adjustment, hangs }));
            for justification in justifications.into_iter().chain([None]) {
                let composed = break_paragraph(
                    style,
                    &paragraph,
                    line_format(measure, justification),
                    line_segmenter(),
                    &[],
                );
                let text = paragraph.as_str();
                check_spaces(&clustered, &composed.lines, measure, justification, text);
            }
        }
    }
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
fn the_rubies_of_a_word_stay_in_order_beside_their_parts() {
    let mut random = Random(23);
    let fonts = test_fonts();
    for _ in 0..800 {
        let runs = random_words(&mut random);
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
        continues_word: false,
        emphasis: false,
        underline: false,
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
