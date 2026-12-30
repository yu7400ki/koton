//! The sections of a paragraph, which the line ends of its text divide.

use std::borrow::Cow;
use std::ops::Range;

use icu_segmenter::LineSegmenterBorrowed;

use super::line_break::{ComposedParagraph, LineCharacter, break_paragraph, measure_text};
use super::line_format::{Alignment, LineFormat};
use super::stand_in::StandIns;
use super::style::TextStyle;
use super::warichu::warichu_brackets;
use crate::document::{ImageInText, NoteMark, Paragraph, find_line_end};

/// The text up to a line end or to the end of the paragraph.
struct Section<'a> {
    start: usize,
    paragraph: Cow<'a, Paragraph>,
    /// The number of the marks of notes in the sections before.
    mark_count: usize,
    /// The bytes of the line end after the text, which the last section does not have.
    line_end: Option<Range<usize>>,
}

impl Section<'_> {
    /// Returns the offsets in the section and after it of `brackets`, which are offsets in the paragraph.
    fn brackets(&self, brackets: &[usize]) -> Vec<usize> {
        let brackets = brackets.iter();
        let brackets = brackets.filter_map(|bracket| bracket.checked_sub(self.start));
        brackets.collect()
    }
}

/// Divides `paragraph` at the line ends of its text.
///
/// A ruby stands over the characters of its base in the first section that has some.
fn sections(paragraph: &Paragraph) -> Vec<Section<'_>> {
    let text = paragraph.as_str();
    let mut sections = Vec::new();
    let runs = paragraph.runs();
    // The end of the characters of each run in the sections before the current one, from its start.
    let mut ends_before = vec![0; runs.len()];
    let mut marks = paragraph.note_marks().iter().peekable();
    let mut mark_count = 0;
    let mut images = paragraph.images().iter().peekable();
    let mut start = 0;
    loop {
        let line_end = find_line_end(&text[start..])
            .map(|line_end| start + line_end.start..start + line_end.end);
        if start == 0 && line_end.is_none() {
            let paragraph = Cow::Borrowed(paragraph);
            return vec![Section {
                start,
                paragraph,
                mark_count: 0,
                line_end,
            }];
        }
        let end = line_end
            .as_ref()
            .map_or(text.len(), |line_end| line_end.start);
        let mut section = Paragraph::new();
        let heading_end = paragraph.run_in_heading_end().filter(|&end| end > start);
        let first = runs.partition_point(|run| run.bytes.end < start);
        let following = runs[first..].iter().zip(&mut ends_before[first..]);
        for (run, end_before) in following.take_while(|(run, _)| run.bytes.start <= end) {
            let part = run.bytes.start.max(start)..run.bytes.end.min(end);
            if part.is_empty() && !run.bytes.is_empty() {
                continue;
            }
            if Some(run.bytes.start) == heading_end {
                section = section.with_run_in_heading(1);
            }
            let mut decoration = run.decoration.clone();
            let in_run = part.start - run.bytes.start..part.end - run.bytes.start;
            decoration.ruby = decoration
                .ruby
                .and_then(|ruby| ruby.within(in_run.clone(), *end_before));
            *end_before = in_run.end;
            section = section.with_run(&text[part], decoration);
        }
        while let Some(image) = images.next_if(|image| image.bytes.start < end) {
            section = section.with_image_in_text(ImageInText {
                bytes: image.bytes.start - start..image.bytes.end - start,
                image: image.image.clone(),
            });
        }
        let marks_before = mark_count;
        // A mark within a line end is before it.
        let next_start = line_end
            .as_ref()
            .map_or(usize::MAX, |line_end| line_end.end);
        while let Some(mark) = marks.next_if(|mark| mark.offset < next_start) {
            section = section.with_note_mark(NoteMark {
                offset: mark.offset.min(end) - start,
                ..mark.clone()
            });
            mark_count += 1;
        }
        sections.push(Section {
            start,
            paragraph: Cow::Owned(section),
            mark_count: marks_before,
            line_end: line_end.clone(),
        });
        match line_end {
            Some(line_end) => start = line_end.end,
            None => return sections,
        }
    }
}

/// Composes `paragraph` into lines at the places of `format`. A line end of the text ends the line.
pub(crate) fn compose_paragraph(
    style: TextStyle<'_>,
    paragraph: &Paragraph,
    mut format: LineFormat,
    segmenter: LineSegmenterBorrowed<'static>,
) -> ComposedParagraph {
    let mut composed = ComposedParagraph::default();
    let stand_ins = StandIns::new(paragraph);
    let brackets = warichu_brackets(&stand_ins.paragraph);
    for section in sections(&stand_ins.paragraph) {
        let brackets = section.brackets(&brackets);
        let lines = break_paragraph(style, &section.paragraph, format, segmenter, &brackets);
        let line_count = lines.lines.len();
        composed.append(lines, section.mark_count, |offset| {
            stand_ins.original_offset(section.start + offset)
        });
        format = format.after(line_count);
        if let (Some(line_end), Some(line)) = (section.line_end, composed.lines.last_mut()) {
            line.characters.push(LineCharacter {
                start_byte: stand_ins.original_offset(line_end.start),
                start: line.extent,
            });
        }
    }
    composed
}

/// The lengths that the text of a paragraph needs.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct TextLengths {
    /// The length of the text up to the first line end.
    pub(crate) first: f32,
    /// The length of the longest text after a line end, or `None` without line ends.
    pub(crate) others: Option<f32>,
    /// The length of the longest part that no line divides by the rules.
    pub(crate) undivided: f32,
}

/// Returns the lengths that the text of `paragraph` needs without its indents.
pub(crate) fn measure_paragraph(
    style: TextStyle<'_>,
    paragraph: &Paragraph,
    alignment: Alignment,
    segmenter: LineSegmenterBorrowed<'static>,
) -> TextLengths {
    let mut lengths = TextLengths {
        first: 0.0,
        others: None,
        undivided: 0.0,
    };
    let stand_ins = StandIns::new(paragraph);
    let brackets = warichu_brackets(&stand_ins.paragraph);
    let sections = sections(&stand_ins.paragraph);
    for (index, section) in sections.iter().enumerate() {
        let brackets = section.brackets(&brackets);
        let (whole, undivided) =
            measure_text(style, &section.paragraph, alignment, segmenter, &brackets);
        if index == 0 {
            lengths.first = whole;
        } else {
            lengths.others = Some(lengths.others.map_or(whole, |longest| longest.max(whole)));
        }
        lengths.undivided = lengths.undivided.max(undivided);
    }
    lengths
}

#[cfg(test)]
mod tests {
    use super::super::line::Measure;
    use super::super::test_support::*;
    use super::*;
    use crate::document::{Decoration, Emphasis};

    /// Returns the start and the text of each section.
    fn split(text: &str) -> Vec<(usize, String)> {
        let paragraph = Paragraph::from(text);
        let sections = sections(&paragraph);
        let parts = sections.iter().map(|section| {
            let text = section.paragraph.as_str().to_owned();
            (section.start, text)
        });
        parts.collect()
    }

    #[test]
    fn a_line_end_divides_the_text() {
        let sections = |parts: &[(usize, &str)]| -> Vec<(usize, String)> {
            let parts = parts.iter().map(|&(start, text)| (start, text.to_owned()));
            parts.collect()
        };
        assert_eq!(split("ab"), sections(&[(0, "ab")]));
        assert_eq!(
            split("a\nb\r\nc\rd"),
            sections(&[(0, "a"), (2, "b"), (5, "c"), (7, "d")])
        );
        assert_eq!(split("\n"), sections(&[(0, ""), (1, "")]));
        assert_eq!(
            split("\n\na\r\r\n"),
            sections(&[(0, ""), (1, ""), (2, "a"), (4, ""), (6, "")])
        );
        // The other characters that end lines in UAX #14 do not divide the paragraph.
        let text = "a\u{2028}b\u{2029}c\u{85}d\u{B}e\u{C}f";
        assert_eq!(split(text), sections(&[(0, text)]));
    }

    #[test]
    fn a_line_end_can_be_in_two_runs() {
        let paragraph = Paragraph::new().emphasis("a\r").text("\nb");
        let sections = sections(&paragraph);
        let texts: Vec<_> = sections
            .iter()
            .map(|part| part.paragraph.as_str())
            .collect();
        assert_eq!(texts, ["a", "b"]);
        assert_eq!(sections[0].line_end, Some(1..3));
    }

    #[test]
    fn a_ruby_stands_over_the_first_part_of_its_base() {
        let ruby = |base: &str| -> Vec<Paragraph> {
            let paragraph = Paragraph::new().decorated(
                base,
                Decoration::new()
                    .with_ruby("る")
                    .with_emphasis(Emphasis::Standard),
            );
            let sections = sections(&paragraph);
            let paragraphs = sections.into_iter().map(|part| part.paragraph.into_owned());
            paragraphs.collect()
        };
        let both = |text: &str| {
            let decoration = Decoration::new()
                .with_ruby("る")
                .with_emphasis(Emphasis::Standard);
            Paragraph::new().decorated(text, decoration)
        };
        let mark = |text: &str| Paragraph::new().emphasis(text);
        assert_eq!(ruby("山\n川\n谷"), [both("山"), mark("川"), mark("谷")]);
        assert_eq!(
            ruby("\r\n\n山\n川"),
            ["".into(), "".into(), both("山"), mark("川")]
        );
        assert_eq!(ruby("\n"), [Paragraph::new(), Paragraph::new()]);
    }

    #[test]
    fn line_ends_in_a_ruby_are_left_out() {
        let font = test_font();
        let style = text_style(&font, TEST_FONT_SIZE, crate::WritingMode::HorizontalTb);
        let compose = |ruby: &str| {
            let paragraph = Paragraph::new().text("あ").ruby("山", ruby);
            let measure = Measure::new(200.0, TEST_FONT_SIZE);
            let segmenter = super::super::line_break::line_segmenter();
            format!(
                "{:?}",
                compose_paragraph(style, &paragraph, justified(measure), segmenter,)
            )
        };
        assert_eq!(compose("や\r\nま\n"), compose("やま"));
        assert_eq!(compose("\n"), compose(""));
    }
}
