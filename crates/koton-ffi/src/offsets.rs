//! The conversion between positions in UTF-8 bytes and in UTF-16 units.

use koton::{Block, Document, Note, TextPosition};

use crate::types::FfiPosition;

/// Returns the text of the block of `position`, or an empty one when it has none.
fn text_of(document: &Document, position: TextPosition) -> &str {
    let blocks = match position.note {
        Some(note) => document.notes().get(note).map_or(&[][..], Note::blocks),
        None => document.blocks(),
    };
    match blocks.get(position.block) {
        Some(Block::Paragraph(paragraph)) => paragraph.as_str(),
        Some(Block::Table(table)) => table.as_str(),
        _ => "",
    }
}

/// Returns `count`, which the limits of a layout keep in the range.
pub(crate) fn to_u32(count: usize) -> u32 {
    u32::try_from(count).unwrap_or(u32::MAX)
}

/// Returns the number of bytes in the first `units` UTF-16 units of `text`. A place in a surrogate
/// pair becomes the start of its character, and one after the end becomes the end.
pub(crate) fn to_byte(text: &str, mut units: usize) -> usize {
    for (offset, character) in text.char_indices() {
        let Some(rest) = units.checked_sub(character.len_utf16()) else {
            return offset;
        };
        units = rest;
    }
    text.len()
}

/// Returns `position` in bytes. The offset becomes the one that [`to_byte`] returns.
pub(crate) fn from_utf16(document: &Document, position: FfiPosition) -> TextPosition {
    let start = TextPosition {
        note: position.note.map(|note| note as usize),
        block: position.block as usize,
        offset: 0,
    };
    TextPosition {
        offset: to_byte(text_of(document, start), position.offset as usize),
        ..start
    }
}

/// Converts positions to UTF-16 units. A conversion takes time for the text between the position and
/// the one before it.
pub(crate) struct Utf16Cursor<'a> {
    document: &'a Document,
    position: TextPosition,
    units: usize,
}

impl<'a> Utf16Cursor<'a> {
    pub(crate) fn new(document: &'a Document) -> Self {
        Self {
            document,
            position: TextPosition::default(),
            units: 0,
        }
    }

    /// Returns the UTF-16 units before the character boundary `position` in its block.
    fn offset(&mut self, position: TextPosition) -> u32 {
        if (position.note, position.block) != (self.position.note, self.position.block) {
            self.position = TextPosition {
                offset: 0,
                ..position
            };
            self.units = 0;
        }
        let text = text_of(self.document, position);
        let units = |from: usize, to: usize| text[from..to].encode_utf16().count();
        if position.offset >= self.position.offset {
            self.units += units(self.position.offset, position.offset);
        } else {
            self.units -= units(position.offset, self.position.offset);
        }
        self.position = position;
        to_u32(self.units)
    }

    pub(crate) fn position(&mut self, position: TextPosition) -> FfiPosition {
        FfiPosition {
            note: position.note.map(to_u32),
            block: to_u32(position.block),
            offset: self.offset(position),
        }
    }
}

#[cfg(test)]
mod tests {
    use koton::{Image, Paragraph};

    use super::*;

    fn at(block: usize, offset: usize) -> TextPosition {
        TextPosition::new(block, offset)
    }

    fn units(block: u32, offset: u32) -> FfiPosition {
        let note = None;
        FfiPosition {
            note,
            block,
            offset,
        }
    }

    fn document() -> Document {
        let mut document = Document::new();
        document.push(
            Paragraph::new()
                .text("a𠮷")
                .ruby("葛\u{e0100}城", "かつらぎ")
                .text("か\u{3099}é\r\n👨‍👩‍👧"),
        );
        document.push(Image::new("", None));
        document.push(Block::PageBreak);
        document.push(Paragraph::new());
        document.push(Paragraph::from("𠮷𠮷"));
        document
    }

    #[test]
    fn every_character_boundary_makes_the_round_trip() {
        let document = document();
        let mut cursor = Utf16Cursor::new(&document);
        for block in 0..document.blocks().len() {
            let text = text_of(&document, at(block, 0));
            let boundaries = (0..=text.len()).filter(|&offset| text.is_char_boundary(offset));
            for offset in boundaries {
                let converted = cursor.position(at(block, offset));
                let expected = text[..offset].encode_utf16().count();
                assert_eq!(converted, units(block as u32, expected as u32));
                assert_eq!(from_utf16(&document, converted), at(block, offset));
            }
        }
    }

    #[test]
    fn a_cursor_moves_back() {
        let document = document();
        let mut cursor = Utf16Cursor::new(&document);
        for (position, expected) in [
            (at(4, 8), units(4, 4)),
            (at(4, 4), units(4, 2)),
            (at(4, 0), units(4, 0)),
            (at(0, 5), units(0, 3)),
            (at(0, 1), units(0, 1)),
        ] {
            assert_eq!(cursor.position(position), expected);
        }
    }

    #[test]
    fn a_cursor_tells_the_blocks_of_the_body_and_of_the_notes_apart() {
        let mut document = document();
        document.push_note("山𠮷川");
        document.push_note("𠮷𠮷");
        let mut cursor = Utf16Cursor::new(&document);
        for (position, expected) in [
            (at(0, 5), units(0, 3)),
            (TextPosition::in_note(0, 0, 7), units(0, 3)),
            (TextPosition::in_note(1, 0, 8), units(0, 4)),
            (TextPosition::in_note(0, 0, 10), units(0, 4)),
            (at(0, 5), units(0, 3)),
        ] {
            let note = position.note.map(|note| note as u32);
            let expected = FfiPosition { note, ..expected };
            assert_eq!(cursor.position(position), expected);
            assert_eq!(from_utf16(&document, expected), position);
        }
    }

    #[test]
    fn an_offset_outside_the_characters_stands_for_the_nearest_boundary() {
        let document = document();
        for (position, expected) in [
            // In a surrogate pair.
            (units(0, 2), at(0, 1)),
            (units(4, 1), at(4, 0)),
            (units(4, 3), at(4, 4)),
            // After the end.
            (units(4, 5), at(4, 8)),
            (units(4, u32::MAX), at(4, 8)),
            // In a block without text.
            (units(1, 7), at(1, 0)),
            (units(2, 7), at(2, 0)),
            (units(3, 7), at(3, 0)),
        ] {
            assert_eq!(from_utf16(&document, position), expected, "{position:?}");
        }
        let outside = from_utf16(&document, units(9, 1));
        assert_eq!(outside.block, 9);
    }
}
