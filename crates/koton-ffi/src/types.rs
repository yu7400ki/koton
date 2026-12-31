//! The values that cross the boundary, and their conversion from and to those of `koton`.

use std::fmt;
use std::sync::Arc;

use koton::{
    Block, Caption, Decoration, Document, Emphasis, Frame, GlyphOrientation, Image, LayoutError,
    LayoutOptions, LineAdjustment, Metrics, Note, NotePlacement, Paragraph, ParagraphFormat, Rect,
    Role, ScriptPosition, Size, Substitution, Table, TableRules, TextAlignment, TextOrientation,
    Underline, WritingMode,
};

use crate::offsets::{Utf16Cursor, to_byte, to_u32};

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
    pub note_placement: FfiNotePlacement,
    pub note_scale: f32,
    pub note_indent: f32,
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
pub enum FfiNotePlacement {
    End,
    AfterParagraph,
    PageEnd,
    Hidden,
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
        columns: i32,
        column_gap: f32,
    },
    Grid {
        mode: FfiWritingMode,
        characters: i32,
        lines: i32,
        columns: i32,
        column_gap: f32,
    },
    Continuous {
        line_length: f32,
    },
}

/// What of a document is laid out.
#[derive(Debug, Clone, Copy, PartialEq, uniffi::Enum)]
pub enum FfiPart {
    Whole,
    Note {
        index: u32,
    },
    /// The block that the position is in.
    Block {
        position: FfiPosition,
    },
}

#[derive(Debug, Clone, Default, PartialEq, uniffi::Record)]
pub struct FfiDocument {
    pub blocks: Vec<FfiBlock>,
    pub notes: Vec<Vec<FfiBlock>>,
}

#[derive(Debug, Clone, PartialEq, uniffi::Enum)]
pub enum FfiBlock {
    Paragraph { paragraph: FfiParagraph },
    Image { image: FfiImage },
    Table { table: FfiTable },
    PageBreak,
}

#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct FfiParagraph {
    pub runs: Vec<FfiRun>,
    /// The marks in the order of the text.
    pub note_marks: Vec<FfiNoteMark>,
    /// The places in the order of the text.
    pub end_alignments: Vec<FfiEndAlignment>,
    pub heading: Option<FfiHeading>,
    pub caption: Option<FfiCaption>,
    pub format: FfiParagraphFormat,
}

/// `offset` counts UTF-16 units. It is at an end of a run or in one without decorations.
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct FfiNoteMark {
    pub offset: u32,
    pub text: String,
    pub note: u32,
}

/// `offset` is like that of an [`FfiNoteMark`].
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct FfiEndAlignment {
    pub offset: u32,
    pub indent: f32,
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
    pub is_cut_in: bool,
    pub spans_columns: bool,
    pub lines_before: u32,
    pub lines_after: u32,
}

/// `id` finds the image again in the document of the caller.
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct FfiImage {
    pub id: u32,
    pub width: Option<f32>,
    pub height: Option<f32>,
    pub spans_columns: bool,
}

#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct FfiTable {
    pub header_rows: Vec<Vec<FfiParagraph>>,
    pub rows: Vec<Vec<FfiParagraph>>,
    pub header_columns: u32,
    pub alignments: Vec<FfiAlignment>,
    pub scale: f32,
    pub rules: FfiTableRules,
    pub spans_columns: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, uniffi::Enum)]
pub enum FfiTableRules {
    Rows,
    Header,
    Grid,
    None,
}

#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct FfiRun {
    pub text: String,
    pub font: Option<String>,
    pub scale: f32,
    pub script_position: Option<FfiScriptPosition>,
    pub is_warichu: bool,
    /// Empty without a ruby. One part stands beside all characters of the run together.
    pub ruby: Vec<FfiRubyPart>,
    pub emphasis: Option<FfiEmphasis>,
    pub underline: Option<FfiUnderline>,
    /// `None` leaves the orientation to the rules for words.
    pub orientation: Option<FfiTextOrientation>,
    pub images: Vec<FfiReplacement>,
}

#[derive(Debug, Clone, Copy, PartialEq, uniffi::Enum)]
pub enum FfiScriptPosition {
    Superscript,
    Subscript,
}

/// An image in the place of every `text` of a run.
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct FfiReplacement {
    pub text: String,
    pub image: FfiImage,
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
    Combined,
}

/// `offset` counts UTF-16 units.
#[derive(Debug, Clone, Copy, PartialEq, uniffi::Record)]
pub struct FfiPosition {
    pub note: Option<u32>,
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
    pub note_marks: Vec<FfiPlacedNoteMark>,
    pub missing: Vec<FfiMissingCharacter>,
}

/// `repeated_to` is `None` in a line that is not repeated. For others, it is the end of the line in its
/// block in UTF-16 units.
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct FfiLine {
    pub start: FfiPosition,
    pub repeated_to: Option<u32>,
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
    NoteMark,
    NoteSeparator,
    TableRule,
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

/// `index` is the number of marks before it in its paragraph or cell.
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct FfiPlacedNoteMark {
    pub index: u32,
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
    pub note_of_mark: Option<u32>,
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

/// Returns the message for the `value` of a parameter, which has its `name` in Kotlin there.
fn invalid_value(name: &str, value: impl fmt::Display) -> String {
    let mut words = name.split('_');
    let first = words.next().unwrap_or_default();
    let others = words.map(|word| word[..1].to_uppercase() + &word[1..]);
    let name: String = std::iter::once(first.to_owned()).chain(others).collect();
    format!("`{name}` cannot be {value}")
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
                detail: invalid_value(name, value),
                position: Utf16Cursor::new(document).position(position),
            },
            LayoutError::UnknownFontName { position, name } => Self::UnknownFontName {
                detail: format!("the fonts have no `{name}`"),
                position: Utf16Cursor::new(document).position(position),
            },
            LayoutError::TooLarge => Self::TooLarge,
            LayoutError::InvalidOption { name, value } => Self::InvalidOption {
                detail: invalid_value(name, value),
            },
            LayoutError::LineHeightTooSmall {
                line_height,
                font_size,
            } => Self::InvalidOption {
                detail: format!(
                    "`lineHeight` {line_height} is less than `fontSize` {font_size}; it is a distance in \
                     pixels and not a multiple of `fontSize`"
                ),
            },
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
            .with_note_placement(options.note_placement.into())
            .with_note_scale(options.note_scale)
            .with_note_indent(options.note_indent)
    }
}

impl From<FfiNotePlacement> for NotePlacement {
    fn from(placement: FfiNotePlacement) -> Self {
        match placement {
            FfiNotePlacement::End => Self::End,
            FfiNotePlacement::AfterParagraph => Self::AfterParagraph,
            FfiNotePlacement::PageEnd => Self::PageEnd,
            FfiNotePlacement::Hidden => Self::Hidden,
        }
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
            is_cut_in,
            spans_columns,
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
        format.is_cut_in = is_cut_in;
        format.spans_columns = spans_columns;
        format
    }
}

impl From<FfiScriptPosition> for ScriptPosition {
    fn from(position: FfiScriptPosition) -> Self {
        match position {
            FfiScriptPosition::Superscript => Self::Superscript,
            FfiScriptPosition::Subscript => Self::Subscript,
        }
    }
}

impl From<FfiTextOrientation> for TextOrientation {
    fn from(orientation: FfiTextOrientation) -> Self {
        match orientation {
            FfiTextOrientation::Upright => Self::Upright,
            FfiTextOrientation::Sideways => Self::Sideways,
            FfiTextOrientation::Combined => Self::Combined,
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

/// Returns `value`, which has its `name` in Kotlin there, as a count.
fn count_of(name: &str, value: i32) -> Result<u32, FfiError> {
    u32::try_from(value).map_err(|_| FfiError::InvalidOption {
        detail: invalid_value(name, value),
    })
}

/// A frame with a negative count is an error.
impl TryFrom<FfiFrame> for Frame {
    type Error = FfiError;

    fn try_from(frame: FfiFrame) -> Result<Self, FfiError> {
        Ok(match frame {
            FfiFrame::Page {
                mode,
                width,
                height,
                columns,
                column_gap,
            } => Self::page(mode.into(), width, height)
                .with_columns(count_of("count", columns)?, column_gap),
            FfiFrame::Grid {
                mode,
                characters,
                lines,
                columns,
                column_gap,
            } => Self::grid(
                mode.into(),
                count_of("characters", characters)?,
                count_of("lines", lines)?,
            )
            .with_columns(count_of("count", columns)?, column_gap),
            FfiFrame::Continuous { line_length } => Self::continuous(line_length),
        })
    }
}

impl From<FfiDocument> for Document {
    fn from(FfiDocument { blocks, notes }: FfiDocument) -> Self {
        let mut document: Self = blocks.into_iter().map(Block::from).collect();
        for note in notes {
            document.push_note(note.into_iter().map(Block::from).collect::<Note>());
        }
        document
    }
}

impl From<FfiBlock> for Block {
    fn from(block: FfiBlock) -> Self {
        match block {
            FfiBlock::Paragraph { paragraph } => Paragraph::from(paragraph).into(),
            FfiBlock::Image { image } => Image::from(image).into(),
            FfiBlock::Table { table } => Table::from(table).into(),
            FfiBlock::PageBreak => Self::PageBreak,
        }
    }
}

impl From<FfiTable> for Table {
    fn from(table: FfiTable) -> Self {
        let FfiTable {
            header_rows,
            rows,
            header_columns,
            alignments,
            scale,
            rules,
            spans_columns,
        } = table;
        let mut table = Self::new()
            .with_header_columns(header_columns as usize)
            .with_alignments(alignments.into_iter().map(TextAlignment::from))
            .with_scale(scale)
            .with_rules(rules.into());
        if spans_columns {
            table = table.with_column_span();
        }
        for row in header_rows {
            table = table.header_row(row);
        }
        for row in rows {
            table = table.row(row);
        }
        table
    }
}

impl From<FfiTableRules> for TableRules {
    fn from(rules: FfiTableRules) -> Self {
        match rules {
            FfiTableRules::Rows => Self::Rows,
            FfiTableRules::Header => Self::Header,
            FfiTableRules::Grid => Self::Grid,
            FfiTableRules::None => Self::None,
        }
    }
}

/// The key of the image is its id.
impl From<FfiImage> for Image {
    fn from(image: FfiImage) -> Self {
        let FfiImage {
            id,
            width,
            height,
            spans_columns,
        } = image;
        let is_length = |length: f32| length.is_finite() && length > 0.0;
        let is_known = width.is_some() && height.is_some();
        let has_invalid = [width, height]
            .into_iter()
            .flatten()
            .any(|it| !is_length(it));
        // The layout refuses a length that is not valid, also beside an unknown one.
        let size = (is_known || has_invalid).then(|| Size {
            width: width.unwrap_or(1.0),
            height: height.unwrap_or(1.0),
        });
        let mut image = Self::new(&id.to_string(), size);
        image.spans_columns = spans_columns;
        image
    }
}

/// Returns the id of an image that was made from an [`FfiImage`].
pub(crate) fn id_of(image: &Image) -> u32 {
    image.key.parse().expect("the key of an image is its id")
}

/// What is between two characters of a paragraph.
enum Insertion {
    NoteMark { text: String, note: u32 },
    EndAlignment { indent: f32 },
}

impl Insertion {
    fn append_to(self, paragraph: Paragraph) -> Paragraph {
        match self {
            Self::NoteMark { text, note } => paragraph.note_mark(&text, note as usize),
            Self::EndAlignment { indent } => paragraph.align_end(indent),
        }
    }
}

impl From<FfiParagraph> for Paragraph {
    fn from(paragraph: FfiParagraph) -> Self {
        let FfiParagraph {
            runs,
            note_marks,
            end_alignments,
            heading,
            caption,
            format,
        } = paragraph;
        let mut paragraph = Self::new().with_format(format.into());
        if let Some(caption) = caption {
            paragraph = paragraph.with_caption(caption.into());
        }
        let marks = note_marks.into_iter().map(|mark| {
            let FfiNoteMark { offset, text, note } = mark;
            (offset, Insertion::NoteMark { text, note })
        });
        let alignments = end_alignments.into_iter().map(|alignment| {
            let FfiEndAlignment { offset, indent } = alignment;
            (offset, Insertion::EndAlignment { indent })
        });
        let mut insertions: Vec<(u32, Insertion)> = marks.chain(alignments).collect();
        insertions.sort_by_key(|&(offset, _)| offset);
        let mut insertions = insertions.into_iter().peekable();
        let mut units = 0;
        for run in runs {
            let mut text = &*run.text;
            let end = units + text.encode_utf16().count();
            let decoration = Decoration::from(&run);
            while let Some((offset, insertion)) = insertions.next_if(|&(offset, _)| {
                let offset = offset as usize;
                offset <= units || (offset < end && decoration == Decoration::default())
            }) {
                let count = (offset as usize).saturating_sub(units);
                let (before, after) = text.split_at(to_byte(text, count));
                paragraph = insertion.append_to(paragraph.text(before));
                units += before.encode_utf16().count();
                text = after;
            }
            paragraph = paragraph.decorated(text, decoration);
            units = end;
            if let Some(heading) = heading
                && units <= heading.end as usize
            {
                // The title is the text so far. The last run of the title sets the whole.
                paragraph = paragraph.with_run_in_heading(heading.level);
            }
        }
        insertions.fold(paragraph, |paragraph, (_, insertion)| {
            insertion.append_to(paragraph)
        })
    }
}

impl From<&FfiRun> for Decoration {
    fn from(run: &FfiRun) -> Self {
        let FfiRun {
            text: _,
            font,
            scale,
            script_position,
            is_warichu,
            ruby,
            emphasis,
            underline,
            orientation,
            images,
        } = run;
        let parts = ruby.iter().map(|part| (&*part.base, &*part.ruby));
        let mut decoration = Self::new().with_scale(*scale).with_ruby_parts(parts);
        decoration.font = font.as_deref().map(Arc::from);
        decoration.script_position = script_position.map(ScriptPosition::from);
        decoration.is_warichu = *is_warichu;
        decoration.emphasis = emphasis.map(Emphasis::from);
        decoration.underline = underline.map(Underline::from);
        decoration.orientation = orientation.map(TextOrientation::from);
        for FfiReplacement { text, image } in images {
            decoration = decoration.with_image(text, image.clone().into());
        }
        decoration
    }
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
            Role::NoteMark => Self::NoteMark,
            Role::NoteSeparator => Self::NoteSeparator,
            Role::TableRule => Self::TableRule,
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
