//! Lays any document out with the fonts of the tests.

#![no_main]

use koton::{Frame, Layout, LayoutError, LayoutOptions, TextPosition, WritingMode};
use koton_fuzz::{document, fonts, read, with_settings};
use libfuzzer_sys::arbitrary::{Result, Unstructured};
use libfuzzer_sys::fuzz_target;

fn lay_out(u: &mut Unstructured<'_>) -> Result<()> {
    let fonts = fonts(u)?;
    let font_size = f32::from(u.int_in_range(1..=100_u8)?);
    let line_height = font_size * f32::from(u.int_in_range(1..=12_u8)?) / 4.0;
    let options = LayoutOptions::new(font_size).with_line_height(line_height);
    let options = with_settings(options, u)?;
    let mode = *u.choose(&[WritingMode::HorizontalTb, WritingMode::VerticalRl])?;
    let (characters, lines) = (u.int_in_range(1..=40)?, u.int_in_range(1..=20)?);
    let length = characters as f32 * font_size * 0.9;
    let frame = match u.int_in_range(0..=2)? {
        0 => Frame::grid(mode, characters, lines),
        1 => Frame::page(mode, length, lines as f32 * line_height * 1.1),
        _ => Frame::continuous(length),
    };
    let frame = if u.arbitrary()? {
        frame.with_columns(
            u.int_in_range(1..=5)?,
            f32::from(u.int_in_range(0..=8_u8)?) / 4.0,
        )
    } else {
        frame
    };
    let is_continuous = frame == Frame::continuous(length);
    let document = document(u)?;
    let layout = match u.int_in_range(0..=5)? {
        0 => Layout::of_note(&document, 0, &fonts, &options, frame),
        1 => {
            let position = TextPosition::new(u.int_in_range(0..=5)?, 0);
            Layout::of_block(&document, position, &fonts, &options, frame)
        }
        _ => Layout::new(&document, &fonts, &options, frame),
    };
    match layout {
        Ok(layout) => read(&layout, u),
        // A large distance between lines takes the places of more lines than a surface can have.
        Err(LayoutError::TooLarge) if is_continuous => Ok(()),
        Err(error) => panic!("the lengths are valid: {error}"),
    }
}

fuzz_target!(|data: &[u8]| {
    // Too few bytes end the document early.
    let _ = lay_out(&mut Unstructured::new(data));
});
