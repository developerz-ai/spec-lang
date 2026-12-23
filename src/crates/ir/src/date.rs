//! A day of the calendar. It has no time and no zone: what day it is somewhere is a question to the outside.

use std::fmt;

/// A day of the Gregorian calendar, which counts back to days before it was in use too. Those that `date"2026-12-23"` can
/// write, 0001-01-01 to 9999-12-31, and no other, so every date reads back. In days from 1970-01-01.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Date(i32);

/// From 0000-03-01 to 1970-01-01.
const TO_1970: i32 = 719_468;
/// Days in 400 years, after which the calendar repeats.
const ERA: i32 = 146_097;

impl Date {
    pub const FIRST: Date = Date(-719_162);
    pub const LAST: Date = Date(2_932_896);

    pub fn days(self) -> i128 {
        i128::from(self.0)
    }

    /// `None` for a day before the first or behind the last.
    pub fn from_days(days: i128) -> Option<Date> {
        let day = i32::try_from(days).ok().map(Date)?;
        (Date::FIRST..=Date::LAST).contains(&day).then_some(day)
    }

    /// `None` for a day the calendar does not have.
    pub fn of(year: i32, month: i32, day: i32) -> Option<Date> {
        if !(1..=9999).contains(&year) || !(1..=12).contains(&month) || !(1..=length(year, month)).contains(&day) {
            return None;
        }
        // Years that begin in March end with the day that not every year has.
        let (year, month) = if month > 2 { (year, month - 3) } else { (year - 1, month + 9) };
        let (era, year) = (year / 400, year % 400);
        let days = 365 * year + year / 4 - year / 100 + (153 * month + 2) / 5 + day - 1;
        Some(Date(era * ERA + days - TO_1970))
    }

    /// 1 for Monday to 7 for Sunday.
    pub fn weekday(self) -> i32 {
        // 1970-01-01 was a Thursday.
        (self.0 + 3).rem_euclid(7) + 1
    }

    /// The day `text` names, `2026-12-23`, or why there is none.
    pub fn read(text: &str) -> Result<Date, String> {
        let form =
            || "a date is four digits of the year, two of the month and two of the day: `2026-12-23`".to_string();
        let digits = |part: &str, n: usize| {
            let all = part.len() == n && part.bytes().all(|b| b.is_ascii_digit());
            all.then(|| part.parse::<i32>().ok()).flatten().ok_or_else(form)
        };
        let [year, month, day] = text.split('-').collect::<Vec<_>>()[..] else { return Err(form()) };
        let (year, month, day) = (digits(year, 4)?, digits(month, 2)?, digits(day, 2)?);
        if year == 0 {
            return Err("the calendar has no year 0: its first day is `0001-01-01`".into());
        }
        if !(1..=12).contains(&month) {
            return Err(format!("a year has the months 01 to 12, not {month:02}"));
        }
        Date::of(year, month, day).ok_or_else(|| {
            let length = length(year, month);
            format!("the month {year:04}-{month:02} has the days 01 to {length}, not {day:02}")
        })
    }

    /// Year, month and day.
    pub fn parts(self) -> (i32, i32, i32) {
        // Not negative, since no date is before the year 1.
        let days = self.0 + TO_1970;
        let (era, day) = (days / ERA, days % ERA);
        let year = (day - day / 1460 + day / 36_524 - day / 146_096) / 365;
        let day = day - (365 * year + year / 4 - year / 100);
        let month = (5 * day + 2) / 153;
        let day = day - (153 * month + 2) / 5 + 1;
        let year = year + era * 400;
        if month < 10 { (year, month + 3, day) } else { (year + 1, month - 9, day) }
    }
}

fn length(year: i32, month: i32) -> i32 {
    match month {
        2 if year % 4 == 0 && (year % 100 != 0 || year % 400 == 0) => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}

/// `2026-12-23`, which [`Date::read`] takes.
impl fmt::Display for Date {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let (year, month, day) = self.parts();
        write!(f, "{year:04}-{month:02}-{day:02}")
    }
}

#[cfg(test)]
mod tests {
    use super::Date;

    #[test]
    fn every_day_is_the_one_after_the_day_before() {
        let (mut year, mut month, mut day) = (1, 1, 1);
        for n in Date::FIRST.days()..=Date::LAST.days() {
            let date = Date::from_days(n).unwrap();
            assert_eq!((date.parts(), Date::of(year, month, day)), ((year, month, day), Some(date)));
            day += 1;
            if Date::of(year, month, day).is_none() {
                (month, day) = (month + 1, 1);
            }
            if month > 12 {
                (year, month) = (year + 1, 1);
            }
        }
        assert_eq!((year, month, day), (10_000, 1, 1));
        assert_eq!((Date::from_days(Date::FIRST.days() - 1), Date::from_days(Date::LAST.days() + 1)), (None, None));
    }

    #[test]
    fn what_is_no_date_says_why() {
        for (text, why) in [
            ("2026-02-29", "the month 2026-02 has the days 01 to 28, not 29"),
            ("1900-02-29", "the month 1900-02 has the days 01 to 28, not 29"),
            ("2024-02-30", "the month 2024-02 has the days 01 to 29, not 30"),
            ("2026-04-31", "the month 2026-04 has the days 01 to 30, not 31"),
            ("2026-01-00", "the month 2026-01 has the days 01 to 31, not 00"),
            ("2026-13-01", "a year has the months 01 to 12, not 13"),
            ("0000-01-01", "the calendar has no year 0"),
        ] {
            assert!(Date::read(text).unwrap_err().starts_with(why), "{text}: {:?}", Date::read(text));
        }
        for text in ["", "2026", "2026-1-01", "26-01-01", "2026-01-01T00:00", "2026/01/01", "+026-01-01", " 2026-01-01"]
        {
            assert!(Date::read(text).unwrap_err().starts_with("a date is four digits"), "{text}");
        }
        assert_eq!(Date::read("2024-02-29").unwrap().to_string(), "2024-02-29");
    }
}
