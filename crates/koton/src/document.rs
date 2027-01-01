mod table;

use std::borrow::Cow;
use std::cmp::Reverse;
use std::ops::Range;
use std::sync::Arc;

pub use self::table::{Table, TableCell, TableRules};
use crate::geometry::Size;
use crate::options::TextAlignment;
use crate::options::{is_positive, is_space};
use crate::position::{PositionRange, TextPosition};

/// A text as a sequence of blocks. The index of a block is its place in the sequence.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Document {
    blocks: Vec<Block>,
    notes: Vec<Note>,
}

impl Document {
    /// Makes a document without blocks.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Makes one paragraph of each line. Lines end at `\r\n`, `\n`, `\r`, or the end of `text`.
    /// An empty `text` makes no paragraph, and neither does a line end at the end of `text`.
    #[must_use]
    pub fn from_plain_text(text: &str) -> Self {
        let mut document = Self::new();
        let mut rest = text;
        while !rest.is_empty() {
            let line_end = find_line_end(rest).unwrap_or(rest.len()..rest.len());
            document.push(Paragraph::from(&rest[..line_end.start]));
            rest = &rest[line_end.end..];
        }
        document
    }

    /// Appends `block` to the body and returns its index.
    pub fn push(&mut self, block: impl Into<Block>) -> usize {
        self.blocks.push(block.into());
        self.blocks.len() - 1
    }

    /// Adds a note and returns its index, which does not depend on the blocks of the body.
    pub fn push_note(&mut self, note: impl Into<Note>) -> usize {
        self.notes.push(note.into());
        self.notes.len() - 1
    }

    /// Returns the blocks of the body in their order.
    #[must_use]
    pub fn blocks(&self) -> &[Block] {
        &self.blocks
    }

    /// Returns the notes in the order in which they were added.
    #[must_use]
    pub fn notes(&self) -> &[Note] {
        &self.notes
    }

    /// Returns the blocks of the note at the index `note`, or those of the body. A note that does not
    /// exist has none.
    pub(crate) fn blocks_of(&self, note: Option<usize>) -> &[Block] {
        match note {
            Some(note) => self.notes.get(note).map_or(&[], Note::blocks),
            None => &self.blocks,
        }
    }

    /// Returns the block that `position` is in, or `None` when the body or the note has no blocks.
    #[must_use]
    pub fn block_at(&self, position: TextPosition) -> Option<&Block> {
        let position = self.resolve(position);
        self.blocks_of(position.note).get(position.block)
    }

    /// Returns the text of `range` without ruby and the marks of notes. `\n` stands between two
    /// paragraphs. Blocks that are images and page breaks have no text.
    #[must_use]
    pub fn text(&self, range: PositionRange) -> String {
        let mut text = String::new();
        self.push_text(range, &mut text, |block, bytes, text| {
            text.push_str(&block.as_str().unwrap_or_default()[bytes]);
        });
        text
    }

    /// Returns the text of `range` in the form that spreadsheets paste. It is that of
    /// [`Document::text`], and where the range has more than one cell of a table, a cell with `\t`,
    /// `\n`, `\r`, or `"` stands in `"`, with each `"` in it doubled.
    #[must_use]
    pub fn text_for_copy(&self, range: PositionRange) -> String {
        let mut text = String::new();
        self.push_text(range, &mut text, |block, bytes, text| match block {
            Block::Table(table) => table.push_for_copy(bytes, text),
            block => text.push_str(&block.as_str().unwrap_or_default()[bytes]),
        });
        text
    }

    /// Appends the text of `range` to `text`. `push` appends the bytes of a block that has a text.
    fn push_text(
        &self,
        range: PositionRange,
        text: &mut String,
        push: impl Fn(&Block, Range<usize>, &mut String),
    ) {
        let start = self.resolve(range.start());
        let end = self.resolve(range.end());
        let mut is_first = true;
        let blocks = self.blocks_of(start.note).iter().enumerate();
        for (index, block) in blocks.skip(start.block).take(end.block - start.block + 1) {
            let Some(of_block) = block.as_str() else {
                continue;
            };
            let from = if index == start.block {
                start.offset
            } else {
                0
            };
            let to = if index == end.block {
                end.offset
            } else {
                of_block.len()
            };
            if !is_first {
                text.push('\n');
            }
            is_first = false;
            push(block, from..to, text);
        }
    }

    /// Returns the position after the last character of the last block of the body.
    #[must_use]
    pub fn end(&self) -> TextPosition {
        self.end_of(None)
    }

    /// Returns the position after the last character of the note at the index `note`, or of the body.
    pub(crate) fn end_of(&self, note: Option<usize>) -> TextPosition {
        let blocks = self.blocks_of(note);
        TextPosition {
            note,
            block: blocks.len().saturating_sub(1),
            offset: blocks.last().and_then(Block::as_str).map_or(0, str::len),
        }
    }
}

/// A text that marks in the body or in other notes refer to.
///
/// The layout draws a mark only at its place in the text that refers to the note. A number before the note
/// itself is a part of the text of the note.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Note {
    blocks: Vec<Block>,
}

impl Note {
    /// Returns the blocks in their order.
    #[must_use]
    pub fn blocks(&self) -> &[Block] {
        &self.blocks
    }
}

impl From<&str> for Note {
    fn from(text: &str) -> Self {
        Paragraph::from(text).into()
    }
}

impl From<Paragraph> for Note {
    fn from(paragraph: Paragraph) -> Self {
        Self {
            blocks: vec![paragraph.into()],
        }
    }
}

impl FromIterator<Block> for Note {
    fn from_iter<I: IntoIterator<Item = Block>>(blocks: I) -> Self {
        Self {
            blocks: blocks.into_iter().collect(),
        }
    }
}

/// Returns the bytes of the first `\r\n`, `\n`, or `\r` of `text`.
pub(crate) fn find_line_end(text: &str) -> Option<Range<usize>> {
    let start = text.find(['\r', '\n'])?;
    let length = if text[start..].starts_with("\r\n") {
        2
    } else {
        1
    };
    Some(start..start + length)
}

impl FromIterator<Block> for Document {
    fn from_iter<I: IntoIterator<Item = Block>>(blocks: I) -> Self {
        Self {
            blocks: blocks.into_iter().collect(),
            notes: Vec::new(),
        }
    }
}

/// A part of a document.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub enum Block {
    /// Text that starts on a line of its own.
    Paragraph(Paragraph),
    /// An image in place of lines.
    Image(Image),
    /// Text in rows and columns.
    Table(Table),
    /// Ends the page that has a line or an image. The next block starts a page.
    PageBreak,
}

impl Block {
    /// Returns the text of the block, or `None` for a block that cannot have any.
    pub(crate) fn as_str(&self) -> Option<&str> {
        match self {
            Self::Paragraph(paragraph) => Some(paragraph.as_str()),
            Self::Table(table) => Some(table.as_str()),
            Self::Image(_) | Self::PageBreak => None,
        }
    }

    /// Returns the texts of the block, each with its place in that of the block.
    pub(crate) fn paragraphs(
        &self,
    ) -> impl DoubleEndedIterator<Item = (usize, &Paragraph)> + Clone {
        let (paragraph, table) = match self {
            Self::Paragraph(paragraph) => (Some((0, paragraph)), None),
            Self::Table(table) => (None, Some(table)),
            Self::Image(_) | Self::PageBreak => (None, None),
        };
        let cells = table.into_iter().flat_map(Table::cells);
        let cells = cells.map(|cell| (cell.bytes.start, cell.paragraph));
        paragraph.into_iter().chain(cells)
    }
}

impl From<Paragraph> for Block {
    fn from(paragraph: Paragraph) -> Self {
        Self::Paragraph(paragraph)
    }
}

impl From<Image> for Block {
    fn from(image: Image) -> Self {
        Self::Image(image)
    }
}

impl From<Table> for Block {
    fn from(table: Table) -> Self {
        Self::Table(table)
    }
}

/// A paragraph. A `\r\n`, `\n`, or `\r` in its text ends the line there.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Paragraph {
    text: String,
    /// The runs cover `text` in order. Two runs without a decoration are adjacent only at the end of a
    /// heading.
    runs: Vec<Run>,
    /// The marks in the order of their offsets.
    note_marks: Vec<NoteMark>,
    /// The images in the place of characters, in the order of the text.
    images: Vec<ImageInText>,
    /// The places from which the text is at the end of its line, in the order of their offsets.
    end_alignments: Vec<EndAlignment>,
    format: ParagraphFormat,
    role: ParagraphRole,
}

impl Paragraph {
    /// Makes a paragraph without text.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Appends `text` without a decoration.
    #[must_use]
    pub fn text(self, text: &str) -> Self {
        self.decorated(text, Decoration::new())
    }

    /// Appends `base` with `ruby` beside it. An empty `ruby` is no ruby. The whole `ruby` stands on one
    /// line, also when `base` is divided, and [`Self::ruby_parts`] gives each part of a long word its own.
    #[must_use]
    pub fn ruby(self, base: &str, ruby: &str) -> Self {
        self.decorated(base, Decoration::new().with_ruby(ruby))
    }

    /// Appends a word with a ruby beside each of its parts. A part is a base and its ruby. A line
    /// can end between two parts, and each ruby stays with its base.
    #[must_use]
    pub fn ruby_parts<'a>(self, parts: impl IntoIterator<Item = (&'a str, &'a str)>) -> Self {
        let parts: Vec<(&str, &str)> = parts.into_iter().collect();
        let base: String = parts.iter().map(|&(base, _)| base).collect();
        self.decorated(&base, Decoration::new().with_ruby_parts(parts))
    }

    /// Appends `base` with an emphasis mark beside each character.
    #[must_use]
    pub fn emphasis(self, base: &str) -> Self {
        self.decorated(base, Decoration::new().with_emphasis(Emphasis::Standard))
    }

    /// Appends `text`, which `image` is drawn in the place of. The image is one character with the
    /// height of a character in horizontal lines, and with its width in vertical ones.
    #[must_use]
    pub fn image(self, text: &str, image: Image) -> Self {
        self.decorated(text, Decoration::new().with_image(text, image))
    }

    /// Appends `text` as small characters at the upper side of the characters around it. In vertical
    /// lines, it is the right side.
    #[must_use]
    pub fn superscript(self, text: &str) -> Self {
        let decoration = Decoration::new().with_script_position(ScriptPosition::Superscript);
        self.decorated(text, decoration)
    }

    /// Appends `text` as small characters at the lower side of the characters around it. In vertical
    /// lines, it is the left side.
    #[must_use]
    pub fn subscript(self, text: &str) -> Self {
        let decoration = Decoration::new().with_script_position(ScriptPosition::Subscript);
        self.decorated(text, decoration)
    }

    /// Appends `text` as a note in two small lines within the line. A pair of `（）`, `〔〕`, or `［］`
    /// around the whole `text` encloses both lines.
    #[must_use]
    pub fn warichu(self, text: &str) -> Self {
        self.decorated(text, Decoration::new().with_warichu())
    }

    /// Appends a mark that refers to the note at `note`. The mark is not a part of the text, and it is in
    /// the fonts of the paragraph. With an empty `text`, the note belongs to this place and nothing is
    /// drawn.
    #[must_use]
    pub fn note_mark(self, text: &str, note: usize) -> Self {
        let offset = self.text.len();
        self.with_note_mark(NoteMark {
            offset,
            text: text.into(),
            note,
        })
    }

    /// Adds `mark`, whose offset is in the text and not less than those of the other marks.
    pub(crate) fn with_note_mark(mut self, mark: NoteMark) -> Self {
        self.note_marks.push(mark);
        self
    }

    pub(crate) fn with_image_in_text(mut self, image: ImageInText) -> Self {
        self.images.push(image);
        self
    }

    /// Moves the text that is appended later to the end of its line, up to the next line end or the next
    /// call. The text ends `indent` ems of the body before the end of the line. When it does not fit
    /// after the text before it, it is at the end of the next line. In a paragraph with
    /// [`with_cut_in`](ParagraphFormat::with_cut_in), it follows the text before it as if it were one text.
    #[must_use]
    pub fn align_end(self, indent: f32) -> Self {
        let offset = self.text.len();
        self.with_end_alignment(EndAlignment { offset, indent })
    }

    /// Returns the paragraph without places from which the text is at the end of its line.
    pub(crate) fn without_end_alignments(&self) -> Cow<'_, Self> {
        if self.end_alignments.is_empty() {
            return Cow::Borrowed(self);
        }
        Cow::Owned(Self {
            end_alignments: Vec::new(),
            ..self.clone()
        })
    }

    /// Adds `alignment`, whose offset is in the text and not less than those of the others.
    pub(crate) fn with_end_alignment(mut self, alignment: EndAlignment) -> Self {
        self.end_alignments.push(alignment);
        self
    }

    /// Appends `base` with `decoration`.
    #[must_use]
    pub fn decorated(mut self, base: &str, mut decoration: Decoration) -> Self {
        if let Some(ruby) = &mut decoration.ruby {
            ruby.match_base(base);
        }
        let start = self.text.len();
        let images = images_in(base, &decoration.images);
        self.images.extend(images.map(|(bytes, image)| ImageInText {
            bytes: start + bytes.start..start + bytes.end,
            image: image.clone(),
        }));
        self.with_run(base, decoration)
    }

    /// Appends a run with `base`, whose images are not looked for.
    pub(crate) fn with_run(mut self, base: &str, decoration: Decoration) -> Self {
        let start = self.text.len();
        self.text.push_str(base);
        let end = self.text.len();
        if decoration == Decoration::default() {
            if start == end {
                return self;
            }
            let ends_heading =
                matches!(self.role, ParagraphRole::Heading { end: Some(end), .. } if end == start);
            if let Some(last) = self.runs.last_mut()
                && last.decoration == decoration
                && !ends_heading
            {
                last.bytes.end = end;
                return self;
            }
        }
        self.runs.push(Run {
            bytes: start..end,
            decoration,
        });
        self
    }

    /// Sets the font, the font size, and where the lines stand.
    #[must_use]
    pub fn with_format(mut self, format: ParagraphFormat) -> Self {
        self.format = format;
        self
    }

    /// Makes the whole paragraph a heading of `level`. The highest level is 1, and 0 stands for it.
    /// The lines of a heading share a page with the text or the image that follows, when they fit.
    #[must_use]
    pub fn with_heading(mut self, level: u8) -> Self {
        self.role = ParagraphRole::Heading {
            level: level.max(1),
            end: None,
        };
        self
    }

    /// Makes the text that the paragraph has so far a heading of `level`. The text that is appended
    /// later follows it on the same line. The highest level is 1, and 0 stands for it.
    #[must_use]
    pub fn with_run_in_heading(mut self, level: u8) -> Self {
        self.role = ParagraphRole::Heading {
            level: level.max(1),
            end: Some(self.text.len()),
        };
        self
    }

    /// Makes the paragraph the caption of an image or a table beside it. Without one there, it is set
    /// like others. A paragraph is a heading or a caption, whichever is given last.
    #[must_use]
    pub fn with_caption(mut self, caption: Caption) -> Self {
        self.role = ParagraphRole::Caption(caption);
        self
    }

    /// Returns which block the paragraph is the caption of.
    #[must_use]
    pub fn caption(&self) -> Option<Caption> {
        match self.role {
            ParagraphRole::Caption(caption) => Some(caption),
            ParagraphRole::Text | ParagraphRole::Heading { .. } => None,
        }
    }

    /// Returns the heading that the paragraph is or starts with. A title without text is none.
    #[must_use]
    pub fn heading(&self) -> Option<Heading> {
        let ParagraphRole::Heading { level, end } = self.role else {
            return None;
        };
        let bytes = 0..end.unwrap_or(self.text.len());
        (!bytes.is_empty()).then_some(Heading { level, bytes })
    }

    /// Returns the end of the title that other text follows on the same line.
    pub(crate) fn run_in_heading_end(&self) -> Option<usize> {
        let end = self.heading()?.bytes.end;
        (end < self.text.len()).then_some(end)
    }

    /// Returns whether the whole paragraph is a heading.
    pub(crate) fn is_heading(&self) -> bool {
        self.heading().is_some() && self.run_in_heading_end().is_none()
    }

    /// Returns whether the paragraph has nothing but spaces.
    pub(crate) fn is_blank(&self) -> bool {
        self.images.is_empty() && self.text.chars().all(char::is_whitespace)
    }

    /// Returns the font, the font size, and where the lines stand.
    #[must_use]
    pub fn format(&self) -> &ParagraphFormat {
        &self.format
    }

    /// Returns the text without ruby and the marks of notes.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.text
    }

    /// Returns the parts of the text with their decorations, in the order of the text.
    #[must_use]
    pub fn runs(&self) -> &[Run] {
        &self.runs
    }

    /// Returns the bytes of the characters whose decorations `is_wanted` returns true for. Runs beside
    /// each other are one part, unless a heading ends between them.
    pub(crate) fn parts_with(&self, is_wanted: impl Fn(&Decoration) -> bool) -> Vec<Range<usize>> {
        let heading_end = self.run_in_heading_end();
        let mut parts: Vec<Range<usize>> = Vec::new();
        for run in &self.runs {
            if run.bytes.is_empty() || !is_wanted(&run.decoration) {
                continue;
            }
            match parts.last_mut() {
                Some(last)
                    if last.end == run.bytes.start && Some(run.bytes.start) != heading_end =>
                {
                    last.end = run.bytes.end;
                }
                _ => parts.push(run.bytes.clone()),
            }
        }
        parts
    }

    /// Returns the marks of notes in the order of the text.
    #[must_use]
    pub fn note_marks(&self) -> &[NoteMark] {
        &self.note_marks
    }

    /// Returns the places from which the text is at the end of its line, in the order of the text.
    #[must_use]
    pub fn end_alignments(&self) -> &[EndAlignment] {
        &self.end_alignments
    }

    /// Returns the images in the place of characters in the order of the text.
    pub(crate) fn images(&self) -> &[ImageInText] {
        &self.images
    }

    /// Returns the first value of the paragraph that is not a length or a scale: the offset of the
    /// text that has it, the name of its field, and the value. Those of the format are before the others.
    pub(crate) fn invalid_value(&self) -> Option<(usize, &'static str, f32)> {
        let of_format = self.format.invalid_field();
        let of_format = of_format.map(|(name, value)| (0, name, value));
        of_format.or_else(|| {
            let of_runs = self.runs.iter().find_map(|run| {
                let scale = run.decoration.scale;
                (!is_positive(scale)).then_some((run.bytes.start, "scale", scale))
            });
            let of_images = self.images.iter().find_map(|image| {
                let (name, value) = image.image.invalid_field()?;
                Some((image.bytes.start, name, value))
            });
            let mut of_alignments = self.end_alignments.iter();
            let of_alignments = of_alignments.find_map(|&EndAlignment { offset, indent }| {
                (!is_space(indent)).then_some((offset, "indent", indent))
            });
            let values = of_runs.into_iter().chain(of_images).chain(of_alignments);
            values.min_by_key(|&(offset, _, _)| offset)
        })
    }

    /// Returns the names of fonts in the paragraph and the offsets of the texts that have them.
    pub(crate) fn font_names(&self) -> impl Iterator<Item = (usize, &Arc<str>)> {
        let of_format = self.format.font.iter().map(|name| (0, name));
        let of_runs = self.runs.iter().filter_map(|run| {
            let name = run.decoration.font.as_ref()?;
            Some((run.bytes.start, name))
        });
        of_format.chain(of_runs)
    }
}

impl From<&str> for Paragraph {
    fn from(text: &str) -> Self {
        Self::new().text(text)
    }
}

/// The font and the font size of a [`Paragraph`], and where its lines stand. By default, they are
/// those of the body: the lines fill their length, and no space is around the paragraph.
///
/// The indents are 0 or more.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub struct ParagraphFormat {
    /// The name of the fonts in [`FontSet::with_named`]. With `None` or [`FontSet::UNNAMED`], they are those
    /// without a name.
    ///
    /// [`FontSet::with_named`]: crate::FontSet::with_named
    /// [`FontSet::UNNAMED`]: crate::FontSet::UNNAMED
    pub font: Option<Arc<str>>,
    /// The font size as a multiple of that of the body.
    ///
    /// The space before a larger paragraph is that between two lines of the body, or half of its own font
    /// size when that is more. The body after it goes on at the places of its lines, so that a heading that
    /// is only larger can have more space after it than before it. With a `line_span`, both are equal.
    pub scale: f32,
    /// The distance between the starts of two lines as a multiple of the font size of the paragraph.
    /// With `None`, it is that of the body for a `scale` of 1 without a `line_span`, and leaves half
    /// of the font size between the characters of two lines for others.
    pub line_height_ratio: Option<f32>,
    /// The number of lines of the body that the paragraph takes the place of. It stands in the middle
    /// of them, and takes more when it does not fit or has several lines. 0 stands for 1. With `None`,
    /// its lines follow those before it.
    pub line_span: Option<u32>,
    /// The space before the start of every line as a multiple of the font size of the body.
    pub indent: f32,
    /// The space after the end of every line as a multiple of the font size of the body.
    pub end_indent: f32,
    /// The space before the start of the first line, after that of `indent`, as a multiple of the
    /// font size of the paragraph.
    pub first_indent: f32,
    /// The space before the start of every line but the first, after that of `indent`, as a multiple
    /// of the font size of the paragraph.
    pub rest_indent: f32,
    /// Where the lines end. With `None`, it is where the options of the layout say.
    pub alignment: Option<TextAlignment>,
    /// Whether the paragraph stands at the start of the lines of the paragraphs that follow, which are
    /// shorter beside it. Without a paragraph or enough length beside it, it stands on lines of its own.
    pub is_cut_in: bool,
    /// Whether the paragraph stands across all columns of the page.
    pub spans_columns: bool,
    /// The number of lines of the body that are left empty before the paragraph.
    pub lines_before: u32,
    /// The number of lines of the body that are left empty after the paragraph. None of them starts
    /// a page.
    pub lines_after: u32,
}

impl Default for ParagraphFormat {
    fn default() -> Self {
        Self {
            font: None,
            scale: 1.0,
            line_height_ratio: None,
            line_span: None,
            indent: 0.0,
            end_indent: 0.0,
            first_indent: 0.0,
            rest_indent: 0.0,
            alignment: None,
            is_cut_in: false,
            spans_columns: false,
            lines_before: 0,
            lines_after: 0,
        }
    }
}

impl ParagraphFormat {
    /// Makes the format of the body.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Sets the name of the fonts.
    #[must_use]
    pub fn with_font(mut self, name: &str) -> Self {
        self.font = Some(name.into());
        self
    }

    /// Sets the font size as a multiple of that of the body. For a heading, [`Self::with_line_span`] makes the
    /// spaces before and after it equal.
    #[must_use]
    pub fn with_scale(mut self, scale: f32) -> Self {
        self.scale = scale;
        self
    }

    /// Sets the distance between the starts of two lines as a multiple of the font size of the
    /// paragraph.
    #[must_use]
    pub fn with_line_height_ratio(mut self, ratio: f32) -> Self {
        self.line_height_ratio = Some(ratio);
        self
    }

    /// Sets the number of lines of the body that the paragraph takes the place of.
    #[must_use]
    pub fn with_line_span(mut self, lines: u32) -> Self {
        self.line_span = Some(lines);
        self
    }

    /// Sets the space before the start of every line.
    #[must_use]
    pub fn with_indent(mut self, indent: f32) -> Self {
        self.indent = indent;
        self
    }

    /// Sets the space after the end of every line.
    #[must_use]
    pub fn with_end_indent(mut self, indent: f32) -> Self {
        self.end_indent = indent;
        self
    }

    /// Sets the space before the start of the first line, after that of every line.
    #[must_use]
    pub fn with_first_indent(mut self, indent: f32) -> Self {
        self.first_indent = indent;
        self
    }

    /// Sets the space before the start of every line but the first, after that of every line.
    #[must_use]
    pub fn with_rest_indent(mut self, indent: f32) -> Self {
        self.rest_indent = indent;
        self
    }

    /// Sets where the lines end.
    #[must_use]
    pub fn with_alignment(mut self, alignment: TextAlignment) -> Self {
        self.alignment = Some(alignment);
        self
    }

    /// Makes the paragraph stand at the start of the lines of the paragraphs that follow.
    #[must_use]
    pub fn with_cut_in(mut self) -> Self {
        self.is_cut_in = true;
        self
    }

    /// Makes the paragraph stand across all columns of the page.
    #[must_use]
    pub fn with_column_span(mut self) -> Self {
        self.spans_columns = true;
        self
    }

    /// Sets the number of empty lines before the paragraph.
    #[must_use]
    pub fn with_lines_before(mut self, lines: u32) -> Self {
        self.lines_before = lines;
        self
    }

    /// Sets the number of empty lines after the paragraph.
    #[must_use]
    pub fn with_lines_after(mut self, lines: u32) -> Self {
        self.lines_after = lines;
        self
    }

    /// Returns the name and the value of the first field that is not a length or a scale.
    fn invalid_field(&self) -> Option<(&'static str, f32)> {
        let scales = [
            ("scale", self.scale),
            ("line_height_ratio", self.line_height_ratio.unwrap_or(1.0)),
        ];
        let indents = [
            ("indent", self.indent),
            ("end_indent", self.end_indent),
            ("first_indent", self.first_indent),
            ("rest_indent", self.rest_indent),
        ];
        let invalid_scale = scales.into_iter().find(|&(_, value)| !is_positive(value));
        invalid_scale.or_else(|| indents.into_iter().find(|&(_, value)| !is_space(value)))
    }
}

/// What a paragraph is in the structure of a document.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
enum ParagraphRole {
    #[default]
    Text,
    Heading {
        level: u8,
        /// The end of the title if text can follow it.
        end: Option<usize>,
    },
    Caption(Caption),
}

/// The image or the table that a [`Paragraph`] is the caption of. The two share a page when they fit.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Caption {
    /// The block before the paragraph. Only other captions of it may stand between the two.
    OfPrevious,
    /// The block after the paragraph. Only other captions of it may stand between the two.
    OfNext,
}

/// The title of a part of a document.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct Heading {
    /// The place in the structure of the document: 1 for the highest level, and more for the parts of
    /// a part.
    pub level: u8,
    /// The bytes of [`Paragraph::as_str`] that are the title.
    pub bytes: Range<usize>,
}

/// A place in a [`Paragraph`] from which the text is at the end of its line.
#[derive(Debug, Clone, Copy, PartialEq)]
#[non_exhaustive]
pub struct EndAlignment {
    /// The number of bytes of [`Paragraph::as_str`] before the place.
    pub offset: usize,
    /// The space between the text and the end of its line in ems of the body.
    pub indent: f32,
}

/// A mark in a [`Paragraph`] that refers to a note.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct NoteMark {
    /// The number of bytes of [`Paragraph::as_str`] before the mark.
    pub offset: usize,
    /// The characters of the mark.
    pub text: Arc<str>,
    /// The index of the note in [`Document::notes`]. A document can lack the note. The mark is then drawn like
    /// the others, and [`Hit::note_of_mark`](crate::Hit::note_of_mark) has this index too.
    pub note: usize,
}

/// A part of the text of a paragraph with one decoration.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub struct Run {
    /// The bytes of [`Paragraph::as_str`].
    pub bytes: Range<usize>,
    /// How the characters are set.
    pub decoration: Decoration,
}

/// How the characters of a [`Run`] are set, and what stands beside them.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub struct Decoration {
    /// The name of the fonts in [`FontSet::with_named`]. With `None`, they are those of the paragraph, and
    /// with [`FontSet::UNNAMED`], those without a name.
    ///
    /// [`FontSet::with_named`]: crate::FontSet::with_named
    /// [`FontSet::UNNAMED`]: crate::FontSet::UNNAMED
    pub font: Option<Arc<str>>,
    /// The font size as a multiple of that of the paragraph.
    pub scale: f32,
    /// Whether the characters are a superscript or a subscript. The font size is then that of `scale`
    /// times 0.6.
    pub script_position: Option<ScriptPosition>,
    /// Whether the characters are a note in two small lines within the line. The font size is then
    /// that of `scale` times 0.6. The runs beside it that have the value too are parts of the same note.
    pub is_warichu: bool,
    /// The text beside the characters.
    pub ruby: Option<Ruby>,
    /// The mark beside each character.
    pub emphasis: Option<Emphasis>,
    /// The line along the characters.
    pub underline: Option<Underline>,
    /// How letters, digits, and signs of half the width stand in vertical lines. With `None`, it
    /// depends on the word that they are in.
    pub orientation: Option<TextOrientation>,
    /// The images that are drawn in the place of characters, each with the characters.
    pub images: Vec<(Arc<str>, Image)>,
}

impl Default for Decoration {
    fn default() -> Self {
        Self {
            font: None,
            scale: 1.0,
            script_position: None,
            is_warichu: false,
            ruby: None,
            emphasis: None,
            underline: None,
            orientation: None,
            images: Vec::new(),
        }
    }
}

impl Decoration {
    /// Makes a decoration that sets the characters like others and has nothing beside them.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Sets the name of the fonts.
    #[must_use]
    pub fn with_font(mut self, name: &str) -> Self {
        self.font = Some(name.into());
        self
    }

    /// Sets the font size as a multiple of that of the paragraph.
    #[must_use]
    pub fn with_scale(mut self, scale: f32) -> Self {
        self.scale = scale;
        self
    }

    /// Makes the characters a superscript or a subscript.
    #[must_use]
    pub fn with_script_position(mut self, position: ScriptPosition) -> Self {
        self.script_position = Some(position);
        self
    }

    /// Makes the characters a note in two small lines within the line.
    #[must_use]
    pub fn with_warichu(mut self) -> Self {
        self.is_warichu = true;
        self
    }

    /// Sets the ruby beside all characters of the run together. An empty `ruby` is no ruby.
    #[must_use]
    pub fn with_ruby(mut self, ruby: &str) -> Self {
        self.ruby = Ruby::from_parts([("", ruby)]);
        self
    }

    /// Sets a ruby beside each part of the run. A part is a base and its ruby. When the bases together
    /// are not the text of the run, the rubies stand beside all its characters together.
    #[must_use]
    pub fn with_ruby_parts<'a>(
        mut self,
        parts: impl IntoIterator<Item = (&'a str, &'a str)>,
    ) -> Self {
        self.ruby = Ruby::from_parts(parts);
        self
    }

    /// Sets the emphasis mark.
    #[must_use]
    pub fn with_emphasis(mut self, emphasis: Emphasis) -> Self {
        self.emphasis = Some(emphasis);
        self
    }

    /// Sets the line along the characters. It is one line with that of the text beside it.
    #[must_use]
    pub fn with_underline(mut self, underline: Underline) -> Self {
        self.underline = Some(underline);
        self
    }

    /// Sets how the characters stand in vertical lines.
    #[must_use]
    pub fn with_orientation(mut self, orientation: TextOrientation) -> Self {
        self.orientation = Some(orientation);
        self
    }

    /// Draws `image` in the place of every `text` in the run. Where the texts of two images overlap,
    /// the first one in the run is drawn, and the longer one of two with the same start.
    #[must_use]
    pub fn with_image(mut self, text: &str, image: Image) -> Self {
        self.images.push((text.into(), image));
        self
    }
}

/// An image in the place of characters of a paragraph.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct ImageInText {
    /// The bytes of the characters.
    pub(crate) bytes: Range<usize>,
    pub(crate) image: Image,
}

/// Returns the images that are in the place of their texts in `base`.
fn images_in<'a>(
    base: &'a str,
    images: &'a [(Arc<str>, Image)],
) -> impl Iterator<Item = (Range<usize>, &'a Image)> {
    let mut start = 0;
    std::iter::from_fn(move || {
        let mut starts = base[start..].char_indices().filter(|_| !images.is_empty());
        let (bytes, image) = starts.find_map(|(offset, _)| {
            let start = start + offset;
            let images = images
                .iter()
                .filter(|(text, _)| !text.is_empty() && base[start..].starts_with(&**text));
            let (text, image) = images.min_by_key(|(text, _)| Reverse(text.len()))?;
            Some((start..start + text.len(), image))
        })?;
        start = bytes.end;
        Some((bytes, image))
    })
}

/// The text beside the characters of a [`Run`].
#[derive(Debug, Clone, PartialEq)]
pub struct Ruby {
    /// The text, which is never empty.
    text: Arc<str>,
    /// At least two parts, or none.
    parts: Arc<[RubyPart]>,
}

/// A part of a word and the ruby beside it.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct RubyPart {
    /// The characters that the ruby belongs to.
    pub base: Arc<str>,
    /// The bytes of [`Ruby::as_str`], which are empty for a part without a ruby.
    pub bytes: Range<usize>,
    /// The start of `base` from that of the word.
    start: usize,
}

impl RubyPart {
    /// Returns the bytes of the base from the start of the word.
    pub(crate) fn base_bytes(&self) -> Range<usize> {
        self.start..self.start + self.base.len()
    }
}

impl Ruby {
    /// Returns the ruby of `parts`, or `None` when no part has one. The ruby of a part without a base
    /// belongs to the part before it, or to the first one with a base.
    fn from_parts<'a>(parts: impl IntoIterator<Item = (&'a str, &'a str)>) -> Option<Self> {
        let mut text = String::new();
        let mut with_base: Vec<RubyPart> = Vec::new();
        for (base, ruby) in parts {
            let start = text.len();
            text.push_str(ruby);
            if !base.is_empty() {
                let previous = with_base.last();
                with_base.push(RubyPart {
                    base: base.into(),
                    bytes: previous.map_or(0, |_| start)..text.len(),
                    start: previous.map_or(0, |previous| previous.base_bytes().end),
                });
            } else if let Some(previous) = with_base.last_mut() {
                previous.bytes.end = text.len();
            }
        }
        if with_base.len() < 2 {
            with_base.clear();
        }
        (!text.is_empty()).then(|| Self {
            text: text.into(),
            parts: with_base.into(),
        })
    }

    /// Joins the parts unless their bases together are `base`.
    fn match_base(&mut self, base: &str) {
        let mut rest = Some(base);
        for part in &*self.parts {
            rest = rest.and_then(|rest| rest.strip_prefix(&*part.base));
        }
        if !self.parts.is_empty() && rest != Some("") {
            self.parts = Arc::default();
        }
    }

    /// Returns the ruby with other bases, which `base_of` returns for the bytes of the run that each
    /// part has.
    pub(crate) fn with_bases(&self, base_of: impl Fn(Range<usize>) -> String) -> Option<Self> {
        if self.parts.is_empty() {
            return Some(self.clone());
        }
        let bases = self.parts.iter().map(|part| base_of(part.base_bytes()));
        let bases: Vec<String> = bases.collect();
        let parts = bases.iter().zip(&*self.parts);
        Self::from_parts(parts.map(|(base, part)| (&**base, &self.text[part.bytes.clone()])))
    }

    /// Returns the ruby of the characters in `range` of the run. The ruby of a part whose characters
    /// start before `end_of_others` belongs to others of them.
    pub(crate) fn within(&self, range: Range<usize>, end_of_others: usize) -> Option<Self> {
        if self.parts.is_empty() {
            return (end_of_others == 0).then(|| self.clone());
        }
        let first = self
            .parts
            .partition_point(|part| part.base_bytes().end <= range.start);
        let parts = self.parts[first..].iter();
        Self::from_parts(parts.take_while(|part| part.start < range.end).map(|part| {
            let base = part.base_bytes();
            let characters =
                range.start.max(base.start) - base.start..range.end.min(base.end) - base.start;
            let ruby = if part.start < end_of_others {
                ""
            } else {
                &self.text[part.bytes.clone()]
            };
            (&part.base[characters], ruby)
        }))
    }

    /// Returns the whole text.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.text
    }

    /// Returns the parts of a word with the ruby of each, in the order of the text. A ruby beside all
    /// characters of the run together has none.
    #[must_use]
    pub fn parts(&self) -> &[RubyPart] {
        &self.parts
    }
}

/// A mark that emphasizes a character.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Emphasis {
    /// The usual mark of the writing mode: `﹅` in vertical lines, and `•` in horizontal ones.
    Standard,
    /// `﹅`, U+FE45.
    Sesame,
    /// `﹆`, U+FE46.
    WhiteSesame,
    /// `•`, U+2022.
    Bullet,
    /// `◦`, U+25E6.
    WhiteBullet,
    /// `●`, U+25CF.
    BlackCircle,
    /// `○`, U+25CB.
    WhiteCircle,
    /// `◎`, U+25CE.
    Bullseye,
    /// `◉`, U+25C9.
    Fisheye,
    /// `▲`, U+25B2.
    BlackTriangle,
    /// `△`, U+25B3.
    WhiteTriangle,
}

/// The side of the characters around it that a small character is at.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum ScriptPosition {
    /// The upper side of horizontal lines, and the right side of vertical ones.
    Superscript,
    /// The lower side of horizontal lines, and the left side of vertical ones.
    Subscript,
}

/// A line along the characters: at the right of vertical ones, and below horizontal ones.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Underline {
    /// One line without gaps.
    Solid,
}

/// How characters stand in a vertical line.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum TextOrientation {
    /// Letters, digits, and signs of half the width upright, one below another.
    Upright,
    /// Letters, digits, and signs of half the width turned clockwise by 90 degrees.
    Sideways,
    /// All characters of the run upright side by side in one em, like one character of the text. Letters,
    /// digits, and signs of full width have their forms of half the width, and brackets have no blank half.
    /// Wider characters shrink together to one em. Each of two adjacent runs has an em, and so has each
    /// part of a run with a ruby beside each part. An image in the run stands between two groups of
    /// characters. The brackets around the whole text of a warichu enclose both lines as in other runs. It
    /// has no effect on the superscripts and the subscripts of Western characters. In horizontal lines,
    /// the run is set as without an orientation, and characters of full width keep their width.
    Combined,
}

/// An image between two paragraphs, or in the place of characters.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub struct Image {
    /// The name by which the caller finds the image again.
    pub key: Arc<str>,
    /// The size in layout units, or `None` while it is unknown. A length that is not a finite positive
    /// number is an error of the layout. In the place of characters, only the ratio of the two matters.
    pub size: Option<Size>,
    /// What the image shows, for readers who do not see it. In the place of characters, `None` stands
    /// for the characters.
    pub description: Option<Arc<str>>,
    /// Whether the image stands across all columns of the page. In the place of characters, it has no
    /// effect.
    pub spans_columns: bool,
}

impl Image {
    /// Makes an image without a description.
    #[must_use]
    pub fn new(key: &str, size: Option<Size>) -> Self {
        Self {
            key: key.into(),
            size,
            description: None,
            spans_columns: false,
        }
    }

    /// Sets what the image shows.
    #[must_use]
    pub fn with_description(mut self, description: &str) -> Self {
        self.description = Some(description.into());
        self
    }

    /// Makes the image stand across all columns of the page.
    #[must_use]
    pub fn with_column_span(mut self) -> Self {
        self.spans_columns = true;
        self
    }

    /// Returns the name and the value of the first length of the size that is not a finite positive number.
    pub(crate) fn invalid_field(&self) -> Option<(&'static str, f32)> {
        let Size { width, height } = self.size?;
        let lengths = [("width", width), ("height", height)];
        lengths.into_iter().find(|&(_, value)| !is_positive(value))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn paragraphs(document: &Document) -> Vec<&str> {
        document
            .blocks()
            .iter()
            .map(|block| match block {
                Block::Paragraph(paragraph) => paragraph.as_str(),
                other => panic!("{other:?} is not a paragraph"),
            })
            .collect()
    }

    fn whole(document: &Document) -> PositionRange {
        PositionRange::new(TextPosition::default(), document.end())
    }

    #[test]
    fn plain_text_makes_one_paragraph_of_each_line() {
        let cases: serde_json::Value =
            serde_json::from_str(include_str!("../../../fixtures/plain-text.json"))
                .expect("the fixture is JSON");
        let cases = cases.as_array().expect("the fixture is an array");
        assert!(!cases.is_empty());
        for case in cases {
            let text = case["text"].as_str().expect("a text");
            let expected: Vec<&str> = case["paragraphs"]
                .as_array()
                .expect("paragraphs")
                .iter()
                .map(|paragraph| paragraph.as_str().expect("a paragraph"))
                .collect();
            assert_eq!(
                paragraphs(&Document::from_plain_text(text)),
                expected,
                "{text:?}"
            );
        }
    }

    #[test]
    fn push_returns_the_index_of_the_block() {
        let mut document = Document::new();
        assert_eq!(document.push(Paragraph::from("一")), 0);
        assert_eq!(document.push(Image::new("image", None)), 1);
        assert_eq!(document.push(Block::PageBreak), 2);
        assert_eq!(document.blocks().len(), 3);
        assert_eq!(document.end(), TextPosition::new(2, 0));
    }

    #[test]
    fn a_document_has_notes_beside_its_blocks() {
        let mut document = Document::new();
        assert_eq!(document.push_note("一の注"), 0);
        assert_eq!(document.push_note(Paragraph::from("二の注")), 1);
        let note = Note::from_iter([
            Paragraph::from("三").into(),
            Block::PageBreak,
            Paragraph::from("の注").into(),
        ]);
        assert_eq!(document.push_note(note), 2);
        assert!(document.blocks().is_empty());
        assert_eq!(document.end(), TextPosition::default());
        assert_eq!(document.block_at(TextPosition::default()), None);
        let at = |note, block| document.block_at(TextPosition::in_note(note, block, 0));
        assert_eq!(at(1, 0), Some(&Paragraph::from("二の注").into()));
        assert_eq!(at(2, 1), Some(&Block::PageBreak));

        document.push(Paragraph::from("一"));
        let whole = PositionRange::new(document.end(), TextPosition::default());
        assert_eq!(document.text(whole), "一");
        let note = |block, offset| TextPosition::in_note(2, block, offset);
        let range = PositionRange::new(note(0, 0), note(2, 3));
        assert_eq!(document.text(range), "三\nの");
        let first = PositionRange::new(
            TextPosition::in_note(0, 0, 3),
            TextPosition::in_note(0, usize::MAX, 0),
        );
        assert_eq!(document.text(first), "の注");
    }

    #[test]
    fn a_mark_is_beside_the_text() {
        let paragraph = Paragraph::from("山")
            .note_mark("1", 4)
            .text("川")
            .note_mark("", 0);
        assert_eq!(paragraph.as_str(), "山川");
        assert_eq!(paragraph.runs().len(), 1);
        let marks = paragraph.note_marks().iter();
        let marks: Vec<_> = marks
            .map(|mark| (mark.offset, &*mark.text, mark.note))
            .collect();
        assert_eq!(marks, [(3, "1", 4), (6, "", 0)]);
    }

    #[test]
    fn adjacent_texts_make_one_run() {
        let paragraph = Paragraph::new().text("一").text("").text("二");
        assert_eq!(paragraph, Paragraph::from("一二"));
        assert_eq!(paragraph.runs().len(), 1);
        assert_eq!(paragraph.runs()[0].bytes, 0..6);
        assert_eq!(Paragraph::from(""), Paragraph::new());
        assert!(Paragraph::new().runs().is_empty());
    }

    #[test]
    fn runs_cover_the_text() {
        let both = Decoration::new()
            .with_ruby("ruby")
            .with_emphasis(Emphasis::Standard);
        let paragraph = Paragraph::new()
            .text("一")
            .ruby("二", "に")
            .ruby("三", "に")
            .emphasis("四")
            .decorated("五", both.clone());
        assert_eq!(paragraph.as_str(), "一二三四五");
        let runs: Vec<_> = paragraph
            .runs()
            .iter()
            .map(|run| (run.bytes.clone(), run.decoration.clone()))
            .collect();
        assert_eq!(
            runs,
            [
                (0..3, Decoration::new()),
                (3..6, Decoration::new().with_ruby("に")),
                (6..9, Decoration::new().with_ruby("に")),
                (9..12, Decoration::new().with_emphasis(Emphasis::Standard)),
                (12..15, both),
            ]
        );
    }

    #[test]
    fn the_parts_of_a_word_are_those_with_a_base() {
        let word = |parts: &[(&str, &str)]| Paragraph::new().ruby_parts(parts.iter().copied());
        let capital = word(&[("東", "とう"), ("京", "きょう")]);
        assert_eq!(capital.as_str(), "東京");
        let ruby = capital.runs()[0].decoration.ruby.as_ref().unwrap();
        assert_eq!(ruby.as_str(), "とうきょう");
        let parts: Vec<_> = ruby
            .parts()
            .iter()
            .map(|part| (&*part.base, &ruby.as_str()[part.bytes.clone()]))
            .collect();
        assert_eq!(parts, [("東", "とう"), ("京", "きょう")]);

        for (parts, expected) in [
            // The ruby of a part without a base is that of a part beside it.
            (
                &[
                    ("", "と"),
                    ("東", "う"),
                    ("", "きょ"),
                    ("京", "う"),
                    ("", ""),
                ][..],
                &[("東", "とうきょ"), ("京", "う")][..],
            ),
            (
                &[("", "と"), ("", "う"), ("東", ""), ("京", "")],
                &[("東", "とう"), ("京", "")],
            ),
        ] {
            assert_eq!(word(parts), word(expected), "{parts:?}");
        }
        assert_eq!(
            word(&[("東京", "とうきょう")]),
            Paragraph::new().ruby("東京", "とうきょう")
        );
        assert_eq!(
            word(&[("", "と"), ("", "う")]),
            Paragraph::new().ruby("", "とう")
        );
        assert_eq!(word(&[("東", ""), ("京", "")]), Paragraph::from("東京"));
        assert_eq!(word(&[]), Paragraph::new());
        assert_ne!(capital, Paragraph::new().ruby("東京", "とうきょう"));
    }

    #[test]
    fn parts_that_are_not_the_text_have_their_rubies_together() {
        let decoration = Decoration::new().with_ruby_parts([("東", "とう"), ("京", "きょう")]);
        let word = Paragraph::new().ruby_parts([("東", "とう"), ("京", "きょう")]);
        assert_eq!(Paragraph::new().decorated("東京", decoration.clone()), word);
        for base in ["東", "東京都", "京東", ""] {
            assert_eq!(
                Paragraph::new().decorated(base, decoration.clone()),
                Paragraph::new().ruby(base, "とうきょう"),
            );
        }
    }

    #[test]
    fn an_empty_ruby_is_no_ruby() {
        assert_eq!(
            Paragraph::new().text("一").ruby("二", ""),
            Paragraph::from("一二")
        );
        assert_eq!(Decoration::new().with_ruby(""), Decoration::new());
    }

    #[test]
    fn a_position_is_in_the_block_nearest_to_it() {
        let blocks = [Paragraph::from("一").into(), Block::PageBreak];
        let document = Document::from_iter(blocks.clone());
        for (block, offset, expected) in [(0, 0, 0), (0, 9, 0), (1, 0, 1), (1, 9, 1), (7, 0, 1)] {
            let position = TextPosition::new(block, offset);
            assert_eq!(document.block_at(position), Some(&blocks[expected]));
        }
        assert_eq!(Document::new().block_at(TextPosition::new(0, 0)), None);
    }

    #[test]
    fn a_decorated_empty_text_separates_runs() {
        let paragraph = Paragraph::new().text("一").ruby("", "る").text("二");
        let bytes: Vec<_> = paragraph
            .runs()
            .iter()
            .map(|run| run.bytes.clone())
            .collect();
        assert_eq!(bytes, [0..3, 3..3, 3..6]);
    }

    #[test]
    fn a_copied_cell_with_a_separator_is_in_quotes() {
        let table = Table::new().row(["一\n二", "a\tb"]).row(["\"三\"", "四"]);
        let document = Document::from_iter([
            Block::from(Paragraph::from("前\"")),
            table.clone().into(),
            Block::from(Paragraph::from("後")),
        ]);
        let copy = |start: (usize, usize), end: (usize, usize)| {
            let at = |(block, offset)| TextPosition::new(block, offset);
            document.text_for_copy(PositionRange::new(at(start), at(end)))
        };
        let end = table.as_str().len();
        assert_eq!(table.as_str(), "一\n二\ta\tb\n\"三\"\t四");
        assert_eq!(
            document.text(whole(&document)),
            format!("前\"\n{}\n後", table.as_str())
        );
        assert_eq!(
            document.text_for_copy(whole(&document)),
            "前\"\n\"一\n二\"\t\"a\tb\"\n\"\"\"三\"\"\"\t四\n後"
        );
        // The parts of the cells at both ends.
        assert_eq!(copy((1, 4), (1, 9)), "二\ta");
        assert_eq!(copy((1, 3), (1, 9)), "\"\n二\"\ta");
        assert_eq!(copy((1, 7), (1, end)), "\t\"a\tb\"\n\"\"\"三\"\"\"\t四");
        // One cell is as it is.
        assert_eq!(copy((1, 0), (1, 7)), "一\n二");
        assert_eq!(copy((1, end - 9), (1, end - 4)), "\"三\"");
    }

    #[test]
    fn text_joins_the_paragraphs_of_a_range() {
        let document = Document::from_iter([
            Block::from(Paragraph::new().text("一").ruby("二", "に")),
            Block::from(Image::new("image", None).with_description("画像")),
            Block::from(Paragraph::new()),
            Block::PageBreak,
            Block::from(Paragraph::from("三四")),
        ]);
        assert_eq!(document.text(whole(&document)), "一二\n\n三四");
        let at = TextPosition::new;
        for (from, to, expected) in [
            (at(0, 3), at(0, 6), "二"),
            (at(0, 3), at(4, 3), "二\n\n三"),
            (at(4, 3), at(0, 3), "二\n\n三"),
            (at(0, 4), at(0, 5), ""),
            (at(1, 0), at(4, 0), "\n"),
            (at(1, 0), at(1, 9), ""),
            (at(4, 0), at(9, 9), "三四"),
        ] {
            assert_eq!(
                document.text(PositionRange::new(from, to)),
                expected,
                "{from:?} {to:?}"
            );
        }
        assert_eq!(Document::new().text(whole(&document)), "");
    }
}
