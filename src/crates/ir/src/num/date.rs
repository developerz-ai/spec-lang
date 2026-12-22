//! Dates of the Gregorian calendar, counted in days since 1970-01-01.

/// Days in 400 years, after which the calendar repeats.
const CYCLE: i128 = 146_097;
/// Days from 0000-03-01 to 1970-01-01.
const BEFORE: i128 = 719_468;

/// The year, the month and the day so many days after 1970-01-01.
fn of_days(days: i128) -> (i128, i128, i128) {
    // A year that begins in March has its odd day at its end.
    let day = days.rem_euclid(CYCLE) + BEFORE;
    let (cycle, day) = (days.div_euclid(CYCLE) + day / CYCLE, day % CYCLE);
    let year = (day - day / 1460 + day / 36_524 - day / 146_096) / 365;
    let day = day - (365 * year + year / 4 - year / 100);
    let month = (5 * day + 2) / 153;
    let day = day - (153 * month + 2) / 5 + 1;
    let (month, next) = if month < 10 { (month + 3, 0) } else { (month - 9, 1) };
    (cycle * 400 + year + next, month, day)
}

/// `2026-11-24`: the date so many days after 1970-01-01.
pub fn date_text(days: i128) -> String {
    let (year, month, day) = of_days(days);
    format!("{year:04}-{month:02}-{day:02}")
}
