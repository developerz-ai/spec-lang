//! A day of the calendar.

use super::data::{AsData, Data};
use super::{Int, R, Show, stop};

/// The days a literal can write: `0001-01-01` and `9999-12-31`.
pub const FIRST: Int = -719_162;
pub const LAST: Int = 2_932_896;

/// Days since 1970-01-01, in the Gregorian calendar, also before it was in use.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Date(pub Int);

impl Date {
    /// `Date::on(2026, 12, 23)`: the day a calendar calls so.
    pub const fn on(year: Int, month: Int, day: Int) -> Date {
        // Years that begin in March end with the leap day.
        let (year, month) = if month > 2 { (year, month - 3) } else { (year - 1, month + 9) };
        let leap_days = year.div_euclid(4) - year.div_euclid(100) + year.div_euclid(400);
        Date(365 * year + leap_days + (153 * month + 2) / 5 + day - 1 - 719_468)
    }

    /// `day + 3`: the calendar has the day, or the claim is broken.
    pub fn of(days: Int) -> R<Date> {
        if (FIRST..=LAST).contains(&days) {
            Ok(Date(days))
        } else {
            Err(stop("E-CLAIM", "the calendar has no such day"))
        }
    }

    pub fn year(self) -> Int {
        self.civil().0
    }

    pub fn month(self) -> Int {
        self.civil().1
    }

    pub fn day(self) -> Int {
        self.civil().2
    }

    /// 1 for Monday to 7 for Sunday.
    pub fn weekday(self) -> Int {
        // 1970-01-01 was a Thursday.
        (self.0 + 3).rem_euclid(7) + 1
    }

    /// `2026-12-23`, when the calendar has the day.
    pub fn read(text: &str) -> Option<Date> {
        // Four digits for the year: no number here is too large to count with.
        let is_day = text.len() == 10 && text.bytes().all(|b| b.is_ascii_digit() || b == b'-');
        let mut parts = text.split('-').map_while(|n| n.parse().ok()).take_while(|_| is_day);
        let date = Date::on(parts.next()?, parts.next()?, parts.next()?);
        ((FIRST..=LAST).contains(&date.0) && date.text() == text).then_some(date)
    }

    /// `2026-12-23`.
    pub fn text(self) -> String {
        let (year, month, day) = self.civil();
        format!("{year:04}-{month:02}-{day:02}")
    }

    /// Year, month, day.
    fn civil(self) -> (Int, Int, Int) {
        // Years that begin in March end with the leap day; 400 of them have 146,097 days, and one began on 0000-03-01.
        let days = self.0 + 719_468;
        let (era, day) = (days.div_euclid(146_097), days.rem_euclid(146_097));
        let year = (day - day / 1_460 + day / 36_524 - day / 146_096) / 365;
        let day = day - (365 * year + year / 4 - year / 100);
        let month = (5 * day + 2) / 153;
        let (month, day) = (if month < 10 { month + 3 } else { month - 9 }, day - (153 * month + 2) / 5 + 1);
        (era * 400 + year + Int::from(month <= 2), month, day)
    }
}

impl Show for Date {
    fn show(&self) -> String {
        format!("date\"{}\"", self.text())
    }
}

/// `2026-12-23`.
impl AsData for Date {
    fn to_data(&self) -> Data {
        Data::Text(self.text())
    }
    fn from_data(d: &Data) -> Option<Self> {
        if let Data::Text(t) = d { Date::read(t) } else { None }
    }
}
