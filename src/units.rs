// Copyright 2026 WMDE
// SPDX-License-Identifier: MPL-2.0

//! WMDE: human-readable sizes, one format for the whole stack.
//!
//! Sizes count in powers of 1024 and are labelled B, KB, MB, GB, TB (Б, КБ, МБ, ГБ, ТБ in
//! Ukrainian), the way the Windows file manager and task manager show them. The number follows
//! the numeric locale of the process (`LC_ALL`, then `LC_NUMERIC`, then `LANG`), so Ukrainian
//! gets a decimal comma. Bytes are whole, values below 100 get one decimal, larger ones are
//! whole again, and the unit steps up once the ROUNDED value would reach 1000: "1000 KB" and
//! "100.0 MB" never appear.
//!
//! A component that prints sizes calls this module instead of keeping its own formatter.

use icu_decimal::DecimalFormatter;
use icu_decimal::input::Decimal;
use icu_locale_core::Locale;

/// The largest unit, terabytes.
const LAST_UNIT: usize = 4;

thread_local! {
    /// Built once per thread, not per call: the task manager formats hundreds of cells a
    /// second. Thread-local because the formatter holds its data behind an `Rc`.
    static FORMATTER: DecimalFormatter = formatter_for(numeric_locale());
}

/// `bytes` as a size, e.g. "2,5 МБ".
#[must_use]
pub fn size(bytes: u64) -> String {
    let scaled = scale(bytes);
    label(
        scaled.unit,
        FORMATTER.with(|formatter| number(formatter, scaled)),
    )
}

/// A transfer rate, e.g. "2,5 МБ/с". Negative and non-finite rates read as zero.
#[must_use]
pub fn rate(bytes_per_second: f64) -> String {
    let bytes = if bytes_per_second.is_finite() && bytes_per_second > 0.0 {
        bytes_per_second.round() as u64
    } else {
        0
    };
    crate::fl!("size-rate", size = size(bytes))
}

/// A whole number with the locale's digit grouping, e.g. "2 621 440".
#[must_use]
pub fn count(n: u64) -> String {
    FORMATTER.with(|formatter| formatter.format(&Decimal::from(n)).to_string())
}

/// A size reduced to what gets printed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Scaled {
    /// The printed digits: tenths when `tenths` is set, whole units otherwise.
    digits: u64,
    /// 0 for bytes, 1 for KB and so on up to [`LAST_UNIT`].
    unit: usize,
    tenths: bool,
}

fn scale(bytes: u64) -> Scaled {
    if bytes < 1000 {
        return Scaled {
            digits: bytes,
            unit: 0,
            tenths: false,
        };
    }
    let mut value = bytes as f64 / 1024.0;
    let mut unit = 1;
    loop {
        // Rounded exactly the way it will be printed, so the thresholds hold after rounding.
        if value < 99.95 {
            return Scaled {
                digits: (value * 10.0).round() as u64,
                unit,
                tenths: true,
            };
        }
        let whole = value.round();
        if whole < 1000.0 || unit == LAST_UNIT {
            return Scaled {
                digits: whole as u64,
                unit,
                tenths: false,
            };
        }
        value /= 1024.0;
        unit += 1;
    }
}

fn number(formatter: &DecimalFormatter, scaled: Scaled) -> String {
    let mut value = Decimal::from(scaled.digits);
    if scaled.tenths {
        value.multiply_pow10(-1);
    }
    formatter.format(&value).to_string()
}

fn label(unit: usize, value: String) -> String {
    match unit {
        0 => crate::fl!("size-b", value = value),
        1 => crate::fl!("size-kb", value = value),
        2 => crate::fl!("size-mb", value = value),
        3 => crate::fl!("size-gb", value = value),
        _ => crate::fl!("size-tb", value = value),
    }
}

/// The numeric locale of the process; C, POSIX and anything unparsable fall back to English.
fn numeric_locale() -> Locale {
    ["LC_ALL", "LC_NUMERIC", "LANG"]
        .iter()
        .filter_map(|key| std::env::var(key).ok())
        .find(|value| !value.is_empty())
        .as_deref()
        .and_then(parse_posix_locale)
        .unwrap_or(icu_locale_core::locale!("en"))
}

/// `uk_UA.UTF-8` or `uk_UA@euro` as an ICU locale.
fn parse_posix_locale(value: &str) -> Option<Locale> {
    let name = value.split(['.', '@']).next()?;
    if name.is_empty() || name == "C" || name == "POSIX" {
        return None;
    }
    name.replacen('_', "-", 1).parse().ok()
}

fn formatter_for(locale: Locale) -> DecimalFormatter {
    DecimalFormatter::try_new((&locale).into(), Default::default())
        .or_else(|_| DecimalFormatter::try_new(Default::default(), Default::default()))
        .expect("the compiled ICU data carries the root decimal formatter")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn printed(bytes: u64, locale: &str) -> (String, usize) {
        let formatter =
            formatter_for(parse_posix_locale(locale).unwrap_or(icu_locale_core::locale!("en")));
        let scaled = scale(bytes);
        (number(&formatter, scaled), scaled.unit)
    }

    #[test]
    fn bytes_stay_whole() {
        assert_eq!(printed(0, "uk_UA.UTF-8"), ("0".into(), 0));
        assert_eq!(printed(999, "uk_UA.UTF-8"), ("999".into(), 0));
    }

    #[test]
    fn a_thousand_bytes_is_already_a_kilobyte() {
        // 1000 / 1024 rounds to 1.0, so "1000 B" never shows.
        assert_eq!(printed(1000, "en_US.UTF-8"), ("1.0".into(), 1));
        assert_eq!(printed(1024, "en_US.UTF-8"), ("1.0".into(), 1));
    }

    #[test]
    fn the_decimal_separator_follows_the_locale() {
        assert_eq!(printed(2_621_440, "uk_UA.UTF-8"), ("2,5".into(), 2));
        assert_eq!(printed(2_621_440, "en_US.UTF-8"), ("2.5".into(), 2));
        assert_eq!(printed(2_621_440, "C"), ("2.5".into(), 2));
    }

    #[test]
    fn one_decimal_below_a_hundred_whole_above() {
        // 99.94 KB keeps its decimal, 99.95 KB rounds to a whole 100.
        assert_eq!(printed(102_339, "en_US.UTF-8"), ("99.9".into(), 1));
        assert_eq!(printed(102_349, "en_US.UTF-8"), ("100".into(), 1));
        assert_eq!(printed(250_000_000, "en_US.UTF-8"), ("238".into(), 2));
    }

    #[test]
    fn the_unit_steps_up_after_rounding() {
        // 999.5 KB would print as "1000 KB": it becomes 1.0 MB instead.
        assert_eq!(printed(1_023_488, "en_US.UTF-8"), ("1.0".into(), 2));
        assert_eq!(printed(1_022_976, "en_US.UTF-8"), ("999".into(), 1));
    }

    #[test]
    fn memory_and_disks_read_like_windows() {
        assert_eq!(printed(16 << 30, "uk_UA.UTF-8"), ("16,0".into(), 3));
        // A "1 TB" SSD.
        assert_eq!(printed(1_000_204_886_016, "uk_UA.UTF-8"), ("932".into(), 3));
    }

    #[test]
    fn terabytes_are_the_ceiling() {
        assert_eq!(printed(u64::MAX, "en_US.UTF-8").1, LAST_UNIT);
    }

    #[test]
    fn posix_locale_names() {
        assert_eq!(
            parse_posix_locale("uk_UA@euro"),
            Some("uk-UA".parse().unwrap())
        );
        assert_eq!(parse_posix_locale("POSIX"), None);
        assert_eq!(parse_posix_locale(""), None);
    }
}
