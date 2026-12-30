//! The values that cross the boundary, and their conversion from and to those of `koton`.

use std::fmt;

use koton::{
    Decoration, Document, Emphasis, Frame, GlyphOrientation, Image, LayoutError, LayoutOptions,
    LineAdjustment, Metrics, Paragraph, Rect, Role, Size, Substitution, TextAlignment,
    TextOrientation, WritingMode,
};

use crate::offsets::to_u32;

#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct FfiVariation {
    pub tag: String,
    pub value: f32,
}

#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct FfiOptions {
    pub font_size: f32,
    pub line_height: f32,
    pub alignment: FfiAlignment,
    pub line_adjustment: FfiLineAdjustment,
    pub hanging_punctuation: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, uniffi::Enum)]
pub enum FfiAlignment {
    Justify,
    Start,
}

#[derive(Debug, Clone, Copy, PartialEq, uniffi::Enum)]
pub enum FfiLineAdjustment {
    LeastChange,
    ShrinkFirst,
}

#[derive(Debug, Clone, Copy, PartialEq, uniffi::Enum)]
pub enum FfiWritingMode {
    HorizontalTb,
    VerticalRl,
}

#[derive(Debug, Clone, PartialEq, uniffi::Enum)]
pub enum FfiFrame {
    Page {
        mode: FfiWritingMode,
        width: f32,
        height: f32,
    },
    Grid {
        mode: FfiWritingMode,
        characters: u32,
        lines: u32,
    },
    Continuous {
        line_length: f32,
    },
}

#[derive(Debug, Clone, PartialEq, uniffi::Enum)]
pub enum FfiBlock {
    Paragraph { runs: Vec<FfiRun> },
    Image { image: FfiImage },
    PageBreak,
}

/// `id` finds the image again in the document of the caller.
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct FfiImage {
    pub id: u32,
    pub width: Option<f32>,
    pub height: Option<f32>,
}

#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct FfiRun {
    pub text: String,
    pub ruby: Option<String>,
    pub emphasis: Option<FfiEmphasis>,
    /// `None` leaves the orientation to the rules for words.
    pub orientation: Option<FfiTextOrientation>,
}

#[derive(Debug, Clone, Copy, PartialEq, uniffi::Enum)]
pub enum FfiEmphasis {
    Standard,
}

#[derive(Debug, Clone, Copy, PartialEq, uniffi::Enum)]
pub enum FfiTextOrientation {
    Upright,
    Sideways,
}

/// `offset` counts UTF-16 units.
#[derive(Debug, Clone, Copy, PartialEq, uniffi::Record)]
pub struct FfiPosition {
    pub block: u32,
    pub offset: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, uniffi::Record)]
pub struct FfiRect {
    pub left: f32,
    pub top: f32,
    pub right: f32,
    pub bottom: f32,
}

#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct FfiMetrics {
    pub font_size: f32,
    pub line_height: f32,
    pub annotation_band: f32,
    pub character_band: f32,
    pub character_ascent: f32,
}

/// What the caller keeps of a layout.
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct FfiLists {
    pub metrics: FfiMetrics,
    pub page_width: f32,
    pub page_height: f32,
    pub is_blank: bool,
    /// The first line of each page, and the number of lines at the end.
    pub page_starts: Vec<u32>,
    pub lines: Vec<FfiLine>,
    pub runs: Vec<FfiGlyphRun>,
    pub shapes: Vec<FfiShape>,
    pub images: Vec<FfiPlacedImage>,
    pub missing: Vec<FfiMissingCharacter>,
}

#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct FfiLine {
    pub start: FfiPosition,
    pub rect: FfiRect,
}

#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct FfiGlyphRun {
    pub font_index: u32,
    pub size: f32,
    pub role: FfiRole,
    pub orientation: FfiGlyphOrientation,
    pub glyph_count: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, uniffi::Enum)]
pub enum FfiRole {
    Body,
    Ruby,
    Emphasis,
}

#[derive(Debug, Clone, Copy, PartialEq, uniffi::Enum)]
pub enum FfiGlyphOrientation {
    Upright,
    Sideways,
}

#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct FfiShape {
    pub is_ellipse: bool,
    pub role: FfiRole,
    pub line: u32,
    pub rect: FfiRect,
}

#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct FfiPlacedImage {
    pub id: u32,
    pub position: FfiPosition,
    pub line: u32,
    pub rect: FfiRect,
}

#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct FfiMissingCharacter {
    pub code_point: u32,
    pub position: FfiPosition,
}

#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct FfiHit {
    pub position: FfiPosition,
    pub character_start: FfiPosition,
    pub character_end: FfiPosition,
    pub line: u32,
    pub is_inside: bool,
}

#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct FfiLineRect {
    pub page: u32,
    pub line: u32,
    pub rect: FfiRect,
}

#[derive(Debug, Clone, Copy, PartialEq, uniffi::Enum)]
pub enum FfiSubstitution {
    EmphasisMark,
    Dash,
    LongDash,
    VerticalForms,
    VerticalMetrics,
    LineMetrics,
    UprightGroups,
    PunctuationWidth,
}

#[derive(Debug, Clone, PartialEq, uniffi::Error)]
pub enum FfiError {
    FontUnreadable { detail: String },
    FontUnsupported { detail: String },
    InvalidOption { detail: String },
    TooLarge,
}

impl fmt::Display for FfiError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::FontUnreadable { detail }
            | Self::FontUnsupported { detail }
            | Self::InvalidOption { detail } => f.write_str(detail),
            Self::TooLarge => LayoutError::TooLarge.fmt(f),
        }
    }
}

impl std::error::Error for FfiError {}

impl From<koton::FontError> for FfiError {
    fn from(error: koton::FontError) -> Self {
        use koton::FontError;

        let detail = error.to_string();
        match error {
            FontError::MissingTable { .. } => Self::FontUnsupported { detail },
            FontError::UnknownAxis { .. } | FontError::InvalidAxisValue { .. } => {
                Self::InvalidOption { detail }
            }
            _ => Self::FontUnreadable { detail },
        }
    }
}

impl From<LayoutError> for FfiError {
    fn from(error: LayoutError) -> Self {
        match error {
            LayoutError::TooLarge => Self::TooLarge,
            _ => Self::InvalidOption {
                detail: error.to_string(),
            },
        }
    }
}

impl From<FfiOptions> for LayoutOptions {
    fn from(options: FfiOptions) -> Self {
        Self::new(options.font_size)
            .with_line_height(options.line_height)
            .with_alignment(options.alignment.into())
            .with_line_adjustment(options.line_adjustment.into())
            .with_hanging_punctuation(options.hanging_punctuation)
    }
}

impl From<FfiAlignment> for TextAlignment {
    fn from(alignment: FfiAlignment) -> Self {
        match alignment {
            FfiAlignment::Justify => Self::Justify,
            FfiAlignment::Start => Self::Start,
        }
    }
}

impl From<FfiLineAdjustment> for LineAdjustment {
    fn from(adjustment: FfiLineAdjustment) -> Self {
        match adjustment {
            FfiLineAdjustment::LeastChange => Self::LeastChange,
            FfiLineAdjustment::ShrinkFirst => Self::ShrinkFirst,
        }
    }
}

impl From<FfiEmphasis> for Emphasis {
    fn from(emphasis: FfiEmphasis) -> Self {
        match emphasis {
            FfiEmphasis::Standard => Self::Standard,
        }
    }
}

impl From<FfiTextOrientation> for TextOrientation {
    fn from(orientation: FfiTextOrientation) -> Self {
        match orientation {
            FfiTextOrientation::Upright => Self::Upright,
            FfiTextOrientation::Sideways => Self::Sideways,
        }
    }
}

impl From<FfiWritingMode> for WritingMode {
    fn from(mode: FfiWritingMode) -> Self {
        match mode {
            FfiWritingMode::HorizontalTb => Self::HorizontalTb,
            FfiWritingMode::VerticalRl => Self::VerticalRl,
        }
    }
}

impl From<FfiFrame> for Frame {
    fn from(frame: FfiFrame) -> Self {
        match frame {
            FfiFrame::Page {
                mode,
                width,
                height,
            } => Self::page(mode.into(), width, height),
            FfiFrame::Grid {
                mode,
                characters,
                lines,
            } => Self::grid(mode.into(), characters, lines),
            FfiFrame::Continuous { line_length } => Self::continuous(line_length),
        }
    }
}

/// Returns the document of `blocks`. The key of an image is its id.
pub(crate) fn document_of(blocks: Vec<FfiBlock>) -> Document {
    let mut document = Document::new();
    for block in blocks {
        match block {
            FfiBlock::Paragraph { runs } => {
                document.push(runs.into_iter().fold(Paragraph::new(), with_run));
            }
            FfiBlock::Image { image } => {
                let size = image.width.zip(image.height);
                let size = size.map(|(width, height)| Size { width, height });
                document.push(Image::new(&image.id.to_string(), size));
            }
            FfiBlock::PageBreak => {
                document.push(koton::Block::PageBreak);
            }
        }
    }
    document
}

/// Returns the id of an image of a document that [`document_of`] made.
pub(crate) fn id_of(image: &Image) -> u32 {
    image.key.parse().expect("the key of an image is its id")
}

fn with_run(paragraph: Paragraph, run: FfiRun) -> Paragraph {
    let mut decoration = Decoration::new();
    if let Some(ruby) = run.ruby {
        decoration = decoration.with_ruby(&ruby);
    }
    if let Some(emphasis) = run.emphasis {
        decoration = decoration.with_emphasis(emphasis.into());
    }
    if let Some(orientation) = run.orientation {
        decoration = decoration.with_orientation(orientation.into());
    }
    paragraph.decorated(&run.text, decoration)
}

impl From<Rect> for FfiRect {
    fn from(rect: Rect) -> Self {
        Self {
            left: rect.left,
            top: rect.top,
            right: rect.right,
            bottom: rect.bottom,
        }
    }
}

impl From<koton::LineRect> for FfiLineRect {
    fn from(rect: koton::LineRect) -> Self {
        Self {
            page: to_u32(rect.page),
            line: to_u32(rect.line),
            rect: rect.rect.into(),
        }
    }
}

impl From<Metrics> for FfiMetrics {
    fn from(metrics: Metrics) -> Self {
        Self {
            font_size: metrics.font_size,
            line_height: metrics.line_height,
            annotation_band: metrics.annotation_band,
            character_band: metrics.character_band,
            character_ascent: metrics.character_ascent,
        }
    }
}

impl From<Role> for FfiRole {
    fn from(role: Role) -> Self {
        match role {
            Role::Ruby => Self::Ruby,
            Role::Emphasis => Self::Emphasis,
            _ => Self::Body,
        }
    }
}

impl From<GlyphOrientation> for FfiGlyphOrientation {
    fn from(orientation: GlyphOrientation) -> Self {
        match orientation {
            GlyphOrientation::Upright => Self::Upright,
            GlyphOrientation::Sideways => Self::Sideways,
        }
    }
}

impl FfiSubstitution {
    pub(crate) fn of(substitution: Substitution) -> Option<Self> {
        Some(match substitution {
            Substitution::EmphasisMark => Self::EmphasisMark,
            Substitution::Dash => Self::Dash,
            Substitution::LongDash => Self::LongDash,
            Substitution::VerticalForms => Self::VerticalForms,
            Substitution::VerticalMetrics => Self::VerticalMetrics,
            Substitution::LineMetrics => Self::LineMetrics,
            Substitution::UprightGroups => Self::UprightGroups,
            Substitution::PunctuationWidth => Self::PunctuationWidth,
            _ => return None,
        })
    }
}
