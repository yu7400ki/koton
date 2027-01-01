//! The blocks of a document that are ready for their places.

use std::collections::VecDeque;
use std::iter::{self, Peekable};
use std::{slice, vec};

use super::page_notes::Unit;
use super::places::{
    Area, CaptionLine, Figure, FigurePlaces, LineBeside, LinePlace, LineToPlace, Places, Together,
};
use super::table::{RowPlaces, RowToPlace, TablePlaces, TableToPlace};
use crate::document::{Image, NoteMark, ParagraphFormat};
use crate::geometry::Rect;
use crate::options::{Metrics, WritingMode};
use crate::position::TextPosition;
use crate::typeset::TextLine;

/// The composed notes of a mark.
#[derive(Clone)]
pub(super) struct ComposedNotes<'a> {
    /// The index of the mark in the paragraph.
    pub(super) mark: usize,
    pub(super) units: Vec<Unit<'a>>,
}

/// The composed lines of a paragraph, or a part of them.
#[derive(Clone)]
pub(super) struct ParagraphToPlace<'a> {
    pub(super) start: TextPosition,
    pub(super) note_marks: &'a [NoteMark],
    pub(super) lines: vec::IntoIter<TextLine>,
    /// The texts of the annotations, one after another, until the layout has them.
    pub(super) annotation_text: String,
    /// The start of the texts of the annotations in those of the layout.
    pub(super) annotation_start: usize,
    /// The characters of the lines without a glyph and their offsets, in the order of the text.
    pub(super) missing_characters: Peekable<vec::IntoIter<(usize, char)>>,
    /// The notes that belong on the pages of the lines, in the order of their marks.
    pub(super) page_notes: VecDeque<ComposedNotes<'a>>,
    pub(super) format: ParagraphFormat,
    pub(super) metrics: Metrics,
    pub(super) is_heading: bool,
    pub(super) sides: SidesAlong,
    /// The offset in the block of the end of the text, with the character between two cells after it.
    pub(super) end: usize,
    /// Whether the same text stands somewhere before.
    pub(super) is_repeated: bool,
}

/// The part of a page along the lines that is that of a column, or the part of a column that is that of a
/// line. Everything beside it is nearer to another one.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct SidesAlong {
    pub(super) start: f32,
    pub(super) end: f32,
}

impl SidesAlong {
    /// All of the page or of the column.
    pub(super) const WHOLE: Self = Self {
        start: f32::NEG_INFINITY,
        end: f32::INFINITY,
    };

    /// Returns the same part `distance` farther along the lines.
    pub(super) fn shifted(self, distance: f32) -> Self {
        Self {
            start: self.start + distance,
            end: self.end + distance,
        }
    }
}

/// A heading with the lines beside it.
#[derive(Clone)]
pub(super) struct CutInToPlace<'a> {
    pub(super) heading: ParagraphToPlace<'a>,
    /// The number of places that the heading takes.
    pub(super) place_count: usize,
    /// The paragraphs that start beside the heading.
    pub(super) beside: Vec<ParagraphToPlace<'a>>,
    /// The number of lines of the last one that are beside the heading.
    pub(super) last_count: usize,
    /// Whether the last one goes on after the heading.
    pub(super) is_passed: bool,
}

/// Where the lines of a [`CutInToPlace`] stand.
#[derive(Clone)]
pub(super) struct CutInPlaces {
    pub(super) heading: Vec<LinePlace>,
    /// The places of the lines beside the heading.
    pub(super) beside: Vec<LinePlace>,
    /// The part of the page with the heading and the lines beside it.
    pub(super) area: Rect,
}

/// An image with its captions.
#[derive(Clone)]
pub(super) struct FigureToPlace<'a> {
    /// The position of the image.
    pub(super) position: TextPosition,
    pub(super) image: &'a Image,
    pub(super) captions_before: Vec<ParagraphToPlace<'a>>,
    pub(super) captions_after: Vec<ParagraphToPlace<'a>>,
    /// The size of the image as a part of that without captions.
    pub(super) scale: f32,
    /// Whether another image follows directly.
    pub(super) is_before_image: bool,
    /// Whether neither a line nor an image follows.
    pub(super) is_last: bool,
}

/// A part of a document that needs a place.
#[derive(Clone)]
pub(super) enum BlockToPlace<'a> {
    Paragraph(ParagraphToPlace<'a>),
    Figure(FigureToPlace<'a>),
    CutIn(CutInToPlace<'a>),
    Table(TableToPlace<'a>),
    /// The number of places for lines of the body to leave empty, as far as the page has them.
    EmptyLines(usize),
    /// The end of a page inside a figure.
    PageEnd,
}

impl BlockToPlace<'_> {
    pub(super) fn is_heading(&self) -> bool {
        matches!(self, Self::Paragraph(paragraph) if paragraph.is_heading)
    }

    /// Returns whether the block has the text or the image that the headings before it belong to.
    pub(super) fn has_content(&self) -> bool {
        match self {
            Self::Paragraph(paragraph) => {
                !paragraph.is_heading && paragraph.first_line_with_text().is_some()
            }
            Self::Figure(_) | Self::CutIn(_) | Self::Table(_) => true,
            Self::EmptyLines(_) | Self::PageEnd => false,
        }
    }

    /// Takes the places of the block.
    pub(super) fn take_places(&self, places: &mut Places) -> BlockPlaces {
        match self {
            Self::Paragraph(paragraph) => BlockPlaces::Lines(paragraph.take_places(places)),
            Self::Figure(figure) => BlockPlaces::Figure(figure.take_places(places)),
            Self::CutIn(cut_in) => BlockPlaces::CutIn(cut_in.take_places(places)),
            Self::Table(table) => BlockPlaces::Table(places.place_table(table)),
            Self::EmptyLines(count) => {
                places.leave_empty(*count);
                BlockPlaces::Lines(Vec::new())
            }
            Self::PageEnd => {
                places.end_page();
                BlockPlaces::Lines(Vec::new())
            }
        }
    }

    /// Returns the first and the last page of the part of the block that shares a page with the headings
    /// before it, which is all of a heading. The block has `taken`, or is on `page` without a line.
    fn shared_pages(&self, taken: &BlockPlaces, page: usize) -> (usize, usize) {
        let page_of = |place: Option<&LinePlace>| place.map_or(page, |place| place.page);
        match (self, taken) {
            (Self::Paragraph(paragraph), BlockPlaces::Lines(lines)) => {
                let last = paragraph
                    .first_line_with_text()
                    .filter(|_| !paragraph.is_heading)
                    .and_then(|index| lines.get(index))
                    .or(lines.last());
                (page_of(lines.first()), page_of(last))
            }
            (_, BlockPlaces::Lines(lines)) => (page_of(lines.first()), page_of(lines.last())),
            (_, BlockPlaces::Figure(figure)) => (figure.page, figure.page),
            (_, BlockPlaces::CutIn(lines)) => (
                page_of(lines.heading.first()),
                page_of(lines.beside.first()),
            ),
            (_, BlockPlaces::Table(_)) => (page, page),
        }
    }
}

/// Where the parts of a [`BlockToPlace`] stand.
#[derive(Clone)]
pub(super) enum BlockPlaces {
    /// The places of the lines of a paragraph, or nothing for empty lines.
    Lines(Vec<LinePlace>),
    Figure(FigurePlaces),
    CutIn(CutInPlaces),
    Table(TablePlaces),
}

impl BlockPlaces {
    /// Returns the same places on `page` and `shift` farther across the lines of `mode`.
    pub(super) fn moved(self, page: usize, shift: f32, mode: WritingMode) -> Self {
        let line = |place: LinePlace| LinePlace {
            page,
            distance: place.distance + shift,
        };
        let lines = |places: Vec<LinePlace>| places.into_iter().map(line).collect();
        let rect = |rect: Rect| {
            rect.shifted(match mode {
                WritingMode::HorizontalTb => (0.0, shift),
                WritingMode::VerticalRl => (-shift, 0.0),
            })
        };
        match self {
            Self::Lines(places) => Self::Lines(lines(places)),
            Self::Table(places) => {
                let row = |row: RowPlaces| RowPlaces {
                    lines: lines(row.lines),
                    rules: row.rules.into_iter().map(rect).collect(),
                    area: rect(row.area),
                };
                Self::Table(TablePlaces {
                    before: lines(places.before),
                    header: places.header.into_iter().map(row).collect(),
                    rows: places.rows.into_iter().map(row).collect(),
                    after: lines(places.after),
                })
            }
            Self::Figure(places) => Self::Figure(FigurePlaces {
                before: lines(places.before),
                page,
                image: rect(places.image),
                after: lines(places.after),
            }),
            Self::CutIn(places) => Self::CutIn(CutInPlaces {
                heading: lines(places.heading),
                beside: lines(places.beside),
                area: rect(places.area),
            }),
        }
    }
}

impl<'a> BlockToPlace<'a> {
    /// Returns the last paragraph if the block ends with one.
    fn last_paragraph(&mut self) -> Option<&mut ParagraphToPlace<'a>> {
        match self {
            Self::Paragraph(paragraph) => Some(paragraph),
            Self::Figure(figure) => figure.captions_after.last_mut(),
            Self::CutIn(cut_in) => cut_in.beside.last_mut(),
            Self::Table(table) => table.captions_after.last_mut(),
            Self::EmptyLines(_) | Self::PageEnd => None,
        }
    }

    /// Returns the paragraphs of the block.
    pub(super) fn paragraphs_mut(&mut self) -> impl Iterator<Item = &mut ParagraphToPlace<'a>> {
        let mut rows: &mut [RowToPlace<'a>] = &mut [];
        let [before, paragraph, after]: [&mut [ParagraphToPlace<'a>]; 3] = match self {
            Self::Paragraph(paragraph) => [&mut [], slice::from_mut(paragraph), &mut []],
            Self::Figure(figure) => [
                &mut figure.captions_before,
                &mut [],
                &mut figure.captions_after,
            ],
            Self::CutIn(cut_in) => [
                slice::from_mut(&mut cut_in.heading),
                &mut cut_in.beside,
                &mut [],
            ],
            Self::Table(table) => {
                rows = &mut table.rows;
                [
                    &mut table.captions_before,
                    &mut [],
                    &mut table.captions_after,
                ]
            }
            Self::EmptyLines(_) | Self::PageEnd => [&mut [], &mut [], &mut []],
        };
        let cells = rows.iter_mut().flat_map(|row| &mut row.cells);
        before.iter_mut().chain(paragraph).chain(cells).chain(after)
    }

    /// Divides a paragraph after its first line with text, unless it takes the places of a number of
    /// lines of the body on a page that `holds` it. Returns the lines after that one.
    pub(super) fn divide_after_text(&mut self, holds: impl Fn(&[Self]) -> bool) -> Option<Self> {
        self.divide_span(holds);
        let Self::Paragraph(paragraph) = self else {
            return None;
        };
        let count = paragraph.first_line_with_text()? + 1;
        if paragraph.format.line_span.is_some() || count == paragraph.lines().len() {
            return None;
        }
        let first = paragraph.take_lines(count);
        Some(Self::Paragraph(std::mem::replace(paragraph, first)))
    }

    /// Lets the lines of a paragraph that takes the places of a number of lines of the body stand one
    /// after another when no page `holds` it.
    fn divide_span(&mut self, holds: impl Fn(&[Self]) -> bool) {
        let has_span =
            matches!(self, Self::Paragraph(paragraph) if paragraph.format.line_span.is_some());
        if has_span
            && !holds(slice::from_ref(self))
            && let Self::Paragraph(paragraph) = self
        {
            paragraph.format.line_span = None;
        }
    }

    /// Divides the block into its lines, except a figure and a paragraph that takes the places of a
    /// number of lines of the body on a page that `holds` it.
    pub(super) fn into_lines(
        mut self,
        holds: impl Fn(&[Self]) -> bool,
    ) -> impl Iterator<Item = Self> {
        self.divide_span(holds);
        let mut rest = Some(self);
        iter::from_fn(move || {
            if let Some(Self::Paragraph(paragraph)) = &mut rest
                && paragraph.format.line_span.is_none()
                && paragraph.lines().len() > 1
            {
                return Some(Self::Paragraph(paragraph.take_lines(1)));
            }
            rest.take()
        })
    }

    /// Divides the block into the parts that take places one after another on pages of `places`.
    pub(super) fn into_parts(self, places: &Places) -> Vec<Self> {
        match self {
            Self::Figure(figure) => figure.into_parts(places),
            Self::CutIn(cut_in) => cut_in.into_parts(),
            Self::Table(table) => table.into_parts(places),
            Self::Paragraph(_) | Self::EmptyLines(_) | Self::PageEnd => vec![self],
        }
    }

    /// Removes the empty lines before the block. Returns their number.
    pub(super) fn take_space_before(&mut self) -> usize {
        let first = match self {
            Self::Paragraph(paragraph) => Some(paragraph),
            Self::Figure(figure) => figure.captions_before.first_mut(),
            Self::CutIn(cut_in) => Some(&mut cut_in.heading),
            Self::Table(table) => table.captions_before.first_mut(),
            Self::EmptyLines(_) | Self::PageEnd => None,
        };
        first.map_or(0, |paragraph| {
            std::mem::take(&mut paragraph.format.lines_before) as usize
        })
    }

    /// Removes the empty lines after the block.
    pub(super) fn remove_space_after(&mut self) {
        if let Some(paragraph) = self.last_paragraph() {
            paragraph.format.lines_after = 0;
        }
    }
}

/// Divides `paragraphs` after the first `count` lines.
fn divided(
    mut paragraphs: Vec<ParagraphToPlace<'_>>,
    mut count: usize,
) -> [Vec<ParagraphToPlace<'_>>; 2] {
    let line_count = |paragraph: &ParagraphToPlace<'_>| paragraph.lines().len();
    let mut index = 0;
    while let Some(paragraph) = paragraphs.get(index)
        && line_count(paragraph) <= count
    {
        count -= line_count(paragraph);
        index += 1;
    }
    let mut rest = paragraphs.split_off(index);
    if count > 0
        && let Some(first) = rest.first_mut()
    {
        paragraphs.push(first.take_lines(count));
    }
    [paragraphs, rest]
}

impl<'a> FigureToPlace<'a> {
    /// Divides the figure into parts that a page of `places` holds each, as far as one holds a line.
    pub(super) fn into_parts(mut self, places: &Places) -> Vec<BlockToPlace<'a>> {
        let before = caption_lines(&self.captions_before);
        let after = caption_lines(&self.captions_after);
        let together = places.lines_together(self.image.size, &before, &after);
        self.scale = together.scale;
        let Together {
            before: near_before,
            after: near_after,
            ..
        } = together;
        let mut parts = Vec::new();
        let has_captions = near_before + near_after > 0;
        if near_before < before.len() {
            let count = before.len() - near_before;
            let [loose, near] = divided(std::mem::take(&mut self.captions_before), count);
            self.captions_before = near;
            parts.extend(loose.into_iter().map(BlockToPlace::Paragraph));
            parts.extend(has_captions.then_some(BlockToPlace::PageEnd));
        }
        let mut loose_after = Vec::new();
        if near_after < after.len() {
            let captions = std::mem::take(&mut self.captions_after);
            [self.captions_after, loose_after] = divided(captions, near_after);
            self.is_before_image = false;
        }
        parts.push(BlockToPlace::Figure(self));
        if !loose_after.is_empty() {
            parts.extend(has_captions.then_some(BlockToPlace::PageEnd));
            parts.extend(loose_after.into_iter().map(BlockToPlace::Paragraph));
        }
        parts
    }
}

impl<'a> CutInToPlace<'a> {
    /// Divides the last paragraph after the lines beside the heading.
    fn into_parts(mut self) -> Vec<BlockToPlace<'a>> {
        let whole = self.beside.split_last().map_or(&[][..], |(_, whole)| whole);
        let count: usize = whole.iter().map(|paragraph| paragraph.lines().len()).sum();
        let [beside, after] = divided(self.beside, count + self.last_count);
        self.beside = beside;
        let after = after.into_iter().map(|paragraph| {
            BlockToPlace::Paragraph(ParagraphToPlace {
                sides: SidesAlong::WHOLE,
                ..paragraph
            })
        });
        iter::once(BlockToPlace::CutIn(self)).chain(after).collect()
    }
}

impl CutInToPlace<'_> {
    /// Takes the places of the heading and the lines beside it, all of them on one page.
    fn take_places(&self, places: &mut Places) -> CutInPlaces {
        let start = places.clone();
        let taken = self.take_next_places(places);
        let page = taken.heading.first().map(|place| place.page);
        let share_page = taken.beside.iter().all(|place| Some(place.page) == page);
        if share_page {
            return taken;
        }
        *places = start;
        places.end_page();
        self.take_next_places(places)
    }

    fn take_next_places(&self, places: &mut Places) -> CutInPlaces {
        let beside = self.beside.first().and_then(ParagraphToPlace::first_beside);
        let area = self.heading.start_area(self.place_count, beside, places);
        let beside = self.beside.iter();
        let beside = beside.flat_map(|paragraph| paragraph.take_places(places));
        let beside = beside.collect();
        if !self.is_passed {
            places.end_area(&area);
        }
        CutInPlaces {
            heading: area.heading,
            beside,
            area: area.rect,
        }
    }
}

/// Returns the lines of `captions`.
pub(super) fn caption_lines(captions: &[ParagraphToPlace<'_>]) -> Vec<CaptionLine> {
    let lines = captions.iter().flat_map(ParagraphToPlace::caption_lines);
    lines.collect()
}

impl FigureToPlace<'_> {
    fn take_places(&self, places: &mut Places) -> FigurePlaces {
        places.place_figure(&Figure {
            size: self.image.size,
            scale: self.scale,
            before: caption_lines(&self.captions_before),
            after: caption_lines(&self.captions_after),
            is_before_image: self.is_before_image,
            is_last: self.is_last,
        })
    }
}

impl ParagraphToPlace<'_> {
    pub(super) fn lines(&self) -> &[TextLine] {
        self.lines.as_slice()
    }

    fn first_line_with_text(&self) -> Option<usize> {
        self.lines().iter().position(|line| line.has_text)
    }

    /// Takes the first `count` lines out of the paragraph. The lines that are left follow them without
    /// empty lines between them.
    pub(super) fn take_lines(&mut self, count: usize) -> Self {
        let lines: Vec<TextLine> = self.lines.by_ref().take(count).collect();
        let next_start = self.lines().first().map(|line| line.start_byte);
        let end = next_start.unwrap_or(usize::MAX);
        let missing = &mut self.missing_characters;
        let missing = iter::from_fn(|| missing.next_if(|&(offset, _)| offset < end));
        let missing: Vec<_> = missing.collect();
        let last_mark = lines.iter().rev().find_map(|line| line.note_marks.last());
        let notes = &mut self.page_notes;
        let of_lines =
            |notes: &ComposedNotes<'_>| last_mark.is_some_and(|last| notes.mark <= last.mark);
        let page_notes = iter::from_fn(|| match notes.front() {
            Some(next) if of_lines(next) => notes.pop_front(),
            _ => None,
        });
        let page_notes = page_notes.collect();
        let format = self.format.clone();
        self.format.lines_before = 0;
        Self {
            start: self.start,
            note_marks: self.note_marks,
            lines: lines.into_iter(),
            annotation_text: String::new(),
            annotation_start: self.annotation_start,
            missing_characters: missing.into_iter().peekable(),
            page_notes,
            format: ParagraphFormat {
                lines_after: 0,
                ..format
            },
            metrics: self.metrics,
            is_heading: self.is_heading,
            sides: self.sides,
            end: next_start.map_or(self.end, |next| self.start.offset + next),
            is_repeated: self.is_repeated,
        }
    }

    /// Returns the same lines for another place. The notes and the characters without a glyph are only
    /// at the first one.
    pub(super) fn repeated(&self) -> Self {
        Self {
            start: self.start,
            note_marks: self.note_marks,
            lines: self.lines().to_vec().into_iter(),
            annotation_text: String::new(),
            annotation_start: self.annotation_start,
            missing_characters: Vec::new().into_iter().peekable(),
            page_notes: VecDeque::new(),
            format: self.format.clone(),
            metrics: self.metrics,
            is_heading: self.is_heading,
            sides: self.sides,
            end: self.end,
            is_repeated: true,
        }
    }

    pub(super) fn take_places(&self, places: &mut Places) -> Vec<LinePlace> {
        places.place_paragraph(&self.format, self.metrics, self.lines_to_place())
    }

    pub(super) fn lines_to_place(&self) -> impl Iterator<Item = LineToPlace> + Clone {
        self.lines().iter().map(|line| LineToPlace {
            reach: line.reach,
            is_continued: line.is_continued,
        })
    }

    /// Returns the number of places of a page of `places` for the heading when other lines stand beside
    /// it, `least` at least, or `None` when a page does not have them.
    pub(super) fn count_of_area(&self, least: usize, places: &Places) -> Option<usize> {
        places.count_of_area(least, self.metrics, self.lines_to_place())
    }

    /// Takes `count` places for the heading, which the next lines stand beside. The first of them is
    /// `beside`, if it is known.
    pub(super) fn start_area(
        &self,
        count: usize,
        beside: Option<LineBeside>,
        places: &mut Places,
    ) -> Area {
        let spaces = self.format.lines_before as usize;
        places.start_area(count, spaces, self.metrics, self.lines_to_place(), beside)
    }

    /// Returns the first line for a place beside a heading.
    fn first_beside(&self) -> Option<LineBeside> {
        Some(LineBeside {
            metrics: self.metrics,
            reach: self.lines().first()?.reach,
            spaces_before: self.format.lines_before as usize,
        })
    }

    /// Takes the places of the lines. Returns the number of those that stand beside the heading of
    /// `area`.
    pub(super) fn take_places_beside(&self, area: &Area, places: &mut Places) -> usize {
        let taken = self.take_places(places);
        let reaches = self.lines().iter().map(|line| line.reach);
        places.count_beside(area, &self.metrics, reaches, &taken)
    }

    fn caption_lines(&self) -> impl Iterator<Item = CaptionLine> {
        let lines = self.lines();
        let spaces = |is_there: bool, count: u32| if is_there { count as usize } else { 0 };
        lines
            .iter()
            .enumerate()
            .map(move |(index, line)| CaptionLine {
                metrics: self.metrics,
                reach: line.reach,
                spaces_before: spaces(index == 0, self.format.lines_before),
                spaces_after: spaces(index + 1 == lines.len(), self.format.lines_after),
            })
    }
}

/// Takes the places of `blocks` one after another.
pub(super) fn take_places(blocks: &[BlockToPlace<'_>], places: &mut Places) -> Vec<BlockPlaces> {
    let taken = blocks.iter().map(|block| block.take_places(places));
    taken.collect()
}

/// Takes the places of `blocks`, of which only the last one can have the text or the image that the headings
/// among them belong to. A heading starts a page if it does not share the current one with what follows it.
pub(super) fn place_blocks(blocks: &[BlockToPlace<'_>], places: &mut Places) -> Vec<BlockPlaces> {
    let mut taken = Vec::new();
    let mut rest = blocks;
    while let Some(first) = rest.first() {
        let count = if first.is_heading() {
            find_page_of_heading(rest, places)
        } else {
            1
        };
        let (group, next) = rest.split_at(count);
        taken.extend(take_places(group, places));
        rest = next;
    }
    taken
}

/// Ends the page of `places` if the heading that `blocks` start with has to start one. Returns the number of
/// the blocks that share the page with it.
///
/// The heading shares a page with all of `blocks` if the last one has content and a page holds them.
/// Otherwise, its own lines share a page if one holds them.
fn find_page_of_heading(blocks: &[BlockToPlace<'_>], places: &mut Places) -> usize {
    let has_content = blocks.last().is_some_and(BlockToPlace::has_content);
    let groups = [has_content.then_some(blocks), blocks.get(..1)];
    for group in groups.into_iter().flatten() {
        if share_page(group, places.clone()) {
            return group.len();
        }
        let mut next_page = places.clone();
        next_page.end_page();
        if share_page(group, next_page.clone()) {
            *places = next_page;
            return group.len();
        }
    }
    1
}

/// Returns whether `blocks` start on one page of `places`, and whether the headings among them end on
/// it as well.
fn share_page(blocks: &[BlockToPlace<'_>], mut places: Places) -> bool {
    let mut page = None;
    blocks.iter().all(|block| {
        let taken = block.take_places(&mut places);
        let (first, last) = block.shared_pages(&taken, places.page());
        let page = *page.get_or_insert(first);
        (first, last) == (page, page)
    })
}
