//! `Date.now()` and `performance.now()`.

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::time::{Instant, SystemTime, UNIX_EPOCH};

/// The two clocks a browser offers, both in milliseconds.
pub trait Clock: Send + Sync {
    /// `Date.now()`: milliseconds since the Unix epoch.
    fn date_now(&self) -> f64;
    /// `performance.now()`: milliseconds since the program started.
    fn performance_now(&self) -> f64;
}

/// The real clocks.
#[derive(Debug)]
pub struct SystemClock {
    started: Instant,
}

impl SystemClock {
    #[must_use]
    pub fn new() -> SystemClock {
        SystemClock {
            started: Instant::now(),
        }
    }
}

impl Default for SystemClock {
    fn default() -> SystemClock {
        SystemClock::new()
    }
}

impl Clock for SystemClock {
    fn date_now(&self) -> f64 {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0.0, |elapsed| elapsed.as_millis() as f64)
    }

    fn performance_now(&self) -> f64 {
        self.started.elapsed().as_secs_f64() * 1000.0
    }
}

/// Clocks that only move when told to. Clones share the same time.
#[derive(Clone, Debug, Default)]
pub struct ManualClock {
    date: Arc<AtomicU64>,
    performance: Arc<AtomicU64>,
}

impl ManualClock {
    #[must_use]
    pub fn new(date_now: f64, performance_now: f64) -> ManualClock {
        let clock = ManualClock::default();
        clock.set_date_now(date_now);
        clock.set_performance_now(performance_now);
        clock
    }

    pub fn set_date_now(&self, value: f64) {
        self.date.store(value.to_bits(), Ordering::Relaxed);
    }

    pub fn set_performance_now(&self, value: f64) {
        self.performance.store(value.to_bits(), Ordering::Relaxed);
    }
}

impl Clock for ManualClock {
    fn date_now(&self) -> f64 {
        f64::from_bits(self.date.load(Ordering::Relaxed))
    }

    fn performance_now(&self) -> f64 {
        f64::from_bits(self.performance.load(Ordering::Relaxed))
    }
}

/// `new Date(milliseconds).toLocaleString()` in the `en-US` form, for example
/// `1/31/2027, 9:05:07 PM`.
///
/// A browser prints the reader's local time. The standard library does not
/// know the local time zone, so this prints UTC.
#[must_use]
pub fn to_locale_string(milliseconds: f64) -> String {
    if !milliseconds.is_finite() {
        return "Invalid Date".to_string();
    }
    let total_seconds = (milliseconds / 1000.0).floor() as i64;
    let days = total_seconds.div_euclid(86_400);
    let second_of_day = total_seconds.rem_euclid(86_400);

    // Days since 1970-01-01 to a calendar date (Howard Hinnant's algorithm).
    let shifted = days + 719_468;
    let era = shifted.div_euclid(146_097);
    let day_of_era = shifted.rem_euclid(146_097);
    let year_of_era =
        (day_of_era - day_of_era / 1460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let month_index = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * month_index + 2) / 5 + 1;
    let month = if month_index < 10 {
        month_index + 3
    } else {
        month_index - 9
    };
    let year = year_of_era + era * 400 + i64::from(month <= 2);

    let (hour, minute, second) = (
        second_of_day / 3600,
        second_of_day % 3600 / 60,
        second_of_day % 60,
    );
    let (hour12, half) = match hour {
        0 => (12, "AM"),
        1..=11 => (hour, "AM"),
        12 => (12, "PM"),
        _ => (hour - 12, "PM"),
    };
    format!("{month}/{day}/{year}, {hour12}:{minute:02}:{second:02} {half}")
}

#[cfg(test)]
mod tests {
    use super::to_locale_string;

    #[test]
    fn prints_dates_the_way_en_us_does() {
        assert_eq!(to_locale_string(0.0), "1/1/1970, 12:00:00 AM");
        // 2027-01-31T21:05:07Z
        assert_eq!(
            to_locale_string(1_801_429_507_000.0),
            "1/31/2027, 9:05:07 PM"
        );
        // 2024-02-29T12:00:00Z, a leap day at noon
        assert_eq!(
            to_locale_string(1_709_208_000_000.0),
            "2/29/2024, 12:00:00 PM"
        );
        assert_eq!(to_locale_string(f64::NAN), "Invalid Date");
    }
}
