//! The notes at the ends of the pages.
//!
//! The lines that share a page are a unit. A unit of the body is placed on a page that also has room
//! for the first unit of its last note and for all of the notes before that one. The notes of the page
//! that do not fit go on at the start of the notes of the next one.

use std::collections::VecDeque;

use super::blocks::{BlockPlaces, BlockToPlace};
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

/// Takes the places of `unit`.
fn take_places(unit: &[BlockToPlace<'_>], places: &mut Places) -> Vec<BlockPlaces> {
    unit.iter().map(|block| block.take_places(places)).collect()
}

/// The notes of the current page and those that wait for a page.
pub(super) struct PageNotes<'a> {
    /// The places on a page without notes. The distances of the places of notes are not from the start
    /// of the page.
    empty: Places,
    places: Places,
    on_page: Vec<(BlockToPlace<'a>, BlockPlaces)>,
    waiting: VecDeque<Unit<'a>>,
    space_before: LineSpace,
}

/// The notes of a page and where they stand.
pub(super) struct NotesOnPage<'a> {
    pub(super) blocks: Vec<(BlockToPlace<'a>, BlockPlaces)>,
    /// How far the notes are from their places.
    pub(super) shift: f32,
    /// The rectangle of the line before the notes.
    pub(super) separator: Rect,
}

impl<'a> PageNotes<'a> {
    /// Returns the notes for the pages of `body`, which has none yet. The font size of the notes is
    /// `font_size`. Returns `None` on a continuous surface.
    pub(super) fn new(body: &Places, font_size: f32) -> Option<Self> {
        let space_before = LineSpace {
            thickness: UNDERLINE_THICKNESS * body.font_size(),
            after: SPACE_AFTER_SEPARATOR * font_size,
        };
        let empty = body.for_notes(space_before)?;
        Some(Self {
            places: empty.clone(),
            empty,
            on_page: Vec::new(),
            waiting: VecDeque::new(),
            space_before,
        })
    }

    /// Returns the places on a page without notes.
    pub(super) fn empty_places(&self) -> &Places {
        &self.empty
    }

    pub(super) fn has_waiting(&self) -> bool {
        !self.waiting.is_empty()
    }

    /// Returns whether the current page has no notes.
    pub(super) fn is_page_empty(&self) -> bool {
        self.on_page.is_empty()
    }

    /// Divides the blocks of a note into units. `empty_page` has nothing.
    ///
    /// The ends of pages in a figure are left out, because no page has room for the parts around one.
    pub(super) fn units(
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
    fn has_room(&self, body: &Places, notes: &Places) -> bool {
        !notes.has_content() || body.has_room_for_notes(notes, self.space_before)
    }

    /// Returns whether the page has room for its notes beside `body`, which ends with a unit that has
    /// the marks of `notes`.
    ///
    /// The last of `notes` needs only its first unit on the page, and the ones before it need all of
    /// theirs. If the unit of the body `is_first` on the page, the first unit of the first note is
    /// enough.
    pub(super) fn has_room_for(
        &self,
        body: &Places,
        notes: &[Vec<Unit<'a>>],
        is_first: bool,
    ) -> bool {
        self.holds_after(self.places.clone(), body, notes, is_first)
    }

    /// Returns whether a page without other notes has room for `notes` beside `body`.
    pub(super) fn holds(&self, body: &Places, notes: &[&[Unit<'a>]]) -> bool {
        self.holds_after(self.empty.clone(), body, notes, false)
    }

    /// Returns whether the page of `body` has room for the notes that have `places` and for `notes`.
    fn holds_after(
        &self,
        mut places: Places,
        body: &Places,
        notes: &[impl AsRef<[Unit<'a>]>],
        is_first: bool,
    ) -> bool {
        let (whole, begun) = match notes {
            [] => (notes, None),
            [first, ..] if is_first => (&notes[..0], first.as_ref().first()),
            [whole @ .., last] => (whole, last.as_ref().first()),
        };
        let whole = whole.iter().flat_map(|units| units.as_ref());
        self.has_room(body, &places)
            && whole.chain(begun).all(|unit| {
                take_places(unit, &mut places);
                self.has_room(body, &places)
            })
    }

    /// Lets `notes` wait for places after those that wait already.
    pub(super) fn push(&mut self, notes: Vec<Vec<Unit<'a>>>) {
        self.waiting.extend(notes.into_iter().flatten());
    }

    /// Places the waiting notes on the page of `body` as far as it has room. A page without anything
    /// takes a unit in any case.
    pub(super) fn place_waiting(&mut self, body: &Places) {
        while let Some(unit) = self.waiting.front() {
            // The notes of a page do not start with empty lines.
            if self.is_page_empty() && matches!(unit[..], [BlockToPlace::EmptyLines(_)]) {
                self.waiting.pop_front();
                continue;
            }
            let mut places = self.places.clone();
            let taken = take_places(unit, &mut places);
            let is_alone = !body.has_content() && self.is_page_empty();
            if !is_alone && !self.has_room(body, &places) {
                break;
            }
            self.places = places;
            if let Some(unit) = self.waiting.pop_front() {
                self.on_page.extend(unit.into_iter().zip(taken));
            }
        }
    }

    /// Takes the notes of the page of `body`, if there are any. The next ones are on another page.
    /// `is_before_break` states whether a page break or the end of the document follows the page.
    pub(super) fn take_page(
        &mut self,
        body: &Places,
        is_before_break: bool,
    ) -> Option<NotesOnPage<'a>> {
        let places = std::mem::replace(&mut self.places, self.empty.clone());
        if self.on_page.is_empty() {
            return None;
        }
        let (shift, separator) = body.position_of_notes(
            &places,
            self.space_before,
            SEPARATOR_LENGTH,
            is_before_break,
        );
        Some(NotesOnPage {
            blocks: std::mem::take(&mut self.on_page),
            shift,
            separator,
        })
    }
}
