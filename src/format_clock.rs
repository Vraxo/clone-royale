/// Formats whole seconds as mm:ss, clamping negative and fractional input.
#[must_use]
pub fn format_clock(seconds: f64) -> String {
    let safe = if seconds.is_finite() {
        seconds.floor().max(0.0) as u64
    } else {
        0
    };
    format!("{:02}:{:02}", safe / 60, safe % 60)
}

#[cfg(test)]
mod tests {
    use super::format_clock;

    #[test]
    fn formats_minutes_and_seconds() {
        assert_eq!(format_clock(0.0), "00:00");
        assert_eq!(format_clock(59.9), "00:59");
        assert_eq!(format_clock(60.0), "01:00");
        assert_eq!(format_clock(185.0), "03:05");
        assert_eq!(format_clock(-4.0), "00:00");
    }
}
