//! The space between clusters.

use super::character_class::CharacterClass;

/// The number of steps in which spaces shrink to fit a line.
pub(super) const SHRINK_STAGES: usize = 2;

/// The number of steps in which spaces grow to fill a line.
pub(super) const STRETCH_STAGES: usize = 4;

/// The space between two clusters and how far it can change to adjust a line.
///
/// `shrink` and `stretch` hold the greatest change in each stage.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub(super) struct Gap {
    /// The space that the characters beside the gap have by themselves.
    pub(super) natural: f32,
    /// The space on the line, which ruby can make wider than the natural one.
    pub(super) width: f32,
    pub(super) shrink: [f32; SHRINK_STAGES],
    pub(super) stretch: [f32; STRETCH_STAGES],
}

impl Gap {
    fn scaled(self, font_size: f32) -> Self {
        Self {
            natural: self.natural * font_size,
            width: self.width * font_size,
            shrink: self.shrink.map(|value| value * font_size),
            stretch: self.stretch.map(|value| value * font_size),
        }
    }

    /// Returns a gap of `width` that does not change.
    pub(super) fn fixed(width: f32) -> Self {
        Self {
            natural: width,
            width,
            ..Self::default()
        }
    }

    /// Returns this gap with a fixed size.
    pub(super) fn rigid(self) -> Self {
        Self {
            natural: self.natural,
            width: self.width,
            ..Self::default()
        }
    }

    pub(super) fn minimum(&self) -> f32 {
        self.width - self.shrink.iter().sum::<f32>()
    }

    /// Limits shrinking so that the gap stays at least `minimum` wide.
    pub(super) fn keep(&mut self, minimum: f32) {
        let mut room = (self.width - minimum).max(0.0);
        for value in &mut self.shrink {
            *value = value.min(room);
            room -= *value;
        }
    }
}

const HALF: f32 = 1.0 / 2.0;
const QUARTER: f32 = 1.0 / 4.0;
const THIRD: f32 = 1.0 / 3.0;
const EIGHTH: f32 = 1.0 / 8.0;

// The stages of `Gap::shrink`.
const SHRINK_PUNCTUATION: usize = 0;
const SHRINK_WESTERN: usize = 1;

// The stages of `Gap::stretch`.
const STRETCH_WORD_SPACE: usize = 0;
const STRETCH_WESTERN: usize = 1;
const STRETCH_LETTER: usize = 2;
const STRETCH_MARK: usize = 3;

/// The greatest growth in ems of a space in all stages together.
const STRETCH_LIMIT: f32 = QUARTER;

impl CharacterClass {
    /// Returns whether the class has a blank half in its full-width cell.
    pub(super) fn is_half_body(self) -> bool {
        matches!(
            self,
            Self::Opening | Self::Closing | Self::Comma | Self::FullStop | Self::MiddleDot
        )
    }

    /// Returns the distance in ems from the start of the full-width cell to the body.
    pub(super) fn body_offset(self) -> f32 {
        match self {
            Self::Opening => HALF,
            Self::MiddleDot => QUARTER,
            _ => 0.0,
        }
    }

    pub(super) fn is_space(self) -> bool {
        matches!(self, Self::IdeographicSpace | Self::WesternSpace)
    }

    /// Returns the part in ems of a cluster of this class that the ruby of the
    /// cluster `after` it can cover, or of the one before it.
    pub(super) fn ruby_overhang(self, after: bool) -> f32 {
        match self {
            Self::Kana | Self::Inseparable | Self::IdeographicSpace => HALF,
            Self::Opening if after => HALF,
            Self::Closing | Self::Comma | Self::FullStop if !after => HALF,
            Self::MiddleDot => QUARTER,
            _ => 0.0,
        }
    }

    /// Returns whether a longer ruby can put spaces between clusters of this class.
    pub(super) fn can_stand_apart(self) -> bool {
        self.is_japanese_letter() || matches!(self, Self::FullWidthWestern | Self::Symbol)
    }

    fn is_japanese_letter(self) -> bool {
        matches!(self, Self::Kana | Self::Ideograph | Self::UprightWestern)
    }

    pub(super) fn is_western(self) -> bool {
        matches!(
            self,
            Self::Western | Self::WesternMark | Self::WesternOpening | Self::WesternClosing
        )
    }

    /// Returns whether the spaces around clusters of this class grow after those between letters.
    fn is_mark(self) -> bool {
        self.is_half_body()
            || matches!(
                self,
                Self::Dividing
                    | Self::Hyphen
                    | Self::IdeographicSpace
                    | Self::WesternOpening
                    | Self::WesternClosing
            )
    }

    /// Returns whether nothing may come between a cluster of this class and
    /// the one before it.
    fn clings_to_previous(self) -> bool {
        matches!(
            self,
            Self::Closing
                | Self::Comma
                | Self::FullStop
                | Self::MiddleDot
                | Self::Dividing
                | Self::Hyphen
        )
    }
}

/// Returns the space in ems between clusters on a line that is not adjusted.
fn natural_gap(before: CharacterClass, after: CharacterClass) -> f32 {
    use CharacterClass::*;
    let after_space = match after {
        Opening => HALF,
        MiddleDot => QUARTER,
        _ => 0.0,
    };
    match (before, after) {
        (Opening, MiddleDot) => QUARTER,
        (Opening, _) => 0.0,
        (Closing | Comma | FullStop, Closing | Comma | FullStop) => 0.0,
        (Closing, IdeographicSpace) => 0.0,
        (Closing, MiddleDot) => QUARTER,
        (Comma | FullStop, MiddleDot) => HALF + QUARTER,
        (Closing | Comma | FullStop, _) => HALF,
        (MiddleDot, MiddleDot) => HALF,
        (MiddleDot, _) => QUARTER,
        (IdeographicSpace, Opening) => 0.0,
        (Dividing, Western) => QUARTER,
        (Western, _) if after.is_japanese_letter() => QUARTER,
        (_, Western) if before.is_japanese_letter() => QUARTER,
        _ => after_space,
    }
}

/// What the spaces beside a cluster depend on.
#[derive(Debug, Clone, Copy)]
pub(super) struct Spacing {
    pub(super) class: CharacterClass,
    /// Whether the cluster is a punctuation mark whose space is a part of its extent.
    pub(super) has_own_space: bool,
    /// Whether the cluster is the symbol of a unit and follows its number.
    pub(super) is_unit_of_number: bool,
    /// Whether the cluster is a bracket around the two rows of a note.
    pub(super) encloses_rows: bool,
    pub(super) font_size: f32,
}

impl Spacing {
    /// Returns the space in ems after the cluster at a line end that has room for it.
    pub(super) fn line_end_space(self) -> f32 {
        use CharacterClass::*;
        match self.class {
            _ if self.has_own_space => 0.0,
            Closing | Comma | FullStop => HALF,
            MiddleDot => QUARTER,
            _ => 0.0,
        }
    }
}

/// Returns the part of the natural space between two clusters that is left when at least one of
/// them has its own space.
fn remaining_gap(before: Spacing, after: Spacing) -> f32 {
    use CharacterClass::*;
    let has_space_after = matches!(before.class, Closing | Comma | FullStop);
    match (before.has_own_space, after.has_own_space) {
        (false, false) => natural_gap(before.class, after.class),
        (true, true) => 0.0,
        (true, false) => match after.class {
            Opening if has_space_after => HALF,
            MiddleDot => QUARTER,
            _ => 0.0,
        },
        (false, true) => match (before.class, after.class) {
            (MiddleDot, _) => QUARTER,
            (Closing, MiddleDot) => 0.0,
            (_, Opening | MiddleDot) if has_space_after => HALF,
            _ => 0.0,
        },
    }
}

/// Returns the font size of which the space between two clusters is a part. `natural` is the space in
/// ems on a line that is not adjusted.
fn em_of_gap(before: Spacing, after: Spacing, natural: f32) -> f32 {
    use CharacterClass::*;
    if natural == 0.0 {
        return before.font_size.min(after.font_size);
    }
    let before_has_space =
        !before.has_own_space && matches!(before.class, Closing | Comma | FullStop | MiddleDot);
    let after_has_space = !after.has_own_space && matches!(after.class, Opening | MiddleDot);
    let beside_rows = before.encloses_rows || after.encloses_rows;
    match (before_has_space, after_has_space) {
        // The space between a bracket and a middle dot is that of the dot.
        (true, true) if before.class == Closing && after.class == MiddleDot => after.font_size,
        (true, true) if before.class == MiddleDot && after.class == Opening => before.font_size,
        (true, true) => before.font_size.max(after.font_size),
        (true, false) => before.font_size,
        (false, true) => after.font_size,
        // The space between Japanese and Western characters has a part of the size of the Japanese one,
        // but that of the Western one beside a bracket around the rows of a note.
        (false, false) if before.class.is_western() != beside_rows => after.font_size,
        (false, false) => before.font_size,
    }
}

/// Returns the space between two clusters that follow each other on a line.
pub(super) fn gap_between(before: Spacing, after: Spacing) -> Gap {
    use CharacterClass::*;
    let natural = remaining_gap(before, after);
    let font_size = em_of_gap(before, after, natural);
    let in_quantity = after.is_unit_of_number;
    let in_run = before.font_size == after.font_size;
    let (before, after) = (before.class, after.class);
    let mut gap = Gap {
        natural,
        width: natural,
        ..Gap::default()
    };

    let beside_western = natural == QUARTER
        && (before.is_western() || after.is_western())
        && before != MiddleDot
        && after != MiddleDot;
    match (before, after) {
        (FullStop | MiddleDot, _) | (_, MiddleDot) => {}
        _ if beside_western => gap.shrink[SHRINK_WESTERN] = QUARTER - EIGHTH,
        _ if natural == HALF => gap.shrink[SHRINK_PUNCTUATION] = HALF - QUARTER,
        _ => {}
    }

    let fixed = in_quantity
        || before == Opening
        || after.clings_to_previous()
        || (before.is_western() && after.is_western())
        || before == WesternOpening
        || after == WesternClosing
        || (before == FullWidthWestern && after == FullWidthWestern)
        || (before == Inseparable && after == Inseparable && in_run)
        || after == WesternSpace;
    if fixed {
        return gap.scaled(font_size);
    }
    if before == WesternSpace {
        gap.stretch[STRETCH_WORD_SPACE] = STRETCH_LIMIT;
    } else if beside_western {
        gap.stretch[STRETCH_WESTERN] = THIRD - QUARTER;
        gap.stretch[STRETCH_MARK] = STRETCH_LIMIT - (THIRD - QUARTER);
    } else if before.is_mark() || after.is_mark() {
        gap.stretch[STRETCH_MARK] = STRETCH_LIMIT;
    } else {
        gap.stretch[STRETCH_LETTER] = STRETCH_LIMIT;
    }
    gap.scaled(font_size)
}

#[cfg(test)]
mod tests {
    use super::CharacterClass::*;
    use super::*;

    fn spacing(class: CharacterClass, has_own_space: bool) -> Spacing {
        Spacing {
            class,
            has_own_space,
            is_unit_of_number: false,
            encloses_rows: false,
            font_size: 1.0,
        }
    }

    /// Every class of characters.
    const CLASSES: [CharacterClass; 19] = [
        Opening,
        Closing,
        Comma,
        FullStop,
        MiddleDot,
        Dividing,
        Hyphen,
        Inseparable,
        IdeographicSpace,
        Kana,
        Ideograph,
        FullWidthWestern,
        UprightWestern,
        Symbol,
        Western,
        WesternMark,
        WesternOpening,
        WesternClosing,
        WesternSpace,
    ];

    fn full_width_gap(before: CharacterClass, after: CharacterClass) -> Gap {
        gap_between(spacing(before, false), spacing(after, false))
    }

    /// JLREQ 3.1.11.
    #[test]
    fn a_unit_is_not_spaced_from_its_number() {
        for number in [UprightWestern, Ideograph, FullWidthWestern, Western] {
            for unit in [WesternMark, Ideograph, Symbol] {
                let unit = Spacing {
                    is_unit_of_number: true,
                    ..spacing(unit, false)
                };
                let gap = gap_between(spacing(number, false), unit);
                assert_eq!(gap.stretch, [0.0; 4], "{number:?} {unit:?}");
            }
        }
    }

    #[test]
    fn a_mark_with_its_own_space_adds_none() {
        for (before, after, only_before, only_after) in [
            // The natural space when only the first or only the second mark has its own.
            (Closing, Kana, 0.0, HALF),
            (Comma, Ideograph, 0.0, HALF),
            (FullStop, Western, 0.0, HALF),
            (MiddleDot, Kana, 0.0, QUARTER),
            (Opening, Kana, 0.0, 0.0),
            (Kana, Opening, HALF, 0.0),
            (Kana, MiddleDot, QUARTER, 0.0),
            (Kana, Closing, 0.0, 0.0),
            (Closing, Opening, HALF, HALF),
            (FullStop, Opening, HALF, HALF),
            (Closing, Closing, 0.0, 0.0),
            (Opening, Opening, 0.0, 0.0),
            (Opening, MiddleDot, QUARTER, 0.0),
            (Closing, MiddleDot, QUARTER, 0.0),
            (Comma, MiddleDot, QUARTER, HALF),
            (MiddleDot, MiddleDot, QUARTER, QUARTER),
            (MiddleDot, Opening, 0.0, QUARTER),
            (MiddleDot, Closing, 0.0, QUARTER),
            (IdeographicSpace, Opening, 0.0, 0.0),
        ] {
            let context = format!("{before:?} {after:?}");
            if [Opening, Closing, Comma, FullStop, MiddleDot].contains(&before) {
                let gap = gap_between(spacing(before, true), spacing(after, false));
                assert_eq!(gap.natural, only_before, "{context}");
                assert!(gap.natural > 0.0 || gap.minimum() == 0.0, "{context}");
            }
            if [Opening, Closing, Comma, FullStop, MiddleDot].contains(&after) {
                let gap = gap_between(spacing(before, false), spacing(after, true));
                assert_eq!(gap.natural, only_after, "{context}");
                assert!(gap.natural > 0.0 || gap.minimum() == 0.0, "{context}");
                let gap = gap_between(spacing(before, true), spacing(after, true));
                assert_eq!((gap.natural, gap.minimum()), (0.0, 0.0), "{context}");
            }
        }
        for class in [Closing, Comma, FullStop, MiddleDot] {
            assert!(spacing(class, false).line_end_space() > 0.0);
            assert_eq!(spacing(class, true).line_end_space(), 0.0);
        }
    }

    /// Returns the space between full-width characters. The first row that has both classes, of
    /// which an empty list has every class, gives it.
    fn space_of_table(before: CharacterClass, after: CharacterClass) -> f32 {
        let letters: &[CharacterClass] = &[Kana, Ideograph, UprightWestern];
        let closing: &[CharacterClass] = &[Closing, Comma, FullStop];
        let rows: &[(&[CharacterClass], &[CharacterClass], f32)] = &[
            (&[Opening], &[MiddleDot], QUARTER),
            (&[Opening], &[], 0.0),
            (closing, closing, 0.0),
            (&[Closing], &[IdeographicSpace], 0.0),
            (&[Closing], &[MiddleDot], QUARTER),
            (&[Comma, FullStop], &[MiddleDot], HALF + QUARTER),
            (closing, &[], HALF),
            (&[MiddleDot], &[MiddleDot], HALF),
            (&[MiddleDot], &[], QUARTER),
            (&[IdeographicSpace], &[Opening], 0.0),
            (&[Dividing], &[Western], QUARTER),
            (letters, &[Western], QUARTER),
            (&[Western], letters, QUARTER),
            (&[], &[Opening], HALF),
            (&[], &[MiddleDot], QUARTER),
            (&[], &[], 0.0),
        ];
        let has =
            |classes: &[CharacterClass], class| classes.is_empty() || classes.contains(&class);
        let mut rows = rows.iter();
        let row = rows.find(|(first, second, _)| has(first, before) && has(second, after));
        row.expect("the last row has every class").2
    }

    /// JLREQ 3.1.2, 3.1.4, and 3.2.6.
    #[test]
    fn every_pair_of_classes_has_the_space_of_the_table() {
        for before in CLASSES {
            for after in CLASSES {
                assert_eq!(
                    full_width_gap(before, after).natural,
                    space_of_table(before, after),
                    "{before:?} {after:?}"
                );
            }
        }
    }

    #[test]
    fn consecutive_punctuation_shares_its_space() {
        for (before, after, expected) in [
            (Closing, Closing, 0.0),
            (Comma, Opening, HALF),
            (Closing, Opening, HALF),
            (Opening, Opening, 0.0),
            (FullStop, Closing, 0.0),
            (Closing, FullStop, 0.0),
            (Closing, MiddleDot, QUARTER),
            (MiddleDot, Opening, QUARTER),
            (Dividing, Closing, 0.0),
            (Dividing, Dividing, 0.0),
            (Dividing, Western, QUARTER),
            (Dividing, Kana, 0.0),
            (Opening, MiddleDot, QUARTER),
            (Comma, MiddleDot, HALF + QUARTER),
            (FullStop, MiddleDot, HALF + QUARTER),
            (MiddleDot, MiddleDot, HALF),
            (Closing, IdeographicSpace, 0.0),
            (Comma, IdeographicSpace, HALF),
            (IdeographicSpace, Opening, 0.0),
            (Kana, Opening, HALF),
            (Closing, Kana, HALF),
            (Kana, Western, QUARTER),
            (Western, Ideograph, QUARTER),
            (Kana, WesternMark, 0.0),
            (WesternMark, Kana, 0.0),
            (Kana, WesternOpening, 0.0),
            (WesternClosing, Kana, 0.0),
            (Kana, WesternClosing, 0.0),
            (WesternOpening, Kana, 0.0),
            (Kana, WesternSpace, 0.0),
        ] {
            assert_eq!(
                full_width_gap(before, after).natural,
                expected,
                "{before:?} {after:?}"
            );
        }
    }

    #[test]
    fn ruby_spaces_letters_and_symbols_and_not_marks_or_words() {
        for class in [Kana, Ideograph, FullWidthWestern, UprightWestern, Symbol] {
            assert!(class.can_stand_apart(), "{class:?}");
        }
        for class in [
            Opening,
            Closing,
            Comma,
            FullStop,
            MiddleDot,
            Inseparable,
            IdeographicSpace,
            Western,
            WesternSpace,
        ] {
            assert!(!class.can_stand_apart(), "{class:?}");
        }
    }

    #[test]
    fn ruby_covers_the_letters_and_marks_that_leave_it_readable() {
        for class in [Kana, Inseparable, IdeographicSpace] {
            assert_eq!(
                [true, false].map(|after| class.ruby_overhang(after)),
                [HALF; 2]
            );
        }
        assert_eq!(
            [true, false].map(|after| MiddleDot.ruby_overhang(after)),
            [QUARTER; 2]
        );
        assert_eq!(
            [true, false].map(|after| Opening.ruby_overhang(after)),
            [HALF, 0.0]
        );
        for class in [Closing, Comma, FullStop] {
            assert_eq!(
                [true, false].map(|after| class.ruby_overhang(after)),
                [0.0, HALF]
            );
        }
        for class in [Ideograph, Western, Symbol] {
            assert_eq!(
                [true, false].map(|after| class.ruby_overhang(after)),
                [0.0; 2]
            );
        }
    }

    /// The marks whose spaces grow after those between letters (JLREQ 3.8.4 widens all of them
    /// together).
    const MARKS: [CharacterClass; 10] = [
        Opening,
        Closing,
        Comma,
        FullStop,
        MiddleDot,
        Dividing,
        Hyphen,
        IdeographicSpace,
        WesternOpening,
        WesternClosing,
    ];

    #[test]
    fn spaces_grow_by_a_quarter_of_an_em_in_the_order_of_their_stages() {
        let letters = [Kana, Ideograph, UprightWestern];
        for before in CLASSES {
            for after in CLASSES {
                let western = [Western, WesternMark, WesternOpening, WesternClosing];
                // JLREQ 3.1.11.
                let is_fixed = before == Opening
                    || [Closing, Comma, FullStop, MiddleDot, Dividing, Hyphen].contains(&after)
                    || (western.contains(&before) && western.contains(&after))
                    || before == WesternOpening
                    || after == WesternClosing
                    || (before, after) == (FullWidthWestern, FullWidthWestern)
                    || (before, after) == (Inseparable, Inseparable)
                    || after == WesternSpace;
                let between_scripts = (letters.contains(&before) && after == Western)
                    || (before == Western && letters.contains(&after))
                    || (before, after) == (Dividing, Western);
                let expected = if is_fixed {
                    [0.0; 4]
                } else if before == WesternSpace {
                    [QUARTER, 0.0, 0.0, 0.0]
                } else if between_scripts {
                    [0.0, THIRD - QUARTER, 0.0, HALF - THIRD]
                } else if MARKS.contains(&before) || MARKS.contains(&after) {
                    [0.0, 0.0, 0.0, QUARTER]
                } else {
                    [0.0, 0.0, QUARTER, 0.0]
                };
                let actual = full_width_gap(before, after).stretch;
                for (actual, expected) in actual.into_iter().zip(expected) {
                    assert!((actual - expected).abs() < 1e-6, "{before:?} {after:?}");
                }
            }
        }
    }

    #[test]
    fn spaces_shrink_to_a_quarter_or_an_eighth_of_an_em() {
        for before in CLASSES {
            for after in CLASSES {
                let gap = full_width_gap(before, after);
                let is_kept = before == FullStop || before == MiddleDot || after == MiddleDot;
                let expected = match gap.natural {
                    natural if is_kept || natural == 0.0 => [0.0, 0.0],
                    HALF => [HALF - QUARTER, 0.0],
                    _ => [0.0, QUARTER - EIGHTH],
                };
                assert_eq!(gap.shrink, expected, "{before:?} {after:?}");
            }
        }
    }

    #[test]
    fn full_stops_and_joined_marks_keep_their_space() {
        assert_eq!(full_width_gap(FullStop, Kana).minimum(), HALF);
        assert_eq!(full_width_gap(Comma, Kana).minimum(), QUARTER);
        assert_eq!(full_width_gap(Kana, Opening).minimum(), QUARTER);
        assert_eq!(full_width_gap(Kana, Western).minimum(), EIGHTH);
        for (before, after) in [
            (Kana, MiddleDot),
            (MiddleDot, Kana),
            (MiddleDot, MiddleDot),
            (MiddleDot, Western),
            (Western, MiddleDot),
            (Closing, MiddleDot),
            (MiddleDot, Opening),
        ] {
            let gap = full_width_gap(before, after);
            assert_eq!(gap.minimum(), gap.natural, "{before:?} {after:?}");
        }
        for (before, after) in [
            (Inseparable, Inseparable),
            (Dividing, Dividing),
            (Western, Western),
            (Western, WesternMark),
            (WesternMark, Western),
            (Kana, FullStop),
            (Opening, Kana),
        ] {
            assert_eq!(
                full_width_gap(before, after),
                Gap::default(),
                "{before:?} {after:?}"
            );
        }
    }
}
