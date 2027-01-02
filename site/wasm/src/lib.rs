//! The layout that the site runs in the browser. `site/wasm/koton.d.wasm.ts` has the types of these functions.

mod markup;
mod page;
mod svg;

use std::cell::RefCell;

use koton::Font;

use crate::page::Options;

thread_local! {
    static FONT: RefCell<Option<Font>> = const { RefCell::new(None) };
    /// What the last call of `lay_out` returned.
    static OUTPUT: RefCell<String> = const { RefCell::new(String::new()) };
}

/// Returns `length` bytes for the caller to write to. The next function that takes the pointer frees them.
#[unsafe(no_mangle)]
pub extern "C" fn allocate(length: usize) -> *mut u8 {
    Box::into_raw(vec![0_u8; length].into_boxed_slice()).cast()
}

/// # Safety
///
/// `pointer` is from `allocate(length)`, and nothing has taken it yet.
unsafe fn take(pointer: *mut u8, length: usize) -> Vec<u8> {
    let bytes = std::ptr::slice_from_raw_parts_mut(pointer, length);
    // SAFETY: `allocate` made the pointer from a box of the same length.
    unsafe { Box::from_raw(bytes) }.into_vec()
}

/// Sets the font of every later layout, and returns whether it can be read.
///
/// # Safety
///
/// `pointer` is from `allocate(length)`, and nothing has taken it yet.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn set_font(pointer: *mut u8, length: usize) -> bool {
    // SAFETY: the caller guarantees the same.
    let font = Font::from_data(unsafe { take(pointer, length) }, 0).ok();
    let is_read = font.is_some();
    FONT.set(font);
    is_read
}

/// Lays out the text at `pointer` and returns the length of the JSON at `output`, which has one page.
///
/// # Safety
///
/// `pointer` is from `allocate(length)`, and nothing has taken it yet.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lay_out(
    pointer: *mut u8,
    length: usize,
    width: f32,
    height: f32,
    size: f32,
    line: f32,
    heading: f32,
    columns: u32,
    flags: u32,
    page: usize,
) -> usize {
    // SAFETY: the caller guarantees the same.
    let text = unsafe { take(pointer, length) };
    let options = Options {
        width,
        height,
        size,
        line,
        heading,
        columns,
        is_vertical: flags & 1 != 0,
        has_notes_at_end: flags & 2 != 0,
        has_boxes: flags & 4 != 0,
        is_grid: flags & 8 != 0,
        page,
    };
    let output = FONT.with_borrow(|font| {
        let font = font.as_ref().ok_or("there is no font")?;
        page::lay_out(&String::from_utf8_lossy(&text), font, &options)
    });
    let output = output.unwrap_or_else(|error| format!("{{\"error\":{}}}", page::quoted(&error)));
    let length = output.len();
    OUTPUT.set(output);
    length
}

/// Returns where the JSON of the last call of `lay_out` is.
#[unsafe(no_mangle)]
pub extern "C" fn output() -> *const u8 {
    OUTPUT.with_borrow(|output| output.as_ptr())
}
