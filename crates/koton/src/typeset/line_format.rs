//! The places of the lines of a paragraph along the lines.

use super::line::{Justification, Measure, whole_ems};
use crate::document::ParagraphFormat;

/// Where the lines of a paragraph end.
#[derive(Debug, Clone, Copy)]
pub(crate) enum Alignment {
    Justify(Justification),
    Start,
    Center,
    End,
}

impl Alignment {
    /// Returns how the lines reach the same end, or `None` when they do not.
    pub(super) fn justification(self) -> Option<Justification> {
        match self {
            Self::Justify(justification) => Some(justification),
            Self::Start | Self::Center | Self::End => None,
        }
    }

    /// Returns the same alignment for lines that no mark hangs from.
    pub(crate) fn without_hanging(self) -> Self {
        match self {
            Self::Justify(justification) => Self::Justify(Justification {
                hangs: false,
                ..justification
            }),
            Self::Start | Self::Center | Self::End => self,
        }
    }

    /// Returns the part of the room that a short line leaves before its start.
    fn room_before(self) -> f32 {
        match self {
            Self::Justify(_) | Self::Start => 0.0,
            Self::Center => 0.5,
            Self::End => 1.0,
        }
    }
}

/// The indents of the lines of a paragraph.
#[derive(Debug, Clone, Copy)]
struct Indents {
    /// The spaces before and after all lines in ems of the body.
    start: f32,
    end: f32,
    /// The spaces before the first line and the others in ems of the paragraph.
    first: f32,
    rest: f32,
}

impl Indents {
    const NONE: Self = Self {
        start: 0.0,
        end: 0.0,
        first: 0.0,
        rest: 0.0,
    };

    fn of(format: &ParagraphFormat) -> Self {
        Self {
            start: format.indent,
            end: format.end_indent,
            first: format.first_indent,
            rest: format.rest_indent,
        }
    }
}

/// The part of the length of a line that its characters have to fit in.
#[derive(Debug, Clone, Copy)]
pub(super) struct LineArea {
    /// The distance from the edge of the page.
    start: f32,
    pub(super) measure: Measure,
}

impl LineArea {
    /// Returns the area of the lines with the indent `own_indent` in addition to those of all lines
    /// of `indents`.
    ///
    /// The area holds one character at least, if the line does. The end indent gets shorter for it
    /// before the others do. The part of an em that justified lines cannot fill is at their end, or at
    /// the start of characters that are smaller than those of the body.
    fn new(
        indents: Indents,
        own_indent: f32,
        measure: Measure,
        em: f32,
        alignment: Alignment,
    ) -> Self {
        let body = measure.font_size;
        let whole_room = measure.length - indents.start * body - indents.end * body;
        let ems = whole_ems(whole_room, em);
        let room = match alignment {
            Alignment::Justify(_) if ems >= 1.0 && ems.is_finite() => ems * em,
            _ => whole_room,
        };
        let rest = if em < body {
            (whole_room - room).max(0.0)
        } else {
            0.0
        };
        let start = indents.start * body + rest + own_indent * em;
        let length = room - own_indent * em;
        let (start, length) = if whole_ems(length, em) < 1.0 {
            let least = em.min(measure.length);
            (start.min(measure.length - least), least)
        } else {
            (start, length)
        };
        Self {
            start,
            measure: Measure {
                length,
                font_size: em,
            },
        }
    }

    /// Returns an area with nothing before it.
    pub(super) fn of_measure(measure: Measure) -> Self {
        Self {
            start: 0.0,
            measure,
        }
    }

    /// Returns the start of a line of `length`.
    pub(super) fn line_start(&self, length: f32, alignment: Alignment) -> f32 {
        let room = (self.measure.length - length).max(0.0);
        self.start + room * alignment.room_before()
    }
}

/// The areas of the first line of a paragraph and of the others.
#[derive(Debug, Clone, Copy)]
struct ParagraphAreas {
    first: LineArea,
    rest: LineArea,
}

impl ParagraphAreas {
    /// Returns the areas of the lines of a paragraph with `indents` that have `measure` after `start`.
    fn new(
        start: f32,
        indents: Indents,
        measure: Measure,
        font_size: f32,
        alignment: Alignment,
    ) -> Self {
        let area = |own_indent| {
            let area = LineArea::new(indents, own_indent, measure, font_size, alignment);
            LineArea {
                start: area.start + start,
                ..area
            }
        };
        Self {
            first: area(indents.first),
            rest: area(indents.rest),
        }
    }

    fn of_line(&self, index: usize) -> LineArea {
        if index == 0 { self.first } else { self.rest }
    }
}

/// The part before the first lines of a paragraph that something beside them takes.
#[derive(Debug, Clone, Copy)]
pub(crate) struct SpaceBeside {
    /// The length along the lines.
    pub(crate) length: f32,
    /// The number of the lines, one at least.
    pub(crate) line_count: usize,
}

/// What the places of the lines of a paragraph depend on.
#[derive(Debug, Clone, Copy)]
struct Room {
    /// The start of the lines without indents.
    start: f32,
    indents: Indents,
    measure: Measure,
    font_size: f32,
    beside: Option<SpaceBeside>,
}

/// The places of the lines of a paragraph.
#[derive(Debug, Clone, Copy)]
pub(crate) struct LineFormat {
    room: Room,
    areas: ParagraphAreas,
    /// The number of lines beside something, and their areas.
    beside: Option<(usize, ParagraphAreas)>,
    /// The index in the paragraph of the next line.
    next: usize,
    pub(super) alignment: Alignment,
    /// Whether the last line starts at the start of its place, whatever `alignment` is.
    pub(super) is_last_at_start: bool,
}

impl LineFormat {
    /// Returns the places of the lines of a paragraph with `format` whose characters of `font_size`
    /// have to fit in `measure`, which is that of the body. `beside` takes a part of the first lines.
    pub(crate) fn new(
        format: &ParagraphFormat,
        measure: Measure,
        font_size: f32,
        alignment: Alignment,
        beside: Option<SpaceBeside>,
    ) -> Self {
        let room = Room {
            start: 0.0,
            indents: Indents::of(format),
            measure,
            font_size,
            beside,
        };
        Self::in_room(room, alignment)
    }

    fn in_room(room: Room, alignment: Alignment) -> Self {
        let areas_after = |space: f32| {
            let measure = Measure {
                length: room.measure.length - space,
                ..room.measure
            };
            let start = room.start + space;
            ParagraphAreas::new(start, room.indents, measure, room.font_size, alignment)
        };
        let beside = room.beside;
        Self {
            room,
            areas: areas_after(0.0),
            beside: beside.map(|space| (space.line_count, areas_after(space.length))),
            next: 0,
            alignment,
            is_last_at_start: false,
        }
    }

    /// Returns the places of the lines of a paragraph with `format` whose characters of `font_size`
    /// have to fit in `measure` after `start`.
    pub(crate) fn after_start(
        start: f32,
        format: &ParagraphFormat,
        measure: Measure,
        font_size: f32,
        alignment: Alignment,
    ) -> Self {
        let room = Room {
            start,
            indents: Indents::of(format),
            measure,
            font_size,
            beside: None,
        };
        Self::in_room(room, alignment)
    }

    /// Returns the format of lines that have `length` for characters of `font_size` after `start`.
    pub(super) fn of_length(start: f32, length: f32, font_size: f32, alignment: Alignment) -> Self {
        let measure = Measure { length, font_size };
        let area = LineArea { start, measure };
        Self {
            room: Room {
                start,
                indents: Indents::NONE,
                measure,
                font_size,
                beside: None,
            },
            areas: ParagraphAreas {
                first: area,
                rest: area,
            },
            beside: None,
            next: 0,
            alignment,
            is_last_at_start: false,
        }
    }

    /// Returns the format of the same lines with the last one at the start of its place, or `None` when all
    /// lines are there.
    pub(super) fn with_last_at_start(self) -> Option<Self> {
        (self.alignment.room_before() > 0.0).then_some(Self {
            is_last_at_start: true,
            ..self
        })
    }

    /// Returns the format of the same lines with text that ends `indent` ems of the body before their ends.
    pub(super) fn aligned_to_end(self, indent: f32) -> Self {
        let mut room = self.room;
        room.indents.end += indent;
        Self {
            next: self.next,
            ..Self::in_room(room, Alignment::End)
        }
    }

    /// Returns the format of the lines after the first `count` ones.
    pub(super) fn after(self, count: usize) -> Self {
        Self {
            next: self.next + count,
            ..self
        }
    }

    /// Returns the length of the shortest line that the characters can fill.
    pub(super) fn least_length(&self) -> f32 {
        self.lengths().fold(f32::INFINITY, f32::min)
    }

    /// Returns the length of the longest line.
    pub(super) fn greatest_length(&self) -> f32 {
        self.lengths().fold(0.0, f32::max)
    }

    /// Returns the lengths of the next line, the one after it, and those that are beside nothing.
    fn lengths(&self) -> impl Iterator<Item = f32> {
        let areas = [self.area(0), self.area(1), self.areas.rest];
        areas.into_iter().map(|area| area.measure.length)
    }

    /// Returns the area of the line at `index` in those from the next one.
    pub(super) fn area(&self, index: usize) -> LineArea {
        let index = self.next + index;
        match &self.beside {
            Some((count, beside)) if index < *count => beside.of_line(index),
            _ => self.areas.of_line(index),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const EM: f32 = 16.0;

    /// Returns the starts and the ends of the first line and of the others in ems, on lines of
    /// `ems`.
    fn areas(format: ParagraphFormat, ems: f32, alignment: Alignment) -> [(f32, f32); 2] {
        let measure = Measure {
            length: ems * EM,
            font_size: EM,
        };
        let format = LineFormat::new(&format, measure, EM, alignment, None);
        [0, 1].map(|index| {
            let area = format.area(index);
            (area.start / EM, (area.start + area.measure.length) / EM)
        })
    }

    fn justified() -> Alignment {
        Alignment::Justify(Justification::default())
    }

    #[test]
    fn indents_move_the_ends_of_the_lines() {
        let format = ParagraphFormat::new;
        for (format, expected) in [
            (format(), [(0.0, 10.0), (0.0, 10.0)]),
            (format().with_indent(2.0), [(2.0, 10.0), (2.0, 10.0)]),
            (format().with_end_indent(3.0), [(0.0, 7.0), (0.0, 7.0)]),
            (format().with_first_indent(1.0), [(1.0, 10.0), (0.0, 10.0)]),
            (format().with_rest_indent(1.5), [(0.0, 10.0), (1.5, 10.0)]),
            (
                format()
                    .with_indent(2.0)
                    .with_end_indent(1.0)
                    .with_first_indent(0.5)
                    .with_rest_indent(3.0),
                [(2.5, 9.0), (5.0, 9.0)],
            ),
        ] {
            for alignment in [
                justified(),
                Alignment::Start,
                Alignment::Center,
                Alignment::End,
            ] {
                assert_eq!(areas(format.clone(), 10.0, alignment), expected);
            }
        }
    }

    #[test]
    fn a_part_of_an_em_is_left_at_the_end_of_justified_lines() {
        let format = ParagraphFormat::new()
            .with_indent(1.5)
            .with_end_indent(0.25)
            .with_first_indent(0.5);
        let areas = |alignment| areas(format.clone(), 10.0, alignment);
        assert_eq!(areas(justified()), [(2.0, 9.5), (1.5, 9.5)]);
        for alignment in [Alignment::Start, Alignment::Center, Alignment::End] {
            assert_eq!(areas(alignment), [(2.0, 9.75), (1.5, 9.75)]);
        }
    }

    #[test]
    fn a_line_has_room_for_a_character() {
        let format = |indent, end_indent, first_indent| {
            ParagraphFormat::new()
                .with_indent(indent)
                .with_end_indent(end_indent)
                .with_first_indent(first_indent)
        };
        for (format, ems, expected) in [
            (format(3.0, 1.0, 0.0), 5.0, [(3.0, 4.0), (3.0, 4.0)]),
            // The end indent gives its room first.
            (format(3.0, 2.0, 0.0), 5.0, [(3.0, 4.0), (3.0, 4.0)]),
            (format(3.0, 9.0, 1.0), 5.0, [(4.0, 5.0), (3.0, 4.0)]),
            (format(5.0, 0.0, 2.0), 5.0, [(4.0, 5.0), (4.0, 5.0)]),
            (format(2.0, 0.0, 9.0), 5.0, [(4.0, 5.0), (2.0, 5.0)]),
            (format(1.0, 1.0, 1.0), 0.5, [(0.0, 0.5), (0.0, 0.5)]),
            (
                format(f32::MAX, f32::MAX, f32::MAX),
                5.0,
                [(4.0, 5.0), (4.0, 5.0)],
            ),
        ] {
            for alignment in [justified(), Alignment::Start, Alignment::End] {
                assert_eq!(
                    areas(format.clone(), ems, alignment),
                    expected,
                    "{format:?}"
                );
            }
        }
    }
}
