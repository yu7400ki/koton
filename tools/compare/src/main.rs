//! Lays documents out with koton and with the implementation that it replaces,
//! and reports the layouts that are not the same in every bit.

mod after;
mod before;
mod input;
mod record;
mod snapshot;

use std::collections::BTreeMap;
use std::process::ExitCode;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};

use input::{Conditions, Document, Mode, random_case, sample_conditions};
use snapshot::{Kind, Snapshot};

const USAGE: &str = "\
Usage: koton-compare --font <path>... [options]

Options:
  --font <path>  Use the font at <path>. It can be given more than once
  --seed <n>     Start the sequence of the random documents from <n> [default: 1]
  --first <n>    Begin with the document at <n> of the sequence [default: 0]
  --count <n>    Compare <n> random documents [default: 1000]
  --self-test    Check that a change of any part of a layout is reported
  --record <path>
                 Write the layouts of `fixtures` by the replaced implementation to <path>
";

/// The number of differences to describe.
const DESCRIBED_DIFFERENCES: usize = 5;

struct Arguments {
    fonts: Vec<String>,
    seed: u64,
    first: u64,
    count: u64,
    self_test: bool,
    record: Option<String>,
}

impl Arguments {
    fn parse(mut arguments: impl Iterator<Item = String>) -> Option<Self> {
        let mut parsed = Self {
            fonts: Vec::new(),
            seed: 1,
            first: 0,
            count: 1000,
            self_test: false,
            record: None,
        };
        while let Some(name) = arguments.next() {
            match name.as_str() {
                "--font" => parsed.fonts.push(arguments.next()?),
                "--seed" => parsed.seed = arguments.next()?.parse().ok()?,
                "--first" => parsed.first = arguments.next()?.parse().ok()?,
                "--count" => parsed.count = arguments.next()?.parse().ok()?,
                "--self-test" => parsed.self_test = true,
                "--record" => parsed.record = Some(arguments.next()?),
                _ => return None,
            }
        }
        (!parsed.fonts.is_empty()).then_some(parsed)
    }
}

struct Fonts {
    path: String,
    before: before::Font,
    after: after::Font,
}

impl Fonts {
    fn load(path: &str) -> Result<Self, String> {
        let describe = |error| format!("{path}: {error}");
        let data = std::fs::read(path).map_err(|error| describe(error.to_string()))?;
        Ok(Self {
            path: path.to_owned(),
            before: before::Font::new(data.clone()).map_err(describe)?,
            after: after::Font::new(data).map_err(describe)?,
        })
    }
}

/// What the comparison covered and what it found.
#[derive(Default)]
struct Report {
    counts: BTreeMap<String, u64>,
    differences: Vec<String>,
    difference_count: u64,
}

impl Report {
    fn count(&mut self, name: impl Into<String>, count: usize) {
        *self.counts.entry(name.into()).or_default() += count as u64;
    }

    fn count_document(&mut self, document: &Document) {
        self.count("documents", 1);
        for (name, found) in [
            ("ruby", document.has(|run| !run.ruby.is_empty())),
            ("emphasis", document.has(|run| run.emphasis)),
            ("dashes", document.has(|run| run.text.contains("――"))),
            (
                "decorated empty text",
                document.has(|run| run.text.is_empty() && (run.emphasis || !run.ruby.is_empty())),
            ),
            (
                "an empty paragraph",
                document.0.iter().any(|paragraph| paragraph.is_empty()),
            ),
        ] {
            self.count(format!("documents with {name}"), found.into());
        }
    }

    fn count_layout(&mut self, conditions: &Conditions, layout: &Snapshot) {
        self.count(format!("layouts of {:?}", conditions.mode), 1);
        self.count("pages", layout.pages.len());
        self.count("lines", layout.lines.len());
        for page in &layout.pages {
            for (kind, glyphs) in Kind::ALL.iter().zip(&page.glyphs) {
                self.count(format!("glyphs of {kind:?}"), glyphs.len());
            }
        }
    }

    fn difference(&mut self, describe: impl FnOnce() -> String) {
        self.difference_count += 1;
        if self.differences.len() < DESCRIBED_DIFFERENCES {
            self.differences.push(describe());
        }
    }

    fn merge(&mut self, other: Self) {
        for (name, count) in other.counts {
            *self.counts.entry(name).or_default() += count;
        }
        self.difference_count += other.difference_count;
        self.differences.extend(other.differences);
        self.differences.truncate(DESCRIBED_DIFFERENCES);
    }
}

/// Compares the layouts of `document` in every mode.
fn compare(
    fonts: &Fonts,
    name: &str,
    document: &Document,
    conditions: Conditions,
    self_test: bool,
    report: &mut Report,
) -> Result<(), String> {
    report.count_document(document);
    for mode in Mode::ALL {
        let conditions = Conditions { mode, ..conditions };
        let context = || format!("{name}, {}, {conditions}", fonts.path);
        let before = fonts.before.snapshot(document, &conditions);
        let before = before.map_err(|error| format!("{}: {error}", context()))?;
        let after = fonts.after.snapshot(document, &conditions);
        report.count_layout(&conditions, &before);
        let difference = match &after {
            Ok(after) => before.difference(after),
            Err(error) => Some(error.clone()),
        };
        if let Some(difference) = difference {
            report.difference(|| format!("{}: {difference}\n  {}", context(), document.to_json()));
        }
        if self_test {
            for change in snapshot::check_changes(&before)? {
                report.count(format!("reported changes of the {change}"), 1);
            }
        }
    }
    Ok(())
}

/// Returns the documents of `fixtures`.
fn samples() -> Result<Vec<(&'static str, Document)>, String> {
    let read = |name, json: &str, key: Option<&str>| {
        let value: serde_json::Value =
            serde_json::from_str(json).map_err(|error| format!("{name}: {error}"))?;
        let value = key.map_or(&value, |key| &value[key]);
        let document = Document::from_json(value).ok_or(format!("{name}: not a document"))?;
        Ok::<_, String>((name, document))
    };
    Ok(vec![
        read(
            "sample-document.json",
            include_str!("../../../fixtures/sample-document.json"),
            None,
        )?,
        read(
            "glyph-probe.json",
            include_str!("../../../fixtures/glyph-probe.json"),
            Some("document"),
        )?,
    ])
}

fn run(arguments: &Arguments) -> Result<Report, String> {
    let fonts: Vec<Fonts> = arguments
        .fonts
        .iter()
        .map(|path| Fonts::load(path))
        .collect::<Result<_, _>>()?;
    if let Some(path) = &arguments.record {
        let layouts = record::layouts(&fonts)?;
        std::fs::write(path, layouts).map_err(|error| format!("{path}: {error}"))?;
    }
    let mut report = Report::default();
    for (name, document) in samples()? {
        for fonts in &fonts {
            for conditions in sample_conditions() {
                let self_test = arguments.self_test;
                compare(fonts, name, &document, conditions, self_test, &mut report)?;
            }
        }
    }

    let next = AtomicU64::new(arguments.first);
    let end = arguments.first + arguments.count;
    let report = Mutex::new(report);
    let failure = Mutex::new(None);
    let work = || {
        let mut found = Report::default();
        loop {
            let index = next.fetch_add(1, Ordering::Relaxed);
            if index >= end {
                break;
            }
            let (document, conditions) = random_case(arguments.seed, index);
            let fonts = &fonts[(index % fonts.len() as u64) as usize];
            let name = format!("--seed {} --first {index} --count 1", arguments.seed);
            let self_test = arguments.self_test;
            let result = compare(fonts, &name, &document, conditions, self_test, &mut found);
            if let Err(error) = result {
                next.store(end, Ordering::Relaxed);
                failure
                    .lock()
                    .expect("no thread panics")
                    .get_or_insert(error);
                break;
            }
        }
        report.lock().expect("no thread panics").merge(found);
    };
    let threads = std::thread::available_parallelism().map_or(1, usize::from);
    std::thread::scope(|scope| {
        for _ in 0..threads {
            scope.spawn(work);
        }
    });
    match failure.into_inner().expect("no thread panics") {
        Some(error) => Err(error),
        None => Ok(report.into_inner().expect("no thread panics")),
    }
}

fn main() -> ExitCode {
    let Some(arguments) = Arguments::parse(std::env::args().skip(1)) else {
        eprint!("{USAGE}");
        return ExitCode::FAILURE;
    };
    let report = match run(&arguments) {
        Ok(report) => report,
        Err(error) => {
            eprintln!("{error}");
            return ExitCode::FAILURE;
        }
    };
    println!("seed {}", arguments.seed);
    for (name, count) in &report.counts {
        println!("{count:>12} {name}");
    }
    for difference in &report.differences {
        println!("{difference}");
    }
    println!("{:>12} differences", report.difference_count);
    if report.difference_count == 0 {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}
