//! The lines of a heading that stands beside other lines.

use icu_segmenter::LineSegmenterBorrowed;

use super::line_break::ComposedParagraph;
use super::line_format::{Alignment, LineFormat};
use super::section::compose_paragraph;
use super::style::TextStyle;
use crate::document::{Paragraph, find_line_end};

/// The greatest numbers of characters on one line and on two.
const CHARACTERS_ON_LINES: [usize; 2] = [6, 20];

/// The accuracy of the length of the lines as a part of the font size.
const ACCURACY: f32 = 0.01;

/// The lines of a heading that stands beside other lines.
pub(crate) struct CutInHeading {
    pub(crate) composed: ComposedParagraph,
    /// The length of the lines.
    pub(crate) length: f32,
}

/// Returns the length of the longest line of `composed`.
fn longest_line(composed: &ComposedParagraph) -> f32 {
    let lengths = composed.lines.iter().map(|line| line.extent);
    lengths.fold(0.0, f32::max)
}

/// Divides `heading` into as many lines as its characters need, all of them as short as possible. The
/// lines start after `start`, and end at the places of `alignment`. The line ends in the text are the
/// only ones if it has some.
///
/// Returns `None` when the lines would be longer than `limit`.
pub(crate) fn compose_cut_in_heading(
    style: TextStyle<'_>,
    heading: &Paragraph,
    start: f32,
    limit: f32,
    alignment: Alignment,
    segmenter: LineSegmenterBorrowed<'static>,
) -> Option<CutInHeading> {
    let compose = |length: f32, alignment: Alignment| {
        let format = LineFormat::of_length(start, length, style.font_size, alignment);
        compose_paragraph(style, heading, format, segmenter)
    };
    let fits = |composed: &ComposedParagraph, line_count: usize| {
        !composed.breaks_rules && composed.lines.len() <= line_count
    };
    if limit <= 0.0 {
        return None;
    }
    let natural = compose(limit, Alignment::Start);
    let line_ends = count_line_ends(heading.as_str());
    let line_count = if line_ends > 0 {
        line_ends + 1
    } else {
        let characters = count_characters(&natural, heading.as_str().len());
        let limits = CHARACTERS_ON_LINES.iter();
        1 + limits.take_while(|&&limit| characters > limit).count()
    };
    if !fits(&natural, line_count) {
        return None;
    }

    let mut length = longest_line(&natural);
    if line_ends == 0 && line_count > 1 {
        // An image that is longer than the lines would get smaller.
        let images = natural.lines.iter().flat_map(|line| &line.images);
        let lengths = images.map(|image| {
            let (start, end) = image.rect.along(style.mode);
            end - start
        });
        let mut too_short = lengths.fold(0.0, f32::max);
        while length - too_short > ACCURACY * style.font_size {
            let middle = (too_short + length) / 2.0;
            let composed = compose(middle, Alignment::Start);
            if fits(&composed, line_count) {
                length = longest_line(&composed).min(middle);
            } else {
                too_short = middle;
            }
        }
    }
    Some(CutInHeading {
        composed: compose(length, alignment.without_hanging()),
        length,
    })
}

/// Returns the number of characters of `composed`, whose text has the length `end`.
fn count_characters(composed: &ComposedParagraph, end: usize) -> usize {
    let characters = composed.lines.iter().flat_map(|line| &line.characters);
    let offsets = characters.map(|character| character.start_byte);
    // The mark of a note has the offset of the character after it.
    let mut offsets: Vec<usize> = offsets.filter(|&offset| offset < end).collect();
    offsets.dedup();
    offsets.len()
}

fn count_line_ends(text: &str) -> usize {
    let mut count = 0;
    let mut rest = text;
    while let Some(line_end) = find_line_end(rest) {
        rest = &rest[line_end.end..];
        count += 1;
    }
    count
}
