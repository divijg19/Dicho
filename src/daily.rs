//! Deterministic daily selection and UTC date helpers.

use std::time::{SystemTime, UNIX_EPOCH};

use anyhow::{Context, Result};

use crate::content::Entry;
use crate::id::{fnv1a, index};

/// Select the entry for a given date from the sorted collection.
///
/// The hash is fixed rather than relying on the standard library hasher so
/// that selections stay stable across Rust versions.
pub fn daily<'a>(entries: &'a [Entry], date: &str) -> &'a Entry {
    &entries[daily_index(entries, date)]
}

fn daily_index(entries: &[Entry], date: &str) -> usize {
    index(fnv1a(date), entries.len())
}

/// Pick a rotating entry that avoids recently seen ids and the daily entry.
pub fn rotating_excluding<'a>(
    entries: &'a [Entry],
    date: &str,
    count: u32,
    recent: &[String],
    daily_id: &str,
) -> &'a Entry {
    let start = daily_index(entries, &format!("{date}-{count}"));
    for offset in 0..entries.len() {
        let candidate = &entries[(start + offset) % entries.len()];
        if candidate.id == daily_id {
            continue;
        }
        if recent.iter().any(|id| id == &candidate.id) {
            continue;
        }
        return candidate;
    }
    &entries[start]
}

/// Select an entry using a time seeded xorshift generator.
///
/// The entry for today is skipped so a random request does not repeat the
/// daily encounter.
pub fn random<'a>(entries: &'a [Entry], date: &str) -> &'a Entry {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |duration| {
            u64::try_from(duration.as_nanos()).unwrap_or(u64::MAX)
        });
    let mut state = nanos ^ u64::from(std::process::id());
    state ^= state << 13;
    state ^= state >> 7;
    state ^= state << 17;

    let mut index = index(state, entries.len());
    if entries.len() > 1 && index == daily_index(entries, date) {
        index = (index + 1) % entries.len();
    }
    &entries[index]
}

/// Format the current UTC date as YYYY-MM-DD.
pub fn today() -> Result<String> {
    let seconds = current_seconds()?;
    let days = seconds.div_euclid(86_400);
    let (year, month, day) = civil_from_days(days);
    Ok(format!("{year:04}-{month:02}-{day:02}"))
}

/// Format the current UTC instant as an ISO style timestamp.
pub fn timestamp() -> Result<String> {
    let seconds = current_seconds()?;
    let days = seconds.div_euclid(86_400);
    let time = seconds.rem_euclid(86_400);
    let (year, month, day) = civil_from_days(days);
    let hour = time / 3600;
    let minute = (time % 3600) / 60;
    let second = time % 60;
    Ok(format!(
        "{year:04}-{month:02}-{day:02}T{hour:02}:{minute:02}:{second:02}Z"
    ))
}

fn current_seconds() -> Result<i64> {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .context("system clock is before the Unix epoch")?
        .as_secs()
        .try_into()
        .context("system clock is out of range")
}

fn civil_from_days(days: i64) -> (i64, i64, i64) {
    let shifted = days + 719_468;
    let era = if shifted >= 0 {
        shifted
    } else {
        shifted - 146_096
    } / 146_097;
    let day_of_era = shifted - era * 146_097;
    let year_of_era =
        (day_of_era - day_of_era / 1460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let year = year_of_era + era * 400;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let month_prime = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * month_prime + 2) / 5 + 1;
    let month = month_prime + if month_prime < 10 { 3 } else { -9 };
    let year = year + i64::from(month <= 2);
    (year, month, day)
}

fn days_from_civil(year: i64, month: i64, day: i64) -> i64 {
    let year = if month <= 2 { year - 1 } else { year };
    let era = if year >= 0 { year } else { year - 399 } / 400;
    let year_of_era = year - era * 400;
    let month_prime = (month + 9) % 12;
    let day_of_year = (153 * month_prime + 2) / 5 + day - 1;
    let day_of_era = year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year;
    era * 146_097 + day_of_era - 719_468
}

/// Whether `date` is a real calendar date in YYYY-MM-DD form.
pub fn is_date(date: &str) -> bool {
    let mut parts = date.split('-');
    let (Some(year), Some(month), Some(day), None) =
        (parts.next(), parts.next(), parts.next(), parts.next())
    else {
        return false;
    };
    let (Ok(year), Ok(month), Ok(day)) = (
        year.parse::<i64>(),
        month.parse::<i64>(),
        day.parse::<i64>(),
    ) else {
        return false;
    };
    civil_from_days(days_from_civil(year, month, day)) == (year, month, day)
}

/// Format the UTC date before `date` as YYYY-MM-DD.
pub fn previous_date(date: &str) -> Option<String> {
    shift_date(date, -1)
}

/// Format the UTC date `days` after `date` as YYYY-MM-DD.
pub fn add_days(date: &str, days: u32) -> Option<String> {
    shift_date(date, i64::from(days))
}

fn shift_date(date: &str, shift: i64) -> Option<String> {
    let mut parts = date.split('-');
    let year = parts.next()?.parse().ok()?;
    let month = parts.next()?.parse().ok()?;
    let day = parts.next()?.parse().ok()?;
    if parts.next().is_some() {
        return None;
    }
    let days = days_from_civil(year, month, day) + shift;
    let (year, month, day) = civil_from_days(days);
    Some(format!("{year:04}-{month:02}-{day:02}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    fn entries() -> Vec<Entry> {
        crate::content::load().expect("embedded collection should parse")
    }

    #[test]
    fn civil_from_days_matches_known_dates() {
        assert_eq!(civil_from_days(0), (1970, 1, 1));
        assert_eq!(civil_from_days(20_454), (2026, 1, 1));
    }

    #[test]
    fn previous_date_crosses_month_and_year_boundaries() {
        assert_eq!(previous_date("2026-12-12").as_deref(), Some("2026-12-11"));
        assert_eq!(previous_date("2026-12-01").as_deref(), Some("2026-11-30"));
        assert_eq!(previous_date("2026-01-01").as_deref(), Some("2025-12-31"));
        assert_eq!(previous_date("2026-03-01").as_deref(), Some("2026-02-28"));
        assert_eq!(previous_date("not-a-date"), None);
        assert_eq!(add_days("2026-12-12", 7).as_deref(), Some("2026-12-19"));
        assert_eq!(add_days("2026-12-31", 1).as_deref(), Some("2027-01-01"));
        assert_eq!(add_days("2024-02-28", 1).as_deref(), Some("2024-02-29"));
        assert_eq!(add_days("not-a-date", 1), None);
    }

    #[test]
    fn timestamp_has_utc_form() {
        let stamp = timestamp().expect("timestamp should be available");
        assert_eq!(stamp.len(), 20);
        assert!(stamp.ends_with('Z'));
        assert!(stamp.contains('T'));
    }

    #[test]
    fn fnv1a_is_stable() {
        assert_eq!(fnv1a("2026-11-25"), fnv1a("2026-11-25"));
        assert_ne!(fnv1a("2026-11-25"), fnv1a("2026-11-26"));
    }

    #[test]
    fn daily_selection_repeats_for_the_same_date() {
        let entries = crate::content::load().expect("embedded collection should parse");
        let first = daily(&entries, "2026-11-25");
        let second = daily(&entries, "2026-11-25");
        assert_eq!(first.id, second.id);
    }

    #[test]
    fn rotating_excluding_skips_recent_and_daily() {
        let collection = entries();
        let daily_entry = daily(&collection, "2026-11-29");
        let excluded = vec![daily_entry.id.clone()];
        let pick = rotating_excluding(&collection, "2026-11-29", 2, &excluded, &daily_entry.id);
        assert_ne!(pick.id, daily_entry.id);
        assert!(!excluded.iter().any(|id| id == &pick.id));
    }

    #[test]
    fn sample_dates_select_multiple_entries() {
        let entries = crate::content::load().expect("embedded collection should parse");
        let mut selected = HashSet::new();
        for day in 1..=28 {
            let date = format!("2026-11-{day:02}");
            selected.insert(daily(&entries, &date).id.clone());
        }
        assert!(selected.len() > 1);
    }

    #[test]
    fn random_never_matches_todays_entry() {
        let entries = crate::content::load().expect("embedded collection should parse");
        let date = "2026-11-25";
        let today = daily(&entries, date).id.clone();
        for _ in 0..64 {
            assert_ne!(random(&entries, date).id, today);
        }
    }
}
