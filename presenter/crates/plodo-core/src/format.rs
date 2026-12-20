//! Count formatting (plan B3, the evident intent of SmileyCounter.vue:80-86, with the boundary rule T02b).
//!
//! * `< 1 000`: plain integer.
//! * thousands with two decimals, `1.23K`, while the ROUNDED value is below `10.00K`.
//! * thousands with one decimal, `12.3K`, while the rounded value is below `1000.0K`.
//! * otherwise: millions with two decimals, `1.23M`. M is the top unit: `1000.00M` and above stay in M.
//!
//! The tier is chosen by the rounded value, so the number part never has more digits than its tier
//! allows: `9999` gives `10.0K` (not `10.00K`) and `999 999` gives `1.00M` (not `1000.0K`).
//! Rounding is half up on the exact integer value (no floating point), so the output is stable.
//! JS `toFixed` rounds the binary value, so a tie such as 1005 printed "1.00K" in the old app
//! (SmileyCounter.vue:81) and prints "1.01K" here, on purpose.

/// Formats a vote count for a stat card.
pub fn format_count(count: u64) -> String {
    if count < 1_000 {
        return count.to_string();
    }
    let n = u128::from(count);
    let hundredths_k = (n + 5) / 10;
    if hundredths_k < 1_000 {
        return format!("{}.{:02}K", hundredths_k / 100, hundredths_k % 100);
    }
    let tenths_k = (n + 50) / 100;
    if tenths_k < 10_000 {
        return format!("{}.{}K", tenths_k / 10, tenths_k % 10);
    }
    let hundredths_m = (n + 5_000) / 10_000;
    format!("{}.{:02}M", hundredths_m / 100, hundredths_m % 100)
}

#[cfg(test)]
mod tests {
    use super::format_count;

    #[test]
    fn b3_count_format_goldens() {
        // Plan B3 (line 473); the old thresholds were unreachable (SmileyCounter.vue:80-86).
        for (n, s) in [
            (0, "0"),
            (999, "999"),
            (1_000, "1.00K"),
            (1_005, "1.01K"),
            (1_234, "1.23K"),
            (1_235, "1.24K"),
            (9_994, "9.99K"),
            (9_995, "10.0K"),
            (9_999, "10.0K"),
            (10_000, "10.0K"),
            (12_345, "12.3K"),
            (99_949, "99.9K"),
            (99_950, "100.0K"),
            (999_949, "999.9K"),
            (999_950, "1.00M"),
            (999_999, "1.00M"),
            (1_000_000, "1.00M"),
            (1_234_567, "1.23M"),
            (12_345_678, "12.35M"),
            (999_999_999, "1000.00M"),
            (1_234_567_890, "1234.57M"),
        ] {
            assert_eq!(format_count(n), s, "{n}");
        }
        // Must not panic or overflow.
        assert!(format_count(u64::MAX).ends_with('M'));
    }
}
