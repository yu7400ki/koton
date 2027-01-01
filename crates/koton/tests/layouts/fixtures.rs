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
