//! What a month looks like. Nothing here calls Windows.

/// 0 = Monday (Sakamoto).
pub(super) fn weekday(y: i32, m: i32, d: i32) -> i32 {
    let y = if m < 3 { y - 1 } else { y };
    (y + y / 4 - y / 100 + y / 400 + [0, 3, 2, 5, 0, 3, 5, 1, 4, 6, 2, 4][(m - 1) as usize] + d + 6) % 7
}

/// The empty cells before the 1st when weeks begin on `first` (0 = Monday), and the days of the month.
pub(super) fn month(y: i32, m: i32, first: i32) -> (i32, i32) {
    let leap = y % 4 == 0 && y % 100 != 0 || y % 400 == 0;
    let days = match m { 2 => 28 + i32::from(leap), 4 | 6 | 9 | 11 => 30, _ => 31 };
    ((weekday(y, m, 1) - first).rem_euclid(7), days)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn months_begin_on_the_right_day() {
        assert_eq!(weekday(2026, 12, 30), 2); // a Wednesday
        assert_eq!(month(2026, 12, 0), (1, 31)); // the 1st is a Tuesday
        assert_eq!(month(2026, 12, 6), (2, 31)); // weeks from Sunday
        assert_eq!(month(2028, 2, 0), (1, 29));
        assert_eq!(month(2100, 2, 0).1, 28);
    }
}
