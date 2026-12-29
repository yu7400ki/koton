//! The fonts and the documents of `fixtures`.

use koton::{Block, Decoration, Document, Emphasis, Font, Paragraph};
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

/// Returns the document of the probe, and the font size, the line height, the
/// width, and the height to lay it out with.
pub fn glyph_probe() -> (Document, [f32; 4]) {
    let json = include_str!("../../../../fixtures/glyph-probe.json");
    let probe: Value = serde_json::from_str(json).expect("the probe is JSON");
    let lengths = ["fontSize", "lineHeight", "pageWidth", "pageHeight"]
        .map(|name| probe["layout"][name].as_f64().expect("a length") as f32);
    (read_document(&probe["document"]), lengths)
}
