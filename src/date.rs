//! Calendar dates without a clock. The caller supplies "today".

use std::fmt;

/// A day in the proleptic Gregorian calendar, held as days since 1970-01-01.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Date {
    days: i64,
}

fn is_leap(year: i64) -> bool {
    (year % 4 == 0 && year % 100 != 0) || year % 400 == 0
}

fn days_in_month(year: i64, month: u32) -> u32 {
    match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if is_leap(year) => 29,
        2 => 28,
        _ => 0,
    }
}

impl Date {
    /// Returns `None` unless the three numbers name a real day.
    pub fn from_ymd(year: i64, month: u32, day: u32) -> Option<Self> {
        if !(1..=12).contains(&month) || day == 0 || day > days_in_month(year, month) {
            return None;
        }
        // Days-from-civil, after Howard Hinnant's public-domain algorithm.
        let y = if month <= 2 { year - 1 } else { year };
        let era = y.div_euclid(400);
        let year_of_era = y.rem_euclid(400);
        let shifted_month = i64::from((month + 9) % 12);
        let day_of_year = (153 * shifted_month + 2) / 5 + i64::from(day) - 1;
        let day_of_era = year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year;
        Some(Self {
            days: era * 146_097 + day_of_era - 719_468,
        })
    }

    /// Parses exactly `YYYY-MM-DD`. Anything else, or a day that does not
    /// exist, is `None`.
    pub fn parse(text: &str) -> Option<Self> {
        let bytes = text.as_bytes();
        if bytes.len() != 10 || bytes[4] != b'-' || bytes[7] != b'-' {
            return None;
        }
        let digits = |range: std::ops::Range<usize>| -> Option<u32> {
            let part = &text[range];
            if part.bytes().all(|b| b.is_ascii_digit()) {
                part.parse().ok()
            } else {
                None
            }
        };
        Self::from_ymd(i64::from(digits(0..4)?), digits(5..7)?, digits(8..10)?)
    }

    /// The UTC date of a Unix timestamp.
    pub fn from_unix_seconds(seconds: u64) -> Self {
        Self {
            days: i64::try_from(seconds / 86_400).unwrap_or(i64::MAX),
        }
    }

    /// Whole days from `earlier` to `self`. Negative when `self` is earlier.
    pub fn days_since(self, earlier: Self) -> i64 {
        self.days - earlier.days
    }

    /// Year, month, day.
    pub fn ymd(self) -> (i64, u32, u32) {
        let z = self.days + 719_468;
        let era = z.div_euclid(146_097);
        let day_of_era = z.rem_euclid(146_097);
        let year_of_era =
            (day_of_era - day_of_era / 1_460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
        let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
        let shifted_month = (5 * day_of_year + 2) / 153;
        let day = day_of_year - (153 * shifted_month + 2) / 5 + 1;
        let month = if shifted_month < 10 {
            shifted_month + 3
        } else {
            shifted_month - 9
        };
        let year = year_of_era + era * 400 + i64::from(month <= 2);
        (year, month as u32, day as u32)
    }
}

impl fmt::Display for Date {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let (year, month, day) = self.ymd();
        write!(f, "{year:04}-{month:02}-{day:02}")
    }
}

/// A moment in UTC, to the second.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Timestamp {
    pub date: Date,
    seconds_of_day: u64,
}

impl Timestamp {
    pub fn from_unix_seconds(seconds: u64) -> Self {
        Self {
            date: Date::from_unix_seconds(seconds),
            seconds_of_day: seconds % 86_400,
        }
    }

    fn hms(self) -> (u64, u64, u64) {
        (
            self.seconds_of_day / 3_600,
            self.seconds_of_day / 60 % 60,
            self.seconds_of_day % 60,
        )
    }

    /// `2026-12-31T19:02:11Z`
    pub fn iso(self) -> String {
        let (hour, minute, second) = self.hms();
        format!("{}T{hour:02}:{minute:02}:{second:02}Z", self.date)
    }

    /// `20261231T190211Z`, for file names.
    pub fn compact(self) -> String {
        let (year, month, day) = self.date.ymd();
        let (hour, minute, second) = self.hms();
        format!("{year:04}{month:02}{day:02}T{hour:02}{minute:02}{second:02}Z")
    }
}

#[cfg(test)]
mod tests {
    use super::{Date, Timestamp};

    #[test]
    fn formats_a_timestamp_two_ways() {
        // 2026-12-31 19:02:11 UTC
        let stamp = Timestamp::from_unix_seconds(1_798_675_200 + 19 * 3_600 + 2 * 60 + 11);
        assert_eq!(stamp.iso(), "2026-12-31T19:02:11Z");
        assert_eq!(stamp.compact(), "20261231T190211Z");
    }

    #[test]
    fn parses_and_prints_a_real_date() {
        let date = Date::parse("2026-12-31").unwrap();
        assert_eq!(date.to_string(), "2026-12-31");
        assert_eq!(date.ymd(), (2026, 12, 31));
    }

    #[test]
    fn rejects_days_that_do_not_exist() {
        assert!(Date::parse("2026-02-30").is_none());
        assert!(Date::parse("2026-13-01").is_none());
        assert!(Date::parse("2025-02-29").is_none());
        assert!(Date::parse("2024-02-29").is_some());
    }

    #[test]
    fn rejects_other_shapes() {
        for text in [
            "2026-1-5",
            "12/31/2026",
            "2026-12-31T00:00",
            "+026-12-31",
            "",
        ] {
            assert!(Date::parse(text).is_none(), "{text}");
        }
    }

    #[test]
    fn counts_days_between_dates() {
        let a = Date::parse("2026-12-31").unwrap();
        let b = Date::parse("2026-01-01").unwrap();
        assert_eq!(a.days_since(b), 364);
        assert_eq!(Date::parse("1970-01-01").unwrap().days_since(a), -20_818);
    }

    #[test]
    fn converts_unix_seconds_to_a_utc_date() {
        assert_eq!(Date::from_unix_seconds(0).to_string(), "1970-01-01");
        assert_eq!(
            Date::from_unix_seconds(1_798_675_200).to_string(),
            "2026-12-31"
        );
    }
}
