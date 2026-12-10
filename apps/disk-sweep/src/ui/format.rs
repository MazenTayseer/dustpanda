//! Turning numbers into friendly text.

const UNITS: [&str; 6] = ["B", "KB", "MB", "GB", "TB", "PB"];

/// 1536 -> "1.5 KB". Uses 1000-based units, like Finder does.
pub fn bytes(bytes: u64) -> String {
    let (value, unit) = split_bytes(bytes);
    format!("{value} {unit}")
}

/// The number and the unit separately, for showing them in different sizes.
pub fn split_bytes(bytes: u64) -> (String, &'static str) {
    let mut value = bytes as f64;
    let mut unit = 0;
    while value >= 1000.0 && unit < UNITS.len() - 1 {
        value /= 1000.0;
        unit += 1;
    }
    let digits = if unit == 0 || value >= 99.95 { 0 } else { 1 };
    (format!("{value:.digits$}"), UNITS[unit])
}

/// 1234567 -> "1,234,567"
pub fn count(count: u64) -> String {
    let digits = count.to_string();
    let mut out = String::with_capacity(digits.len() + digits.len() / 3);
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    out
}

/// 0.4 -> "0.4%", 12.345 -> "12.3%", 0.001 -> "<0.1%"
pub fn percent(percent: f64) -> String {
    if percent > 0.0 && percent < 0.1 {
        return "<0.1%".into();
    }
    format!("{percent:.1}%")
}

/// plural(1, "folder") -> "1 folder", plural(3, "folder") -> "3 folders"
pub fn plural(n: u64, word: &str) -> String {
    format!("{} {word}{}", count(n), if n == 1 { "" } else { "s" })
}

/// How long ago something happened, from its age in seconds: "today", "3 days ago", ...
pub fn ago(seconds: u64) -> String {
    let days = seconds / 86_400;
    match days {
        0 => "today".into(),
        1 => "yesterday".into(),
        2..=13 => format!("{days} days ago"),
        14..=59 => format!("{} weeks ago", days / 7),
        60..=729 => format!("{} months ago", days / 30),
        _ => format!("{} years ago", days / 365),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ages_read_naturally() {
        assert_eq!(ago(3_600), "today");
        assert_eq!(ago(86_400 + 5), "yesterday");
        assert_eq!(ago(3 * 86_400), "3 days ago");
        assert_eq!(ago(20 * 86_400), "2 weeks ago");
        assert_eq!(ago(90 * 86_400), "3 months ago");
        assert_eq!(ago(800 * 86_400), "2 years ago");
    }

    #[test]
    fn bytes_use_finder_style_units() {
        assert_eq!(bytes(0), "0 B");
        assert_eq!(bytes(999), "999 B");
        assert_eq!(bytes(1536), "1.5 KB");
        assert_eq!(bytes(38_200_000_000), "38.2 GB");
        assert_eq!(bytes(228_300_000_000), "228 GB");
        assert_eq!(bytes(2_000_000_000_000), "2.0 TB");
    }

    #[test]
    fn values_that_round_up_to_100_drop_the_decimal() {
        assert_eq!(bytes(99_960_000), "100 MB");
    }

    #[test]
    fn counts_get_thousands_separators() {
        assert_eq!(count(7), "7");
        assert_eq!(count(1000), "1,000");
        assert_eq!(count(1_234_567), "1,234,567");
    }

    #[test]
    fn tiny_percentages_are_not_shown_as_zero() {
        assert_eq!(percent(0.0), "0.0%");
        assert_eq!(percent(0.001), "<0.1%");
        assert_eq!(percent(12.345), "12.3%");
    }

    #[test]
    fn plural_matches_the_count() {
        assert_eq!(plural(1, "folder"), "1 folder");
        assert_eq!(plural(1200, "file"), "1,200 files");
    }
}
