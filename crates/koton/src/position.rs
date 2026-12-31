use crate::document::{Block, Document, Paragraph};

/// A place between two characters. A position outside a document stands for the
/// nearest position in it, and one inside a character for the start of the character.
///
/// The positions of the body are less than those of the notes, wherever the notes are placed.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TextPosition {
    /// The index of the note that the block is in, or `None` in the body.
    pub note: Option<usize>,
    /// The index of the block in the body or in the note.
    pub block: usize,
    /// The number of UTF-8 bytes before the position in the block. It is 0 in an image and a page break.
    pub offset: usize,
}

impl TextPosition {
    /// Makes the position after `offset` UTF-8 bytes of the block of the body at `block`.
    #[must_use]
    pub fn new(block: usize, offset: usize) -> Self {
        Self {
            note: None,
            block,
            offset,
        }
    }

    /// Makes the position after `offset` UTF-8 bytes of the block at `block` of the note at `note`.
    #[must_use]
    pub fn in_note(note: usize, block: usize, offset: usize) -> Self {
        Self {
            note: Some(note),
            block,
            offset,
        }
    }

    /// Makes the position of the block at `block` of the body or of `note`.
    pub(crate) fn start_of_block(note: Option<usize>, block: usize) -> Self {
        Self {
            note,
            block,
            offset: 0,
        }
    }

    /// Returns the position at `offset` in the same block.
    pub(crate) fn with_offset(self, offset: usize) -> Self {
        Self { offset, ..self }
    }

    /// Returns whether both positions are in one block.
    pub(crate) fn shares_block(self, other: Self) -> bool {
        self.with_offset(0) == other.with_offset(0)
    }
}

/// The text from one position to another. The order of the two arguments makes no difference.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct PositionRange {
    start: TextPosition,
    end: TextPosition,
}

impl PositionRange {
    /// Makes the range between two positions. When only one of them is in the body, or they are in two
    /// notes, the range is empty and at the lesser position.
    #[must_use]
    pub fn new(a: TextPosition, b: TextPosition) -> Self {
        let (start, end) = (a.min(b), a.max(b));
        Self {
            start,
            end: if start.note == end.note { end } else { start },
        }
    }

    /// Returns the lesser position.
    #[must_use]
    pub fn start(&self) -> TextPosition {
        self.start
    }

    /// Returns the greater position.
    #[must_use]
    pub fn end(&self) -> TextPosition {
        self.end
    }

    /// Returns whether the two positions are the same.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.start == self.end
    }
}

impl Document {
    /// Returns the position in the document that `position` stands for.
    pub(crate) fn resolve(&self, position: TextPosition) -> TextPosition {
        let note = position.note.filter(|&note| note < self.notes().len());
        if note != position.note {
            return self.end();
        }
        let Some(block) = self.blocks_of(note).get(position.block) else {
            return self.end_of(note);
        };
        let offset = match block {
            Block::Paragraph(paragraph) => resolve_offset(paragraph, position.offset),
            Block::Table(table) => table.cell_at(position.offset).map_or(0, |cell| {
                let start = cell.bytes.start;
                start + resolve_offset(cell.paragraph, position.offset - start)
            }),
            Block::Image(_) | Block::PageBreak => 0,
        };
        position.with_offset(offset)
    }
}

/// Returns the start of the character of `paragraph` that `offset` is in. A `\r\n` is one character, and
/// so is the text of an image.
fn resolve_offset(paragraph: &Paragraph, offset: usize) -> usize {
    let text = paragraph.as_str();
    let mut offset = offset.min(text.len());
    while !text.is_char_boundary(offset) {
        offset -= 1;
    }
    let images = paragraph.images();
    let next = images.partition_point(|image| image.bytes.end <= offset);
    if let Some(image) = images.get(next)
        && image.bytes.start <= offset
    {
        return image.bytes.start;
    }
    if images[..next]
        .last()
        .is_some_and(|image| image.bytes.end == offset)
    {
        return offset;
    }
    let (before, after) = text.split_at(offset);
    if before.ends_with('\r') && after.starts_with('\n') {
        offset -= 1;
    }
    offset
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::document::{Image, Note, Paragraph};

    fn at(block: usize, offset: usize) -> TextPosition {
        TextPosition::new(block, offset)
    }

    #[test]
    fn a_position_outside_the_document_stands_for_the_nearest_one() {
        let document = Document::from_iter([
            Block::from(Paragraph::from("漢𠮷a")),
            Block::from(Image::new("image", None)),
            Block::PageBreak,
            Block::from(Paragraph::from("a\r\nb")),
        ]);
        for (position, expected) in [
            // At the boundaries of the characters.
            (at(0, 0), at(0, 0)),
            (at(0, 3), at(0, 3)),
            (at(0, 7), at(0, 7)),
            (at(0, 8), at(0, 8)),
            // In a character.
            (at(0, 1), at(0, 0)),
            (at(0, 2), at(0, 0)),
            (at(0, 5), at(0, 3)),
            // Past the end of the paragraph.
            (at(0, 9), at(0, 8)),
            (at(0, usize::MAX), at(0, 8)),
            // In a block without text.
            (at(1, 4), at(1, 0)),
            (at(2, 4), at(2, 0)),
            // In a line end of two characters.
            (at(3, 1), at(3, 1)),
            (at(3, 2), at(3, 1)),
            (at(3, 3), at(3, 3)),
            // Past the last block.
            (at(4, 0), at(3, 4)),
            (at(usize::MAX, usize::MAX), at(3, 4)),
        ] {
            assert_eq!(document.resolve(position), expected, "{position:?}");
        }
    }

    #[test]
    fn a_position_in_an_image_stands_for_its_start() {
        let image = || Image::new("image", None);
        let paragraph = Paragraph::from("a")
            .image("bcd", image())
            .image("\r", image())
            .text("\n");
        let document = Document::from_iter([Block::from(paragraph)]);
        for (offset, expected) in [(0, 0), (1, 1), (2, 1), (3, 1), (4, 4), (5, 5), (6, 6)] {
            assert_eq!(document.resolve(at(0, offset)), at(0, expected), "{offset}");
        }
    }

    #[test]
    fn a_position_in_a_note_stands_for_the_nearest_one_in_it() {
        let mut document = Document::from_iter([Block::from(Paragraph::from("山"))]);
        document.push_note("漢字");
        document.push_note(Note::default());
        for (position, expected) in [
            (
                TextPosition::in_note(0, 0, 4),
                TextPosition::in_note(0, 0, 3),
            ),
            (
                TextPosition::in_note(0, 0, 9),
                TextPosition::in_note(0, 0, 6),
            ),
            (
                TextPosition::in_note(0, 1, 0),
                TextPosition::in_note(0, 0, 6),
            ),
            (
                TextPosition::in_note(1, 2, 3),
                TextPosition::in_note(1, 0, 0),
            ),
            // Without the note.
            (TextPosition::in_note(2, 0, 0), at(0, 3)),
            (TextPosition::in_note(usize::MAX, 0, 0), at(0, 3)),
        ] {
            assert_eq!(document.resolve(position), expected, "{position:?}");
        }
    }

    #[test]
    fn a_range_is_in_the_body_or_in_one_note() {
        let (body, note) = (at(3, 1), TextPosition::in_note(0, 1, 2));
        assert!(body < note);
        let range = PositionRange::new(note, body);
        assert_eq!((range.start(), range.end()), (body, body));
        let range = PositionRange::new(TextPosition::in_note(1, 0, 0), note);
        assert_eq!((range.start(), range.end()), (note, note));
        let end = TextPosition::in_note(0, 2, 0);
        let range = PositionRange::new(end, note);
        assert_eq!((range.start(), range.end()), (note, end));
    }

    #[test]
    fn an_empty_document_has_one_position() {
        let document = Document::new();
        assert_eq!(document.end(), at(0, 0));
        assert_eq!(document.resolve(at(3, 5)), at(0, 0));
    }

    #[test]
    fn a_range_is_in_the_order_of_the_text() {
        let range = PositionRange::new(at(1, 2), at(0, 5));
        assert_eq!(range.start(), at(0, 5));
        assert_eq!(range.end(), at(1, 2));
        assert_eq!(range, PositionRange::new(at(0, 5), at(1, 2)));
        assert!(!range.is_empty());
        assert!(PositionRange::new(at(1, 2), at(1, 2)).is_empty());
    }
}
