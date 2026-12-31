//! The fonts and the documents of `fixtures`.

use koton::{
    Block, Caption, Decoration, Document, Emphasis, Font, Frame, Image, Layout, LayoutOptions,
    LineAdjustment, Note, NotePlacement, Paragraph, ParagraphFormat, ScriptPosition, Size, Table,
    TextAlignment, TextOrientation, Underline, WritingMode,
};
use serde_json::Value;

/// Returns the name of each font and the font.
pub fn fonts() -> [(&'static str, Font); 2] {
    [
        ("KotonTestSerif-Regular.otf", serif()),
        ("KotonTestSans-Regular.otf", sans()),
    ]
}

/// Returns the fonts of boxes, most of which lack one part each.
pub fn minimal_fonts() -> [(&'static str, Font); 22] {
    macro_rules! minimal {
        ($($name:literal)*) => {
            [$((
                $name,
                include_bytes!(concat!("../../../../fixtures/fonts/minimal/", $name)).as_slice(),
            )),*]
        };
    }
    let fonts = minimal![
        "complete.ttf"
        "no-sesame-mark.ttf"
        "no-bullet.ttf"
        "no-emphasis-marks.ttf"
        "no-dash.ttf"
        "no-dash-characters.ttf"
        "no-bar.ttf"
        "no-dash-ligature.ttf"
        "no-long-dash.ttf"
        "thick-bar.ttf"
        "high-bar.ttf"
        "only-em-dash.ttf"
        "no-vertical-forms.ttf"
        "only-vrt2.ttf"
        "no-vertical-metrics.ttf"
        "tall-line.ttf"
        "no-line.ttf"
        "only-hhea.ttf"
        "wide-digits.ttf"
        "narrow-punctuation.ttf"
        "negative-advance.ttf"
        "variable.ttf"
    ];
    fonts.map(|(name, data)| (name, Font::from_data(data, 0).expect("the font loads")))
}

/// Returns the font of boxes in the file `name`.
pub fn minimal_font(name: &str) -> Font {
    let directory = concat!(env!("CARGO_MANIFEST_DIR"), "/../../fixtures/fonts/minimal");
    let data = std::fs::read(format!("{directory}/{name}")).expect("the font exists");
    Font::from_data(data, 0).expect("the font loads")
}

pub fn serif() -> Font {
    let data = include_bytes!("../../../../fixtures/fonts/KotonTestSerif-Regular.otf");
    Font::from_data(data, 0).expect("the serif font loads")
}

fn sans() -> Font {
    let data = include_bytes!("../../../../fixtures/fonts/KotonTestSans-Regular.otf");
    Font::from_data(data, 0).expect("the sans font loads")
}

fn read_document(value: &Value) -> Document {
    let blocks = value["blocks"].as_array().expect("the blocks");
    let paragraphs = blocks.iter().map(|block| {
        let runs = block["runs"].as_array().expect("the runs");
        runs.iter().fold(Paragraph::new(), |paragraph, run| {
            let mut decoration = Decoration::new();
            if let Some(ruby) = run["ruby"].as_str() {
                decoration = decoration.with_ruby(ruby);
            }
            if run["emphasis"] == "sesame" {
                decoration = decoration.with_emphasis(Emphasis::Standard);
            }
            paragraph.decorated(run["text"].as_str().expect("the text"), decoration)
        })
    });
    paragraphs.map(Block::from).collect()
}

pub fn sample_document() -> Document {
    let json = include_str!("../../../../fixtures/sample-document.json");
    read_document(&serde_json::from_str(json).expect("the sample is JSON"))
}

/// A document and the conditions to lay it out in.
pub struct Case {
    pub name: String,
    document: Document,
    font: Font,
    options: LayoutOptions,
    frame: Frame,
}

impl Case {
    /// `mode` is `horizontal`, `vertical`, or `continuous`. `lengths` are the font size, the
    /// line height, the width, and the height.
    fn new(file: &str, font_name: &str, mode: &str, lengths: [f32; 4], document: Document) -> Self {
        let [font_size, line_height, width, height] = lengths;
        Self {
            name: format!(
                "{file} {font_name} {mode} font_size={font_size} line_height={line_height} \
                 width={width} height={height}"
            ),
            document,
            font: match font_name {
                "serif" => serif(),
                "sans" => sans(),
                _ => panic!("{font_name} is not a font"),
            },
            options: LayoutOptions::new(font_size).with_line_height(line_height),
            frame: match mode {
                "horizontal" => Frame::page(WritingMode::HorizontalTb, width, height),
                "vertical" => Frame::page(WritingMode::VerticalRl, width, height),
                "continuous" => Frame::continuous(width),
                _ => panic!("{mode} is not a mode"),
            },
        }
    }

    pub fn layout(&self) -> Layout {
        Layout::new(&self.document, &self.font, &self.options, self.frame).expect("a layout")
    }
}

fn read_lengths(value: &Value) -> [f32; 4] {
    ["fontSize", "lineHeight", "pageWidth", "pageHeight"]
        .map(|name| value[name].as_f64().expect("a length") as f32)
}

/// Returns a document with line ends in a paragraph, page breaks, and images.
fn document_of_all_blocks() -> Document {
    let image = |width, height| Image::new("image", Some(Size { width, height }));
    Document::from_iter([
        Block::PageBreak,
        Paragraph::new()
            .text("　古い\n時計が、\r\n\n")
            .ruby("静\nか", "しず")
            .text("に時を刻んで")
            .emphasis("いた。\r")
            .into(),
        image(40.0, 30.0).into(),
        image(20.0, 700.0).into(),
        Paragraph::from("窓辺で").into(),
        image(7.0, 3.0).into(),
        Block::PageBreak,
        Block::PageBreak,
        Paragraph::from("").into(),
        Image::new("unknown", None).into(),
        Paragraph::from("朝の時計が、窓辺で止まった。").into(),
        image(500.0, 100.0).into(),
        Block::PageBreak,
    ])
}

/// Returns a document whose characters take a substitute in some of the fonts of boxes.
fn document_of_substitutes() -> Document {
    let marked = Decoration::new()
        .with_ruby("かっ、")
        .with_emphasis(Emphasis::Standard);
    Document::from_iter([
        Paragraph::new()
            .text("あっ、「か――き―――」・山ー。")
            .decorated("山川", marked)
            .text("12か!?A―か")
            .emphasis("ぁ1き")
            .into(),
        Paragraph::from("きか、「か」。「か」・き、").into(),
    ])
}

/// Returns a document with words of every orientation in vertical lines.
fn document_of_words() -> Document {
    let upright = Decoration::new().with_orientation(TextOrientation::Upright);
    let sideways = Decoration::new().with_orientation(TextOrientation::Sideways);
    let paragraph = Paragraph::from("1か12か312か2026か12345か-5か1.5か50%か12℃か312!か!!!か")
        .text("か A かVAVAかAVかinfoか12 1かＡＷ２か１２％か")
        .decorated("AV-12", upright.clone())
        .text("か-")
        .decorated("12", upright)
        .text("%かVA")
        .decorated("AV2", sideways)
        .text("か€100か\u{2212}5か5m²か5′か１０°か");
    let ruby = [
        "12",
        "か12!か",
        "2026",
        "VA",
        "V×A",
        "5%",
        "info",
        "かinfo",
        "12345",
        "A",
    ];
    let with_ruby = ruby.into_iter().fold(Paragraph::new(), |paragraph, ruby| {
        paragraph.ruby("山川山", ruby).text("か")
    });
    Document::from_iter([paragraph.into(), with_ruby.into()])
}

/// Returns a document with characters that share one em in vertical lines.
fn document_of_combined_characters() -> Document {
    let combined = || Decoration::new().with_orientation(TextOrientation::Combined);
    let groups = [
        "（29）",
        "２９",
        "123",
        "（ａ）",
        "Ａ１",
        "「山」",
        "【1】",
        "!?",
        "か",
        "a b",
    ];
    let paragraph = groups
        .into_iter()
        .fold(Paragraph::from("山"), |paragraph, group| {
            paragraph.decorated(group, combined()).text("か、")
        });
    let parts = [("12", "かき"), ("345", "かきか")];
    let paragraph = paragraph
        .decorated("100", combined())
        .text("℃か")
        .decorated("（29）", combined().with_emphasis(Emphasis::Standard))
        .text("か")
        .decorated("（29）", combined().with_underline(Underline::Solid))
        .decorated("（29）", combined().with_ruby("かき"))
        .decorated("12345", combined().with_ruby_parts(parts))
        .decorated(
            "（2）",
            combined().with_script_position(ScriptPosition::Superscript),
        )
        .decorated("（か（29）か）", combined().with_warichu())
        .text("か。");
    Document::from_iter([paragraph.into()])
}

/// Returns a document with rubies that are shorter and longer than their bases.
fn document_of_rubies() -> Document {
    let paragraph = Paragraph::new()
        .ruby("山川", "かきかきかか")
        .text("山か")
        .ruby("川", "かきかき")
        .text("か")
        .ruby("山川山川", "かき")
        .ruby("か", "かきか")
        .ruby("山か山", "かきかきかきか")
        .text("。山")
        .ruby("山、川", "かきかきかきか")
        .text("山か")
        .ruby("山川", "かきかきか");
    Document::from_iter([paragraph.into()])
}

/// Returns a document of words whose parts have rubies.
fn document_of_ruby_parts() -> Document {
    let paragraph = Paragraph::new()
        .ruby_parts([("山", "かき"), ("川", "かきか")])
        .text("か")
        .ruby_parts([("川", "かき"), ("山", "かきか")])
        .text("山")
        .ruby_parts([("山", "かきか"), ("川", "かきか")])
        .ruby("山", "かきか")
        .text("か")
        .ruby_parts([("山", "か"), ("か", ""), ("川山", "かき")])
        .text("山か。")
        .ruby_parts([
            ("山", "かきかきか"),
            ("か", ""),
            ("川", "かきか"),
            ("か", ""),
        ])
        .text("、山")
        .ruby_parts([("12", "かき"), ("山", "info")])
        .text("か")
        .ruby_parts([("川", "か"), ("山", "かきか")]);
    Document::from_iter([paragraph.into()])
}

/// Returns a document of paragraphs that have a format.
fn document_of_formats() -> Document {
    let format = ParagraphFormat::new;
    let ruby = |text: &str| Paragraph::new().ruby("山", "かきかき").text(text);
    Document::from_iter([
        Paragraph::from("山か「川か」、山かきか。")
            .with_format(format().with_first_indent(1.0))
            .into(),
        Paragraph::from("・山か川か、\n山かきか。")
            .with_format(
                format()
                    .with_indent(1.5)
                    .with_rest_indent(1.0)
                    .with_end_indent(1.0)
                    .with_lines_before(1),
            )
            .into(),
        ruby("か、山か川か。")
            .with_format(
                format()
                    .with_alignment(TextAlignment::Center)
                    .with_lines_after(2),
            )
            .into(),
        ruby("か川")
            .with_format(format().with_alignment(TextAlignment::End))
            .into(),
        Paragraph::from("山か、山かきか川か。")
            .with_format(format().with_alignment(TextAlignment::Start))
            .into(),
    ])
}

/// Returns a document with characters and lines of different sizes.
fn document_of_sizes() -> Document {
    let format = ParagraphFormat::new;
    let scale = |scale| Decoration::new().with_scale(scale);
    Document::from_iter([
        Paragraph::from("山か「川か」、山かきか。").into(),
        Paragraph::from("山か、川かきか。")
            .with_format(format().with_scale(1.6))
            .into(),
        Paragraph::new()
            .ruby("山", "かきか")
            .text("か――川か、山か川かきか。")
            .with_format(format().with_scale(0.8).with_lines_after(1))
            .into(),
        Paragraph::new()
            .text("か")
            .decorated("山川", scale(1.5).with_ruby("かきかき"))
            .text("か、―")
            .decorated("――か」", scale(0.75))
            .text("「山")
            .decorated("か。", scale(1.5).with_emphasis(Emphasis::Standard))
            .text("か川か")
            .into(),
        Paragraph::from("山か川か、山かきか。")
            .with_format(format().with_line_height_ratio(2.0))
            .into(),
        Paragraph::from("山か川か。").into(),
    ])
}

/// Returns a document with headings that wrap, follow each other, and start a page.
fn document_of_headings() -> Document {
    let format = |scale, lines| {
        ParagraphFormat::new()
            .with_scale(scale)
            .with_line_span(lines)
    };
    let title = |text: &str, level: u8, format: ParagraphFormat| {
        Paragraph::from(text)
            .with_heading(level)
            .with_format(format)
            .into()
    };
    Document::from_iter([
        title("山川かき", 1, format(1.6, 3)),
        title("山か", 2, format(1.2, 2)),
        Paragraph::from("山か「川か」、山かきか。").into(),
        title("山川かきか、山か", 1, format(1.6, 3)),
        Paragraph::from("山か川か、山かきか。山か").into(),
        title("山か", 3, ParagraphFormat::new()),
        Paragraph::new()
            .decorated("山川", Decoration::new().with_scale(1.25))
            .with_run_in_heading(4)
            .text("「山か」川か、山かきか。")
            .into(),
    ])
}

/// Returns a document with underlines beside ruby, marks, larger characters, and an image, and in the
/// last line.
fn document_of_underlines() -> Document {
    let underlined = || Decoration::new().with_underline(Underline::Solid);
    let image = Image::new(
        "image",
        Some(Size {
            width: 60.0,
            height: 30.0,
        }),
    );
    Document::from_iter([
        Paragraph::new()
            .text("山か「")
            .decorated("川か」、山　か", underlined())
            .decorated("山川", underlined().with_ruby("かきかきかき"))
            .decorated("か12", underlined().with_emphasis(Emphasis::Fisheye))
            .ruby("山", "かきか")
            .text("か。")
            .into(),
        Paragraph::new()
            .decorated("山か", underlined())
            .decorated("川", underlined().with_scale(2.0).with_ruby("か"))
            .text("か、")
            .decorated("山", Decoration::new().with_scale(2.5))
            .into(),
        Paragraph::new()
            .decorated("か――川か、山か。", underlined())
            .into(),
        image.into(),
        Paragraph::new()
            .decorated("山か川か、山かきか。", underlined())
            .into(),
    ])
}

/// Returns a document with images that have captions on either side, share the page with a heading, and
/// are too large for all lines of their captions.
fn document_of_captions() -> Document {
    let caption = |text: &str, caption: Caption| {
        let format = ParagraphFormat::new()
            .with_scale(0.8)
            .with_alignment(TextAlignment::Center);
        let paragraph = Paragraph::from(text).with_caption(caption);
        paragraph.with_format(format).into()
    };
    let image = |width, height| Image::new("image", Some(Size { width, height })).into();
    Document::from_iter([
        Paragraph::from("山か「川か」、山かきか。").into(),
        Paragraph::from("山か").with_heading(1).into(),
        image(60.0, 30.0),
        caption("山川かきか、山か川か。", Caption::OfPrevious),
        caption("川", Caption::OfNext),
        image(40.0, 200.0),
        caption("山川か", Caption::OfPrevious),
        Paragraph::from("山か川か、山かきか。").into(),
        image(120.0, 130.0),
        caption(
            "山川かきか、山か川か。山か川か、山かきか。山か",
            Caption::OfPrevious,
        ),
        caption("山か川か、山かきか。", Caption::OfPrevious),
        Paragraph::from("山か").into(),
    ])
}

/// Returns a document with marks beside ruby, punctuation, and digits, and with a mark in a note.
fn document_of_notes() -> Document {
    let heading = Paragraph::from("山か").note_mark("1", 0).with_heading(1);
    let mut document = Document::from_iter([
        heading.into(),
        Paragraph::new()
            .text("山か")
            .note_mark("1", 0)
            .text("「川か」")
            .note_mark("（2）", 1)
            .text("、山")
            .ruby("川", "かきかき")
            .note_mark("*", 2)
            .text("か12")
            .note_mark("12", 1)
            .text("か。")
            .note_mark("3", 2)
            .into(),
        Paragraph::from("山か川か、山かきか。").into(),
    ]);
    let hanging = ParagraphFormat::new().with_rest_indent(1.0);
    document.push_note(Paragraph::from("1　山か川か、山かきか。").with_format(hanging));
    document.push_note(Paragraph::from("2　川か").note_mark("4", 3).text("。"));
    document.push_note(Note::from_iter([
        Paragraph::from("山か。").into(),
        Image::new("image", None).into(),
    ]));
    document.push_note(Paragraph::from("4　か"));
    document
}

/// Returns a document with headings of one line and of more beside other lines.
fn document_of_cut_ins() -> Document {
    let heading = |paragraph: Paragraph, format: ParagraphFormat| {
        paragraph.with_heading(2).with_format(format.with_cut_in())
    };
    let first = Paragraph::new()
        .text("山")
        .ruby("川", "かき")
        .note_mark("1", 0);
    let paragraphs = [
        heading(first, ParagraphFormat::new()),
        Paragraph::from("山か川か、山かきか。「山か川」か、山か。川か山か、川かきか。"),
        heading(
            Paragraph::from("山か川か、山かきか"),
            ParagraphFormat::new().with_scale(0.9),
        ),
        Paragraph::from("山か。"),
        Paragraph::from("川かきか、山か川か。山か、川か。")
            .with_format(ParagraphFormat::new().with_first_indent(1.0)),
        heading(
            Paragraph::from("山\n川かきか"),
            ParagraphFormat::new().with_alignment(TextAlignment::Center),
        ),
        Paragraph::from("山か川か、山かきか。山か川か、山かきか。山か川か、山かきか。"),
        Paragraph::from("川か。"),
    ];
    let mut document = Document::from_iter(paragraphs.map(Block::from));
    document.push_note(Paragraph::from("1　川か山か。"));
    document
}

fn document_of_images_in_text() -> Document {
    let image = |width, height| Image::new("image", Some(Size { width, height }));
    let word = Decoration::new()
        .with_ruby_parts([("山", "か"), ("川", "かきか")])
        .with_image("川", image(1.0, 1.0));
    let large = Decoration::new()
        .with_scale(1.5)
        .with_emphasis(Emphasis::Standard)
        .with_image("川", image(1.0, 2.0));
    let paragraph = Paragraph::new()
        .text("山か")
        .image("（川）", Image::new("image", None))
        .text("、山")
        .decorated("山川", word)
        .text("か12")
        .image("かき", image(3.0, 1.0))
        .note_mark("1", 0)
        .text("A")
        .decorated("川", large)
        .text("か。\nか")
        .image("山", image(20.0, 1.0));
    let mut document = Document::from_iter([Block::from(paragraph)]);
    document.push_note(Paragraph::from("1　か").image("山", image(2.0, 1.0)));
    document
}

fn document_of_scripts() -> Document {
    let small = |position| Decoration::new().with_script_position(position);
    let paragraph = Paragraph::new()
        .text("山か")
        .superscript("12")
        .text("、x")
        .subscript("1")
        .superscript("2")
        .text("か")
        .superscript("14")
        .text("C川")
        .decorated("か", small(ScriptPosition::Superscript).with_ruby("き"))
        .text("か山")
        .decorated(
            "A",
            Decoration::new()
                .with_scale(1.5)
                .with_underline(Underline::Solid),
        )
        .decorated(
            "ab",
            small(ScriptPosition::Subscript)
                .with_scale(1.5)
                .with_underline(Underline::Solid),
        )
        .text("か")
        .decorated(
            "山川",
            small(ScriptPosition::Subscript)
                .with_emphasis(Emphasis::Standard)
                .with_image("川", Image::new("image", None)),
        )
        .text("か。");
    Document::from_iter([Block::from(paragraph)])
}

fn document_of_warichu() -> Document {
    let small = || Decoration::new().with_warichu();
    let paragraph = Paragraph::new()
        .text("山か")
        .warichu("（かきか、山川）")
        .text("か。")
        .warichu("山川かきか")
        .text("A")
        .warichu("（か）")
        .text("\n川")
        .decorated("〔か", small())
        .decorated("山川", small().with_ruby("か"))
        .decorated("か", small().with_emphasis(Emphasis::Standard))
        .note_mark("1", 0)
        .decorated(
            "かき、かきか12Aか山",
            small().with_underline(Underline::Solid),
        )
        .decorated("川", small().with_image("川", Image::new("image", None)))
        .decorated("かき〕", small())
        .text("（か）")
        .decorated("（かきか\nか）", small().with_scale(1.5))
        .text("か。");
    Document::from_iter([Block::from(paragraph)])
}

/// Returns a document with parts at the ends of lines: after text, on a line of their own, longer than a
/// line, and in a table.
fn document_of_end_alignments() -> Document {
    let underline = Decoration::new().with_underline(Underline::Solid);
    let centered = ParagraphFormat::new().with_alignment(TextAlignment::Center);
    Document::from_iter([
        Paragraph::from("山か。")
            .align_end(1.0)
            .ruby("川", "かわか")
            .note_mark("1", 0)
            .into(),
        Paragraph::from("山川かきか")
            .align_end(0.0)
            .decorated("山川", underline)
            .text("\n12")
            .align_end(4.0)
            .text("A")
            .align_end(0.0)
            .emphasis("川")
            .with_format(centered.clone())
            .into(),
        Paragraph::from("か")
            .align_end(0.5)
            .text("山川、かきか「山」川。")
            .warichu("かきか")
            .into(),
        Table::new()
            .row([Paragraph::from("山").align_end(1.0).text("川"), "か".into()])
            .into(),
    ])
}

/// Returns the documents of this file with their conditions.
fn written_cases() -> Vec<Case> {
    let case = |document: &str, font: (&str, Font), frame: Frame| Case {
        name: format!("{document} {} {frame:?}", font.0),
        document: match document {
            "blocks" => document_of_all_blocks(),
            "words" => document_of_words(),
            "combined characters" => document_of_combined_characters(),
            "end alignments" => document_of_end_alignments(),
            "rubies" => document_of_rubies(),
            "ruby parts" => document_of_ruby_parts(),
            "formats" => document_of_formats(),
            "sizes" => document_of_sizes(),
            "headings" => document_of_headings(),
            "captions" => document_of_captions(),
            "underlines" => document_of_underlines(),
            "notes" => document_of_notes(),
            "images in text" => document_of_images_in_text(),
            "scripts" => document_of_scripts(),
            "warichu" => document_of_warichu(),
            "cut-ins" => document_of_cut_ins(),
            _ => document_of_substitutes(),
        },
        font: font.1,
        options: LayoutOptions::new(16.0).with_line_height(24.0),
        frame,
    };
    let grids =
        [WritingMode::HorizontalTb, WritingMode::VerticalRl].map(|mode| Frame::grid(mode, 8, 6));
    let frames = grids.into_iter().chain([Frame::continuous(130.0)]);
    let blocks = frames
        .clone()
        .map(|frame| case("blocks", ("serif", serif()), frame));
    let words = grids.into_iter().flat_map(|frame| {
        [("serif", serif()), ("sans", sans())].map(|font| case("words", font, frame))
    });
    let combined = grids.into_iter().flat_map(|frame| {
        [("serif", serif()), ("sans", sans())].map(|font| case("combined characters", font, frame))
    });
    let end_alignments = frames
        .clone()
        .map(|frame| case("end alignments", ("serif", serif()), frame));
    let rubies = grids.map(|frame| case("rubies", ("serif", serif()), frame));
    let ruby_parts = frames
        .clone()
        .map(|frame| case("ruby parts", ("serif", serif()), frame));
    let formats = frames
        .clone()
        .map(|frame| case("formats", ("serif", serif()), frame));
    let sizes = frames
        .clone()
        .map(|frame| case("sizes", ("serif", serif()), frame));
    let headings = frames
        .clone()
        .map(|frame| case("headings", ("serif", serif()), frame));
    let captions = frames
        .clone()
        .map(|frame| case("captions", ("serif", serif()), frame));
    let notes_at_end = frames
        .clone()
        .map(|frame| case("notes", ("serif", serif()), frame));
    let placements = [
        ("after paragraphs", NotePlacement::AfterParagraph),
        ("at the ends of pages", NotePlacement::PageEnd),
    ];
    let notes_in_body = placements.into_iter().flat_map(|(name, placement)| {
        grids.map(|frame| {
            let mut case = case("notes", ("serif", serif()), frame);
            case.name = format!("{} {name}", case.name);
            case.options = case.options.with_note_placement(placement);
            case
        })
    });
    let images_in_text = frames
        .clone()
        .map(|frame| case("images in text", ("serif", serif()), frame));
    let scripts = frames
        .clone()
        .map(|frame| case("scripts", ("serif", serif()), frame));
    let warichu = frames
        .clone()
        .map(|frame| case("warichu", ("serif", serif()), frame));
    let wide = [WritingMode::HorizontalTb, WritingMode::VerticalRl]
        .map(|mode| Frame::grid(mode, 16, 8))
        .into_iter()
        .chain([Frame::continuous(260.0)]);
    let cut_ins = wide.map(|frame| case("cut-ins", ("serif", serif()), frame));
    let underlines = frames.map(|frame| case("underlines", ("serif", serif()), frame));
    let substitutes = minimal_fonts()
        .into_iter()
        .flat_map(|font| grids.map(|frame| case("substitutes", font.clone(), frame)));
    blocks
        .chain(substitutes)
        .chain(words)
        .chain(combined)
        .chain(rubies)
        .chain(formats)
        .chain(sizes)
        .chain(headings)
        .chain(captions)
        .chain(underlines)
        .chain(ruby_parts)
        .chain(notes_at_end)
        .chain(notes_in_body)
        .chain(images_in_text)
        .chain(scripts)
        .chain(warichu)
        .chain(cut_ins)
        .chain(end_alignments)
        .collect()
}

/// Returns the sample document with the options that differ from the default ones.
fn option_cases() -> Vec<Case> {
    let options = LayoutOptions::new(16.0).with_line_height(24.0);
    let settings = [
        (
            "shrink-first",
            options
                .clone()
                .with_line_adjustment(LineAdjustment::ShrinkFirst),
        ),
        (
            "no-hanging",
            options.clone().with_hanging_punctuation(false),
        ),
        ("start", options.with_alignment(TextAlignment::Start)),
    ];
    let modes = [WritingMode::HorizontalTb, WritingMode::VerticalRl];
    let cases = settings.into_iter().flat_map(|(name, options)| {
        modes.map(|mode| Case {
            name: format!("sample-document serif {mode:?} {name}"),
            document: sample_document(),
            font: serif(),
            options: options.clone(),
            frame: Frame::grid(mode, 9, 12),
        })
    });
    cases.collect()
}

/// Returns the documents of `fixtures` and of this file with their conditions.
pub fn cases() -> Vec<Case> {
    let mut cases = Vec::new();
    let probe: Value = serde_json::from_str(include_str!("../../../../fixtures/glyph-probe.json"))
        .expect("the probe is JSON");
    for font in ["serif", "sans"] {
        let (document, lengths) = (
            read_document(&probe["document"]),
            read_lengths(&probe["layout"]),
        );
        cases.push(Case::new(
            "glyph-probe",
            font,
            "vertical",
            lengths,
            document,
        ));
        for mode in ["horizontal", "vertical", "continuous"] {
            let lengths = [16.0, 24.0, 132.0, 150.0];
            cases.push(Case::new(
                "sample-document",
                font,
                mode,
                lengths,
                sample_document(),
            ));
        }
    }
    let random: Vec<Value> =
        serde_json::from_str(include_str!("../../../../fixtures/random-documents.json"))
            .expect("the random documents are JSON");
    for (index, case) in random.iter().enumerate() {
        let text = |name: &str| case[name].as_str().expect("a name");
        cases.push(Case::new(
            &format!("random-documents {index}"),
            text("font"),
            text("mode"),
            read_lengths(&case["layout"]),
            read_document(&case["document"]),
        ));
    }
    cases.extend(written_cases());
    cases.extend(option_cases());
    cases
}
