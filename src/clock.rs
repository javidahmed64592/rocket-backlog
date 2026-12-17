//! Dates and times, always in UTC.

use rocket::time::{Date, Month, OffsetDateTime};

use crate::error::{ApiError, ApiResult};

/// Returns the time now, such as `2026-12-17T09:30:00Z`.
pub fn now() -> String {
    let now = OffsetDateTime::now_utc();
    format!(
        "{}T{:02}:{:02}:{:02}Z",
        format_date(now.date()),
        now.hour(),
        now.minute(),
        now.second()
    )
}

/// Returns today's date, such as `2026-12-17`.
pub fn today() -> String {
    format_date(OffsetDateTime::now_utc().date())
}

/// Returns the date a number of days ago.
pub fn days_ago(days: i64) -> String {
    format_date((OffsetDateTime::now_utc() - rocket::time::Duration::days(days)).date())
}

/// Writes a date as `2026-12-17`.
fn format_date(date: Date) -> String {
    format!(
        "{:04}-{:02}-{:02}",
        date.year(),
        u8::from(date.month()),
        date.day()
    )
}

/// Checks that a text is a real date, written as `2026-12-17`.
pub fn check_date(text: &str) -> ApiResult<String> {
    let text = text.trim();
    parse_date(text)
        .filter(|date| format_date(*date) == text)
        .map(format_date)
        .ok_or_else(|| ApiError::invalid(format!("'{text}' isn't a date such as 2026-12-17")))
}

/// Reads a date's three numbers.
fn parse_date(text: &str) -> Option<Date> {
    let mut parts = text.splitn(3, '-');
    let year = parts.next()?.parse().ok()?;
    let month = Month::try_from(parts.next()?.parse::<u8>().ok()?).ok()?;
    Date::from_calendar_date(year, month, parts.next()?.parse().ok()?).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Only real dates in the one format are allowed.
    #[test]
    fn dates_are_checked() {
        assert_eq!(check_date("2028-02-29").unwrap(), "2028-02-29");
        for text in [
            "2026-02-29",
            "2026-2-1",
            "17/12/2026",
            "",
            "2026-12-17T09:30",
        ] {
            assert!(check_date(text).is_err(), "{text}");
        }
        assert_eq!(check_date(&today()).unwrap(), today());
    }
}
