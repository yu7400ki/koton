//! A cache of a number for each glyph.

use std::sync::atomic::{AtomicU32, Ordering};

use read_fonts::types::GlyphId;

/// The number of slots, a power of two.
const SLOT_COUNT: u32 = 1 << SLOT_BITS;
const SLOT_BITS: u32 = 13;

/// The bits of a slot for the number. The other bits tell which of the glyphs with the slot has it.
const NUMBER_BITS: u32 = 21;
/// What makes the least number that a slot holds 0.
const BIAS: i32 = 1 << (NUMBER_BITS - 1);

/// A slot without a number. The greatest number of the last owner has the same bits and is not held.
const EMPTY: u32 = u32::MAX;

/// The numbers of the glyphs that were asked for last. Threads share it without waiting for each other.
pub(super) struct GlyphCache(Box<[AtomicU32]>);

impl GlyphCache {
    pub(super) fn new() -> Self {
        Self((0..SLOT_COUNT).map(|_| AtomicU32::new(EMPTY)).collect())
    }

    /// Returns the number of `glyph`, which is always the result of `compute`.
    pub(super) fn get_or_compute(&self, glyph: GlyphId, compute: impl FnOnce() -> i32) -> i32 {
        let glyph = glyph.to_u32();
        let slot = &self.0[(glyph % SLOT_COUNT) as usize];
        let owner = glyph >> SLOT_BITS;
        // A slot is one integer, so that no thread sees the number of another glyph.
        let held = slot.load(Ordering::Relaxed);
        if held != EMPTY && held >> NUMBER_BITS == owner {
            return (held & ((1 << NUMBER_BITS) - 1)).cast_signed() - BIAS;
        }
        let number = compute();
        if let Some(held) = pack(owner, number) {
            slot.store(held, Ordering::Relaxed);
        }
        number
    }
}

/// Returns the content of a slot, or `None` when it does not have the bits for it.
fn pack(owner: u32, number: i32) -> Option<u32> {
    let number = u32::try_from(number.checked_add(BIAS)?).ok()?;
    let fits = owner < 1 << (u32::BITS - NUMBER_BITS) && number < 1 << NUMBER_BITS;
    fits.then_some(owner << NUMBER_BITS | number)
}

#[cfg(test)]
mod tests {
    use std::thread;

    use super::*;

    /// Glyphs that share slots, and those whose owner needs all bits or more than a slot has.
    const GLYPHS: [u32; 9] = [
        0,
        1,
        SLOT_COUNT - 1,
        SLOT_COUNT,
        SLOT_COUNT + 1,
        0xFFFF,
        (1 << 24) - 1,
        1 << 24,
        u32::MAX,
    ];

    #[test]
    fn a_number_is_computed_once_when_a_slot_can_hold_it() {
        for (number, is_held) in [
            (0, true),
            (-1000, true),
            (1000, true),
            (-BIAS, true),
            (BIAS - 1, true),
            (-BIAS - 1, false),
            (BIAS, false),
            (i32::MIN, false),
            (i32::MAX, false),
        ] {
            let cache = GlyphCache::new();
            let glyph = GlyphId::new(SLOT_COUNT + 7);
            assert_eq!(cache.get_or_compute(glyph, || number), number);
            let mut is_computed = false;
            let again = cache.get_or_compute(glyph, || {
                is_computed = true;
                number
            });
            assert_eq!((again, is_computed), (number, !is_held));
        }
    }

    #[test]
    fn an_empty_slot_has_no_number_for_any_glyph() {
        for glyph in GLYPHS {
            assert_eq!(
                GlyphCache::new().get_or_compute(GlyphId::new(glyph), || 5),
                5
            );
        }
    }

    #[test]
    fn glyphs_with_the_same_slot_have_their_own_numbers() {
        let cache = GlyphCache::new();
        let number_of = |glyph: u32| BIAS - 2 - (glyph % 5).cast_signed();
        thread::scope(|scope| {
            for first in 0..4 {
                let cache = &cache;
                scope.spawn(move || {
                    for index in 0..20_000 {
                        let glyph = GLYPHS[(first + index * (first + 1)) % GLYPHS.len()];
                        let number = cache.get_or_compute(GlyphId::new(glyph), || number_of(glyph));
                        assert_eq!(number, number_of(glyph), "{glyph}");
                    }
                });
            }
        });
    }
}
