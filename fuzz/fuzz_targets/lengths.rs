//! Lays documents out with any numbers as the lengths.

#![no_main]

use koton::{Frame, Layout, LayoutOptions, Metrics, WritingMode};
use koton_fuzz::{document, fonts, read, with_settings};
use libfuzzer_sys::arbitrary::{Result, Unstructured};
use libfuzzer_sys::fuzz_target;

fn length(u: &mut Unstructured<'_>) -> Result<f32> {
    let any = f32::from_bits(u.arbitrary()?);
    Ok(match u.int_in_range(0..=5)? {
        0 => any,
        1 => any.abs() % 1000.0,
        2 => 16.0,
        3 => *u.choose(&[f32::MIN_POSITIVE, f32::EPSILON, 1e-3, 1e6, 1e30, f32::MAX])?,
        _ => f32::from(u.arbitrary::<u8>()?),
    })
}

fn lay_out(u: &mut Unstructured<'_>) -> Result<()> {
    let fonts = fonts(u)?;
    let mut options = LayoutOptions::new(length(u)?);
    if u.arbitrary()? {
        options = options.with_line_height(length(u)?);
    }
    let options = with_settings(options, u)?;
    let mode = *u.choose(&[WritingMode::HorizontalTb, WritingMode::VerticalRl])?;
    let frame = match u.int_in_range(0..=2)? {
        0 => Frame::grid(mode, u.arbitrary()?, u.arbitrary()?),
        1 => Frame::page(mode, length(u)?, length(u)?),
        _ => Frame::continuous(length(u)?),
    };
    let frame = if u.arbitrary()? {
        frame.with_columns(u.arbitrary()?, length(u)?)
    } else {
        frame
    };
    let metrics = Metrics::new(&fonts, &options);
    match Layout::new(&document(u)?, &fonts, &options, frame) {
        Ok(layout) => {
            assert_eq!(metrics, Ok(layout.metrics()));
            read(&layout, u)
        }
        Err(_) => Ok(()),
    }
}

fuzz_target!(|data: &[u8]| {
    // Too few bytes end the document early.
    let _ = lay_out(&mut Unstructured::new(data));
});
