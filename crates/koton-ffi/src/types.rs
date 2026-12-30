//! The values that cross the boundary, and their conversion from and to those of `koton`.

use std::fmt;
use std::sync::Arc;

use koton::{
    Caption, Decoration, Document, Emphasis, Frame, GlyphOrientation, Image, LayoutError,
    LayoutOptions, LineAdjustment, Metrics, Paragraph, ParagraphFormat, Rect, Role, Size,
    Substitution, TextAlignment, TextOrientation, Underline, WritingMode,
};

use crate::offsets::{Utf16Cursor, to_u32};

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
    Center,
    End,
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
    Paragraph { paragraph: FfiParagraph },
    Image { image: FfiImage },
    PageBreak,
}

#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct FfiParagraph {
    pub runs: Vec<FfiRun>,
    pub heading: Option<FfiHeading>,
    pub caption: Option<FfiCaption>,
    pub format: FfiParagraphFormat,
}

/// `end` counts UTF-16 units, and is the end of a run.
#[derive(Debug, Clone, Copy, PartialEq, uniffi::Record)]
pub struct FfiHeading {
    pub level: u8,
    pub end: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, uniffi::Enum)]
pub enum FfiCaption {
    OfPrevious,
    OfNext,
}

#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct FfiParagraphFormat {
    pub font: Option<String>,
    pub scale: f32,
    pub line_height_ratio: Option<f32>,
    pub line_span: Option<u32>,
    pub indent: f32,
    pub end_indent: f32,
    pub first_indent: f32,
    pub rest_indent: f32,
    pub alignment: Option<FfiAlignment>,
    pub lines_before: u32,
    pub lines_after: u32,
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
    pub font: Option<String>,
    pub scale: f32,
    /// Empty without a ruby. One part stands beside all characters of the run together.
    pub ruby: Vec<FfiRubyPart>,
    pub emphasis: Option<FfiEmphasis>,
    pub underline: Option<FfiUnderline>,
    /// `None` leaves the orientation to the rules for words.
    pub orientation: Option<FfiTextOrientation>,
}

#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct FfiRubyPart {
    pub base: String,
    pub ruby: String,
}

#[derive(Debug, Clone, Copy, PartialEq, uniffi::Enum)]
pub enum FfiEmphasis {
    Standard,
    Sesame,
    WhiteSesame,
    Bullet,
    WhiteBullet,
    BlackCircle,
    WhiteCircle,
    Bullseye,
    Fisheye,
    BlackTriangle,
    WhiteTriangle,
}

#[derive(Debug, Clone, Copy, PartialEq, uniffi::Enum)]
pub enum FfiUnderline {
    Solid,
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
    Underline,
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
    FontUnreadable {
        detail: String,
    },
    FontUnsupported {
        detail: String,
    },
    InvalidOption {
        detail: String,
    },
    InvalidDocument {
        detail: String,
        position: FfiPosition,
    },
    UnknownFontName {
        detail: String,
        position: FfiPosition,
    },
    TooLarge,
}

impl fmt::Display for FfiError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::FontUnreadable { detail }
            | Self::FontUnsupported { detail }
            | Self::InvalidOption { detail }
            | Self::InvalidDocument { detail, .. }
            | Self::UnknownFontName { detail, .. } => f.write_str(detail),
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

impl FfiError {
    /// Returns the error of a layout of `document`.
    pub(crate) fn of_layout(error: LayoutError, document: &Document) -> Self {
        match error {
            LayoutError::InvalidDocument {
                position,
                name,
                value,
            } => Self::InvalidDocument {
                detail: format!("`{name}` cannot be {value}"),
                position: Utf16Cursor::new(document).position(position),
            },
            LayoutError::UnknownFontName { position, name } => Self::UnknownFontName {
                detail: format!("the fonts have no `{name}`"),
                position: Utf16Cursor::new(document).position(position),
            },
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
            FfiAlignment::Center => Self::Center,
            FfiAlignment::End => Self::End,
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
            FfiEmphasis::Sesame => Self::Sesame,
            FfiEmphasis::WhiteSesame => Self::WhiteSesame,
            FfiEmphasis::Bullet => Self::Bullet,
            FfiEmphasis::WhiteBullet => Self::WhiteBullet,
            FfiEmphasis::BlackCircle => Self::BlackCircle,
            FfiEmphasis::WhiteCircle => Self::WhiteCircle,
            FfiEmphasis::Bullseye => Self::Bullseye,
            FfiEmphasis::Fisheye => Self::Fisheye,
            FfiEmphasis::BlackTriangle => Self::BlackTriangle,
            FfiEmphasis::WhiteTriangle => Self::WhiteTriangle,
        }
    }
}

impl From<FfiUnderline> for Underline {
    fn from(underline: FfiUnderline) -> Self {
        match underline {
            FfiUnderline::Solid => Self::Solid,
        }
    }
}

impl From<FfiCaption> for Caption {
    fn from(caption: FfiCaption) -> Self {
        match caption {
            FfiCaption::OfPrevious => Self::OfPrevious,
            FfiCaption::OfNext => Self::OfNext,
        }
    }
}

impl From<FfiParagraphFormat> for ParagraphFormat {
    fn from(format: FfiParagraphFormat) -> Self {
        let FfiParagraphFormat {
            font,
            scale,
            line_height_ratio,
            line_span,
            indent,
            end_indent,
            first_indent,
            rest_indent,
            alignment,
            lines_before,
            lines_after,
        } = format;
        let mut format = Self::new()
            .with_scale(scale)
            .with_indent(indent)
            .with_end_indent(end_indent)
            .with_first_indent(first_indent)
            .with_rest_indent(rest_indent)
            .with_lines_before(lines_before)
            .with_lines_after(lines_after);
        format.font = font.map(Arc::from);
        format.line_height_ratio = line_height_ratio;
        format.line_span = line_span;
        format.alignment = alignment.map(TextAlignment::from);
        format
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
            FfiBlock::Paragraph { paragraph } => {
                document.push(Paragraph::from(paragraph));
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

impl From<FfiParagraph> for Paragraph {
    fn from(paragraph: FfiParagraph) -> Self {
        let FfiParagraph {
            runs,
            heading,
            caption,
            format,
        } = paragraph;
        let mut paragraph = Self::new().with_format(format.into());
        if let Some(caption) = caption {
            paragraph = paragraph.with_caption(caption.into());
        }
        let mut units = 0;
        for run in runs {
            units += run.text.encode_utf16().count();
            paragraph = with_run(paragraph, run);
            if let Some(heading) = heading
                && units <= heading.end as usize
            {
                // The title is the text so far. The last run of the title sets the whole.
                paragraph = paragraph.with_run_in_heading(heading.level);
            }
        }
        paragraph
    }
}

fn with_run(paragraph: Paragraph, run: FfiRun) -> Paragraph {
    let FfiRun {
        text,
        font,
        scale,
        ruby,
        emphasis,
        underline,
        orientation,
    } = run;
    let parts = ruby.iter().map(|part| (&*part.base, &*part.ruby));
    let mut decoration = Decoration::new().with_scale(scale).with_ruby_parts(parts);
    decoration.font = font.map(Arc::from);
    decoration.emphasis = emphasis.map(Emphasis::from);
    decoration.underline = underline.map(Underline::from);
    decoration.orientation = orientation.map(TextOrientation::from);
    paragraph.decorated(&text, decoration)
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
            Role::Underline => Self::Underline,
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
