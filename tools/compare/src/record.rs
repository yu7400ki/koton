//! The record of the layouts of `fixtures`, which a test of koton reads.

use std::fmt::Write;
use std::path::Path;

use serde_json::Value;

use crate::Fonts;
use crate::input::{Conditions, Document, Mode};
use crate::snapshot::{Kind, Position, Snapshot};

/// Lays the documents of `fixtures` out with the replaced implementation and
/// describes the layouts.
pub fn layouts(fonts: &[Fonts]) -> Result<String, String> {
    let mut record = String::new();
    for fonts in fonts {
        let font = Path::new(&fonts.path).file_name().unwrap_or_default();
        for (name, document, conditions) in cases()? {
            let heading = format!(
                "{} {name} {} font_size={} line_height={} width={} height={}",
                font.display(),
                match conditions.mode {
                    Mode::HorizontalPages => "horizontal",
                    Mode::VerticalPages => "vertical",
                    Mode::HorizontalSurface => "continuous",
                },
                conditions.font_size,
                conditions.line_height,
                conditions.width(),
                conditions.height(),
            );
            let layout = fonts.before.snapshot(&document, &conditions)?;
            describe(&mut record, &heading, &layout).map_err(|error| error.to_string())?;
        }
    }
    Ok(record)
}

/// Returns the documents and the conditions to lay them out in.
fn cases() -> Result<Vec<(&'static str, Document, Conditions)>, String> {
    let parse = |json| serde_json::from_str::<Value>(json).map_err(|error| error.to_string());
    let probe = parse(include_str!("../../../fixtures/glyph-probe.json"))?;
    let sample = parse(include_str!("../../../fixtures/sample-document.json"))?;
    let length = |name| probe["layout"][name].as_f64().map(|value| value as f32);
    let conditions = || {
        Some(Conditions {
            mode: Mode::VerticalPages,
            font_size: length("fontSize")?,
            line_height: length("lineHeight")?,
            line_length: length("pageHeight")?,
            depth: length("pageWidth")?,
        })
    };
    let probe_conditions = conditions().ok_or("glyph-probe.json lacks a length")?;
    let probe = Document::from_json(&probe["document"]).ok_or("glyph-probe.json")?;
    let sample = Document::from_json(&sample).ok_or("sample-document.json")?;
    let mut cases = vec![("glyph-probe.json", probe, probe_conditions)];
    for mode in Mode::ALL {
        let (line_length, depth) = match mode {
            Mode::VerticalPages => (150.0, 132.0),
            Mode::HorizontalPages | Mode::HorizontalSurface => (132.0, 150.0),
        };
        let conditions = Conditions {
            mode,
            font_size: 16.0,
            line_height: 24.0,
            line_length,
            depth,
        };
        cases.push(("sample-document.json", sample.clone(), conditions));
    }
    Ok(cases)
}

fn describe(record: &mut String, heading: &str, layout: &Snapshot) -> std::fmt::Result {
    let position = |Position { paragraph, offset }| format!("{paragraph}:{offset}");
    writeln!(record, "layout {heading}")?;
    if let Some(surface) = &layout.surface {
        writeln!(record, "surface height {}", surface.height.value())?;
    }
    let lines: Vec<String> = layout
        .lines
        .iter()
        .map(|line| position(line.start))
        .collect();
    writeln!(record, "lines {}", lines.join(" "))?;
    for page in &layout.pages {
        writeln!(record, "page {}", position(page.start))?;
        for (kind, glyphs) in Kind::ALL.iter().zip(&page.glyphs) {
            if glyphs.is_empty() {
                continue;
            }
            let (role, orientation) = match kind {
                Kind::Body => ("Body", "Upright"),
                Kind::SidewaysBody => ("Body", "Sideways"),
                Kind::Ruby => ("Ruby", "Upright"),
                Kind::SidewaysRuby => ("Ruby", "Sideways"),
                Kind::Emphasis => ("Emphasis", "Upright"),
                Kind::SidewaysEmphasis => ("Emphasis", "Sideways"),
            };
            let size = layout.sizes[usize::from(role != "Body")].value();
            writeln!(record, "{role} {orientation} {size}")?;
            for glyph in glyphs {
                let (x, y) = (glyph.x.value(), glyph.y.value());
                writeln!(record, "{} {x} {y}", glyph.id)?;
            }
        }
    }
    Ok(())
}
