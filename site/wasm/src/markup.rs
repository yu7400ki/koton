//! Reads the marks that the site explains below the text field.
//!
//! | Mark | Meaning |
//! | --- | --- |
//! | `漢字《かんじ》`, `｜親文字《ルビ》`, `漢字《かん・じ》` | Ruby, for the base from `｜`, and for each character |
//! | `《《文字》》` | Emphasis marks |
//! | `〔文字〕` | Warichu |
//! | `［＃文字］` | A note |
//! | `# ` at the start of a line | A heading |
//! | `\| ` at the start of a line | A row of a table, the first of which is the header |

use koton::{Document, Paragraph, ParagraphFormat, Table, TableRules};

/// Reads `text`, whose headings are `heading` times as large as the other characters.
pub fn read(text: &str, heading: f32) -> Document {
    let mut document = Document::new();
    let mut lines = text.lines().peekable();
    while let Some(line) = lines.next() {
        if line.starts_with("| ") {
            let mut table = Table::new()
                .with_rules(TableRules::Header)
                .header_row(cells(line, &mut document));
            while let Some(line) = lines.next_if(|line| line.starts_with("| ")) {
                table = table.row(cells(line, &mut document));
            }
            document.push(table);
        } else if let Some(title) = line.strip_prefix("# ") {
            let format = ParagraphFormat::new()
                .with_scale(heading)
                .with_line_height_ratio(1.45);
            let paragraph = paragraph(title, &mut document)
                .with_heading(1)
                .with_format(format);
            document.push(paragraph);
        } else {
            let paragraph = paragraph(line, &mut document);
            document.push(paragraph);
        }
    }
    document
}

fn cells(line: &str, document: &mut Document) -> Vec<Paragraph> {
    let cells = line.trim_matches('|').split('|');
    cells.map(|cell| paragraph(cell.trim(), document)).collect()
}

fn paragraph(line: &str, document: &mut Document) -> Paragraph {
    let mut paragraph = Paragraph::new();
    // The text after the last mark, and where the base of the next ruby starts in it if `｜` says so.
    let mut text = String::new();
    let mut base = None;
    let mut rest = line;
    while let Some(character) = rest.chars().next() {
        let next = if let Some((marked, next)) = enclosed(rest, "《《", "》》") {
            paragraph = paragraph.text(&text).emphasis(marked);
            next
        } else if let Some(((marked, next), start)) =
            enclosed(rest, "《", "》").zip(base.or_else(|| start_of_kanji(&text)))
        {
            paragraph = with_ruby(paragraph.text(&text[..start]), &text[start..], marked);
            next
        } else if let Some((marked, next)) = enclosed(rest, "〔", "〕") {
            paragraph = paragraph.text(&text).warichu(marked);
            next
        } else if let Some((marked, next)) = enclosed(rest, "［＃", "］") {
            let mark = format!("（{}）", full_width(document.notes().len() + 1));
            let note = document.push_note(Paragraph::from(format!("{mark}　{marked}").as_str()));
            paragraph = paragraph.text(&text).note_mark(&mark, note);
            next
        } else {
            rest = &rest[character.len_utf8()..];
            if character == '｜' {
                paragraph = paragraph.text(&text);
                text.clear();
                base = Some(0);
            } else {
                text.push(character);
            }
            continue;
        };
        text.clear();
        base = None;
        rest = next;
    }
    paragraph.text(&text)
}

/// Returns what is between `open` at the start of `text` and `close`, and what follows, unless it is empty.
fn enclosed<'a>(text: &'a str, open: &str, close: &str) -> Option<(&'a str, &'a str)> {
    let (inner, rest) = text.strip_prefix(open)?.split_once(close)?;
    (!inner.is_empty()).then_some((inner, rest))
}

/// Returns where the kanji at the end of `text` start.
fn start_of_kanji(text: &str) -> Option<usize> {
    let kanji = text
        .char_indices()
        .rev()
        .take_while(|&(_, character)| is_kanji(character));
    kanji.last().map(|(start, _)| start)
}

fn is_kanji(character: char) -> bool {
    matches!(character, '々' | '〆' | '\u{3400}'..='\u{9fff}' | '\u{f900}'..='\u{faff}' | '\u{20000}'..='\u{3ffff}')
}

/// Adds `base` with the ruby `text`, which has a part for each character when `・` divides it into as many.
fn with_ruby(paragraph: Paragraph, base: &str, text: &str) -> Paragraph {
    if base.is_empty() {
        return paragraph;
    }
    let parts: Vec<&str> = text.split('・').collect();
    if parts.len() > 1 && parts.len() == base.chars().count() {
        let bases = base
            .char_indices()
            .map(|(start, character)| &base[start..start + character.len_utf8()]);
        paragraph.ruby_parts(bases.zip(parts))
    } else {
        paragraph.ruby(base, text)
    }
}

fn full_width(number: usize) -> String {
    let digits = number.to_string();
    digits
        .chars()
        .filter_map(|digit| char::from_u32(digit as u32 - '0' as u32 + '０' as u32))
        .collect()
}
