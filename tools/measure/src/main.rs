//! Measures how well the lines of the texts in `fixtures/texts` are filled.
//!
//! ```text
//! cargo run --release -p measure -- <serif font> <sans font>
//! ```
//!
//! The lines have 8 to 45 characters, and the last lines of paragraphs do not count.

use std::error::Error;
use std::process::ExitCode;

use koton::{
    Block, Decoration, Document, Emphasis, Font, Frame, Layout, LayoutOptions, Line,
    LineAdjustment, Paragraph, PositionRange, TextPosition, WritingMode,
};

const TEXTS: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../fixtures/texts");

const FONT_SIZE: f32 = 16.0;

/// The length in characters that a line may lack without counting as short.
const TOLERANCE: f32 = 0.02;

/// The space in characters between letters from which a line counts as wide.
const WIDE: f32 = 1.0 / 6.0;

fn main() -> ExitCode {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let [serif, sans] = arguments.as_slice() else {
        eprintln!("Usage: measure <serif font> <sans font>");
        return ExitCode::FAILURE;
    };
    match measure_all(serif, sans) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}

fn measure_all(serif: &str, sans: &str) -> Result<(), Box<dyn Error>> {
    let read = |path: &str| -> Result<Font, Box<dyn Error>> {
        Ok(Font::from_data(std::fs::read(path)?, 0)?)
    };
    let (serif, sans) = (read(serif)?, read(sans)?);
    let options = LayoutOptions::new(FONT_SIZE);
    let settings = [
        ("least change", options.clone()),
        (
            "shrink first",
            options
                .clone()
                .with_line_adjustment(LineAdjustment::ShrinkFirst),
        ),
        ("no hanging", options.with_hanging_punctuation(false)),
    ];
    println!("| text | setting | lines | short | wide |");
    println!("| --- | --- | --- | --- | --- |");
    for (name, font, mode) in [
        ("dialogue", &serif, WritingMode::VerticalRl),
        ("ruby", &serif, WritingMode::VerticalRl),
        ("numbers", &serif, WritingMode::VerticalRl),
        ("practical", &sans, WritingMode::HorizontalTb),
        ("technical", &sans, WritingMode::HorizontalTb),
    ] {
        let text = std::fs::read_to_string(format!("{TEXTS}/{name}.txt"))?;
        let document: Document = text.lines().map(|line| paragraph(line).into()).collect();
        for (setting, options) in &settings {
            let mut counts = Counts::default();
            for characters in 8..=45 {
                let frame = Frame::grid(mode, characters, 16);
                counts.add(&Layout::new(&document, font, options, frame)?, characters);
            }
            let percent = |count: usize| 100.0 * count as f64 / counts.inner as f64;
            println!(
                "| {name} | {setting} | {} | {:.2}% | {:.2}% |",
                counts.lines,
                percent(counts.short),
                percent(counts.wide)
            );
        }
    }
    Ok(())
}

/// Returns the paragraph of `line`, in which `｜base《ruby》` has ruby, `｜base《・》` has emphasis
/// marks, and `｜base《ruby／・》` has both.
fn paragraph(line: &str) -> Paragraph {
    let mut paragraph = Paragraph::new();
    let mut rest = line;
    while let Some((before, decorated)) = rest.split_once('｜') {
        let Some((base, (ruby, after))) = decorated
            .split_once('《')
            .and_then(|(base, rest)| Some((base, rest.split_once('》')?)))
        else {
            break;
        };
        let (ruby, has_marks) = match ruby.strip_suffix('・') {
            Some(ruby) => (ruby.strip_suffix('／').unwrap_or(ruby), true),
            None => (ruby, false),
        };
        let mut decoration = Decoration::new().with_ruby(ruby);
        if has_marks {
            decoration = decoration.with_emphasis(Emphasis::Standard);
        }
        paragraph = paragraph.text(before).decorated(base, decoration);
        rest = after;
    }
    paragraph.text(rest)
}

#[derive(Default)]
struct Counts {
    lines: usize,
    /// The lines that are not the last ones of their paragraphs.
    inner: usize,
    /// Those of them that end before the end of the measure.
    short: usize,
    /// Those of them with a wide space between two letters.
    wide: usize,
}

impl Counts {
    /// Adds the lines of `layout`, which have room for `characters` full-width characters.
    fn add(&mut self, layout: &Layout, characters: u32) {
        let lines: Vec<Line<'_>> = layout.lines().collect();
        self.lines += lines.len();
        for pair in lines.windows(2) {
            if pair[0].block() != pair[1].block() {
                continue;
            }
            let line = characters_of(layout, &pair[0]);
            self.inner += 1;
            self.short += usize::from(is_short(&line, characters as f32));
            self.wide += usize::from(has_wide_space(&line));
        }
    }
}

/// A character of a line. The places are in characters from the start of the line.
struct Character {
    character: char,
    has_ruby: bool,
    start: f32,
    end: f32,
}

fn characters_of(layout: &Layout, line: &Line<'_>) -> Vec<Character> {
    let block = line.block();
    let Block::Paragraph(paragraph) = &layout.document().blocks()[block] else {
        return Vec::new();
    };
    let is_vertical = layout.frame().writing_mode() == WritingMode::VerticalRl;
    let range = line.range();
    let text = paragraph.as_str();
    let end = if range.end().block == block {
        range.end().offset
    } else {
        text.len()
    };
    let start = range.start().offset;
    let characters = text[start..end].char_indices();
    characters
        .filter_map(|(offset, character)| {
            let first = start + offset;
            let position = |offset| TextPosition::new(block, offset);
            let range = PositionRange::new(position(first), position(first + character.len_utf8()));
            let rect = layout.rects(range).first()?.rect;
            let (start, end) = if is_vertical {
                (rect.top, rect.bottom)
            } else {
                (rect.left, rect.right)
            };
            let mut runs = paragraph.runs().iter();
            let run = runs.find(|run| run.bytes.contains(&first))?;
            Some(Character {
                character,
                has_ruby: run.decoration.ruby.is_some(),
                start: start / FONT_SIZE,
                end: end / FONT_SIZE,
            })
        })
        .collect()
}

/// Returns whether `line` ends before `length` by more than the space of its last mark.
fn is_short(line: &[Character], length: f32) -> bool {
    let visible = line.iter().rfind(|last| !last.character.is_whitespace());
    visible.is_some_and(|last| {
        let rest = length - last.end;
        let space = match last.character {
            '、' | '。' | '，' | '．' | '」' | '』' | '）' | '”' => 0.5,
            '・' | '：' | '；' => 0.25,
            _ => 0.0,
        };
        rest > TOLERANCE && (rest - space).abs() > TOLERANCE
    })
}

/// Returns whether two letters without ruby stand apart by a wide space.
fn has_wide_space(line: &[Character]) -> bool {
    // Hiragana, katakana, and ideographs, which are one em wide.
    let is_letter = |character: &Character| {
        !character.has_ruby
            && matches!(character.character, 'ぁ'..='ん' | 'ァ'..='ヶ' | 'ー' | '一'..='鿿')
    };
    line.windows(2).any(|pair| {
        let space = pair[1].start - pair[0].start - 1.0;
        is_letter(&pair[0]) && is_letter(&pair[1]) && space > WIDE + 0.002
    })
}
