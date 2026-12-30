//! The widths of the columns of a table.
//!
//! The widths are whole numbers of characters. They do not depend on the order of the columns.

use std::cmp::Reverse;

/// The least width of a column with longer cells.
const LEAST_WIDTH: u64 = 4;

/// The greatest width of a column that gets all of its width before the others get more than the
/// least one.
const SHORT_WIDTH: u64 = 8;

/// The accuracy of the length of a line in characters.
const ACCURACY: f32 = 0.01;

/// The space at each side of a column in characters.
const SPACE: f32 = 0.5;
const NARROW_SPACE: f32 = 0.25;

/// What the cells of a column need.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::layout) struct ColumnNeeds {
    /// The width that holds the cells without dividing their lines.
    whole: u64,
    /// The least width.
    least: u64,
}

impl ColumnNeeds {
    /// Returns the needs of a column whose longest line has `whole` characters, and whose longest part
    /// that no line divides has `undivided` ones.
    pub(in crate::layout) fn new(whole: u32, undivided: u32) -> Self {
        let (whole, undivided) = (u64::from(whole), u64::from(undivided));
        Self {
            whole,
            least: undivided.max(LEAST_WIDTH).min(whole),
        }
    }
}

/// Columns that stand beside each other.
#[derive(Debug, Clone, PartialEq)]
pub(in crate::layout) struct Columns {
    /// The indexes of the columns in the table.
    pub(in crate::layout) indexes: Vec<usize>,
    /// The width of each column in characters without the spaces at its sides.
    pub(in crate::layout) widths: Vec<u64>,
    /// The space at each side of a column in characters.
    pub(in crate::layout) space: f32,
}

/// Returns the number of characters that `count` columns with `space` at each side have together in a
/// line of `length` characters, or `None` when the spaces alone are longer.
fn room(length: f32, count: usize, space: f32) -> Option<u64> {
    let room = length - 2.0 * space * count as f32 + ACCURACY;
    // A greater length than the greatest one is that one.
    (room >= 0.0).then_some(room as u64)
}

/// Divides the columns with `needs` into those that fit beside each other in a line of `length`
/// characters. The first `header_count` ones are repeated in each part when another one fits beside
/// them.
pub(in crate::layout) fn divide_columns(
    needs: &[ColumnNeeds],
    header_count: usize,
    length: f32,
) -> Vec<Columns> {
    let mut parts = Vec::new();
    let mut start = 0;
    while start < needs.len() {
        let mut indexes: Vec<usize> = (0..header_count.min(start)).collect();
        let mut least: u64 = indexes.iter().map(|&index| needs[index].least).sum();
        let holds = |least: u64, count: usize| {
            room(length, count, NARROW_SPACE).is_some_and(|room| least <= room)
        };
        if !holds(least + needs[start].least, indexes.len() + 1) {
            indexes.clear();
            least = 0;
        }
        indexes.push(start);
        least += needs[start].least;
        start += 1;
        while let Some(next) = needs.get(start)
            && holds(least + next.least, indexes.len() + 1)
        {
            indexes.push(start);
            least += next.least;
            start += 1;
        }
        let of_part: Vec<ColumnNeeds> = indexes.iter().map(|&index| needs[index]).collect();
        let (widths, space) = widths(&of_part, length);
        parts.push(Columns {
            indexes,
            widths,
            space,
        });
    }
    parts
}

/// Returns the widths of the columns with `needs` in a line of `length` characters, and the space at each
/// side of a column. A column that is too long alone gets the whole line.
fn widths(needs: &[ColumnNeeds], length: f32) -> (Vec<u64>, f32) {
    let whole: Vec<u64> = needs.iter().map(|column| column.whole).collect();
    for space in [SPACE, NARROW_SPACE] {
        let room = room(length, needs.len(), space);
        if room.is_some_and(|room| whole.iter().sum::<u64>() <= room) {
            return (whole, space);
        }
    }
    let room = room(length, needs.len(), NARROW_SPACE).unwrap_or(0);
    let mut widths: Vec<u64> = needs.iter().map(|column| column.least).collect();
    let Some(mut rest) = room.checked_sub(widths.iter().sum()) else {
        return (vec![room.max(1); needs.len()], NARROW_SPACE);
    };
    widen_short_columns(&whole, &mut widths, &mut rest, room);
    share_rest(&whole, &mut widths, rest);
    (widths, NARROW_SPACE)
}

/// Gives the short columns their `whole` widths, those with the least ones first, as far as `rest`
/// has them. All columns have `room` together.
fn widen_short_columns(whole: &[u64], widths: &mut [u64], rest: &mut u64, room: u64) {
    let count = whole.len() as u64;
    let mut short: Vec<usize> = (0..whole.len())
        .filter(|&index| whole[index] <= SHORT_WIDTH && whole[index] * count <= room)
        .collect();
    short.sort_by_key(|&index| whole[index]);
    for equal in short.chunk_by(|&a, &b| whole[a] == whole[b]) {
        let growth: u64 = equal
            .iter()
            .map(|&index| whole[index] - widths[index])
            .sum();
        let Some(left) = rest.checked_sub(growth) else {
            return;
        };
        *rest = left;
        for &index in equal {
            widths[index] = whole[index];
        }
    }
}

/// Shares `rest` among the columns in proportion to what they lack to their `whole` widths. Columns that
/// lack the same get the same.
fn share_rest(whole: &[u64], widths: &mut [u64], rest: u64) {
    let lacks = whole.iter().zip(&*widths);
    let lacks: Vec<u64> = lacks.map(|(whole, width)| whole - width).collect();
    let all = lacks
        .iter()
        .map(|&lack| u128::from(lack))
        .sum::<u128>()
        .max(1);
    let share = |lack: u64| u128::from(rest) * u128::from(lack);
    let mut left = rest;
    for (width, &lack) in widths.iter_mut().zip(&lacks) {
        let part = (share(lack) / all) as u64;
        *width += part;
        left -= part;
    }
    let mut order: Vec<usize> = (0..whole.len()).filter(|&index| lacks[index] > 0).collect();
    order.sort_by_key(|&index| Reverse((share(lacks[index]) % all, lacks[index])));
    for equal in order.chunk_by(|&a, &b| lacks[a] == lacks[b]) {
        if equal.len() as u64 <= left {
            left -= equal.len() as u64;
            for &index in equal {
                widths[index] += 1;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn needs(columns: &[(u32, u32)]) -> Vec<ColumnNeeds> {
        let columns = columns.iter();
        columns
            .map(|&(whole, undivided)| ColumnNeeds::new(whole, undivided))
            .collect()
    }

    #[track_caller]
    fn assert_widths(columns: &[(u32, u32)], length: f32, expected: &[u64], space: f32) {
        let actual = widths(&needs(columns), length);
        assert_eq!(actual, (expected.to_vec(), space));
    }

    #[test]
    fn columns_that_fit_have_their_whole_widths() {
        assert_widths(&[(2, 1), (4, 4), (12, 1)], 21.0, &[2, 4, 12], 0.5);
        assert_widths(&[(2, 1), (4, 4), (12, 1)], 20.9, &[2, 4, 12], 0.25);
        assert_widths(&[(2, 1), (4, 4), (12, 1)], 19.5, &[2, 4, 12], 0.25);
        assert_widths(&[(0, 0)], 20.0, &[0], 0.5);
    }

    #[test]
    fn short_columns_get_their_whole_widths_first() {
        // 18 characters are left after the spaces, and a column has 6 of them on average.
        assert_widths(&[(6, 1), (30, 1), (5, 1)], 19.5, &[6, 7, 5], 0.25);
        // Columns of 7 characters are not short here.
        assert_widths(&[(7, 1), (30, 1), (5, 1)], 19.5, &[5, 8, 5], 0.25);
        // Columns of more than 8 characters are never short.
        assert_widths(&[(9, 1), (40, 1)], 30.0, &[7, 22], 0.25);
        // Both or none get their widths.
        assert_widths(
            &[(8, 1), (8, 1), (40, 12), (40, 12)],
            34.0,
            &[4, 4, 12, 12],
            0.25,
        );
    }

    #[test]
    fn no_column_gets_its_whole_width_after_a_shorter_one_without_it() {
        // The rest of 2 characters is enough for the column of 6 ones, but not for those of 5 ones.
        assert_widths(
            &[(5, 1), (5, 1), (5, 1), (6, 1), (40, 20)],
            40.5,
            &[4, 4, 4, 4, 22],
            0.25,
        );
    }

    #[test]
    fn columns_without_text_are_not_longer_together_than_the_line() {
        let parts = divide_columns(&needs(&[(0, 0); 90]), 0, 20.0);
        let counts: Vec<usize> = parts.iter().map(|part| part.indexes.len()).collect();
        assert_eq!(counts, [40, 40, 10]);
    }

    #[test]
    fn the_rest_is_in_proportion_to_what_columns_lack() {
        // The least widths leave 10 characters for 10 and 30 ones.
        assert_widths(&[(14, 1), (34, 1)], 19.0, &[6, 12], 0.25);
        // 7.5 and 2.5 are equally far from whole numbers, and the longer column is first.
        assert_widths(&[(34, 1), (14, 1)], 19.0, &[12, 6], 0.25);
        // Two equal columns get the same, and one character stays free.
        assert_widths(&[(20, 1), (20, 1)], 20.0, &[9, 9], 0.25);
    }

    #[test]
    fn a_column_that_does_not_fit_has_the_whole_line() {
        assert_widths(&[(30, 12)], 10.0, &[9], 0.25);
        assert_widths(&[(30, 12)], 0.2, &[1], 0.25);
    }

    #[test]
    fn columns_that_do_not_fit_are_in_several_parts() {
        let parts = |columns: &[(u32, u32)], header_count: usize, length: f32| {
            let parts = divide_columns(&needs(columns), header_count, length);
            let parts = parts.into_iter().map(|part| part.indexes);
            parts.collect::<Vec<_>>()
        };
        let columns = [(10, 1); 5];
        assert_eq!(parts(&columns, 0, 22.5), [vec![0, 1, 2, 3, 4]]);
        assert_eq!(parts(&columns, 0, 22.0), [vec![0, 1, 2, 3], vec![4]]);
        assert_eq!(parts(&columns, 1, 14.0), [vec![0, 1, 2], vec![0, 3, 4]]);
        assert_eq!(
            parts(&columns, 2, 9.0),
            [[0, 1], [2, 3]]
                .map(Vec::from)
                .into_iter()
                .chain([vec![4]])
                .collect::<Vec<_>>()
        );
        assert_eq!(parts(&columns, 9, 9.0).concat(), [0, 1, 2, 3, 4]);
        // A column that needs the whole line stands alone.
        let columns = [(4, 1), (30, 12), (4, 1)];
        assert_eq!(parts(&columns, 1, 14.0), [vec![0], vec![1], vec![0, 2]]);
        assert!(parts(&[], 1, 14.0).is_empty());
    }

    #[test]
    fn random_widths_follow_the_rules() {
        let mut state = 7u64;
        let mut below = |limit: u64| {
            state = state
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            (state >> 33) % limit
        };
        for _ in 0..20_000 {
            let count = 1 + below(5) as usize;
            let columns: Vec<(u32, u32)> = (0..count)
                .map(|_| {
                    let limit = [6, 12, 60][below(3) as usize];
                    let whole = below(limit) as u32;
                    (whole, below(u64::from(whole) + 1) as u32 / 2)
                })
                .collect();
            let length = 4.0 + below(300) as f32 / 8.0;
            let of_table = needs(&columns);
            let (found, space) = widths(&of_table, length);
            let least: u64 = of_table.iter().map(|column| column.least).sum();
            let limit = room(length, count, space).unwrap_or(0);
            if least > limit {
                assert_eq!(found, vec![limit.max(1); count]);
                continue;
            }
            assert!(found.iter().sum::<u64>() <= limit, "{columns:?} {length}");
            for ((column, &width), index) in of_table.iter().zip(&found).zip(0..) {
                assert!((column.least..=column.whole).contains(&width));
                // Equal columns have equal widths.
                for (other, other_width) in of_table.iter().zip(&found).skip(index) {
                    if column == other {
                        assert_eq!(width, *other_width, "{columns:?} {length}");
                    }
                }
            }
            // No order of the columns changes the widths.
            let mut turned = of_table.clone();
            turned.rotate_left(below(count as u64) as usize);
            turned.reverse();
            let mut of_turned: Vec<_> = turned.iter().zip(widths(&turned, length).0).collect();
            let mut of_first: Vec<_> = of_table.iter().zip(found).collect();
            let key = |entry: &(&ColumnNeeds, u64)| (entry.0.whole, entry.0.least, entry.1);
            of_turned.sort_by_key(key);
            of_first.sort_by_key(key);
            assert_eq!(of_turned, of_first, "{columns:?} {length}");
        }
    }
}
