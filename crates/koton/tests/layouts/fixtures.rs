//! The fonts and the documents of `fixtures`.

use koton::{
    Block, Decoration, Document, Emphasis, Font, Frame, Layout, LayoutOptions, Paragraph,
    WritingMode,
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
pub fn minimal_fonts() -> [(&'static str, Font); 12] {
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
        "no-sesame-marks.ttf"
        "no-dash.ttf"
        "no-long-dash.ttf"
        "no-vertical-forms.ttf"
        "no-vertical-metrics.ttf"
        "tall-line.ttf"
        "wide-digits.ttf"
        "narrow-punctuation.ttf"
        "negative-advance.ttf"
        "variable.ttf"
    ];
    fonts.map(|(name, data)| (name, Font::from_data(data, 0).expect("the font loads")))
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
                decoration = decoration.with_emphasis(Emphasis::Sesame);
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

/// Returns the documents of `fixtures` with their conditions.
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
    cases
}
