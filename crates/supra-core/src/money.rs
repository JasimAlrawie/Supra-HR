use serde::{Deserialize, Serialize};
use std::fmt;
use thiserror::Error;

#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum MoneyError {
    #[error("money arithmetic overflow")]
    Overflow,
    #[error("invalid cash rounding unit: {0}")]
    InvalidUnit(i64),
    #[error("could not parse money amount: {0}")]
    Parse(String),
}

/// How a fractional result is rounded to whole IQD.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum RoundingMode {
    /// 0.5 rounds away from zero (the usual payroll convention).
    #[default]
    HalfUp,
    HalfEven,
    /// Toward zero.
    Down,
    /// Away from zero.
    Up,
}

/// Exact integer amount in Iraqi Dinar (whole IQD). Never use f32/f64 for money.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default, Hash, Serialize, Deserialize,
)]
#[serde(transparent)]
pub struct Iqd(pub i64);

pub(crate) fn div_round(num: i128, den: i128, mode: RoundingMode) -> i128 {
    debug_assert!(den != 0);
    let q = num / den;
    let r = num % den;
    if r == 0 {
        return q;
    }
    let sign: i128 = if (num < 0) != (den < 0) { -1 } else { 1 };
    let twice = r.abs() * 2;
    let aden = den.abs();
    match mode {
        RoundingMode::Down => q,
        RoundingMode::Up => q + sign,
        RoundingMode::HalfUp => {
            if twice >= aden {
                q + sign
            } else {
                q
            }
        }
        RoundingMode::HalfEven => {
            if twice > aden || (twice == aden && q % 2 != 0) {
                q + sign
            } else {
                q
            }
        }
    }
}

fn to_i64(v: i128) -> Result<i64, MoneyError> {
    i64::try_from(v).map_err(|_| MoneyError::Overflow)
}

impl Iqd {
    pub const ZERO: Self = Self(0);

    pub fn new(amount: i64) -> Self {
        Self(amount)
    }
    pub fn amount(self) -> i64 {
        self.0
    }
    pub fn is_negative(self) -> bool {
        self.0 < 0
    }

    pub fn checked_add(self, rhs: Self) -> Result<Self, MoneyError> {
        self.0
            .checked_add(rhs.0)
            .map(Self)
            .ok_or(MoneyError::Overflow)
    }
    pub fn checked_sub(self, rhs: Self) -> Result<Self, MoneyError> {
        self.0
            .checked_sub(rhs.0)
            .map(Self)
            .ok_or(MoneyError::Overflow)
    }
    pub fn checked_neg(self) -> Result<Self, MoneyError> {
        self.0.checked_neg().map(Self).ok_or(MoneyError::Overflow)
    }
    pub fn sum_checked<I: Iterator<Item = Self>>(iter: I) -> Result<Self, MoneyError> {
        let mut total = Self::ZERO;
        for v in iter {
            total = total.checked_add(v)?;
        }
        Ok(total)
    }

    /// Multiply by basis points (1% = 100 bps, 5% = 500, 12% = 1200).
    pub fn mul_bps(self, bps: i64, mode: RoundingMode) -> Result<Self, MoneyError> {
        let v = div_round(i128::from(self.0) * i128::from(bps), 10_000, mode);
        Ok(Self(to_i64(v)?))
    }

    /// `self * numerator / denominator`, exact until the final rounding.
    pub fn mul_ratio(
        self,
        numerator: i64,
        denominator: i64,
        mode: RoundingMode,
    ) -> Result<Self, MoneyError> {
        if denominator == 0 {
            return Err(MoneyError::Overflow);
        }
        let v = div_round(
            i128::from(self.0) * i128::from(numerator),
            i128::from(denominator),
            mode,
        );
        Ok(Self(to_i64(v)?))
    }

    /// Round to a cash denomination (250 IQD note). Returns (rounded, delta)
    /// where `delta = rounded - self`, so the ledger always balances.
    pub fn round_to_cash_unit(
        self,
        unit: i64,
        mode: RoundingMode,
    ) -> Result<(Self, Self), MoneyError> {
        if unit <= 0 {
            return Err(MoneyError::InvalidUnit(unit));
        }
        if unit == 1 {
            return Ok((self, Self::ZERO));
        }
        let units = div_round(i128::from(self.0), i128::from(unit), mode);
        let rounded = to_i64(units * i128::from(unit))?;
        let delta = rounded.checked_sub(self.0).ok_or(MoneyError::Overflow)?;
        Ok((Self(rounded), Self(delta)))
    }

    pub fn format_grouped(self) -> String {
        let neg = self.0 < 0;
        let digits = (self.0 as i128).abs().to_string();
        let mut out = String::new();
        for (i, ch) in digits.chars().enumerate() {
            if i > 0 && (digits.len() - i) % 3 == 0 {
                out.push(',');
            }
            out.push(ch);
        }
        if neg {
            format!("-{out}")
        } else {
            out
        }
    }
    pub fn format_en(self) -> String {
        format!("IQD {}", self.format_grouped())
    }
    pub fn format_ar(self) -> String {
        format!("{} د.ع", self.format_grouped())
    }

    /// Parse "1,250,000", "IQD 1250000", "١٬٢٥٠٬٠٠٠ د.ع", "-500".
    pub fn parse(input: &str) -> Result<Self, MoneyError> {
        let mut cleaned = String::new();
        for ch in input.chars() {
            match ch {
                '0'..='9' | '-' => cleaned.push(ch),
                '٠'..='٩' => {
                    let d = (ch as u32) - ('٠' as u32);
                    cleaned.push(char::from_digit(d, 10).unwrap_or('0'));
                }
                ',' | '٬' | ' ' | '\u{00a0}' | '_' => {}
                _ => {}
            }
        }
        if cleaned.is_empty() || cleaned == "-" {
            return Err(MoneyError::Parse(input.to_string()));
        }
        cleaned
            .parse::<i64>()
            .map(Self)
            .map_err(|_| MoneyError::Parse(input.to_string()))
    }
}

impl fmt::Display for Iqd {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.format_grouped())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bps_percentages() {
        let base = Iqd(1_250_000);
        assert_eq!(base.mul_bps(500, RoundingMode::HalfUp).unwrap(), Iqd(62_500));
        assert_eq!(base.mul_bps(1200, RoundingMode::HalfUp).unwrap(), Iqd(150_000));
    }
    #[test]
    fn rounding_modes() {
        // 5% of 1,010 = 50.5
        assert_eq!(Iqd(1010).mul_bps(500, RoundingMode::HalfUp).unwrap(), Iqd(51));
        assert_eq!(Iqd(1010).mul_bps(500, RoundingMode::HalfEven).unwrap(), Iqd(50));
        assert_eq!(Iqd(1010).mul_bps(500, RoundingMode::Down).unwrap(), Iqd(50));
        assert_eq!(Iqd(-1010).mul_bps(500, RoundingMode::HalfUp).unwrap(), Iqd(-51));
    }
    #[test]
    fn cash_rounding_250_balances() {
        let (rounded, delta) = Iqd(1_087_630)
            .round_to_cash_unit(250, RoundingMode::HalfUp)
            .unwrap();
        assert_eq!(rounded, Iqd(1_087_750));
        assert_eq!(delta, Iqd(120));
        assert_eq!(Iqd(1_087_630).checked_add(delta).unwrap(), rounded);
        let (r2, d2) = Iqd(1000).round_to_cash_unit(1, RoundingMode::HalfUp).unwrap();
        assert_eq!((r2, d2), (Iqd(1000), Iqd::ZERO));
    }
    #[test]
    fn overflow_is_error_not_wrap() {
        assert_eq!(Iqd(i64::MAX).checked_add(Iqd(1)), Err(MoneyError::Overflow));
        assert!(Iqd(i64::MAX).mul_bps(20_000, RoundingMode::HalfUp).is_err());
    }
    #[test]
    fn format_and_parse() {
        assert_eq!(Iqd(1_250_000).format_en(), "IQD 1,250,000");
        assert_eq!(Iqd(1_250_000).format_ar(), "1,250,000 د.ع");
        assert_eq!(Iqd(-500).format_grouped(), "-500");
        assert_eq!(Iqd::parse("1,250,000").unwrap(), Iqd(1_250_000));
        assert_eq!(Iqd::parse("IQD 1250000").unwrap(), Iqd(1_250_000));
        assert_eq!(Iqd::parse("١٬٢٥٠٬٠٠٠ د.ع").unwrap(), Iqd(1_250_000));
        assert!(Iqd::parse("abc").is_err());
    }
}
