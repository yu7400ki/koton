use std::ops::Range;
use std::sync::Arc;

use crate::geometry::Size;
use crate::options::TextAlignment;
use crate::options::is_positive;
use crate::position::{PositionRange, TextPosition};

/// A text as a sequence of blocks. The index of a block is its place in the sequence.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Document {
    blocks: Vec<Block>,
}

impl Document {
    /// Makes a document without blocks.
    pub fn new() -> Self {
        Self::default()
    }

    /// Makes one paragraph of each line. Lines end at `\r\n`, `\n`, `\r`, or the end of `text`.
    /// An empty `text` makes no paragraph, and neither does a line end at the end of `text`.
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

    /// Appends `block` and returns its index.
    pub fn push(&mut self, block: impl Into<Block>) -> usize {
        self.blocks.push(block.into());
        self.blocks.len() - 1
    }

    /// Returns the blocks in their order.
    pub fn blocks(&self) -> &[Block] {
        &self.blocks
    }

    /// Returns the block that `position` is in, or `None` in a document without blocks.
    pub fn block_at(&self, position: TextPosition) -> Option<&Block> {
        self.blocks.get(self.resolve(position).block)
    }

    /// Returns the text of `range` without ruby. `\n` stands between two paragraphs.
    /// Images and page breaks have no text.
    pub fn text(&self, range: PositionRange) -> String {
        let start = self.resolve(range.start());
        let end = self.resolve(range.end());
        let mut text = String::new();
        let mut is_first = true;
        let blocks = self.blocks.iter().enumerate();
        for (index, block) in blocks.skip(start.block).take(end.block - start.block + 1) {
            let Block::Paragraph(paragraph) = block else {
                continue;
            };
            let paragraph = paragraph.as_str();
            let from = if index == start.block {
                start.offset
            } else {
                0
            };
            let to = if index == end.block {
                end.offset
            } else {
                paragraph.len()
            };
            if !is_first {
                text.push('\n');
            }
            is_first = false;
            text.push_str(&paragraph[from..to]);
        }
        text
    }

    /// Returns the position after the last character of the last block.
    pub fn end(&self) -> TextPosition {
        match self.blocks.last() {
            Some(block) => TextPosition {
                block: self.blocks.len() - 1,
                offset: match block {
                    Block::Paragraph(paragraph) => paragraph.as_str().len(),
                    Block::Image(_) | Block::PageBreak => 0,
                },
            },
            None => TextPosition::default(),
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
    /// Ends the page that has a line or an image. The next block starts a page.
    PageBreak,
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

/// A paragraph. A `\r\n`, `\n`, or `\r` in its text ends the line there.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Paragraph {
    text: String,
    /// The runs cover `text` in order. Two runs without a decoration are adjacent only at the end of a
    /// heading.
    runs: Vec<Run>,
    format: ParagraphFormat,
    role: ParagraphRole,
}

impl Paragraph {
    /// Makes a paragraph without text.
    pub fn new() -> Self {
        Self::default()
    }

    /// Appends `text` without a decoration.
    pub fn text(self, text: &str) -> Self {
        self.decorated(text, Decoration::new())
    }

    /// Appends `base` with `ruby` beside it. An empty `ruby` is no ruby.
    pub fn ruby(self, base: &str, ruby: &str) -> Self {
        self.decorated(base, Decoration::new().with_ruby(ruby))
    }

    /// Appends `base` with an emphasis mark beside each character.
    pub fn emphasis(self, base: &str) -> Self {
        self.decorated(base, Decoration::new().with_emphasis(Emphasis::Standard))
    }

    /// Appends `base` with `decoration`.
    pub fn decorated(mut self, base: &str, decoration: Decoration) -> Self {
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

    /// Sets where the lines stand.
    pub fn with_format(mut self, format: ParagraphFormat) -> Self {
        self.format = format;
        self
    }

    /// Makes the whole paragraph a heading of `level`. The highest level is 1, and 0 stands for it.
    /// The lines of a heading share a page with the text or the image that follows, when they fit.
    pub fn with_heading(mut self, level: u8) -> Self {
        self.role = ParagraphRole::Heading {
            level: level.max(1),
            end: None,
        };
        self
    }

    /// Makes the text that the paragraph has so far a heading of `level`. The text that is appended
    /// later follows it on the same line. The highest level is 1, and 0 stands for it.
    pub fn with_run_in_heading(mut self, level: u8) -> Self {
        self.role = ParagraphRole::Heading {
            level: level.max(1),
            end: Some(self.text.len()),
        };
        self
    }

    /// Makes the paragraph the caption of an image beside it. Without one there, it is set like
    /// others. A paragraph is a heading or a caption, whichever is given last.
    pub fn with_caption(mut self, caption: Caption) -> Self {
        self.role = ParagraphRole::Caption(caption);
        self
    }

    /// Returns which block the paragraph is the caption of.
    pub fn caption(&self) -> Option<Caption> {
        match self.role {
            ParagraphRole::Caption(caption) => Some(caption),
            ParagraphRole::Text | ParagraphRole::Heading { .. } => None,
        }
    }

    /// Returns the heading that the paragraph is or starts with. A title without text is none.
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

    /// Returns where the lines stand.
    pub fn format(&self) -> &ParagraphFormat {
        &self.format
    }

    /// Returns the text without ruby.
    pub fn as_str(&self) -> &str {
        &self.text
    }

    /// Returns the parts of the text with their decorations, in the order of the text.
    pub fn runs(&self) -> &[Run] {
        &self.runs
    }

    /// Returns the first value of the paragraph that is not a length or a scale: the offset of the
    /// text that has it, the name of its field, and the value.
    pub(crate) fn invalid_value(&self) -> Option<(usize, &'static str, f32)> {
        let of_format = self.format.invalid_field();
        let of_format = of_format.map(|(name, value)| (0, name, value));
        of_format.or_else(|| {
            let scales = self
                .runs
                .iter()
                .map(|run| (run.bytes.start, "scale", run.decoration.scale));
            scales
                .into_iter()
                .find(|&(_, _, value)| !is_positive(value))
        })
    }
}

impl From<&str> for Paragraph {
    fn from(text: &str) -> Self {
        Self::new().text(text)
    }
}

/// The font size of a [`Paragraph`], and where its lines stand. By default, they are those of the
/// body: the lines fill their length, and no space is around the paragraph.
///
/// The indents are 0 or more.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub struct ParagraphFormat {
    /// The font size as a multiple of that of the body.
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
    /// The number of lines of the body that are left empty before the paragraph.
    pub lines_before: u32,
    /// The number of lines of the body that are left empty after the paragraph. None of them starts
    /// a page.
    pub lines_after: u32,
}

impl Default for ParagraphFormat {
    fn default() -> Self {
        Self {
            scale: 1.0,
            line_height_ratio: None,
            line_span: None,
            indent: 0.0,
            end_indent: 0.0,
            first_indent: 0.0,
            rest_indent: 0.0,
            alignment: None,
            lines_before: 0,
            lines_after: 0,
        }
    }
}

impl ParagraphFormat {
    /// Makes the format of the body.
    pub fn new() -> Self {
        Self::default()
    }

    /// Sets the font size as a multiple of that of the body.
    pub fn with_scale(mut self, scale: f32) -> Self {
        self.scale = scale;
        self
    }

    /// Sets the distance between the starts of two lines as a multiple of the font size of the
    /// paragraph.
    pub fn with_line_height_ratio(mut self, ratio: f32) -> Self {
        self.line_height_ratio = Some(ratio);
        self
    }

    /// Sets the number of lines of the body that the paragraph takes the place of.
    pub fn with_line_span(mut self, lines: u32) -> Self {
        self.line_span = Some(lines);
        self
    }

    /// Sets the space before the start of every line.
    pub fn with_indent(mut self, indent: f32) -> Self {
        self.indent = indent;
        self
    }

    /// Sets the space after the end of every line.
    pub fn with_end_indent(mut self, indent: f32) -> Self {
        self.end_indent = indent;
        self
    }

    /// Sets the space before the start of the first line, after that of every line.
    pub fn with_first_indent(mut self, indent: f32) -> Self {
        self.first_indent = indent;
        self
    }

    /// Sets the space before the start of every line but the first, after that of every line.
    pub fn with_rest_indent(mut self, indent: f32) -> Self {
        self.rest_indent = indent;
        self
    }

    /// Sets where the lines end.
    pub fn with_alignment(mut self, alignment: TextAlignment) -> Self {
        self.alignment = Some(alignment);
        self
    }

    /// Sets the number of empty lines before the paragraph.
    pub fn with_lines_before(mut self, lines: u32) -> Self {
        self.lines_before = lines;
        self
    }

    /// Sets the number of empty lines after the paragraph.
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
        let is_indent = |value: f32| value.is_finite() && value >= 0.0;
        let invalid_scale = scales.into_iter().find(|&(_, value)| !is_positive(value));
        invalid_scale.or_else(|| indents.into_iter().find(|&(_, value)| !is_indent(value)))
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

/// The image that a [`Paragraph`] is the caption of. The two share a page when they fit.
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
    /// The font size as a multiple of that of the paragraph.
    pub scale: f32,
    /// The text beside the characters.
    pub ruby: Option<Ruby>,
    /// The mark beside each character.
    pub emphasis: Option<Emphasis>,
    /// The line along the characters.
    pub underline: Option<Underline>,
    /// How letters, digits, and signs of half the width stand in vertical lines. With `None`, it
    /// depends on the word that they are in.
    pub orientation: Option<TextOrientation>,
}

impl Default for Decoration {
    fn default() -> Self {
        Self {
            scale: 1.0,
            ruby: None,
            emphasis: None,
            underline: None,
            orientation: None,
        }
    }
}

impl Decoration {
    /// Makes a decoration that sets the characters like others and has nothing beside them.
    pub fn new() -> Self {
        Self::default()
    }

    /// Sets the font size as a multiple of that of the paragraph.
    pub fn with_scale(mut self, scale: f32) -> Self {
        self.scale = scale;
        self
    }

    /// Sets the ruby beside all characters of the run together. An empty `ruby` is no ruby.
    pub fn with_ruby(mut self, ruby: &str) -> Self {
        self.ruby = (!ruby.is_empty()).then(|| Ruby { text: ruby.into() });
        self
    }

    /// Sets the emphasis mark.
    pub fn with_emphasis(mut self, emphasis: Emphasis) -> Self {
        self.emphasis = Some(emphasis);
        self
    }

    /// Sets the line along the characters.
    pub fn with_underline(mut self, underline: Underline) -> Self {
        self.underline = Some(underline);
        self
    }

    /// Sets how letters, digits, and signs of half the width stand in vertical lines.
    pub fn with_orientation(mut self, orientation: TextOrientation) -> Self {
        self.orientation = Some(orientation);
        self
    }
}

/// The text beside the characters of a [`Run`].
#[derive(Debug, Clone, PartialEq)]
pub struct Ruby {
    /// The text, which is never empty.
    text: Arc<str>,
}

impl Ruby {
    /// Returns the whole text.
    pub fn as_str(&self) -> &str {
        &self.text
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

/// A line along the characters: at the right of vertical ones, and below horizontal ones.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Underline {
    /// One line without gaps.
    Solid,
}

/// How letters, digits, and signs of half the width stand in a vertical line.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum TextOrientation {
    /// Upright, one below another.
    Upright,
    /// Turned clockwise by 90 degrees.
    Sideways,
}

/// An image between two paragraphs.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub struct Image {
    /// The name by which the caller finds the image again.
    pub key: Arc<str>,
    /// The size in layout units, or `None` while it is unknown.
    pub size: Option<Size>,
    /// What the image shows, for readers who do not see it.
    pub description: Option<Arc<str>>,
}

impl Image {
    /// Makes an image without a description.
    pub fn new(key: &str, size: Option<Size>) -> Self {
        Self {
            key: key.into(),
            size,
            description: None,
        }
    }

    /// Sets what the image shows.
    pub fn with_description(mut self, description: &str) -> Self {
        self.description = Some(description.into());
        self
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
        assert_eq!(
            document.end(),
            TextPosition {
                block: 2,
                offset: 0
            }
        );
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
    fn text_joins_the_paragraphs_of_a_range() {
        let document = Document::from_iter([
            Block::from(Paragraph::new().text("一").ruby("二", "に")),
            Block::from(Image::new("image", None).with_description("画像")),
            Block::from(Paragraph::new()),
            Block::PageBreak,
            Block::from(Paragraph::from("三四")),
        ]);
        assert_eq!(document.text(whole(&document)), "一二\n\n三四");
        let at = |block, offset| TextPosition { block, offset };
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
