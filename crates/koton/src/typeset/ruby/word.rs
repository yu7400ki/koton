//! The places of the rubies of a word, each of which belongs to a part of the word.
//!
//! The rubies stay in order, apart from the characters outside the word as far as they can, and as
//! near to the centers of their parts as they can. The word gets spaces only when it is too short
//! for its rubies even so.

/// A part of a word on a line.
#[derive(Debug, Clone, Copy)]
pub(super) struct WordPart {
    /// The space after the part before it. It has no effect on the first part.
    pub(super) gap: f32,
    /// The length of the characters.
    pub(super) base: f32,
    /// The length of the ruby.
    pub(super) ruby: Option<f32>,
}

impl WordPart {
    fn is_long(&self, tolerance: f32) -> bool {
        self.ruby.is_some_and(|ruby| ruby > self.base + tolerance)
    }
}

/// What is beside a word.
#[derive(Debug, Clone, Copy)]
pub(super) enum WordEdge {
    /// An end of the line, which the rubies do not leave.
    LineEnd,
    /// An end of the line with nothing beyond it.
    Free,
    /// Characters that the rubies can cover for this length. Only here can the word get a space.
    Neighbor(f32),
}

impl WordEdge {
    fn room(self) -> f32 {
        match self {
            Self::LineEnd => 0.0,
            Self::Free => f32::INFINITY,
            Self::Neighbor(room) => room,
        }
    }
}

/// The places of the rubies of a word, and the spaces that it gets.
#[derive(Debug)]
pub(super) struct PlacedWord {
    /// The spaces before each part and after the last one.
    pub(super) spaces: Vec<f32>,
    /// The distances from the start of the characters of each part to that of its ruby.
    pub(super) offsets: Vec<f32>,
}

/// The places from `low` to `high` for a ruby, from the end of those before it.
#[derive(Debug, Clone, Copy)]
struct Bounds {
    low: f32,
    high: f32,
}

/// The parts of a word with their places from the start of the first one.
struct Word<'a> {
    parts: &'a [WordPart],
    starts: Vec<f32>,
    /// The length of the rubies before each part, and of all of them.
    ruby_ends: Vec<f32>,
    /// The length of a neighboring part that a ruby can cover.
    overhang: f32,
}

impl Word<'_> {
    /// Returns the length without spaces.
    fn length(&self) -> f32 {
        let last = self.parts.len() - 1;
        self.starts[last] + self.parts[last].base
    }

    /// Returns the parts with rubies as their indexes and the lengths of the rubies.
    fn rubies(&self) -> impl Iterator<Item = (usize, f32)> {
        let parts = self.parts.iter().enumerate();
        parts.filter_map(|(index, part)| Some((index, part.ruby?)))
    }

    /// Returns the bounds of each ruby when the rubies reach `before` and `after` beyond the word.
    fn bounds(&self, before: f32, after: f32) -> Vec<Bounds> {
        let last = self.parts.len() - 1;
        let rubies = self.rubies();
        let bounds = rubies.map(|(index, _)| {
            let start = match index {
                0 => -before,
                _ => self.starts[index - 1] + self.covered_from(index - 1),
            };
            let end = if index == last {
                self.length() + after
            } else {
                self.starts[index + 1] + self.overhang.min(self.parts[index + 1].base)
            };
            Bounds {
                low: start - self.ruby_ends[index],
                high: end - self.ruby_ends[index + 1],
            }
        });
        bounds.collect()
    }

    /// Returns the place from which the ruby after the part at `index` can cover it.
    fn covered_from(&self, index: usize) -> f32 {
        let base = self.parts[index].base;
        base - self.overhang.min(base)
    }

    /// Returns the share of each space in the length that the word gets. A part with a longer ruby
    /// has a share in proportion to the ruby, half of it on each side.
    fn shares(&self, before: WordEdge, after: WordEdge, tolerance: f32) -> Vec<f32> {
        let last = self.parts.len() - 1;
        let mut shares = vec![0.0_f32; self.parts.len() + 1];
        for (index, ruby) in self.rubies() {
            if !self.parts[index].is_long(tolerance) {
                continue;
            }
            let at_start = index == 0 && !matches!(before, WordEdge::Neighbor(_));
            let at_end = index == last && !matches!(after, WordEdge::Neighbor(_));
            shares[if at_start { index + 1 } else { index }] += ruby / 2.0;
            shares[if at_end { index } else { index + 1 }] += ruby / 2.0;
        }
        let total: f32 = shares.iter().sum();
        if total > 0.0 {
            for share in &mut shares {
                *share /= total;
            }
        }
        shares
    }

    /// Returns the least length that the word needs in `shares` so that the rubies with `bounds`
    /// have a place in order.
    fn needed_length(&self, bounds: &[Bounds], shares: &[f32]) -> f32 {
        // The shares of the spaces before each part.
        let mut shares_before = vec![0.0_f32];
        for share in shares {
            shares_before.push(shares_before[shares_before.len() - 1] + share);
        }
        let indexes = self.rubies().map(|(index, _)| index);
        // The rubies can stand over the spaces on both sides of their parts.
        let shares: Vec<(f32, f32)> = indexes
            .map(|index| (shares_before[index], shares_before[index + 2]))
            .collect();
        // The rubies from one to another need a length and have a share of it. Each step takes the
        // rubies that lack the most at the current length, until none need more.
        let mut length = 0.0_f32;
        loop {
            let mut first = (f32::NEG_INFINITY, 0.0_f32);
            let mut most = (f32::NEG_INFINITY, 0.0_f32, 0.0_f32);
            for (bounds, &(before, through)) in bounds.iter().zip(&shares) {
                if bounds.low + before * length > first.0 + first.1 * length {
                    first = (bounds.low, before);
                }
                let (missing, share) = (first.0 - bounds.high, through - first.1);
                if missing - share * length > most.0 {
                    most = (missing - share * length, missing, share);
                }
            }
            let (_, missing, share) = most;
            let needed = if share > 0.0 { missing / share } else { 0.0 };
            if needed <= length {
                return length;
            }
            length = needed;
        }
    }

    /// Returns the start of each ruby between its bounds at which the rubies are in order and the
    /// sum of the squared distances from the centers of their parts is the least.
    ///
    /// Rubies that would overlap touch each other and move as one.
    fn ruby_starts(&self, bounds: &[Bounds]) -> Vec<f32> {
        struct Group {
            count: usize,
            sum: f32,
            bounds: Bounds,
        }
        impl Group {
            fn place(&self) -> f32 {
                let center = self.sum / self.count as f32;
                center.max(self.bounds.low).min(self.bounds.high)
            }
        }
        let mut groups: Vec<Group> = Vec::with_capacity(bounds.len());
        for ((index, ruby), &bounds) in self.rubies().zip(bounds) {
            let centered = self.starts[index] + (self.parts[index].base - ruby) / 2.0;
            let mut group = Group {
                count: 1,
                sum: centered - self.ruby_ends[index],
                bounds,
            };
            while let Some(previous) = groups.pop_if(|previous| previous.place() > group.place()) {
                group.count += previous.count;
                group.sum += previous.sum;
                group.bounds.low = group.bounds.low.max(previous.bounds.low);
                group.bounds.high = group.bounds.high.min(previous.bounds.high);
            }
            groups.push(group);
        }
        let places = groups
            .iter()
            .flat_map(|group| std::iter::repeat_n(group.place(), group.count));
        self.rubies()
            .zip(places)
            .map(|((index, _), place)| place + self.ruby_ends[index])
            .collect()
    }
}

/// Returns whether rubies with `bounds` have a place in order.
fn have_places(bounds: &[Bounds], tolerance: f32) -> bool {
    let mut low = f32::NEG_INFINITY;
    bounds.iter().all(|bounds| {
        low = low.max(bounds.low);
        low <= bounds.high + tolerance
    })
}

/// Places the rubies of `parts`, which have at least one. A ruby covers up to `overhang` of a
/// neighboring part.
///
/// Rubies that exceed their places by `tolerance` still fit.
pub(super) fn place_word(
    parts: &[WordPart],
    before: WordEdge,
    after: WordEdge,
    overhang: f32,
    tolerance: f32,
) -> PlacedWord {
    let mut word = Word {
        parts,
        starts: Vec::with_capacity(parts.len()),
        ruby_ends: vec![0.0],
        overhang,
    };
    let (mut end, mut ruby_end) = (0.0_f32, 0.0_f32);
    for (index, part) in parts.iter().enumerate() {
        let start = if index == 0 { 0.0 } else { end + part.gap };
        word.starts.push(start);
        end = start + part.base;
        ruby_end += part.ruby.unwrap_or(0.0);
        word.ruby_ends.push(ruby_end);
    }

    let mut spaces = vec![0.0_f32; parts.len() + 1];
    let mut bounds = word.bounds(0.0, 0.0);
    if !have_places(&bounds, tolerance) {
        bounds = word.bounds(before.room(), after.room());
        if !have_places(&bounds, tolerance) {
            let shares = word.shares(before, after, tolerance);
            let length = word.needed_length(&bounds, &shares);
            spaces = shares.iter().map(|share| share * length).collect();
            let mut added = 0.0_f32;
            for (start, space) in word.starts.iter_mut().zip(&spaces) {
                added += space;
                *start += added;
            }
            let last_space = spaces[parts.len()];
            bounds = word.bounds(before.room(), after.room() + last_space);
        }
    }
    let starts = word.ruby_starts(&bounds);
    let mut offsets = vec![0.0_f32; parts.len()];
    for ((index, _), start) in word.rubies().zip(starts) {
        offsets[index] = start - word.starts[index];
    }
    PlacedWord { spaces, offsets }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::typeset::test_support::Random;

    const LINE: WordEdge = WordEdge::LineEnd;
    /// A neighbor that rubies do not cover.
    const NONE: WordEdge = WordEdge::Neighbor(0.0);
    /// A neighbor that rubies cover by one of their characters.
    const KANA: WordEdge = WordEdge::Neighbor(1.0);
    const TOLERANCE: f32 = 1.0 / 256.0;

    /// Returns parts that follow each other. The lengths are those of the bases and the rubies in
    /// ruby characters, and a ruby of the length 0 is none.
    fn parts(lengths: &[(f32, f32)]) -> Vec<WordPart> {
        let parts = lengths.iter().map(|&(base, ruby)| WordPart {
            gap: 0.0,
            base,
            ruby: (ruby > 0.0).then_some(ruby),
        });
        parts.collect()
    }

    /// Returns the start and the end of each ruby from the end of the space before the word.
    fn rubies(parts: &[WordPart], placed: &PlacedWord) -> Vec<(f32, f32)> {
        let mut pen = 0.0;
        let mut rubies = Vec::new();
        for (index, part) in parts.iter().enumerate() {
            if index > 0 {
                pen += part.gap + placed.spaces[index];
            }
            if let Some(ruby) = part.ruby {
                let start = pen + placed.offsets[index];
                rubies.push((start, start + ruby));
            }
            pen += part.base;
        }
        rubies
    }

    fn is_near(actual: &[f32], expected: &[f32]) -> bool {
        let mut pairs = actual.iter().zip(expected);
        actual.len() == expected.len() && pairs.all(|(a, b)| (a - b).abs() < 0.01)
    }

    #[test]
    fn a_reading_that_is_longer_by_a_rounding_error_gets_no_space() {
        let spaces = |first: f32| {
            let parts = parts(&[(2.0, first), (2.0, 4.0)]);
            place_word(&parts, NONE, NONE, 1.0, TOLERANCE).spaces
        };
        let (exact, longer) = (spaces(2.0), spaces(2.0 + TOLERANCE / 2.0));
        assert!(exact[0] == 0.0 && exact[2] > 0.0, "{exact:?}");
        assert!(is_near(&exact, &longer), "{exact:?} are not {longer:?}");
    }

    #[test]
    fn readings_that_exceed_their_places_by_a_rounding_error_fit() {
        let excess = TOLERANCE / 2.0;
        // The readings fill the word, and each of them is beside the center of its part.
        let filled = parts(&[(2.0, 1.0), (2.0, 3.0 + excess)]);
        let placed = place_word(&filled, KANA, KANA, 1.0, TOLERANCE);
        assert!(
            is_near(&placed.offsets, &[0.0, -1.0]),
            "{:?}",
            placed.offsets
        );
        assert_eq!(placed.spaces, [0.0; 3]);
        // They fill the word and what they cover beside it.
        let filled = parts(&[(2.0, 3.0), (2.0, 3.0 + excess)]);
        let placed = place_word(&filled, KANA, KANA, 1.0, TOLERANCE);
        assert!(
            is_near(&placed.offsets, &[-1.0, 0.0]),
            "{:?}",
            placed.offsets
        );
        assert_eq!(placed.spaces, [0.0; 3]);
    }

    #[test]
    fn two_kanji_have_the_places_of_their_readings() {
        // The readings, the edges, the spaces, and the places of the rubies.
        type Case<'a> = ([f32; 2], [WordEdge; 2], [f32; 3], [(f32, f32); 2]);
        let cases: [Case<'_>; 12] = [
            (
                [3.0, 1.0],
                [NONE, NONE],
                [0.0, 0.0, 0.0],
                [(0.0, 3.0), (3.0, 4.0)],
            ),
            (
                [3.0, 1.0],
                [KANA, KANA],
                [0.0, 0.0, 0.0],
                [(0.0, 3.0), (3.0, 4.0)],
            ),
            (
                [3.0, 1.0],
                [LINE, LINE],
                [0.0, 0.0, 0.0],
                [(0.0, 3.0), (3.0, 4.0)],
            ),
            (
                [2.0, 3.0],
                [KANA, KANA],
                [0.0, 0.0, 0.0],
                [(-0.25, 1.75), (1.75, 4.75)],
            ),
            (
                [2.0, 3.0],
                [NONE, NONE],
                [0.0, 0.5, 0.5],
                [(0.0, 2.0), (2.0, 5.0)],
            ),
            (
                [2.0, 3.0],
                [LINE, KANA],
                [0.0, 0.0, 0.0],
                [(0.0, 2.0), (2.0, 5.0)],
            ),
            (
                [3.0, 3.0],
                [KANA, KANA],
                [0.0, 0.0, 0.0],
                [(-1.0, 2.0), (2.0, 5.0)],
            ),
            (
                [3.0, 3.0],
                [NONE, NONE],
                [0.5, 1.0, 0.5],
                [(-0.5, 2.5), (2.5, 5.5)],
            ),
            (
                [4.0, 1.0],
                [NONE, NONE],
                [0.5, 0.5, 0.0],
                [(-0.5, 3.5), (3.5, 4.5)],
            ),
            (
                [4.0, 1.0],
                [LINE, KANA],
                [0.0, 1.0, 0.0],
                [(0.0, 4.0), (4.0, 5.0)],
            ),
            // The whole length is between the parts of a word that fills its line.
            (
                [3.0, 3.0],
                [LINE, LINE],
                [0.0, 2.0, 0.0],
                [(0.0, 3.0), (3.0, 6.0)],
            ),
            // The rubies stand over free room at their centers.
            (
                [2.0, 5.0],
                [NONE, WordEdge::Free],
                [0.0, 0.0, 0.0],
                [(0.0, 2.0), (2.0, 7.0)],
            ),
        ];
        for ([first, second], [before, after], spaces, expected) in cases {
            let parts = parts(&[(2.0, first), (2.0, second)]);
            let placed = place_word(&parts, before, after, 1.0, TOLERANCE);
            let context = format!("{first} {second} {before:?} {after:?}: {placed:?}");
            assert!(is_near(&placed.spaces, &spaces), "{context}");
            for (actual, expected) in rubies(&parts, &placed).iter().zip(expected) {
                let actual = [actual.0, actual.1];
                assert!(is_near(&actual, &[expected.0, expected.1]), "{context}");
            }
        }
    }

    #[test]
    fn a_ruby_covers_one_of_its_characters_in_a_neighboring_part() {
        // The ruby of the second part is 5 long, and has the 2 of its part and 1 on each side.
        let kanji = parts(&[(2.0, 1.0), (2.0, 5.0), (2.0, 0.0), (2.0, 2.0)]);
        let placed = place_word(&kanji, KANA, KANA, 1.0, TOLERANCE);
        assert!(is_near(&placed.spaces, &[0.0, 0.5, 0.5, 0.0, 0.0]));
        assert!(
            is_near(&placed.offsets, &[0.0, -1.5, 0.0, 0.0]),
            "{placed:?}"
        );
        // It covers the whole of a shorter part.
        let digits = parts(&[(0.5, 0.0), (2.0, 3.0), (2.0, 0.0)]);
        let placed = place_word(&digits, KANA, KANA, 1.0, TOLERANCE);
        assert!(is_near(&placed.spaces, &[0.0; 4]) && is_near(&placed.offsets, &[0.0, -0.5, 0.0]));
        // A space that is there already takes a part of the ruby.
        let mut spaced = parts(&[(2.0, 0.0), (2.0, 5.0), (2.0, 0.0)]);
        spaced[1].gap = 0.5;
        spaced[2].gap = 0.5;
        let placed = place_word(&spaced, KANA, KANA, 1.0, TOLERANCE);
        assert!(is_near(&placed.spaces, &[0.0; 4]) && is_near(&placed.offsets, &[0.0, -1.5, 0.0]));
    }

    fn random_edge(random: &mut Random) -> WordEdge {
        random.pick(&[LINE, NONE, KANA, WordEdge::Neighbor(0.5), WordEdge::Free])
    }

    fn random_parts(random: &mut Random) -> Vec<WordPart> {
        let parts = (0..2 + random.below(5)).map(|_| WordPart {
            gap: random.below(3) as f32 / 4.0 * random.below(2) as f32,
            base: [0.5, 1.0, 2.0, 2.0, 2.0, 4.0][random.below(6)],
            ruby: (random.below(5) > 0).then(|| 1.0 + random.below(12) as f32 / 2.0),
        });
        let mut parts: Vec<WordPart> = parts.collect();
        if parts.iter().all(|part| part.ruby.is_none()) {
            parts[0].ruby = Some(3.0);
        }
        parts
    }

    #[test]
    fn a_reversed_word_has_the_reversed_places() {
        let mut random = Random(31);
        for _ in 0..4000 {
            let word = random_parts(&mut random);
            let [before, after] = [random_edge(&mut random), random_edge(&mut random)];
            let count = word.len();
            let reversed: Vec<WordPart> = (0..count)
                .map(|index| WordPart {
                    gap: if index == 0 {
                        0.0
                    } else {
                        word[count - index].gap
                    },
                    ..word[count - 1 - index]
                })
                .collect();
            let placed = place_word(&word, before, after, 1.0, TOLERANCE);
            let opposite = place_word(&reversed, after, before, 1.0, TOLERANCE);
            let spaces: Vec<f32> = opposite.spaces.iter().rev().copied().collect();
            let context = format!("{word:?} {before:?} {after:?}: {placed:?} {opposite:?}");
            assert!(is_near(&placed.spaces, &spaces), "{context}");
            for (index, part) in word.iter().enumerate() {
                let Some(ruby) = part.ruby else { continue };
                let expected = part.base - ruby - opposite.offsets[count - 1 - index];
                assert!(is_near(&[placed.offsets[index]], &[expected]), "{context}");
            }
        }
    }

    /// Returns whether rubies of `word` have places in order with `spaces`, when they reach
    /// `before` and `after` beyond the word.
    fn fits(word: &[WordPart], spaces: &[f32], before: f32, after: f32) -> bool {
        let mut pen = spaces[0];
        let mut end = f32::NEG_INFINITY;
        for (index, part) in word.iter().enumerate() {
            let gap = if index == 0 {
                0.0
            } else {
                part.gap + spaces[index]
            };
            let low = match index {
                0 => pen - spaces[0] - before,
                _ => pen - word[index - 1].base.min(1.0),
            };
            pen += gap + part.base;
            let high = match word.get(index + 1) {
                Some(next) => pen + next.gap + spaces[index + 1] + next.base.min(1.0),
                None => pen + spaces[index + 1] + after,
            };
            if let Some(ruby) = part.ruby {
                end = end.max(low) + ruby;
                if end > high + TOLERANCE {
                    return false;
                }
            }
        }
        true
    }

    #[test]
    fn a_word_gets_the_least_length_for_the_best_places() {
        let mut random = Random(32);
        let mut stages = [0; 3];
        for _ in 0..4000 {
            let word = random_parts(&mut random);
            let [before, after] = [random_edge(&mut random), random_edge(&mut random)];
            let placed = place_word(&word, before, after, 1.0, TOLERANCE);
            let context = format!("{word:?} {before:?} {after:?}: {placed:?}");
            let none = vec![0.0; word.len() + 1];
            let stage = if fits(&word, &none, 0.0, 0.0) {
                0
            } else if fits(&word, &none, before.room(), after.room()) {
                1
            } else {
                2
            };
            stages[stage] += 1;
            let reach = |edge: WordEdge| if stage == 0 { 0.0 } else { edge.room() };
            let (before, after) = (reach(before), reach(after));
            assert!(fits(&word, &placed.spaces, before, after), "{context}");
            if stage < 2 {
                assert_eq!(placed.spaces, none, "{context}");
            } else {
                let less: Vec<f32> = placed.spaces.iter().map(|space| space * 0.97).collect();
                assert!(!fits(&word, &less, before, after), "{context}");
            }

            // No step of one ruby or of rubies that touch brings them nearer to their centers.
            let places = rubies(&word, &placed);
            let with_ruby: Vec<&WordPart> =
                word.iter().filter(|part| part.ruby.is_some()).collect();
            let offsets: Vec<f32> = word
                .iter()
                .zip(&placed.offsets)
                .filter_map(|(part, offset)| Some(offset - (part.base - part.ruby?) / 2.0))
                .collect();
            let is_valid = |starts: &[f32]| {
                let mut pen = 0.0;
                let mut ruby_index = 0;
                let mut end = f32::NEG_INFINITY;
                for (index, part) in word.iter().enumerate() {
                    let start = if index == 0 {
                        0.0
                    } else {
                        pen + part.gap + placed.spaces[index]
                    };
                    let low = match index {
                        0 => -before - placed.spaces[0],
                        _ => pen - word[index - 1].base.min(1.0),
                    };
                    pen = start + part.base;
                    let space = placed.spaces[index + 1];
                    let high = match word.get(index + 1) {
                        Some(next) => pen + next.gap + space + next.base.min(1.0),
                        None => pen + space + after,
                    };
                    if let Some(ruby) = part.ruby {
                        let start = starts[ruby_index];
                        let is_inside = start >= low - 0.01 && start + ruby <= high + 0.01;
                        if !is_inside || start < end - 0.01 {
                            return false;
                        }
                        end = start + ruby;
                        ruby_index += 1;
                    }
                }
                true
            };
            let starts: Vec<f32> = places.iter().map(|place| place.0).collect();
            assert!(is_valid(&starts), "{context}");
            for first in 0..with_ruby.len() {
                for end in first + 1..=with_ruby.len() {
                    for step in [-0.05, 0.05] {
                        let mut moved = starts.clone();
                        for start in &mut moved[first..end] {
                            *start += step;
                        }
                        let change: f32 = offsets[first..end]
                            .iter()
                            .map(|offset| (offset + step) * (offset + step) - offset * offset)
                            .sum();
                        assert!(change > -0.004 || !is_valid(&moved), "{context} {moved:?}");
                    }
                }
            }
        }
        assert!(stages.iter().all(|&count| count > 300), "{stages:?}");
    }
}
