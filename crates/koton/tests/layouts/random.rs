//! Documents and conditions from a fixed random sequence.

use koton::{
    Block, Caption, Decoration, Document, Emphasis, Frame, Image, LayoutOptions, LineAdjustment,
    Note, Paragraph, ParagraphFormat, ScriptPosition, Size, Table, TableRules, TextAlignment,
    TextOrientation, Underline, WritingMode,
};

/// A sequence of numbers that depends only on its seed.
pub struct Random(u64);

impl Random {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut value = self.0;
        value = (value ^ (value >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        value = (value ^ (value >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        value ^ (value >> 31)
    }

    pub fn below(&mut self, limit: usize) -> usize {
        ((self.next() >> 33) as usize) % limit
    }

    pub fn one_in(&mut self, count: usize) -> bool {
        self.below(count) == 0
    }

    pub fn pick<'a, T>(&mut self, items: &'a [T]) -> &'a T {
        &items[self.below(items.len())]
    }

    /// Returns a number from 0 to 1.
    pub fn fraction(&mut self) -> f32 {
        self.below(1 << 20) as f32 / (1 << 20) as f32
    }
}

const LETTERS: &[&str] = &[
    "あ",
    "い",
    "う",
    "ん",
    "の",
    "を",
    "ア",
    "カ",
    "ン",
    "山",
    "光",
    "漢",
    "字",
    "国",
    "鬱",
    "𠮷",
    "葛\u{E0100}",
    "か\u{3099}",
    "は\u{309A}",
    "ヴ",
    "〆",
    "〇",
    "㋿",
    "㍿",
];
const SMALL_LETTERS: &[&str] = &[
    "っ", "ゃ", "ょ", "ぁ", "ッ", "ャ", "ヵ", "ー", "々", "ゝ", "ヽ", "〻",
];
const MARKS: &[&str] = &[
    "、", "。", "，", "．", "「", "」", "（", "）", "『", "』", "【", "】", "〈", "〉", "［", "］",
    "・", "：", "；", "！", "？", "‼", "⁉", "！？", "！！", "…", "……", "‥", "〜", "～", "－", "“",
    "”", "‘", "’", "〝", "〟", "／", "＼", "％", "℃", "￥",
];
const DASHES: &[&str] = &[
    "―",
    "――",
    "―――",
    "――――――――",
    "—",
    "——",
    "─",
    "──",
    "━",
    "‐",
    "–",
    "-",
    "−",
];
const SPACES: &[&str] = &[
    "　", "　　", " ", "  ", "\u{A0}", "\u{2003}", "\u{2009}", "\u{200B}", "\t",
];
const DIGITS: &[&str] = &[
    "1", "3", "12", "09", "100", "2026", "!?", "!!", "??", "!", "?", "!!!", "1.5", "10,000", "50%",
    "１", "１２", "Ａ", "Ｗ",
];
const WESTERN: &[&str] = &[
    "a",
    "Q",
    "Wi-Fi",
    "settings/network_advanced.json",
    "supercalifragilisticexpialidocious",
    "AVA",
    "office",
    "ﬁnd",
    "it's",
    "(",
    ")",
    "[x]",
    "\"",
    "~",
    "/",
    "&",
    "é",
    "e\u{301}",
    "ß",
    "Привет",
    "Ω",
    "don\u{2019}t",
    "https://example.com/a?b=c#d",
    "$5",
    "€5",
    "10–20",
    "№",
];
const OTHERS: &[&str] = &[
    "👨\u{200D}👩\u{200D}👧",
    "🇯🇵",
    "❤\u{FE0F}",
    "한국어",
    "ｱｲｳ",
    "ｶﾞ",
    "①",
    "㍍",
    "→",
    "★",
    "♪",
    "\u{2028}",
    "\u{2029}",
    "\u{85}",
    "\u{B}",
    "\u{C}",
    "\u{1}",
    "\u{2060}",
    "\u{AD}",
    "שלום",
    "مرحبا",
    "नमस्ते",
    "ภาษาไทย",
    "\u{FFFD}",
    "\u{E000}",
];
const RUBY: &[&str] = &["か", "き", "く", "け", "こ", "しょ", "っ", "ー", "ん", "を"];
const EMPHASIS: &[Emphasis] = &[
    Emphasis::Standard,
    Emphasis::Sesame,
    Emphasis::WhiteSesame,
    Emphasis::Bullet,
    Emphasis::WhiteBullet,
    Emphasis::BlackCircle,
    Emphasis::WhiteCircle,
    Emphasis::Bullseye,
    Emphasis::Fisheye,
    Emphasis::BlackTriangle,
    Emphasis::WhiteTriangle,
];

/// Returns `paragraph` with other decorations.
pub fn rebuilt(
    paragraph: &Paragraph,
    mut decorate: impl FnMut(Decoration) -> Decoration,
) -> Paragraph {
    with_decorations(paragraph, |copy, text, decoration| {
        copy.decorated(text, decorate(decoration))
    })
}

/// Returns `paragraph` whose runs are appended by `append`, which gets the text and the decoration.
pub fn with_decorations(
    paragraph: &Paragraph,
    mut append: impl FnMut(Paragraph, &str, Decoration) -> Paragraph,
) -> Paragraph {
    let text = paragraph.as_str();
    let mut copy = Paragraph::new().with_format(paragraph.format().clone());
    if let Some(caption) = paragraph.caption() {
        copy = copy.with_caption(caption);
    }
    let heading = paragraph.heading();
    for run in paragraph.runs() {
        copy = append(copy, &text[run.bytes.clone()], run.decoration.clone());
        if let Some(heading) = heading
            .as_ref()
            .filter(|title| title.bytes.end == run.bytes.end)
        {
            copy = copy.with_run_in_heading(heading.level);
        }
    }
    copy
}

/// Returns `table` with the cells that `edit` returns.
fn with_cells(table: &Table, mut edit: impl FnMut(&Paragraph) -> Paragraph) -> Table {
    let mut copy = Table::new()
        .with_header_columns(table.header_columns())
        .with_scale(table.scale())
        .with_rules(table.rules())
        .with_alignments(table.alignments().to_vec());
    for row in 0..table.row_count() {
        let cells = (0..table.column_count()).filter_map(|column| {
            let cell = table.cell(row, column)?;
            Some(edit(cell.paragraph))
        });
        let cells: Vec<Paragraph> = cells.collect();
        copy = if row < table.header_rows() {
            copy.header_row(cells)
        } else {
            copy.row(cells)
        };
    }
    copy
}

impl Random {
    pub fn new(seed: u64) -> Self {
        Self(seed)
    }

    fn text(&mut self, pieces: usize) -> String {
        let mut text = String::new();
        for _ in 0..pieces {
            let kind: &[&str] = match self.below(100) {
                0..=44 => LETTERS,
                45..=54 => SMALL_LETTERS,
                55..=74 => MARKS,
                75..=78 => DASHES,
                79..=83 => SPACES,
                84..=88 => DIGITS,
                89..=95 => WESTERN,
                96..=97 => OTHERS,
                _ => {
                    let character = char::from_u32(self.below(0x3_0000) as u32);
                    text.extend(character.filter(|character| !matches!(character, '\r' | '\n')));
                    continue;
                }
            };
            let piece: &&str = self.pick(kind);
            text.push_str(piece);
        }
        text
    }

    fn line_end(&mut self) -> &'static str {
        let line_ends: &'static [&'static str] = &["\n", "\r\n", "\r", "\n\n"];
        line_ends[self.below(line_ends.len())]
    }

    fn ruby(&mut self, base: &str) -> String {
        let count = match self.below(12) {
            0 => return self.text(1 + base.chars().count()),
            1 => return (*self.pick(WESTERN)).to_owned(),
            2 => 12 + self.below(30),
            _ => 1 + self.below(6),
        };
        (0..count).map(|_| *self.pick(RUBY)).collect()
    }

    /// Divides `text` and gives most parts a ruby.
    fn ruby_parts<'a>(&mut self, text: &'a str) -> Vec<(&'a str, String)> {
        let mut parts = Vec::new();
        let mut rest = text;
        while !rest.is_empty() {
            let count = 1 + self.below(2);
            let end = rest
                .char_indices()
                .nth(count)
                .map_or(rest.len(), |(end, _)| end);
            let (base, after) = rest.split_at(end);
            let ruby = if self.one_in(4) {
                String::new()
            } else {
                self.ruby(base)
            };
            parts.push((base, ruby));
            rest = after;
        }
        parts
    }

    fn scale(&mut self) -> f32 {
        match self.below(4) {
            0 => 0.3 + 3.0 * self.fraction(),
            _ => *self.pick(&[0.5, 0.8, 0.9, 1.2, 1.5, 2.0]),
        }
    }

    /// Returns a format with any font size and distance of the lines.
    fn format(&mut self) -> ParagraphFormat {
        let mut format = ParagraphFormat::new()
            .with_lines_before(self.below(3) as u32)
            .with_lines_after(self.below(3) as u32);
        if self.one_in(2) {
            format.scale = self.scale();
        }
        if self.one_in(4) {
            format.line_height_ratio = Some(0.8 + 2.0 * self.fraction());
        }
        if self.one_in(4) {
            format.line_span = Some(self.below(6) as u32);
        }
        if self.one_in(3) {
            format.indent = 3.0 * self.fraction();
            format.first_indent = 2.0 * self.fraction();
        }
        format
    }

    fn paragraph(&mut self, has_line_ends: bool, has_sizes: bool) -> Paragraph {
        let runs = if self.one_in(8) {
            0
        } else {
            1 + self.below(10)
        };
        let mut paragraph = Paragraph::new();
        for _ in 0..runs {
            let has_ruby = self.one_in(3);
            let pieces = match self.below(25) {
                0 => 0,
                1 => 40,
                _ if has_ruby => 1 + self.below(4),
                _ => 1 + self.below(12),
            };
            let mut text = self.text(pieces);
            if has_line_ends && self.one_in(6) {
                text.push_str(self.line_end());
                text.push_str(&self.text(pieces));
            }
            let mut decoration = Decoration::new();
            if has_ruby {
                let mut ruby = self.ruby(&text);
                if has_line_ends && self.one_in(12) {
                    ruby.push_str(self.line_end());
                }
                decoration = if self.one_in(3) {
                    let parts = self.ruby_parts(&text);
                    decoration.with_ruby_parts(parts.iter().map(|(base, ruby)| (*base, &**ruby)))
                } else {
                    decoration.with_ruby(&ruby)
                };
            }
            if self.one_in(6) {
                decoration = decoration.with_emphasis(*self.pick(EMPHASIS));
            }
            if self.one_in(6) {
                decoration = decoration.with_underline(Underline::Solid);
            }
            decoration.orientation = match self.below(16) {
                0 => Some(TextOrientation::Upright),
                1 => Some(TextOrientation::Sideways),
                2 => Some(TextOrientation::Combined),
                _ => None,
            };
            if has_sizes && self.one_in(6) {
                decoration.scale = self.scale();
            }
            paragraph = paragraph.decorated(&text, decoration);
        }
        paragraph
    }

    /// Returns a paragraph of characters that take the same length in both writing modes.
    pub fn japanese_paragraph(&mut self) -> Paragraph {
        // Quotation marks and this semicolon have other rules in vertical lines, and the glyphs of
        // double marks are narrow in horizontal ones.
        let differs = |mark: &&str| "“”‘’；‼⁉".contains(*mark);
        let marks: Vec<&str> = MARKS
            .iter()
            .copied()
            .filter(|mark| !differs(mark))
            .collect();
        let mut paragraph = Paragraph::new();
        for _ in 0..1 + self.below(8) {
            let text: String = (0..1 + self.below(12))
                .map(|_| match self.below(10) {
                    0..=5 => *self.pick(LETTERS),
                    6 => *self.pick(SMALL_LETTERS),
                    7 => *self.pick(&["　", "――", "……"]),
                    _ => *self.pick(&marks),
                })
                .collect();
            let mut decoration = Decoration::new();
            if self.one_in(4) {
                let count = 1 + self.below(8);
                let ruby: String = (0..count).map(|_| *self.pick(RUBY)).collect();
                decoration = decoration.with_ruby(&ruby);
            }
            if self.one_in(8) {
                decoration = decoration.with_emphasis(*self.pick(EMPHASIS));
            }
            paragraph = paragraph.decorated(&text, decoration);
        }
        paragraph
    }

    /// Returns paragraphs without line ends in their texts.
    pub fn paragraphs(&mut self) -> Vec<Paragraph> {
        let count = 1 + self.below(5);
        (0..count).map(|_| self.paragraph(false, false)).collect()
    }

    fn image(&mut self, font_size: f32) -> Image {
        let mut length = || match self.below(5) {
            0 => font_size * 1000.0 * self.fraction(),
            1 => font_size * 0.01,
            2 => font_size * (1 + self.below(12)) as f32,
            _ => font_size * 30.0 * self.fraction(),
        };
        let (width, height) = (length(), length());
        let size = (!self.one_in(8)).then_some(Size { width, height });
        Image::new("image", size)
    }

    /// Returns images with captions of any number of lines, and paragraphs between them.
    pub fn document_with_figures(&mut self) -> Document {
        let mut document = Document::new();
        for _ in 0..1 + self.below(4) {
            for caption in [Caption::OfNext, Caption::OfPrevious] {
                for _ in 0..self.below(3) {
                    let mut format = self.format();
                    format.lines_before %= 3;
                    format.lines_after %= 3;
                    // The lines of the paragraph do not overlap each other.
                    format.line_height_ratio = format.line_height_ratio.map(|ratio| ratio.max(1.0));
                    let paragraph = self.paragraph(true, true).with_format(format);
                    document.push(paragraph.with_caption(caption));
                }
                if caption == Caption::OfNext {
                    document.push(self.image(16.0));
                }
            }
            if self.one_in(2) {
                document.push(self.paragraph(true, false));
            }
        }
        document
    }

    /// Returns a document with every kind of block and characters of any size. The sizes of its images are for characters
    /// of `font_size`.
    pub fn document(&mut self, font_size: f32) -> Document {
        let count = self.below(8);
        let blocks = (0..count).map(|_| match self.below(10) {
            0 => Block::PageBreak,
            1..=3 => self.image(font_size).into(),
            _ => {
                let paragraph = self.paragraph(true, true);
                let format = self.format();
                let paragraph = paragraph.with_format(format);
                let level = self.below(4) as u8;
                match self.below(8) {
                    0 => paragraph.with_heading(level).into(),
                    1 => {
                        let text = self.text(5);
                        paragraph.with_run_in_heading(level).text(&text).into()
                    }
                    2 => paragraph.with_caption(Caption::OfNext).into(),
                    3 => paragraph.with_caption(Caption::OfPrevious).into(),
                    _ => paragraph.into(),
                }
            }
        });
        blocks.collect()
    }

    /// Returns a document like [`Random::document`] with notes and marks in the body and the notes. Some
    /// marks have no note, and some notes have no mark.
    pub fn document_with_notes(&mut self, font_size: f32) -> Document {
        let count = self.below(5);
        let mut document = Document::from_iter(self.marked_blocks(font_size, count));
        for _ in 0..count {
            let blocks = self.marked_blocks(font_size, count);
            document.push_note(Note::from_iter(blocks.into_iter().take(3)));
        }
        document
    }

    /// Returns the blocks of a document with marks between their runs for `note_count` notes.
    fn marked_blocks(&mut self, font_size: f32, note_count: usize) -> Vec<Block> {
        let document = self.document(font_size);
        let blocks = document.blocks().iter().map(|block| match block {
            Block::Paragraph(paragraph) => {
                let mut marked = with_decorations(paragraph, |copy, text, decoration| {
                    self.with_mark(copy, note_count).decorated(text, decoration)
                });
                if paragraph.heading().is_none() {
                    marked = self.with_mark(marked, note_count);
                }
                marked.into()
            }
            other => other.clone(),
        });
        blocks.collect()
    }

    /// Returns `paragraph` with parts at the ends of lines. Its marks are at the ends of its runs.
    fn with_parts(&mut self, paragraph: &Paragraph) -> Paragraph {
        let mut marks = paragraph.note_marks().iter().peekable();
        let copy = with_decorations(paragraph, |mut copy, text, decoration| {
            let start = copy.as_str().len();
            while let Some(mark) = marks.next_if(|mark| mark.offset <= start) {
                copy = copy.note_mark(&mark.text, mark.note);
            }
            if !self.one_in(6) {
                return copy.decorated(text, decoration);
            }
            let place = if decoration.ruby.is_none() {
                self.below(text.chars().count() + 1)
            } else {
                0
            };
            let place = text.char_indices().nth(place);
            let (before, part) = text.split_at(place.map_or(text.len(), |(place, _)| place));
            copy.decorated(before, decoration.clone())
                .align_end(*self.pick(&[0.0, 1.0, 0.3, 4.0, 100.0]))
                .decorated(part, decoration)
        });
        marks.fold(copy, |copy, mark| copy.note_mark(&mark.text, mark.note))
    }

    /// Returns `document` with parts at the ends of lines in its paragraphs and cells.
    pub fn document_with_parts(&mut self, document: &Document) -> Document {
        let mut with_parts = |blocks: &[Block]| -> Vec<Block> {
            let blocks = blocks.iter().map(|block| match block {
                Block::Paragraph(paragraph) => self.with_parts(paragraph).into(),
                Block::Table(table) => with_cells(table, |cell| self.with_parts(cell)).into(),
                other => other.clone(),
            });
            blocks.collect()
        };
        let mut copy = Document::from_iter(with_parts(document.blocks()));
        for note in document.notes() {
            copy.push_note(Note::from_iter(with_parts(note.blocks())));
        }
        copy
    }

    /// Returns `paragraph` with a mark in some cases.
    fn with_mark(&mut self, paragraph: Paragraph, note_count: usize) -> Paragraph {
        if !self.one_in(4) {
            return paragraph;
        }
        let text = *self.pick(&["1", "12", "", "（3）", "*", "注a", "\n4", "ー—"]);
        paragraph.note_mark(text, self.below(note_count + 1))
    }

    /// Returns a document like [`Random::document`] with superscripts and subscripts.
    pub fn document_with_scripts(&mut self, font_size: f32) -> Document {
        let document = self.document(font_size);
        let blocks = document.blocks().iter().map(|block| match block {
            Block::Paragraph(paragraph) => rebuilt(paragraph, |decoration| match self.below(6) {
                0 => decoration.with_script_position(ScriptPosition::Superscript),
                1 => decoration.with_script_position(ScriptPosition::Subscript),
                _ => decoration,
            })
            .into(),
            other => other.clone(),
        });
        blocks.collect()
    }

    /// Returns a document like [`Random::document_with_scripts`] with notes within the lines, some of which
    /// have brackets.
    pub fn document_with_warichu(&mut self, font_size: f32) -> Document {
        let document = self.document_with_scripts(font_size);
        let blocks = document.blocks().iter().map(|block| match block {
            Block::Paragraph(paragraph) => with_decorations(paragraph, |copy, text, decoration| {
                let brackets = match self.below(12) {
                    0 | 1 => ["（", "）"],
                    2 => ["[", "]"],
                    3..=5 => ["", ""],
                    _ => return copy.decorated(text, decoration),
                };
                let bracket = || Decoration::new().with_warichu();
                copy.decorated(brackets[0], bracket())
                    .decorated(text, decoration.with_warichu())
                    .decorated(brackets[1], bracket())
            })
            .into(),
            other => other.clone(),
        });
        blocks.collect()
    }

    /// Returns the text of a cell of a table.
    fn cell(&mut self) -> Paragraph {
        let mut cell = match self.below(8) {
            0 => return Paragraph::new(),
            1 => self.paragraph(true, true),
            2..=4 => {
                let pieces = 1 + self.below(3);
                Paragraph::from(&*self.text(pieces))
            }
            _ => {
                let count = 1 + self.below(20);
                let text = (0..count).map(|_| *self.pick(LETTERS));
                Paragraph::from(&*text.collect::<String>())
            }
        };
        if self.one_in(6) {
            cell = cell.with_format(self.format());
        }
        cell
    }

    /// Returns a table with cells of any length.
    pub fn table(&mut self) -> Table {
        let mut table = Table::new()
            .with_header_columns(self.below(3))
            .with_rules(*self.pick(&[
                TableRules::Rows,
                TableRules::Header,
                TableRules::Grid,
                TableRules::None,
            ]));
        if self.one_in(4) {
            table = table.with_scale(self.scale());
        }
        if self.one_in(3) {
            let alignments = [
                TextAlignment::Justify,
                TextAlignment::Center,
                TextAlignment::End,
            ];
            let count = 1 + self.below(3);
            table = table.with_alignments((0..count).map(|_| *self.pick(&alignments)));
        }
        let columns = 1 + self.below(6);
        for _ in 0..self.below(3) {
            table = table.header_row((0..columns).map(|_| self.cell()));
        }
        for _ in 0..self.below(8) {
            let count = if self.one_in(6) {
                self.below(columns + 1)
            } else {
                columns
            };
            table = table.row((0..count).map(|_| self.cell()));
        }
        table
    }

    /// Returns a document like [`Random::document_with_notes`] with tables, whose cells have marks as well.
    pub fn document_with_tables(&mut self, font_size: f32) -> Document {
        let notes = self.document_with_notes(font_size);
        let count = notes.notes().len();
        let mut with_tables = |blocks: &[Block]| {
            let mut result = Vec::new();
            for block in blocks {
                if self.one_in(3) {
                    let table = self.table();
                    let marked = with_cells(&table, |cell| self.with_mark(cell.clone(), count));
                    result.push(marked.into());
                }
                result.push(block.clone());
            }
            result
        };
        let mut document = Document::from_iter(with_tables(notes.blocks()));
        for note in notes.notes() {
            document.push_note(Note::from_iter(with_tables(note.blocks())));
        }
        document
    }

    /// Returns `document` with one in `count` of the blocks across all columns.
    pub fn with_column_spans(&mut self, document: &Document, count: usize) -> Document {
        let mut with_spans = |blocks: &[Block]| {
            let blocks = blocks.iter().map(|block| {
                if !self.one_in(count) {
                    return block.clone();
                }
                match block {
                    Block::Paragraph(paragraph) => {
                        let format = paragraph.format().clone().with_column_span();
                        paragraph.clone().with_format(format).into()
                    }
                    Block::Image(image) => image.clone().with_column_span().into(),
                    Block::Table(table) => table.clone().with_column_span().into(),
                    other => other.clone(),
                }
            });
            blocks.collect::<Vec<_>>()
        };
        let mut result = Document::from_iter(with_spans(document.blocks()));
        for note in document.notes() {
            result.push_note(Note::from_iter(with_spans(note.blocks())));
        }
        result
    }

    pub fn options(&mut self) -> LayoutOptions {
        let font_size = match self.below(4) {
            0 => 1.0 + 99.0 * self.fraction(),
            _ => *self.pick(&[10.0, 13.3, 16.0, 17.5, 20.0, 24.0, 32.0, 48.0, 63.7]),
        };
        let line_height = match self.below(4) {
            0 => 1.0 + 2.0 * self.fraction(),
            _ => *self.pick(&[1.5, 1.6, 1.7, 1.75, 2.0]),
        };
        let adjustments = [LineAdjustment::LeastChange, LineAdjustment::ShrinkFirst];
        let alignment = if self.one_in(4) {
            TextAlignment::Start
        } else {
            TextAlignment::Justify
        };
        LayoutOptions::new(font_size)
            .with_alignment(alignment)
            .with_line_height(font_size * line_height)
            .with_line_adjustment(*self.pick(&adjustments))
            .with_hanging_punctuation(!self.one_in(3))
    }

    /// Returns a frame of each kind for characters of `font_size`.
    pub fn frames(&mut self, font_size: f32) -> [Frame; 3] {
        let line_length = font_size
            * match self.below(10) {
                0 => 0.2 + 3.0 * self.fraction(),
                1..=4 => (1 + self.below(40)) as f32,
                _ => 3.0 + 40.0 * self.fraction(),
            };
        let depth = match self.below(6) {
            0 => font_size * 0.5,
            _ => font_size * (1.0 + 30.0 * self.fraction()),
        };
        [
            Frame::page(WritingMode::HorizontalTb, line_length, depth),
            Frame::page(WritingMode::VerticalRl, depth, line_length),
            Frame::continuous(line_length),
        ]
    }
}
