//! The composition of paragraphs into lines.
//!
//! Lines are composed from the start of the first line, without regard to
//! their place on a page. [`crate::layout`] puts them there.

mod annotation;
mod character_class;
mod cluster;
mod combined;
mod cut_in;
mod dash;
mod fonts;
mod glyph_cache;
mod line;
mod line_break;
mod line_format;
mod measures;
mod note_mark;
mod orientation;
mod outline;
#[cfg(test)]
mod random_text_tests;
mod ruby;
mod script;
mod script_position;
mod section;
mod shape;
mod sized_image;
mod spacing;
mod stand_in;
mod style;
#[cfg(test)]
mod substitution_tests;
#[cfg(test)]
pub(crate) mod test_support;
mod warichu;
mod word;

pub(crate) use annotation::{LineGlyph, UNDERLINE_THICKNESS};
pub(crate) use cut_in::{CutInHeading, compose_cut_in_heading};
pub(crate) use fonts::LayoutFonts;
pub(crate) use line::{Justification, Measure, ems_for, whole_ems};
pub(crate) use line_break::{
    ComposedParagraph, LineCharacter, LineReach, LineRow, TextLine, line_segmenter,
};
pub(crate) use line_format::{Alignment, LineFormat, SpaceBeside};
pub(crate) use measures::Measures;
pub(crate) use orientation::GlyphPlacement;
pub(crate) use section::{compose_paragraph, measure_paragraph};
pub(crate) use shape::ShapingFont;
pub(crate) use style::{FontSizes, TextStyle};
