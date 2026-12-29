//! The places of the lines of a paragraph along the lines.

use super::line::{Justification, Measure};

/// Where the lines of a paragraph end.
#[derive(Debug, Clone, Copy)]
pub(crate) enum Alignment {
    Justify(Justification),
    Start,
}

/// The part of the length of a line that its characters have to fit in.
#[derive(Debug, Clone, Copy)]
pub(super) struct LineArea {
    /// The distance from the edge of the page.
    pub(super) start: f32,
    pub(super) measure: Measure,
}

/// The places of the lines of a paragraph.
#[derive(Debug, Clone, Copy)]
pub(crate) struct LineFormat {
    area: LineArea,
    alignment: Alignment,
}

impl LineFormat {
    /// Returns the format of lines that fill `measure`.
    pub(crate) fn new(measure: Measure, alignment: Alignment) -> Self {
        Self {
            area: LineArea {
                start: 0.0,
                measure,
            },
            alignment,
        }
    }

    /// Returns the area of every line.
    pub(super) fn area(&self) -> LineArea {
        self.area
    }

    /// Returns how the lines reach the same end, or `None` when they do not.
    pub(super) fn justification(&self) -> Option<Justification> {
        match self.alignment {
            Alignment::Justify(justification) => Some(justification),
            Alignment::Start => None,
        }
    }
}
