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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::document::{Decoration, Image};

    fn image() -> Image {
        Image::new("image", None)
    }

    #[test]
    fn a_character_stands_in_for_each_image() {
        let paragraph = Paragraph::from("a")
            .image("image", image())
            .note_mark("1", 0)
            .decorated("b--c", Decoration::new().with_image("-", image()))
            .note_mark("2", 0);
        let stand_ins = StandIns::new(&paragraph);
        let replaced = &stand_ins.paragraph;
        assert_eq!(replaced.as_str(), "a漢b漢漢c");
        let texts = replaced.images().iter();
        let texts: Vec<_> = texts
            .map(|image| &replaced.as_str()[image.bytes.clone()])
            .collect();
        assert_eq!(texts, ["漢"; 3]);
        let marks: Vec<_> = replaced.note_marks().iter().map(|m| m.offset).collect();
        assert_eq!(marks, [4, 12]);
        // The bounds of the characters.
        for (offset, original) in [(0, 0), (1, 1), (4, 6), (5, 7), (8, 8), (11, 9), (12, 10)] {
            assert_eq!(stand_ins.original_offset(offset), original, "{offset}");
        }
    }

    #[test]
    fn an_image_is_in_the_part_of_a_word_that_it_starts_in() {
        let ruby = |image_text: &str| -> Vec<(String, String)> {
            let decoration = Decoration::new()
                .with_ruby_parts([("森", "もり"), ("鷗", "おう"), ("外", "がい")])
                .with_image(image_text, image());
            let paragraph = Paragraph::new().decorated("森鷗外", decoration);
            let stand_ins = StandIns::new(&paragraph);
            let ruby = stand_ins.paragraph.runs()[0].decoration.ruby.clone();
            let ruby = ruby.expect("a ruby");
            let parts = ruby.parts().iter();
            parts
                .map(|part| {
                    let text = &ruby.as_str()[part.bytes.clone()];
                    (part.base.to_string(), text.to_owned())
                })
                .collect()
        };
        let parts = |parts: &[(&str, &str)]| -> Vec<(String, String)> {
            let parts = parts.iter();
            parts
                .map(|&(base, ruby)| (base.to_owned(), ruby.to_owned()))
                .collect()
        };
        assert_eq!(
            ruby("鷗"),
            parts(&[("森", "もり"), ("漢", "おう"), ("外", "がい")])
        );
        assert_eq!(ruby("鷗外"), parts(&[("森", "もり"), ("漢", "おうがい")]));
        assert_eq!(ruby("森鷗"), parts(&[("漢", "もりおう"), ("外", "がい")]));
        assert_eq!(ruby("森鷗外"), []);
    }
}
