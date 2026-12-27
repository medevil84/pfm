//! Bounds on client-supplied dates and periods.
//!
//! Several computations walk a period day by day (or cycle by cycle): without
//! bounds a single request spanning millennia would exhaust CPU and memory.

use chrono::{Datelike, NaiveDate};

/// First and last calendar year accepted for any date sent by a client.
pub const MIN_YEAR: i32 = 1900;
pub const MAX_YEAR: i32 = 2200;

/// Longest period, in days, a day-by-day computation accepts (about 100 years).
pub const MAX_PERIOD_DAYS: i64 = 36_600;

/// Whether `date` falls in the supported years.
pub fn is_supported_date(date: NaiveDate) -> bool {
    (MIN_YEAR..=MAX_YEAR).contains(&date.year())
}

/// Whether `[from, to]` is longer than [`MAX_PERIOD_DAYS`].
pub fn is_period_too_long(from: NaiveDate, to: NaiveDate) -> bool {
    (to - from).num_days() > MAX_PERIOD_DAYS
}
