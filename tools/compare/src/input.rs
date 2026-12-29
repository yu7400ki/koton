//! The documents and the conditions to lay them out in.

use std::fmt;

use serde_json::{Value, json};

/// A text with what stands beside it.
#[derive(Debug, Clone, PartialEq)]
pub struct Run {
    pub text: String,
    pub ruby: String,
    pub emphasis: bool,
}

pub type Paragraph = Vec<Run>;

#[derive(Debug, Clone, PartialEq)]
pub struct Document(pub Vec<Paragraph>);

impl Document {
    /// Reads the format that [`Document::to_json`] writes.
    pub fn from_json(value: &Value) -> Option<Self> {
        let blocks = value["blocks"].as_array()?;
        let paragraphs = blocks.iter().map(|block| {
            let runs = block["runs"].as_array()?.iter().map(|run| {
                Some(Run {
                    text: run["text"].as_str()?.to_owned(),
                    ruby: run["ruby"].as_str().unwrap_or_default().to_owned(),
                    emphasis: run["emphasis"].is_string(),
                })
            });
            runs.collect()
        });
        paragraphs.collect::<Option<_>>().map(Self)
    }

    pub fn to_json(&self) -> String {
        let blocks: Vec<Value> = self
            .0
            .iter()
            .map(|paragraph| {
                let runs: Vec<Value> = paragraph
                    .iter()
                    .map(|run| {
                        let mut value = json!({ "text": run.text });
                        if !run.ruby.is_empty() {
                            value["ruby"] = json!(run.ruby);
                        }
                        if run.emphasis {
                            value["emphasis"] = json!("sesame");
                        }
                        value
                    })
                    .collect();
                json!({ "type": "paragraph", "runs": runs })
            })
            .collect();
        json!({ "blocks": blocks }).to_string()
    }

    pub fn has(&self, predicate: impl Fn(&Run) -> bool) -> bool {
        self.0.iter().flatten().any(predicate)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    HorizontalPages,
    VerticalPages,
    HorizontalSurface,
}

impl Mode {
    pub const ALL: [Self; 3] = [
        Self::HorizontalPages,
        Self::VerticalPages,
        Self::HorizontalSurface,
    ];
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Conditions {
    pub mode: Mode,
    pub font_size: f32,
    pub line_height: f32,
    /// The extent of the frame along the lines.
    pub line_length: f32,
    /// The extent of the frame across the lines, which a surface does not have.
    pub depth: f32,
}

impl Conditions {
    /// Returns the conditions that put each line on a page of its own.
    pub fn with_one_line_on_a_page(self) -> Self {
        Self {
            mode: match self.mode {
                Mode::HorizontalSurface => Mode::HorizontalPages,
                mode => mode,
            },
            depth: self.font_size * 0.01,
            ..self
        }
    }

    pub fn width(&self) -> f32 {
        match self.mode {
            Mode::VerticalPages => self.depth,
            _ => self.line_length,
        }
    }

    pub fn height(&self) -> f32 {
        match self.mode {
            Mode::VerticalPages => self.line_length,
            _ => self.depth,
        }
    }
}

impl fmt::Display for Conditions {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Self {
            mode,
            font_size,
            line_height,
            line_length,
            depth,
        } = self;
        write!(
            f,
            "{mode:?} font_size={font_size:?} line_height={line_height:?} \
             line_length={line_length:?} depth={depth:?}"
        )
    }
}

/// A sequence of numbers that depends only on its seed.
struct Random(u64);

impl Random {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut value = self.0;
        value = (value ^ (value >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        value = (value ^ (value >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        value ^ (value >> 31)
    }

    fn below(&mut self, limit: usize) -> usize {
        ((self.next() >> 33) as usize) % limit
    }

    fn one_in(&mut self, count: usize) -> bool {
        self.below(count) == 0
    }

    fn pick<'a, T>(&mut self, items: &'a [T]) -> &'a T {
        &items[self.below(items.len())]
    }

    /// Returns a number from 0 to 1.
    fn fraction(&mut self) -> f32 {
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

fn random_text(random: &mut Random, pieces: usize) -> String {
    let mut text = String::new();
    for _ in 0..pieces {
        let kind: &[&str] = match random.below(100) {
            0..=44 => LETTERS,
            45..=54 => SMALL_LETTERS,
            55..=74 => MARKS,
            75..=78 => DASHES,
            79..=83 => SPACES,
            84..=88 => DIGITS,
            89..=95 => WESTERN,
            96..=97 => OTHERS,
            _ => {
                // A character from all but the unusual planes. Line ends are not compared.
                let code = random.below(0x3_0000) as u32;
                if let Some(character) = char::from_u32(code)
                    && !matches!(character, '\r' | '\n')
                {
                    text.push(character);
                }
                continue;
            }
        };
        text.push_str(random.pick(kind));
    }
    text
}

fn random_ruby(random: &mut Random, base: &str) -> String {
    match random.below(12) {
        0 => random_text(random, 1 + base.chars().count()).replace([EMPHASIS_MARK, '⼂'], ""),
        1 => (*random.pick(WESTERN)).to_owned(),
        2 => (0..12 + random.below(30))
            .map(|_| *random.pick(RUBY))
            .collect(),
        _ => (0..1 + random.below(6))
            .map(|_| *random.pick(RUBY))
            .collect(),
    }
}

/// The character of the emphasis marks. A ruby does not have it, so that its
/// glyph tells the marks from the ruby. The radical `⼂` has the same glyph.
pub const EMPHASIS_MARK: char = '丶';

fn random_run(random: &mut Random) -> Run {
    if random.one_in(25) {
        return Run {
            text: String::new(),
            ruby: if random.one_in(2) {
                "か".into()
            } else {
                String::new()
            },
            emphasis: random.one_in(3),
        };
    }
    let has_ruby = random.one_in(3);
    let pieces = match random.below(20) {
        0 => 40,
        _ if has_ruby => 1 + random.below(4),
        _ => 1 + random.below(12),
    };
    let text = random_text(random, pieces);
    let ruby = if has_ruby {
        random_ruby(random, &text)
    } else {
        String::new()
    };
    Run {
        text,
        ruby,
        emphasis: random.one_in(6),
    }
}

fn random_document(random: &mut Random) -> Document {
    let paragraphs = (0..1 + random.below(5)).map(|_| {
        if random.one_in(8) {
            Vec::new()
        } else {
            (0..1 + random.below(10))
                .map(|_| random_run(random))
                .collect()
        }
    });
    Document(paragraphs.collect())
}

fn random_conditions(random: &mut Random) -> Conditions {
    let font_size = match random.below(4) {
        0 => 1.0 + 99.0 * random.fraction(),
        _ => *random.pick(&[10.0, 13.3, 16.0, 17.5, 20.0, 24.0, 32.0, 48.0, 63.7]),
    };
    let line_height = font_size
        * match random.below(4) {
            0 => 0.5 + 2.5 * random.fraction(),
            _ => *random.pick(&[1.5, 1.6, 1.7, 1.75, 2.0]),
        };
    let line_length = font_size
        * match random.below(10) {
            0 => 0.2 + 3.0 * random.fraction(),
            1..=4 => (3 + random.below(40)) as f32,
            _ => 3.0 + 40.0 * random.fraction(),
        };
    let depth = match random.below(6) {
        0 => font_size * 0.5,
        _ => font_size * (1.0 + 30.0 * random.fraction()),
    };
    Conditions {
        mode: Mode::HorizontalPages,
        font_size,
        line_height,
        line_length,
        depth,
    }
}

/// Returns the document at `index` of the sequence of `seed`.
pub fn random_case(seed: u64, index: u64) -> (Document, Conditions) {
    let mut random = Random(seed);
    random.0 = random.next() ^ index.wrapping_mul(0xD605_BBB5_8C8A_BBD5);
    let document = random_document(&mut random);
    (document, random_conditions(&mut random))
}

/// Returns the conditions for the sample documents.
pub fn sample_conditions() -> Vec<Conditions> {
    let mut all = Vec::new();
    for (font_size, line_height) in [(16.0, 24.0), (20.0, 34.0), (17.3, 29.41)] {
        for (line_length, depth) in [(132.0, 150.0), (150.0, 132.0), (700.0, 340.0), (8.0, 90.0)] {
            all.push(Conditions {
                mode: Mode::HorizontalPages,
                font_size,
                line_height,
                line_length,
                depth,
            });
        }
    }
    all
}
