//! A day of the calendar.

use super::{Int, Show};

/// Days since 1970-01-01, in the Gregorian calendar, also before it was in use.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Date(pub Int);

impl Date {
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
        let (year, month, day) = self.civil();
        format!("date\"{year:04}-{month:02}-{day:02}\"")
    }
}
