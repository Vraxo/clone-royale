//! JavaScript number semantics the simulation depends on.
//!
//! The TypeScript core uses `Math.hypot`, `Math.round` and `>>> 0`. Their
//! results differ in the last bit (or in tie-breaking) from the nearest Rust
//! standard-library calls, which is enough to desynchronise a deterministic
//! replay. These helpers reproduce the JavaScript behaviour exactly.

/// `Math.hypot(x, y)` as implemented by V8: scale by the larger magnitude,
/// then Kahan-sum the squares. Bit-identical to Node and Chrome.
#[must_use]
pub fn hypot(x: f64, y: f64) -> f64 {
    if x.is_infinite() || y.is_infinite() {
        return f64::INFINITY;
    }
    if x.is_nan() || y.is_nan() {
        return f64::NAN;
    }
    let values = [x.abs(), y.abs()];
    let max = if values[1] > values[0] {
        values[1]
    } else {
        values[0]
    };
    if max == 0.0 {
        return 0.0;
    }

    let mut sum = 0.0_f64;
    let mut compensation = 0.0_f64;
    for value in values {
        let n = value / max;
        let summand = n * n - compensation;
        let preliminary = sum + summand;
        compensation = (preliminary - sum) - summand;
        sum = preliminary;
    }
    sum.sqrt() * max
}

/// `Math.round(value)`: nearest integer, ties toward positive infinity.
#[must_use]
pub fn round(value: f64) -> f64 {
    let floor = value.floor();
    if value - floor >= 0.5 {
        floor + 1.0
    } else {
        floor
    }
}

/// The `ToUint32` conversion (`value >>> 0`).
#[must_use]
pub fn to_uint32(value: f64) -> u32 {
    if !value.is_finite() {
        return 0;
    }
    // Truncate toward zero, then wrap modulo 2^32.
    value.trunc().rem_euclid(4_294_967_296.0) as u32
}

/// `String(value)`: how JavaScript writes a number, used where the original
/// builds text from numbers. Shortest digits that read back as the same value;
/// exponent form from 1e21 upward and below 1e-6.
#[must_use]
pub fn number_to_string(value: f64) -> String {
    if value.is_nan() {
        return "NaN".to_string();
    }
    if value.is_infinite() {
        return if value > 0.0 {
            "Infinity".to_string()
        } else {
            "-Infinity".to_string()
        };
    }
    if value == 0.0 {
        return "0".to_string();
    }
    let magnitude = value.abs();
    if (1e-6..1e21).contains(&magnitude) {
        return format!("{value}");
    }
    // Rust writes `1.5e-7` and `1e21`; JavaScript writes `1.5e-7` and `1e+21`.
    let text = format!("{value:e}");
    match text.split_once('e') {
        Some((mantissa, exponent)) if !exponent.starts_with('-') => {
            format!("{mantissa}e+{exponent}")
        }
        _ => text,
    }
}

/// `value.toFixed(digits)`: rounds the exact decimal value, a tie going away
/// from zero (Rust's own formatting sends ties to the even digit).
#[must_use]
pub fn to_fixed(value: f64, digits: usize) -> String {
    if !value.is_finite() {
        return number_to_string(value);
    }
    if value.abs() >= 1e21 {
        return number_to_string(value);
    }
    // The exact expansion, cut (not rounded) one digit past the wanted precision.
    let exact = format!("{:.*}", digits + 340, value.abs());
    let (whole, fraction) = exact.split_once('.').unwrap_or((exact.as_str(), ""));
    let mut kept: Vec<u8> = whole
        .bytes()
        .chain(fraction.bytes().take(digits))
        .map(|byte| byte - b'0')
        .collect();
    let round_up = fraction
        .as_bytes()
        .get(digits)
        .is_some_and(|next| *next >= b'5');
    if round_up {
        let mut position = kept.len();
        loop {
            if position == 0 {
                kept.insert(0, 1);
                break;
            }
            position -= 1;
            if kept[position] == 9 {
                kept[position] = 0;
            } else {
                kept[position] += 1;
                break;
            }
        }
    }
    let whole_len = kept.len() - digits;
    let mut text: String = kept[..whole_len]
        .iter()
        .map(|digit| char::from(b'0' + digit))
        .collect();
    if digits > 0 {
        text.push('.');
        text.extend(
            kept[whole_len..]
                .iter()
                .map(|digit| char::from(b'0' + digit)),
        );
    }
    // The sign stays even when everything rounds away: `(-0.04).toFixed(1)` is "-0.0".
    if value < 0.0 {
        text.insert(0, '-');
    }
    text
}

#[cfg(test)]
mod tests {
    use super::{hypot, round, to_uint32};

    #[test]
    fn hypot_matches_exact_triples() {
        assert_eq!(hypot(3.0, 4.0), 5.0);
        assert_eq!(hypot(-5.0, 12.0), 13.0);
        assert_eq!(hypot(0.0, 0.0), 0.0);
        assert_eq!(hypot(0.0, -7.5), 7.5);
    }

    #[test]
    fn round_breaks_ties_upward() {
        assert_eq!(round(2.5), 3.0);
        assert_eq!(round(-2.5), -2.0);
        assert_eq!(round(36.96), 37.0);
        assert_eq!(round(0.499_999_999_999_999_94), 0.0);
    }

    #[test]
    fn to_uint32_wraps_like_javascript() {
        assert_eq!(to_uint32(0.0), 0);
        assert_eq!(to_uint32(4_294_967_296.0), 0);
        assert_eq!(to_uint32(4_294_967_297.0), 1);
        assert_eq!(to_uint32(-1.0), 4_294_967_295);
        assert_eq!(to_uint32(20_261_115.9), 20_261_115);
    }
}
