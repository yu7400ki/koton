//! Words whose parts have rubies of their own.

use koton::{
    Decoration, Document, Emphasis, Frame, Layout, Paragraph, ParagraphFormat, Role, TextAlignment,
    Underline, WritingMode,
};

use crate::random::Random;
use crate::support::*;

/// Returns the start of each glyph of `role` along its line in ems, by line.
fn starts(layout: &Layout, role: Role) -> Vec<Vec<f32>> {
    let mut lines = vec![Vec::new(); layout.lines().count()];
    for run in layout.glyph_runs().filter(|run| run.role() == role) {
        for (index, line) in lines.iter_mut().enumerate() {
            let glyphs = run.glyphs_of_line(index);
            let glyphs = run.glyphs().skip(glyphs.start).take(glyphs.len());
            line.extend(glyphs.map(|glyph| {
                let origin = glyph.origin();
                match layout.frame().writing_mode() {
                    WritingMode::HorizontalTb => origin.x / EM,
                    WritingMode::VerticalRl => (origin.y - 0.88 * run.size()) / EM,
                }
            }));
        }
    }
    lines
}

fn word(parts: &[(&str, &str)]) -> Paragraph {
    Paragraph::new().ruby_parts(parts.iter().copied())
}

/// Checks where the characters and the rubies of `paragraph` start on each line of `length`
/// characters, in ems.
fn assert_starts(paragraph: &Paragraph, length: u32, body: &[&[f32]], ruby: &[&[f32]]) {
    for mode in MODES {
        let layout = lay_out([paragraph.clone()], Frame::grid(mode, length, 5));
        for (role, expected) in [(Role::Body, body), (Role::Ruby, ruby)] {
            let actual = starts(&layout, role);
            let is_equal = |(actual, expected): (&Vec<f32>, &&[f32])| {
                let mut pairs = actual.iter().zip(*expected);
                actual.len() == expected.len() && pairs.all(|(&a, &b)| is_near(a, b))
            };
            assert!(
                actual.len() == expected.len() && actual.iter().zip(expected).all(is_equal),
                "{mode:?} {role:?}: {actual:?} instead of {expected:?} for {paragraph:?}"
            );
        }
    }
}

const SHORT_AND_LONG: [(&str, &str); 2] = [("山", "かき"), ("川", "かきか")];
const LONG_AND_LONG: [(&str, &str); 2] = [("山", "かきか"), ("川", "かきか")];

#[test]
fn readings_cover_the_word_and_then_its_neighbors() {
    // The word is long enough for both readings.
    assert_starts(
        &word(&[("山", "かきか"), ("川", "か")]).text("山"),
        10,
        &[&[0.0, 1.0, 2.0]],
        &[&[0.0, 0.5, 1.0, 1.5]],
    );
    // The readings move by the same length from the centers of their characters.
    assert_starts(
        &Paragraph::new()
            .text("か")
            .ruby_parts(SHORT_AND_LONG)
            .text("か"),
        10,
        &[&[0.0, 1.0, 2.0, 3.0]],
        &[&[0.875, 1.375, 1.875, 2.375, 2.875]],
    );
    // Nothing is before the start of a line.
    assert_starts(
        &word(&SHORT_AND_LONG).text("か"),
        10,
        &[&[0.0, 1.0, 2.0]],
        &[&[0.0, 0.5, 1.0, 1.5, 2.0]],
    );
    // A part without a reading takes one character of the reading beside it.
    assert_starts(
        &word(&[("山", "か"), ("か", ""), ("川", "かきか"), ("き", "")]).text("山"),
        10,
        &[&[0.0, 1.0, 2.0, 3.0, 4.0]],
        &[&[0.25, 1.75, 2.25, 2.75]],
    );
}

#[test]
fn a_word_beside_kanji_gets_the_length_that_its_readings_need() {
    let between = |parts| Paragraph::new().text("山").ruby_parts(parts).text("川");
    assert_starts(
        &between(SHORT_AND_LONG),
        10,
        &[&[0.0, 1.0, 2.25, 3.5]],
        &[&[1.0, 1.5, 2.0, 2.5, 3.0]],
    );
    assert_starts(
        &between(LONG_AND_LONG),
        10,
        &[&[0.0, 1.25, 2.75, 4.0]],
        &[&[1.0, 1.5, 2.0, 2.5, 3.0, 3.5]],
    );
    // At the start of a line, all of the length is after the character.
    assert_starts(
        &word(&[("山", "かきかき"), ("川", "か")]).text("か"),
        10,
        &[&[0.0, 1.5, 2.5]],
        &[&[0.0, 0.5, 1.0, 1.5, 2.0]],
    );
    // The space inside a part does not grow. Its reading covers half of the next character.
    assert_starts(
        &between([("山川", "かきかきかき"), ("山", "か")]),
        10,
        &[&[0.0, 1.25, 2.25, 3.5, 4.5]],
        &[&[1.0, 1.5, 2.0, 2.5, 3.0, 3.5, 4.0]],
    );
}

#[test]
fn a_shorter_reading_is_spread_over_its_part() {
    // The two characters of the first reading are half an em from the ends of the part and one em
    // from each other. The second reading leaves its part by a quarter of an em on both sides.
    assert_starts(
        &word(&[("山川", "かき"), ("山", "かきか"), ("か", "")]),
        10,
        &[&[0.0, 1.0, 2.0, 3.0]],
        &[&[0.25, 1.25, 1.75, 2.25, 2.75]],
    );
}

#[test]
fn a_word_ends_with_its_paragraph_or_its_line() {
    let after = |text: &str| Paragraph::new().text(text).ruby_parts(SHORT_AND_LONG);
    // The reading takes the room after the paragraph.
    assert_starts(
        &after("山"),
        10,
        &[&[0.0, 1.0, 2.0]],
        &[&[1.0, 1.5, 2.0, 2.5, 3.0]],
    );
    // There is not enough of it for the center, but enough beside the word.
    assert_starts(
        &after("山か"),
        4,
        &[&[0.0, 1.0, 2.0, 3.0]],
        &[&[1.5, 2.0, 2.5, 3.0, 3.5]],
    );
}

#[test]
fn a_word_at_the_end_of_an_aligned_paragraph_fits_its_line() {
    let readings = ["か", "かな", "かなよ", "かなよみが"];
    for alignment in [TextAlignment::Center, TextAlignment::End] {
        let format = ParagraphFormat::new().with_alignment(alignment);
        for index in 0..4 * 4 * 4 * 4 {
            let reading = |place: u32| readings[index / 4_usize.pow(place) % 4];
            let word = Decoration::new().with_ruby_parts([
                ("川川", reading(0)),
                ("川", reading(1)),
                ("川", reading(2)),
                ("川", reading(3)),
            ]);
            let paragraph = Paragraph::from("山山山山山").decorated("川川川川川", word);
            let layout = lay_out(
                [paragraph.with_format(format.clone())],
                Frame::grid(WritingMode::HorizontalTb, 6, 9),
            );
            for line in layout.lines() {
                let rect = line.rect();
                assert!(
                    rect.left > -0.01 && rect.right < 6.01 * EM,
                    "{rect:?} of {index} with {alignment:?}"
                );
            }
        }
    }
}

#[test]
fn the_readings_at_the_end_of_an_end_aligned_paragraph_are_on_the_line() {
    let word = Decoration::new().with_ruby_parts([
        ("川川", "かなよみが"),
        ("川", "か"),
        ("川", "かなよみが"),
    ]);
    let format = ParagraphFormat::new().with_alignment(TextAlignment::End);
    let paragraph = Paragraph::new().decorated("川川川川", word);
    let layout = lay_out(
        [paragraph.with_format(format)],
        Frame::grid(WritingMode::HorizontalTb, 6, 9),
    );
    let rubies = layout.glyph_runs().filter(|run| run.role() == Role::Ruby);
    let starts = rubies.flat_map(|run| {
        let glyphs = run.glyphs();
        let starts = glyphs.map(|glyph| glyph.origin().x / EM);
        starts.collect::<Vec<_>>()
    });
    let starts: Vec<f32> = starts.collect();
    // The readings fill the line, except the space beside the short one.
    let expected = [0.0, 0.5, 1.0, 1.5, 2.0, 3.0, 3.5, 4.0, 4.5, 5.0, 5.5];
    assert_eq!(starts.len(), expected.len());
    let are_near = starts
        .iter()
        .zip(expected)
        .all(|(&start, expected)| is_near(start, expected));
    assert!(are_near, "{starts:?}");
}

#[test]
fn a_line_ends_between_two_parts() {
    for (text, parts, following) in [
        ("山川山", SHORT_AND_LONG, "山"),
        ("山川", LONG_AND_LONG, "か"),
    ] {
        let divided = Paragraph::new()
            .text(text)
            .ruby_parts(parts)
            .text(following);
        let alone = parts
            .iter()
            .fold(Paragraph::new().text(text), |paragraph, (base, ruby)| {
                paragraph.ruby(base, ruby)
            })
            .text(following);
        for mode in MODES {
            let frame = Frame::grid(mode, 4, 5);
            let [divided, alone] = [&divided, &alone].map(|text| lay_out([text.clone()], frame));
            let second = divided.line(1).expect("a second line").range().start();
            assert_eq!(second.offset, text.len() + 3);
            for role in [Role::Body, Role::Ruby] {
                assert_eq!(starts(&divided, role), starts(&alone, role), "{mode:?}");
            }
        }
    }
    // The base of a part is not divided, and its reading follows it.
    let word = word(&[("山", "か"), ("川山", "かきか"), ("川", "か")]);
    assert_starts(
        &Paragraph::new()
            .text("山")
            .ruby_parts([("川", "か")])
            .text("山")
            .text("川"),
        4,
        &[&[0.0, 1.0, 2.0, 3.0]],
        &[&[1.25]],
    );
    let layout = lay_out([word], Frame::grid(WritingMode::HorizontalTb, 2, 5));
    let lines: Vec<usize> = layout
        .lines()
        .map(|line| line.range().start().offset)
        .collect();
    assert_eq!(lines, [0, 3, 9]);
}

#[test]
fn a_word_keeps_its_readings_apart_from_other_rubies() {
    // The ruby before the word is longer than its character. The two are half a ruby character
    // apart.
    assert_starts(
        &Paragraph::new()
            .ruby("山", "かきか")
            .ruby_parts(SHORT_AND_LONG)
            .text("川"),
        10,
        &[&[0.0, 1.75, 3.0, 4.25]],
        &[&[0.0, 0.5, 1.0, 1.75, 2.25, 2.75, 3.25, 3.75]],
    );
    // With a character between them, they are one ruby character apart.
    assert_starts(
        &word(&SHORT_AND_LONG)
            .text("か")
            .ruby("山", "かきか")
            .text("川"),
        10,
        &[&[0.0, 1.0, 2.0, 3.25, 4.5]],
        &[&[0.0, 0.5, 1.0, 1.5, 2.0, 3.0, 3.5, 4.0]],
    );
    // So they are when the character is the first part of the word.
    assert_starts(
        &Paragraph::new()
            .decorated("山", scale(2.0).with_ruby("かき"))
            .ruby_parts([("山", ""), ("川", "かきかき")])
            .text("川"),
        10,
        &[&[0.0, 2.5, 3.75, 5.0]],
        &[&[0.0, 1.0, 3.0, 3.5, 4.0, 4.5]],
    );
}

#[test]
fn the_marks_of_a_word_are_beyond_its_readings() {
    let decoration = Decoration::new()
        .with_emphasis(Emphasis::Standard)
        .with_underline(Underline::Solid);
    let parts = [("山", "かきか"), ("か", ""), ("川", "か")];
    let word = Paragraph::new().decorated("山か川", decoration.clone().with_ruby_parts(parts));
    let alone = Paragraph::new()
        .decorated("山", decoration.clone().with_ruby("か"))
        .decorated("か", decoration.clone())
        .decorated("川", decoration.with_ruby("か"));
    for mode in MODES {
        let frame = Frame::grid(mode, 10, 5);
        let [word, alone] = [&word, &alone].map(|text| lay_out([text.clone()], frame));
        let marks = |layout: &Layout| -> Vec<_> {
            let runs = layout
                .glyph_runs()
                .filter(|run| run.role() == Role::Emphasis);
            runs.flat_map(|run| run.glyphs().map(|glyph| glyph.origin()).collect::<Vec<_>>())
                .collect()
        };
        assert_eq!(marks(&word), marks(&alone));
        let lines = |layout: &Layout| layout.shapes().map(|shape| shape.rect).collect::<Vec<_>>();
        assert_eq!(lines(&word).len(), 1);
        assert_eq!(lines(&word), lines(&alone));
    }
}

/// Returns the glyphs with their roles and places.
fn describe(layout: &Layout) -> Vec<String> {
    let runs = layout.glyph_runs().map(|run| {
        let glyphs = run.glyphs().map(|glyph| (glyph.id(), glyph.origin()));
        format!("{:?} {:?}", run.role(), glyphs.collect::<Vec<_>>())
    });
    runs.collect()
}

#[test]
fn shorter_readings_are_like_separate_rubies() {
    let mut random = Random::new(61);
    let kanji = ["山", "川", "か", "き"];
    let start = ParagraphFormat::new().with_alignment(TextAlignment::Start);
    for _ in 0..500 {
        let mut word_paragraph = Paragraph::new().with_format(start.clone());
        let mut separate = word_paragraph.clone();
        for _ in 0..1 + random.below(4) {
            let text: String = (0..random.below(5))
                .map(|_| kanji[random.below(4)])
                .collect();
            let parts: Vec<(String, String)> = (0..2 + random.below(3))
                .map(|_| {
                    let count = 1 + random.below(3);
                    let base = (0..count).map(|_| kanji[random.below(4)]).collect();
                    let ruby = "かきかきかき".chars();
                    (base, ruby.take(1 + random.below(2 * count)).collect())
                })
                .collect();
            let parts = || parts.iter().map(|(base, ruby)| (&**base, &**ruby));
            word_paragraph = word_paragraph.text(&text).ruby_parts(parts());
            separate = parts().fold(separate.text(&text), |paragraph, (base, ruby)| {
                paragraph.ruby(base, ruby)
            });
        }
        for mode in MODES {
            let frame = Frame::grid(mode, 3 + random.below(12) as u32, 9);
            let [word, separate] =
                [&word_paragraph, &separate].map(|text| lay_out([text.clone()], frame));
            assert_eq!(describe(&word), describe(&separate), "{word_paragraph:?}");
        }
    }
}

#[test]
fn a_line_end_in_a_word_divides_its_parts() {
    // The first part with a line end has its reading at the first of its characters.
    let word = word(&[
        ("山", "か"),
        ("川\n山", "かき"),
        ("\n川", "か"),
        ("か\nき", ""),
    ]);
    let layout = lay_out([word], Frame::grid(WritingMode::HorizontalTb, 10, 9));
    let actual: Vec<usize> = starts(&layout, Role::Ruby).iter().map(Vec::len).collect();
    assert_eq!(actual, [3, 0, 1, 0]);

    let document = Document::from_iter([Paragraph::new()
        .ruby_parts([("山", "\u{E000}"), ("川", "\u{E001}")])
        .into()]);
    let layout = koton::Layout::new(
        &document,
        crate::fixtures::serif(),
        &options(),
        Frame::grid(WritingMode::HorizontalTb, 10, 9),
    )
    .expect("the document is laid out");
    let missing: Vec<_> = layout
        .missing_characters()
        .iter()
        .map(|missing| (missing.position.offset, missing.character))
        .collect();
    assert_eq!(missing, [(0, '\u{E000}'), (3, '\u{E001}')]);
}
