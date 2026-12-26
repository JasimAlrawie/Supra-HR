//! Leave balances in milli-days (21 days = 21_000) so half days and
//! monthly accrual stay exact integers.

/// Days since civil epoch (Howard Hinnant's algorithm), for YYYY-MM-DD.
pub fn date_to_days(text: &str) -> Option<i64> {
    let mut parts = text.trim().split('-');
    let y: i64 = parts.next()?.parse().ok()?;
    let m: i64 = parts.next()?.parse().ok()?;
    let d: i64 = parts.next()?.parse().ok()?;
    if parts.next().is_some() || !(1..=12).contains(&m) || !(1..=31).contains(&d) {
        return None;
    }
    let y_adj = if m <= 2 { y - 1 } else { y };
    let era = if y_adj >= 0 { y_adj } else { y_adj - 399 } / 400;
    let yoe = y_adj - era * 400;
    let mp = (m + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    Some(era * 146_097 + doe - 719_468)
}

pub fn inclusive_days(start: &str, end: &str) -> Option<i64> {
    let s = date_to_days(start)?;
    let e = date_to_days(end)?;
    if e < s { None } else { Some(e - s + 1) }
}

/// Accrued milli-days after `months_worked` of a leave year.
pub fn accrued_milli_days(annual_days: i64, months_worked: i64) -> i64 {
    let months = months_worked.clamp(0, 12);
    annual_days * 1000 * months / 12
}

pub fn balance_milli_days(granted: i64, used: i64, carry_over: i64, max_carry_over: i64) -> i64 {
    granted + carry_over.min(max_carry_over.max(0)) - used
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn date_math() {
        assert_eq!(inclusive_days("2026-01-01", "2026-01-01"), Some(1));
        assert_eq!(inclusive_days("2026-01-30", "2026-02-02"), Some(4));
        assert_eq!(inclusive_days("2026-02-02", "2026-01-30"), None);
        assert_eq!(date_to_days("not-a-date"), None);
    }
    #[test]
    fn accrual_21_days() {
        assert_eq!(accrued_milli_days(21, 12), 21_000);
        assert_eq!(accrued_milli_days(21, 6), 10_500);
        assert_eq!(balance_milli_days(21_000, 5_000, 9_000, 5_000), 21_000);
    }
}
