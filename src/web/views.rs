//! View helpers for templates: time zone, dates, ratings.

use std::sync::OnceLock;

use chrono::{NaiveDate, TimeZone};

static TZ: OnceLock<chrono_tz::Tz> = OnceLock::new();

pub fn set_timezone(tz: chrono_tz::Tz) {
    let _ = TZ.set(tz);
}

pub fn tz() -> chrono_tz::Tz {
    *TZ.get().unwrap_or(&chrono_tz::Europe::Berlin)
}

/// Today in the configured time zone.
pub fn today() -> NaiveDate {
    tz().from_utc_datetime(&chrono::Utc::now().naive_utc())
        .date_naive()
}

/// "★★★★☆" for a rating, empty without one.
pub fn stars(r: impl std::borrow::Borrow<Option<i64>>) -> String {
    match r.borrow() {
        Some(n @ 1..=5) => {
            let n = *n as usize;
            format!("{}{}", "★".repeat(n), "☆".repeat(5 - n))
        }
        _ => String::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn star_strings() {
        assert_eq!(stars(Some(4)), "★★★★☆");
        assert_eq!(stars(None), "");
        assert_eq!(stars(Some(9)), "");
    }
}
