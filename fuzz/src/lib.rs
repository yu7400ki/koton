//! Documents from arbitrary bytes, and calls of every function of a layout.
//!
//! `CONTRIBUTING.md` of the repository describes how to run the targets.

use std::sync::LazyLock;

use koton::{
    Block, Caption, Decoration, Document, Emphasis, Font, FontSet, GlyphRun, Image, Layout,
    LayoutOptions, LineAdjustment, Note, NotePlacement, Painter, Paragraph, ParagraphFormat,
    PlacedImage, Point, PositionRange, ScriptPosition, Shape, Size, Table, TableRules,
    TextAlignment, TextOrientation, TextPosition, Underline,
};
use libfuzzer_sys::arbitrary::{Result, Unstructured};

/// The fonts of the tests, which lack different things.
pub static FONTS: LazyLock<Vec<Font>> = LazyLock::new(|| {
    let directory = concat!(env!("CARGO_MANIFEST_DIR"), "/../fixtures/fonts");
    let files = [directory.to_owned(), format!("{directory}/minimal")]
        .into_iter()
        .flat_map(|directory| std::fs::read_dir(directory).expect("the fonts are there"))
        .map(|entry| entry.expect("the directory is readable").path());
    let mut files: Vec<_> = files
        .filter(|path| {
            path.extension()
                .is_some_and(|extension| extension == "ttf" || extension == "otf")
        })
        .collect();
    files.sort();
    let font = |path| Font::from_data(std::fs::read(path).expect("a font"), 0).expect("a font");
    files.into_iter().map(font).collect()
});

/// The names of the fonts that [`fonts`] returns.
const FONT_NAMES: [&str; 2] = ["first", "second"];

/// The names that text has in [`document`].
const NAMES_IN_TEXT: [&str; 3] = [FONT_NAMES[0], FONT_NAMES[1], FontSet::UNNAMED];

/// A scale of the font for Western characters that no font size of the tests makes too large.
const GREATEST_LATIN_SCALE: f32 = 1e20;

fn unnamed_fonts(u: &mut Unstructured<'_>) -> Result<FontSet> {
    let mut fonts = FontSet::from(u.choose(&FONTS)?);
    if u.arbitrary()? {
        fonts = fonts.with_latin(u.choose(&FONTS)?.clone());
    }
    if u.arbitrary()? {
        fonts = fonts.with_latin_scale(scale(u)?.min(GREATEST_LATIN_SCALE));
    }
    for _ in 0..u.int_in_range(0..=2)? {
        fonts = fonts.with_fallback(u.choose(&FONTS)?.clone());
    }
    Ok(fonts)
}

/// Returns fonts of the tests for the text without a name and for each name.
pub fn fonts(u: &mut Unstructured<'_>) -> Result<FontSet> {
    let mut fonts = unnamed_fonts(u)?;
    for name in FONT_NAMES {
        fonts = fonts.with_named(name, unnamed_fonts(u)?);
    }
    Ok(fonts)
}

/// Characters that the layout treats in different ways.
const CHARACTERS: &[char] = &[
    'あ',
    'っ',
    'ー',
    '山',
    '𠮷',
    '、',
    '。',
    '「',
    '」',
    '・',
    '？',
    '！',
    '…',
    '―',
    '—',
    '─',
    '“',
    '”',
    '〳',
    '〵',
    '　',
    ' ',
    '\t',
    '\n',
    '\r',
    '\u{200D}',
    '\u{3099}',
    '\u{E0100}',
    '\u{FE0F}',
    '\u{2028}',
    '1',
    '2',
    '!',
    '?',
    'a',
    'A',
    'V',
    '.',
    ':',
    '/',
    '-',
    'é',
    '🙂',
    'ש',
    '\0',
    '%',
    '％',
    '℃',
    'k',
    'm',
    '５',
    'Ａ',
    '‼',
    '～',
    '々',
];

fn text(u: &mut Unstructured<'_>) -> Result<String> {
    let count = u
        .arbitrary_len::<u8>()?
        .min(usize::from(u.arbitrary::<u8>()?));
    (0..count)
        .map(|_| {
            if u.ratio(1, 8)? {
                u.arbitrary()
            } else {
                u.choose(CHARACTERS).copied()
            }
        })
        .collect()
}

const ALIGNMENTS: [TextAlignment; 4] = [
    TextAlignment::Justify,
    TextAlignment::Start,
    TextAlignment::Center,
    TextAlignment::End,
];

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

/// Returns a valid indent. Most of them are shorter than a line.
fn indent(u: &mut Unstructured<'_>) -> Result<f32> {
    if u.ratio(1, 8)? {
        let any: f32 = u.arbitrary()?;
        Ok(if any.is_finite() { any.abs() } else { 0.0 })
    } else {
        Ok(f32::from(u.int_in_range(0..=40_u8)?) / 4.0)
    }
}

/// Returns a valid multiple of a length. Most of them are near 1.
fn scale(u: &mut Unstructured<'_>) -> Result<f32> {
    if u.ratio(1, 8)? {
        let any = u.arbitrary::<f32>()?.abs();
        Ok(if any.is_finite() && any > 0.0 {
            any
        } else {
            1.0
        })
    } else {
        Ok(f32::from(u.int_in_range(1..=30_u8)?) / 10.0)
    }
}

fn format(u: &mut Unstructured<'_>) -> Result<ParagraphFormat> {
    let mut format = ParagraphFormat::new();
    if u.arbitrary()? {
        format.scale = scale(u)?;
    }
    if u.arbitrary()? {
        format = format.with_font(u.choose(&NAMES_IN_TEXT)?);
    }
    if u.arbitrary()? {
        format.line_height_ratio = Some(scale(u)?);
    }
    if u.arbitrary()? {
        format.line_span = Some(if u.ratio(1, 8)? {
            u.arbitrary()?
        } else {
            u.int_in_range(0..=8)?
        });
    }
    if u.arbitrary()? {
        format.indent = indent(u)?;
        format.end_indent = indent(u)?;
        format.first_indent = indent(u)?;
        format.rest_indent = indent(u)?;
    }
    if u.arbitrary()? {
        format.alignment = Some(*u.choose(&ALIGNMENTS)?);
    }
    if u.arbitrary()? {
        format.lines_before = u.int_in_range(0..=30)?;
        format.lines_after = u.int_in_range(0..=30)?;
    }
    format.is_cut_in = u.ratio(1, 4)?;
    format.spans_columns = u.ratio(1, 4)?;
    Ok(format)
}

/// Returns an image whose lengths are any positive numbers.
fn image(u: &mut Unstructured<'_>) -> Result<Image> {
    let (width, height): (f32, f32) = (u.arbitrary()?, u.arbitrary()?);
    let is_length = |length: f32| length.is_finite() && length > 0.0;
    let is_known = u.arbitrary()? && is_length(width) && is_length(height);
    let size = is_known.then_some(Size { width, height });
    let mut image = Image::new("image", size);
    image.spans_columns = u.ratio(1, 4)?;
    Ok(image)
}

fn paragraph(u: &mut Unstructured<'_>) -> Result<Paragraph> {
    let mut paragraph = Paragraph::new().with_format(format(u)?);
    for _ in 0..u.int_in_range(0..=6)? {
        if u.ratio(1, 4)? {
            paragraph = paragraph.note_mark(&text(u)?, u.int_in_range(0..=4)?);
        }
        if u.ratio(1, 6)? {
            paragraph = paragraph.align_end(indent(u)?);
        }
        let mut decoration = Decoration::new();
        if u.arbitrary()? {
            decoration = decoration.with_ruby(&text(u)?);
        }
        let mut base = None;
        if u.ratio(1, 3)? {
            let mut parts = Vec::new();
            for _ in 0..u.int_in_range(0..=6)? {
                parts.push((text(u)?, text(u)?));
            }
            let with_ruby = parts.iter().map(|(base, ruby)| (&**base, &**ruby));
            decoration = decoration.with_ruby_parts(with_ruby);
            if u.ratio(7, 8)? {
                base = Some(parts.iter().map(|(base, _)| &**base).collect::<String>());
            }
        }
        if u.arbitrary()? {
            decoration = decoration.with_emphasis(*u.choose(EMPHASIS)?);
        }
        if u.arbitrary()? {
            decoration = decoration.with_underline(Underline::Solid);
        }
        if u.arbitrary()? {
            decoration.scale = scale(u)?;
        }
        if u.arbitrary()? {
            decoration = decoration.with_font(u.choose(&NAMES_IN_TEXT)?);
        }
        decoration.orientation = *u.choose(&[
            None,
            Some(TextOrientation::Upright),
            Some(TextOrientation::Sideways),
            Some(TextOrientation::Combined),
        ])?;
        decoration.script_position = *u.choose(&[
            None,
            None,
            Some(ScriptPosition::Superscript),
            Some(ScriptPosition::Subscript),
        ])?;
        decoration.is_warichu = u.ratio(1, 3)?;
        let base = match base {
            Some(base) => base,
            None => text(u)?,
        };
        for _ in 0..u.int_in_range(0..=2)? {
            let ends = [u.arbitrary::<u8>()?, u.arbitrary()?];
            let [a, b] = ends.map(|end| base.floor_char_boundary(usize::from(end)));
            decoration = decoration.with_image(&base[a.min(b)..a.max(b)], image(u)?);
        }
        paragraph = paragraph.decorated(&base, decoration);
    }
    if u.ratio(1, 4)? {
        paragraph = paragraph.with_heading(u.arbitrary()?);
    } else if u.ratio(1, 4)? {
        let title = paragraph.with_run_in_heading(u.arbitrary()?);
        paragraph = title.text(&text(u)?);
    } else if u.arbitrary()? {
        paragraph = paragraph.with_caption(*u.choose(&[Caption::OfPrevious, Caption::OfNext])?);
    }
    Ok(paragraph)
}

const TABLE_RULES: [TableRules; 4] = [
    TableRules::Rows,
    TableRules::Header,
    TableRules::Grid,
    TableRules::None,
];

/// Returns the cells of a row, most of which have only a text.
fn cells(u: &mut Unstructured<'_>, count: usize) -> Result<Vec<Paragraph>> {
    let mut cell = || {
        if u.ratio(1, 6)? {
            paragraph(u)
        } else {
            Ok(Paragraph::from(&*text(u)?))
        }
    };
    (0..count).map(|_| cell()).collect()
}

fn table(u: &mut Unstructured<'_>) -> Result<Table> {
    let mut table = Table::new()
        .with_header_columns(u.int_in_range(0..=3)?)
        .with_rules(*u.choose(&TABLE_RULES)?);
    if u.arbitrary()? {
        table = table.with_scale(scale(u)?);
    }
    for _ in 0..u.int_in_range(0..=2)? {
        let alignments = [*u.choose(&ALIGNMENTS)?, *u.choose(&ALIGNMENTS)?];
        table = table.with_alignments(alignments);
    }
    if u.ratio(1, 4)? {
        table = table.with_column_span();
    }
    let columns = u.int_in_range(0..=6)?;
    for _ in 0..u.int_in_range(0..=6)? {
        let count = u.int_in_range(0..=columns)?;
        let cells = cells(u, count)?;
        table = if u.ratio(1, 4)? {
            table.header_row(cells)
        } else {
            table.row(cells)
        };
    }
    Ok(table)
}

/// Returns the blocks of a body or of a note.
fn blocks(u: &mut Unstructured<'_>) -> Result<Vec<Block>> {
    let mut blocks = Vec::new();
    for _ in 0..u.int_in_range(0..=6)? {
        let block = match u.int_in_range(0..=9)? {
            0 => Block::PageBreak,
            1..=2 => image(u)?.into(),
            3..=4 => table(u)?.into(),
            _ => paragraph(u)?.into(),
        };
        blocks.push(block);
    }
    Ok(blocks)
}

/// Returns any document with the names of [`fonts`]. The lengths of its images are any numbers.
pub fn document(u: &mut Unstructured<'_>) -> Result<Document> {
    let mut document = Document::from_iter(blocks(u)?);
    for _ in 0..u.int_in_range(0..=3)? {
        document.push_note(Note::from_iter(blocks(u)?));
    }
    Ok(document)
}

const NOTE_PLACEMENTS: [NotePlacement; 4] = [
    NotePlacement::End,
    NotePlacement::AfterParagraph,
    NotePlacement::PageEnd,
    NotePlacement::Hidden,
];

/// Returns `options` with any settings for the ends of the lines and the notes.
pub fn with_settings(options: LayoutOptions, u: &mut Unstructured<'_>) -> Result<LayoutOptions> {
    let adjustments = [LineAdjustment::LeastChange, LineAdjustment::ShrinkFirst];
    Ok(options
        .with_alignment(*u.choose(&ALIGNMENTS)?)
        .with_line_adjustment(*u.choose(&adjustments)?)
        .with_hanging_punctuation(u.arbitrary()?)
        .with_note_placement(*u.choose(&NOTE_PLACEMENTS)?)
        .with_note_scale(scale(u)?)
        .with_note_indent(indent(u)?))
}

/// Reads everything that it is given.
#[derive(Default)]
struct Reader {
    glyphs: usize,
    others: usize,
}

impl Painter for Reader {
    fn glyphs(&mut self, run: GlyphRun<'_>) {
        for line in run.lines() {
            self.glyphs += run.glyphs_of_line(line).len();
        }
        let texts = run.glyphs().filter_map(|glyph| glyph.text()).count();
        assert!(texts <= run.glyphs().len());
    }

    fn rectangle(&mut self, _shape: Shape) {
        self.others += 1;
    }

    fn ellipse(&mut self, _shape: Shape) {
        self.others += 1;
    }

    fn image(&mut self, _image: PlacedImage<'_>) {
        self.others += 1;
    }
}

/// Calls the functions of `layout`, and checks that its pages and lines cover it.
pub fn read(layout: &Layout, u: &mut Unstructured<'_>) -> Result<()> {
    let mut reader = Reader::default();
    let mut next_line = 0;
    for page in layout.pages() {
        assert_eq!(page.lines().start, next_line);
        assert!(!page.lines().is_empty());
        next_line = page.lines().end;
        page.draw(&mut reader);
    }
    assert_eq!(next_line, layout.line_count());
    let glyphs: usize = layout.glyph_runs().map(|run| run.glyphs().len()).sum();
    assert_eq!(reader.glyphs, glyphs);
    assert_eq!(reader.others, layout.shapes().len() + layout.images().len());
    assert_eq!(layout.is_blank(), glyphs + reader.others == 0);

    let document = layout.document();
    let marks: Vec<_> = layout.note_marks().map(|mark| mark.line).collect();
    assert!(marks.is_sorted());
    for line in layout.lines() {
        let range = line.range();
        assert!(range.start() <= range.end());
        assert!(line.items().count() <= glyphs + reader.others);
        let _ = document.text(range);
        // The text after a mark that has the whole line is on another line.
        let is_mark = range.is_empty() && marks.binary_search(&line.index()).is_ok();
        if !is_mark && !line.is_repeated() {
            assert_eq!(layout.line_of(range.start()), Some(line.index()));
            assert_eq!(layout.page_of(range.start()), Some(line.page()));
        }
    }
    for missing in layout.missing_characters() {
        assert!(layout.caret(missing.position).is_some());
    }

    let mut position = || -> Result<TextPosition> {
        let (block, offset) = (u.int_in_range(0..=8)?, usize::from(u.arbitrary::<u8>()?));
        Ok(match u.int_in_range(0..=4)? {
            0 => TextPosition::new(block, offset),
            note => TextPosition::in_note(note - 1, block, offset),
        })
    };
    let (start, end) = (position()?, position()?);
    let _ = layout.caret(start);
    let _ = layout.rects(PositionRange::new(start, end));
    let _ = document.text(PositionRange::new(start, end));
    let _ = document.text_for_copy(PositionRange::new(start, end));
    let size = layout.page_size();
    for page in 0..layout.page_count().min(4) {
        for point in [
            Point {
                x: size.width * f32::from(u.arbitrary::<u8>()?) / 255.0,
                y: size.height * f32::from(u.arbitrary::<u8>()?) / 255.0,
            },
            Point {
                x: u.arbitrary()?,
                y: u.arbitrary()?,
            },
        ] {
            let hit = layout.hit_test(page, point).expect("the page has lines");
            assert!(layout.caret(hit.position).is_some());
        }
    }
    Ok(())
}
