//! The notes at the ends of the pages.
//!
//! The lines that share a page are a unit. A unit of the body is placed on a page that also has room
//! for the first unit of its last note and for all of the notes before that one. The notes of the page
//! that do not fit go on at the start of the notes of the next one.

use std::collections::VecDeque;
use std::ops::Deref;

use super::blocks::{BlockToPlace, take_places};
use super::places::{LineSpace, Places};
use crate::geometry::Rect;
use crate::typeset::UNDERLINE_THICKNESS;

/// The space between the line before the notes and their first line in ems of the notes.
const SPACE_AFTER_SEPARATOR: f32 = 0.75;

/// The length of the line before the notes as a part of the length of the lines.
const SEPARATOR_LENGTH: f32 = 1.0 / 3.0;

/// Blocks that share a page.
pub(super) type Unit<'a> = Vec<BlockToPlace<'a>>;

/// Divides `blocks` into units. `holds` states whether a page without anything else holds blocks.
///
/// A heading is in a unit with what follows it up to the first line of text or the first image, as
/// far as a page holds them. Every other line is in a unit of its own, except those in a figure and
/// those that take the places of a number of lines of the body.
pub(super) fn units<'a>(
    blocks: Vec<BlockToPlace<'a>>,
    holds: impl Fn(&[BlockToPlace<'a>]) -> bool,
) -> Vec<Unit<'a>> {
    let mut units = Vec::new();
    let mut blocks = VecDeque::from(blocks);
    while let Some(first) = blocks.front() {
        if first.is_heading() {
            let mut counts = vec![1];
            if let Some(index) = blocks.iter().position(BlockToPlace::has_content) {
                let rest = blocks[index].divide_after_text(&holds);
                if let Some(rest) = rest {
                    blocks.insert(index + 1, rest);
                }
                counts.insert(0, index + 1);
            }
            let slice = &*blocks.make_contiguous();
            if let Some(count) = counts.into_iter().find(|&count| holds(&slice[..count])) {
                units.push(blocks.drain(..count).collect());
                continue;
            }
        }
        if let Some(block) = blocks.pop_front() {
            units.extend(block.into_lines(&holds).map(|line| vec![line]));
        }
    }
    units
}

/// Returns the number of the units of notes that share the page with their marks. The units of each note
/// end at `note_ends` in those of all notes.
///
/// The last note needs only its first unit on the page, and the ones before it need all of theirs. If the
/// line with the marks `is_first` on the page, the first unit of the first note is enough.
pub(super) fn needed_count(note_ends: &[usize], is_first: bool) -> usize {
    match note_ends {
        [] => 0,
        [first, ..] if is_first => 1.min(*first),
        [.., before, last] => (before + 1).min(*last),
        [last] => 1.min(*last),
    }
}

/// The room for the notes at the ends of the pages.
pub(super) struct PageNotes {
    /// The places on a page without notes. The distances of the places of notes are not from the start
    /// of the page.
    empty: Places,
    space_before: LineSpace,
}

impl PageNotes {
    /// Returns the room for the notes on pages like `empty_page`, which has nothing. The font size of the
    /// notes is `font_size`. Returns `None` on a continuous surface.
    pub(super) fn new(empty_page: &Places, font_size: f32) -> Option<Self> {
        let space_before = LineSpace {
            thickness: UNDERLINE_THICKNESS * empty_page.font_size(),
            after: SPACE_AFTER_SEPARATOR * font_size,
        };
        Some(Self {
            empty: empty_page.for_notes(space_before)?,
            space_before,
        })
    }

    /// Returns the places on a page without notes.
    pub(super) fn empty_places(&self) -> &Places {
        &self.empty
    }

    /// Divides the blocks of a note into units. `empty_page` has nothing.
    ///
    /// The ends of pages in a figure are left out, because no page has room for the parts around one.
    pub(super) fn units<'a>(
        &self,
        mut note: Vec<BlockToPlace<'a>>,
        empty_page: &Places,
    ) -> Vec<Unit<'a>> {
        note.retain(|block| !matches!(block, BlockToPlace::PageEnd));
        units(note, |blocks| {
            let mut places = self.empty.clone();
            blocks.iter().all(|block| {
                block.take_places(&mut places);
                self.has_room(empty_page, &places)
            })
        })
    }

    /// Returns whether a page with the lines of `body` has room for `notes`.
    pub(super) fn has_room(&self, body: &Places, notes: &Places) -> bool {
        !notes.has_content() || body.has_room_for_notes(notes, self.space_before)
    }

    /// Returns a number of places. A page with fewer of them has no room for `notes` and the lines of `body`.
    pub(super) fn least_count(&self, body: &Places, notes: &Places) -> usize {
        let end = if notes.has_content() {
            body.end_with_notes(notes, self.space_before)
        } else {
            body.end_of_content()
        };
        body.count_to(end)
    }

    /// Returns whether the page of `body` has room for the notes that have `places` and for `units`.
    pub(super) fn holds<'a>(
        &self,
        body: &Places,
        mut places: Places,
        units: &[impl Deref<Target = Unit<'a>>],
    ) -> bool {
        self.has_room(body, &places)
            && units.iter().all(|unit| {
                take_places(unit, &mut places);
                self.has_room(body, &places)
            })
    }

    /// Returns how far the notes that have `places` are from them on the page of `body`, and the rectangle
    /// of the line before them. `is_before_break` states whether a page break or the end of the document
    /// follows the page.
    pub(super) fn position(
        &self,
        body: &Places,
        places: &Places,
        is_before_break: bool,
    ) -> (f32, Rect) {
        body.position_of_notes(places, self.space_before, SEPARATOR_LENGTH, is_before_break)
    }
}
