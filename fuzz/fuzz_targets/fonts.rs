//! Lays a document out with any bytes as the font.

#![no_main]

use std::sync::LazyLock;

use koton::{
    Axis, Document, Font, FontSet, Frame, Layout, LayoutOptions, Paragraph, Variation, WritingMode,
};
use koton_fuzz::{FONTS, with_settings};
use libfuzzer_sys::arbitrary::Unstructured;
use libfuzzer_sys::{Corpus, fuzz_target};

static DOCUMENT: LazyLock<Document> = LazyLock::new(|| {
    let paragraph = Paragraph::new()
        .text("あっ、「か――き―――」・山ー。―“か”")
        .ruby("山川", "かっ、")
        .text("12か!?A\u{3099}aAV\u{E0100}🙂")
        .emphasis("ぁ1き");
    Document::from_iter([paragraph.into()])
});

fn read(font: &Font, data: &[u8]) {
    let modes = [WritingMode::HorizontalTb, WritingMode::VerticalRl];
    let grids = modes.map(|mode| Frame::grid(mode, 7, 5));
    for frame in grids.into_iter().chain([Frame::continuous(130.0)]) {
        // The end of the bytes has the settings and says where to look in the layout.
        let mut end = Unstructured::new(&data[data.len().saturating_sub(64)..]);
        let Ok(options) = with_settings(LayoutOptions::new(16.0), &mut end) else {
            continue;
        };
        let other = &FONTS[0];
        let as_latin = FontSet::from(other).with_latin(font.clone());
        let as_fallback = FontSet::from(other).with_fallback(font.clone());
        for fonts in [FontSet::from(font), as_latin, as_fallback] {
            if let Ok(layout) = Layout::new(&DOCUMENT, fonts, &options, frame) {
                let _ = koton_fuzz::read(&layout, &mut end);
            }
        }
    }
}

fuzz_target!(|data: &[u8]| -> Corpus {
    let mut corpus = Corpus::Reject;
    for index in 0..2 {
        let Ok(font) = Font::from_data(data.to_vec(), index) else {
            continue;
        };
        corpus = Corpus::Keep;
        read(&font, data);
        let middle = |axis: &Axis| Variation {
            tag: axis.tag,
            value: axis.min / 2.0 + axis.max / 2.0,
        };
        let variations: Vec<_> = font.axes().iter().map(middle).collect();
        if let Ok(font) = font.with_variations(&variations) {
            read(&font, data);
        }
    }
    corpus
});
