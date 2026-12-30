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

/// The day of the month `n` days after a date, or before it; `n` is less than a month.
pub(super) fn day_after((y, m, d): (i32, i32, i32), n: i32) -> i32 {
    let long = |m: i32| month(y, (m - 1).rem_euclid(12) + 1, 0).1; // the year is only for February, whose neighbours are in the same one
    match d + n {
        day if day < 1 => day + long(m - 1),
        day if day > long(m) => day - long(m),
        day => day,
    }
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
        assert_eq!([day_after((2026, 12, 30), 4), day_after((2027, 1, 1), -4), day_after((2028, 3, 1), -1), day_after((2026, 12, 30), 0)], [3, 28, 29, 30]);
    }
}
