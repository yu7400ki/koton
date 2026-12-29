use crate::document::{Block, Document};

/// A place between two characters. A position outside a document stands for the
/// nearest position in it, and one inside a character for the start of the character.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TextPosition {
    /// The index of the block in the document.
    pub block: usize,
    /// The number of UTF-8 bytes before the position in the block. It is 0 in an image and a page break.
    pub offset: usize,
}

impl TextPosition {
    /// Makes the position after `offset` UTF-8 bytes of the block at `block`.
    pub fn new(block: usize, offset: usize) -> Self {
        Self { block, offset }
    }
}

/// The text from one position to another. The order of the two arguments makes no difference.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct PositionRange {
    start: TextPosition,
    end: TextPosition,
}

impl PositionRange {
    /// Makes the range between two positions.
    pub fn new(a: TextPosition, b: TextPosition) -> Self {
        Self {
            start: a.min(b),
            end: a.max(b),
        }
    }

    /// Returns the lesser position.
    pub fn start(&self) -> TextPosition {
        self.start
    }

    /// Returns the greater position.
    pub fn end(&self) -> TextPosition {
        self.end
    }

    /// Returns whether the two positions are the same.
    pub fn is_empty(&self) -> bool {
        self.start == self.end
    }
}

impl Document {
    /// Returns the position in the document that `position` stands for.
    pub(crate) fn resolve(&self, position: TextPosition) -> TextPosition {
        let Some(block) = self.blocks().get(position.block) else {
            return self.end();
        };
        let offset = match block {
            Block::Paragraph(paragraph) => resolve_offset(paragraph.as_str(), position.offset),
            Block::Image(_) | Block::PageBreak => 0,
        };
        TextPosition {
            block: position.block,
            offset,
        }
    }
}

/// Returns the start of the character of `text` that `offset` is in. A `\r\n` is one character.
fn resolve_offset(text: &str, offset: usize) -> usize {
    let mut offset = offset.min(text.len());
    while !text.is_char_boundary(offset) {
        offset -= 1;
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
    use crate::document::{Image, Paragraph};

    fn at(block: usize, offset: usize) -> TextPosition {
        TextPosition { block, offset }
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
