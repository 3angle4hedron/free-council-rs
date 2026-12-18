//! UTC date and timestamp formatting without an external time crate.

use std::time::{SystemTime, UNIX_EPOCH};

/// Seconds since the Unix epoch, or 0 if the clock is before it.
pub fn now_unix() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

/// Civil date (year, month, day) for a count of days since 1970-01-01.
/// Howard Hinnant's `civil_from_days` algorithm.
fn civil_from_days(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (if m <= 2 { y + 1 } else { y }, m, d)
}

/// `YYYY-MM-DD` in UTC.
pub fn utc_date(unix: u64) -> String {
    let (y, m, d) = civil_from_days((unix / 86_400) as i64);
    format!("{y:04}-{m:02}-{d:02}")
}

/// `YYYYMMDDTHHMMSSZ` in UTC — safe in file names.
pub fn utc_stamp(unix: u64) -> String {
    let (y, m, d) = civil_from_days((unix / 86_400) as i64);
    let s = unix % 86_400;
    format!("{y:04}{m:02}{d:02}T{:02}{:02}{:02}Z", s / 3600, (s % 3600) / 60, s % 60)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn epoch_formats_as_1970() {
        assert_eq!(utc_date(0), "1970-01-01");
        assert_eq!(utc_stamp(0), "19700101T000000Z");
    }

    #[test]
    fn known_timestamps() {
        // date -u -d @1700000000
        assert_eq!(utc_date(1_700_000_000), "2023-11-14");
        assert_eq!(utc_stamp(1_700_000_000), "20231114T221320Z");
        assert_eq!(utc_date(1_735_689_600), "2025-01-01");
        // leap day
        assert_eq!(utc_date(1_709_164_800), "2024-02-29");
    }

    #[test]
    fn date_and_stamp_agree() {
        let t = 1_797_571_297;
        let d = utc_date(t);
        let s = utc_stamp(t);
        assert_eq!(s[..4].to_string(), d[..4].to_string());
        assert_eq!(s[4..6], d[5..7]);
        assert_eq!(s[6..8], d[8..10]);
        assert_eq!(s.len(), 16);
    }
}
