//! The images in the text, each of which is composed like one Japanese character.

use std::borrow::Cow;
use std::ops::Range;

use crate::document::{EndAlignment, ImageInText, NoteMark, Paragraph};

/// The character that has the rules of an image.
pub(super) const STAND_IN: &str = "漢";

/// A paragraph with [`STAND_IN`] in the place of the characters of each image.
pub(super) struct StandIns<'a> {
    original: &'a Paragraph,
    /// The paragraph without the texts of the images.
    pub(super) paragraph: Cow<'a, Paragraph>,
}

impl<'a> StandIns<'a> {
    pub(super) fn new(original: &'a Paragraph) -> Self {
        if original.images().is_empty() {
            return Self {
                original,
                paragraph: Cow::Borrowed(original),
            };
        }
        let text = original.as_str();
        let heading_end = original.run_in_heading_end();
        let mut images = original.images().iter().peekable();
        let mut paragraph = Paragraph::new();
        for run in original.runs() {
            if Some(run.bytes.start) == heading_end {
                paragraph = paragraph.with_run_in_heading(1);
            }
            let mut in_run: Vec<Range<usize>> = Vec::new();
            let mut start = paragraph.as_str().len();
            let mut end_of_last = run.bytes.start;
            while let Some(image) = images.next_if(|image| image.bytes.start < run.bytes.end) {
                start += image.bytes.start - end_of_last;
                paragraph = paragraph.with_image_in_text(ImageInText {
                    bytes: start..start + STAND_IN.len(),
                    image: image.image.clone(),
                });
                start += STAND_IN.len();
                end_of_last = image.bytes.end;
                in_run.push(image.bytes.clone());
            }
            let mut decoration = run.decoration.clone();
            decoration.ruby = decoration.ruby.and_then(|ruby| {
                ruby.with_bases(|base| {
                    let base = run.bytes.start + base.start..run.bytes.start + base.end;
                    replace(text, base, &in_run)
                })
            });
            paragraph = paragraph.with_run(&replace(text, run.bytes.clone(), &in_run), decoration);
        }
        for mark in original.note_marks() {
            let offset = transfer(mark.offset, original.images(), paragraph.images());
            paragraph = paragraph.with_note_mark(NoteMark {
                offset,
                ..mark.clone()
            });
        }
        for alignment in original.end_alignments() {
            let offset = transfer(alignment.offset, original.images(), paragraph.images());
            paragraph = paragraph.with_end_alignment(EndAlignment {
                offset,
                ..*alignment
            });
        }
        Self {
            original,
            paragraph: Cow::Owned(paragraph),
        }
    }

    /// Returns the offset in the text of the document of `offset`, which is not inside a stand-in.
    pub(super) fn original_offset(&self, offset: usize) -> usize {
        transfer(offset, self.paragraph.images(), self.original.images())
    }
}

/// Returns `range` of `text` with [`STAND_IN`] in the place of each of `images` that starts in it, and
/// without the rest of one that starts before it.
fn replace(text: &str, range: Range<usize>, images: &[Range<usize>]) -> String {
    let mut replaced = String::with_capacity(range.len());
    let mut start = range.start;
    let first = images.partition_point(|image| image.end <= range.start);
    for image in images[first..]
        .iter()
        .take_while(|image| image.start < range.end)
    {
        if image.start >= range.start {
            replaced.push_str(&text[start..image.start]);
            replaced.push_str(STAND_IN);
        }
        start = image.end;
    }
    replaced.push_str(text.get(start..range.end).unwrap_or_default());
    replaced
}

/// Returns the offset in the text with the images `to` that is as far after the last image as `offset`
/// is in the text with the same images at `from`.
fn transfer(offset: usize, from: &[ImageInText], to: &[ImageInText]) -> usize {
    let count = from.partition_point(|image| image.bytes.end <= offset);
    match from[..count].last().zip(to[..count].last()) {
        Some((from, to)) => to.bytes.end + (offset - from.bytes.end),
        None => offset,
    }
}
