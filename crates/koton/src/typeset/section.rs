//! The sections of a paragraph, which the line ends of its text divide.

use std::borrow::Cow;
use std::ops::Range;

use icu_segmenter::LineSegmenterBorrowed;

use super::line_break::{
    ComposedParagraph, LineCharacter, TextLine, break_paragraph, measure_text,
};
use super::line_format::LineFormat;
use super::stand_in::StandIns;
use super::style::TextStyle;
use super::warichu::warichu_brackets;
use crate::document::{ImageInText, NoteMark, Paragraph, find_line_end};

/// The text up to a line end, to the end of the paragraph, or to a part at the end of a line, or such a
/// part.
struct Section<'a> {
    start: usize,
    /// The space after a part at the end of its line, or `None` for other text.
    end_indent: Option<f32>,
    paragraph: Cow<'a, Paragraph>,
    /// The number of the marks of notes in the sections before.
    mark_count: usize,
    /// The bytes of the line end after the text. The last section and one before a part at the end of the
    /// same line do not have it.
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

/// Returns the places in the text of `paragraph` from which it is at the end of its line, and the spaces
/// after it. The text of each of them has a character. `line_ends` are the bytes of the line ends.
fn end_alignments(paragraph: &Paragraph, line_ends: &[Range<usize>]) -> Vec<(usize, f32)> {
    let alignments = paragraph.end_alignments();
    let next_line_end = |offset: usize| {
        let index = line_ends.partition_point(|line_end| line_end.end <= offset);
        line_ends.get(index)
    };
    // A place within a line end is after it.
    let start_of = |offset: usize| match next_line_end(offset) {
        Some(line_end) if line_end.start < offset => line_end.end,
        _ => offset,
    };
    let places = alignments.iter().enumerate();
    let places = places.filter_map(|(index, alignment)| {
        let start = start_of(alignment.offset);
        let next = alignments.get(index + 1).map(|next| start_of(next.offset));
        let line_end = next_line_end(start).map(|line_end| line_end.start);
        let end = next.into_iter().chain(line_end).min();
        let end = end.unwrap_or(paragraph.as_str().len());
        (start < end).then_some((start, alignment.indent))
    });
    places.collect()
}

/// Returns the bytes of the line ends of `text`.
fn line_ends(text: &str) -> Vec<Range<usize>> {
    let mut line_ends: Vec<Range<usize>> = Vec::new();
    let mut start = 0;
    while let Some(line_end) = find_line_end(&text[start..]) {
        line_ends.push(start + line_end.start..start + line_end.end);
        start += line_end.end;
    }
    line_ends
}

/// Divides `paragraph` at the line ends of its text and at the parts that are at the end of a line.
///
/// A ruby stands over the characters of its base in the first section that has some.
fn sections(paragraph: &Paragraph) -> Vec<Section<'_>> {
    let text = paragraph.as_str();
    let line_ends = line_ends(text);
    let alignments = end_alignments(paragraph, &line_ends);
    let mut line_ends = line_ends.into_iter().peekable();
    let mut alignments = alignments.into_iter().peekable();
    let mut sections = Vec::new();
    let runs = paragraph.runs();
    // The end of the characters of each run in the sections before the current one, from its start.
    let mut ends_before = vec![0; runs.len()];
    let mut marks = paragraph.note_marks().iter().peekable();
    let mut mark_count = 0;
    let mut images = paragraph.images().iter().peekable();
    let mut start = 0;
    loop {
        let alignment = alignments.next_if(|&(offset, _)| offset == start);
        let end_indent = alignment.map(|(_, indent)| indent);
        let next_alignment = alignments.peek().map(|&(offset, _)| offset);
        let is_before_part = |line_end: &Range<usize>| {
            next_alignment.is_none_or(|alignment| line_end.start < alignment)
        };
        let line_end = line_ends.next_if(is_before_part);
        if start == 0 && line_end.is_none() && next_alignment.is_none() && end_indent.is_none() {
            let paragraph = Cow::Borrowed(paragraph);
            return vec![Section {
                start,
                end_indent: None,
                paragraph,
                mark_count: 0,
                line_end,
            }];
        }
        let end = match &line_end {
            Some(line_end) => line_end.start,
            None => next_alignment.unwrap_or(text.len()),
        };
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
        let is_in_section = |mark: &&NoteMark| match &line_end {
            // A mark within a line end is before it.
            Some(line_end) => mark.offset < line_end.end,
            None => next_alignment.is_none_or(|alignment| mark.offset <= alignment),
        };
        while let Some(mark) = marks.next_if(is_in_section) {
            section = section.with_note_mark(NoteMark {
                offset: mark.offset.min(end) - start,
                ..mark.clone()
            });
            mark_count += 1;
        }
        sections.push(Section {
            start,
            end_indent,
            paragraph: Cow::Owned(section),
            mark_count: marks_before,
            line_end: line_end.clone(),
        });
        match line_end.map(|line_end| line_end.end).or(next_alignment) {
            Some(next) => start = next,
            None => return sections,
        }
    }
}

/// Composes `paragraph` into lines at the places of `format`. A line end of the text ends the line, and a
/// part at the end of a line is on that of the text before it when it fits there.
pub(crate) fn compose_paragraph(
    style: TextStyle<'_>,
    paragraph: &Paragraph,
    format: LineFormat,
    segmenter: LineSegmenterBorrowed<'static>,
) -> ComposedParagraph {
    let mut composed = ComposedParagraph::default();
    let stand_ins = StandIns::new(paragraph);
    let brackets = warichu_brackets(&stand_ins.paragraph);
    let sections = sections(&stand_ins.paragraph);
    let compose = |section: &Section<'_>, format: LineFormat| {
        let format = match section.end_indent {
            Some(indent) => format.aligned_to_end(indent),
            None => format,
        };
        let brackets = section.brackets(&brackets);
        break_paragraph(style, &section.paragraph, format, segmenter, &brackets)
    };
    // Returns the lines of `part` if it fits on the line at `index` after the text of `line`.
    let compose_on = |part: &Section<'_>, line: &TextLine, index: usize| {
        let part = compose(part, format.after(index));
        line.has_room_for(&part.lines, style.font_size)
            .then_some(part)
    };
    let mut follows_text = false;
    for (index, section) in sections.iter().enumerate() {
        let line_count = composed.lines.len();
        let last = composed.lines.last().filter(|_| follows_text);
        let on_last = last.and_then(|last| compose_on(section, last, line_count - 1));
        let is_on_last = on_last.is_some();
        // The line of text that a part follows is at the start of its place.
        let before_part = || {
            let is_before_part = section.end_indent.is_none() && section.line_end.is_none();
            let part = sections.get(index + 1).filter(|_| is_before_part)?;
            let format = format.after(line_count).with_last_at_start()?;
            let lines = compose(section, format);
            let last = lines.lines.last()?;
            compose_on(part, last, line_count + lines.lines.len() - 1)?;
            Some(lines)
        };
        let mut lines = on_last
            .or_else(before_part)
            .unwrap_or_else(|| compose(section, format.after(line_count)));
        if let Some(first) = lines.lines.first_mut() {
            first.is_continued |= follows_text;
        }
        composed.append(lines, section.mark_count, |offset| {
            stand_ins.original_offset(section.start + offset)
        });
        if is_on_last
            && let Some(part) = composed.lines.pop()
            && let Some(last) = composed.lines.last_mut()
        {
            last.join(part, style.mode);
        }
        if let (Some(line_end), Some(line)) = (&section.line_end, composed.lines.last_mut()) {
            line.characters.push(LineCharacter {
                start_byte: stand_ins.original_offset(line_end.start),
                start: line.extent,
            });
        }
        follows_text = section.line_end.is_none();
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

/// Returns the lengths that the text of `paragraph` needs without its indents. The font size of the body is
/// `body_size`.
pub(crate) fn measure_paragraph(
    style: TextStyle<'_>,
    paragraph: &Paragraph,
    body_size: f32,
    segmenter: LineSegmenterBorrowed<'static>,
) -> TextLengths {
    let mut lengths = TextLengths {
        first: 0.0,
        others: None,
        undivided: 0.0,
    };
    let stand_ins = StandIns::new(paragraph);
    let brackets = warichu_brackets(&stand_ins.paragraph);
    // The length of the text of the current line, and that of the text that the next part follows.
    let (mut line, mut before) = (0.0_f32, 0.0);
    let mut sections = sections(&stand_ins.paragraph).into_iter().peekable();
    let mut is_first = true;
    while let Some(section) = sections.next() {
        let brackets = section.brackets(&brackets);
        let (whole, undivided) = measure_text(style, &section.paragraph, segmenter, &brackets);
        let indent = section.end_indent.unwrap_or(0.0) * body_size;
        line = line.max(before + whole + indent);
        lengths.undivided = lengths.undivided.max(undivided + indent);
        before = match section.end_indent {
            None => whole + style.font_size,
            // The place of a part does not depend on the length of the line.
            Some(_) => 0.0,
        };
        if section.line_end.is_none() && sections.peek().is_some() {
            continue;
        }
        if is_first {
            lengths.first = line;
        } else {
            lengths.others = Some(lengths.others.map_or(line, |longest| longest.max(line)));
        }
        is_first = false;
        (line, before) = (0.0, 0.0);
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
