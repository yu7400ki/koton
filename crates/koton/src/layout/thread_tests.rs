//! Tests of the layouts that several threads make.

use std::collections::HashSet;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::Barrier;
use std::thread::{self, ThreadId};
use std::time::Duration;

use super::*;
use crate::document::Decoration;
use crate::random::{Random, rebuilt};
use crate::typeset::test_support::test_fonts;

const NAME: &str = "emphasized";

/// Returns `blocks` in which some headings have other lines beside them, some characters have an image
/// in their place, and some have the font [`NAME`].
fn with_more_kinds(blocks: &[Block], random: &mut Random) -> Vec<Block> {
    let blocks = blocks.iter().map(|block| {
        let Block::Paragraph(paragraph) = block else {
            return block.clone();
        };
        let has_marks = !paragraph.note_marks().is_empty();
        let mut paragraph = if has_marks {
            paragraph.clone()
        } else {
            rebuilt(paragraph, |decoration| match random.below(12) {
                0 => decoration.with_image("山", Image::new("mountain", None)),
                1 => decoration.with_font(NAME),
                _ => decoration,
            })
        };
        if random.one_in(6) {
            let format = paragraph.format().clone().with_cut_in();
            paragraph = paragraph.with_format(format);
        }
        paragraph.into()
    });
    blocks.collect()
}

/// Returns a document with every kind of content.
fn random_document(random: &mut Random, font_size: f32) -> Document {
    let mut blocks = Vec::new();
    let mut notes = Vec::new();
    for kind in 0..7 {
        let document = match kind {
            0 => random.document_with_figures(),
            1 => random.document_with_scripts(font_size),
            2 => random.document_with_warichu(font_size),
            3 | 4 => random.document_with_tables(font_size),
            _ => random.document_with_notes(font_size),
        };
        let document = random.with_column_spans(&document, 8);
        blocks.extend(with_more_kinds(document.blocks(), random));
        // The marks of each document refer to the first notes.
        notes.extend(document.notes().iter().cloned());
    }
    let mut document = Document::from_iter(blocks);
    for note in notes {
        document.push_note(note);
    }
    random.document_with_parts(&document)
}

/// Returns `document` with a value that is an error in one or two of its paragraphs.
fn with_errors(document: &Document, random: &mut Random) -> Document {
    let mut blocks = document.blocks().to_vec();
    for _ in 0..1 + random.below(2) {
        let decoration = if random.one_in(2) {
            Decoration::new().with_scale(-1.0)
        } else {
            Decoration::new().with_font("unknown")
        };
        let index = random.below(blocks.len() + 1);
        blocks.insert(index, Paragraph::new().decorated("誤", decoration).into());
    }
    let mut result = Document::from_iter(blocks);
    for note in document.notes() {
        result.push_note(note.clone());
    }
    result
}

/// Asserts that a layout in 1 thread is the same as those in several ones, and returns whether it is
/// an error.
fn assert_same_in_threads(
    document: &Document,
    fonts: &FontSet,
    options: &LayoutOptions,
    frame: Frame,
    count: usize,
    batch_size: usize,
) -> bool {
    let results = [1, 2, 4].map(|thread_count| {
        let limits = Limits {
            count,
            threads: Threads {
                count: thread_count,
                batch_size,
            },
        };
        let layout = Layout::with_limits(document, fonts, options, frame, limits);
        layout.map(|layout| format!("{:?}", layout.0))
    });
    let [one, others @ ..] = &results;
    for other in others {
        // The whole of two layouts is too long for a message.
        assert!(one == other, "{:?} and {:?}", one.is_ok(), other.is_ok());
    }
    one.is_err()
}

#[test]
fn a_layout_does_not_depend_on_the_number_of_threads() {
    let [serif, sans] = test_fonts();
    let mut counts = [0, 0];
    for seed in 0..16 {
        let mut random = Random::new(seed);
        let placement = *random.pick(&[
            NotePlacement::End,
            NotePlacement::PageEnd,
            NotePlacement::Hidden,
        ]);
        let options = random.options().with_note_placement(placement);
        let mut fonts = FontSet::new(serif.clone()).with_named(NAME, sans.clone());
        if random.one_in(2) {
            fonts = fonts.with_latin(sans.clone()).with_latin_scale(1.1);
        }
        let document = random_document(&mut random, options.font_size());
        let broken = with_errors(&document, &mut random);
        for frame in random.frames(options.font_size()) {
            let frame = frame.with_columns(1 + random.below(3) as u32, 1.0);
            let batch_size = *random.pick(&[1, 40, 300, 3000]);
            let mut assert_same = |document: &Document, limit: usize| {
                let is_error =
                    assert_same_in_threads(document, &fonts, &options, frame, limit, batch_size);
                counts[usize::from(is_error)] += 1;
            };
            assert_same(&document, COUNT_LIMIT);
            assert_same(&document, 2000 + random.below(20_000));
            assert_same(&broken, COUNT_LIMIT);
        }
    }
    let [layouts, errors] = counts;
    assert!(layouts > 50 && errors > 50, "{layouts} and {errors}");
}

#[test]
fn the_results_are_in_the_order_of_the_items() {
    let items: Vec<usize> = (0..1000).collect();
    for count in 1..=5 {
        let threads = Threads {
            count,
            ..Threads::DEFAULT
        };
        let results = threads.map(&items, |&item| item * 2);
        assert!(results.iter().copied().eq((0..1000).map(|item| item * 2)));
        assert!(threads.map(&[], |item: &usize| *item).is_empty());
    }
}

#[test]
fn no_more_threads_than_the_count_work_at_the_same_time() {
    for count in 1..=4 {
        let barrier = Barrier::new(count);
        let threads = Threads {
            count,
            ..Threads::DEFAULT
        };
        let ids = threads.map(&vec![(); count], |()| {
            barrier.wait();
            thread::current().id()
        });
        assert_eq!(HashSet::<ThreadId>::from_iter(ids).len(), count);
        let ids = threads.map(&[(); 100], |()| {
            thread::sleep(Duration::from_millis(1));
            thread::current().id()
        });
        assert!(HashSet::<ThreadId>::from_iter(ids).len() <= count);
    }
}

#[test]
fn a_panic_in_a_thread_goes_on_in_the_current_one() {
    let current = thread::current().id();
    for is_in_other in [false, true] {
        let barrier = Barrier::new(2);
        let threads = Threads {
            count: 2,
            ..Threads::DEFAULT
        };
        let result = catch_unwind(AssertUnwindSafe(|| {
            threads.map(&[(), ()], |()| {
                barrier.wait();
                assert!(
                    (thread::current().id() != current) != is_in_other,
                    "the message of {is_in_other}"
                );
            })
        }));
        let panic = result.expect_err("a thread panics");
        let message = panic.downcast_ref::<String>().expect("a message");
        assert_eq!(*message, format!("the message of {is_in_other}"));
    }
}
