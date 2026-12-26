use std::fmt;
use std::ops::{Add, Neg, Sub};

use serde::{Deserialize, Serialize};

use crate::error::CoreError;

/// Deterministic rounding modes for integer IQD calculations.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RoundingMode {
    /// Round halves away from zero (standard commercial rounding).
    #[default]
    HalfUp,
    /// Round toward zero (truncate).
    Down,
    /// Round away from zero.
    Up,
}

/// Company-level physical cash payout rounding policy.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CashRoundingPolicy {
    /// Exact 1 IQD precision (ideal for bank transfers and ledgers).
    #[default]
    Exact,
    /// Round to the nearest denomination (commonly 250 or 500 IQD).
    Nearest { unit: i64 },
    /// Always round up to the denomination.
    Up { unit: i64 },
    /// Always round down to the denomination.
    Down { unit: i64 },
}

impl CashRoundingPolicy {
    pub fn unit(self) -> i64 {
        match self {
            Self::Exact => 1,
            Self::Nearest { unit } | Self::Up { unit } | Self::Down { unit } => unit,
        }
    }

    pub fn from_unit(unit: i64) -> Result<Self, CoreError> {
        match unit {
            1 => Ok(Self::Exact),
            u if u > 1 => Ok(Self::Nearest { unit: u }),
            u => Err(CoreError::InvalidRoundingUnit { unit: u }),
        }
    }
}

/// Exact integer amount in Iraqi Dinar (whole IQD).
///
/// Floating-point arithmetic (`f32`/`f64`) is strictly prohibited for monetary values.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default, Hash, Serialize, Deserialize,
)]
#[serde(transparent)]
pub struct Iqd(pub i64);

impl Iqd {
    pub const ZERO: Self = Self(0);

    #[inline]
    pub const fn new(amount: i64) -> Self {
        Self(amount)
    }

    #[inline]
    pub const fn amount(self) -> i64 {
        self.0
    }

    #[inline]
    pub const fn is_negative(self) -> bool {
        self.0 < 0
    }

    #[inline]
    pub const fn is_zero(self) -> bool {
        self.0 == 0
    }

    pub fn checked_add(self, rhs: Self) -> Result<Self, CoreError> {
        self.0
            .checked_add(rhs.0)
            .map(Self)
            .ok_or(CoreError::Overflow { context: "add IQD" })
    }

    pub fn checked_sub(self, rhs: Self) -> Result<Self, CoreError> {
        self.0
            .checked_sub(rhs.0)
            .map(Self)
            .ok_or(CoreError::Overflow { context: "sub IQD" })
    }

    pub fn checked_mul(self, factor: i64) -> Result<Self, CoreError> {
        self.0
            .checked_mul(factor)
            .map(Self)
            .ok_or(CoreError::Overflow { context: "mul IQD" })
    }

    pub fn checked_div_round(self, divisor: i64, mode: RoundingMode) -> Result<Self, CoreError> {
        div_round_i128(i128::from(self.0), i128::from(divisor), mode)
            .and_then(|v| i64::try_from(v).map_err(|_| CoreError::Overflow { context: "div IQD" }))
            .map(Self)
    }

    /// Multiply by basis points (`100 bps = 1%`, `1200 bps = 12%`) with explicit rounding.
    /// Intermediate multiplication uses `i128` to prevent premature overflow.
    pub fn mul_bps(self, bps: i64, mode: RoundingMode) -> Result<Self, CoreError> {
        let numerator =
            i128::from(self.0)
                .checked_mul(i128::from(bps))
                .ok_or(CoreError::Overflow {
                    context: "mul_bps numerator",
                })?;
        let rounded = div_round_i128(numerator, 10_000, mode)?;
        let narrowed = i64::try_from(rounded).map_err(|_| CoreError::Overflow {
            context: "mul_bps narrow",
        })?;
        Ok(Self(narrowed))
    }

    /// Multiply by a rational factor (`numerator / denominator`) using `i128` intermediates.
    pub fn mul_ratio(
        self,
        numerator: i64,
        denominator: i64,
        mode: RoundingMode,
    ) -> Result<Self, CoreError> {
        let num = i128::from(self.0)
            .checked_mul(i128::from(numerator))
            .ok_or(CoreError::Overflow {
                context: "mul_ratio numerator",
            })?;
        let rounded = div_round_i128(num, i128::from(denominator), mode)?;
        let narrowed = i64::try_from(rounded).map_err(|_| CoreError::Overflow {
            context: "mul_ratio narrow",
        })?;
        Ok(Self(narrowed))
    }

    /// Round to a cash denomination unit (e.g. `250` IQD banknote), returning
    /// `(rounded_amount, rounding_delta)` such that `self + rounding_delta == rounded_amount`.
    pub fn round_to_cash_policy(
        self,
        policy: CashRoundingPolicy,
    ) -> Result<(Self, Self), CoreError> {
        let (unit, mode) = match policy {
            CashRoundingPolicy::Exact => return Ok((self, Self::ZERO)),
            CashRoundingPolicy::Nearest { unit } => (unit, RoundingMode::HalfUp),
            CashRoundingPolicy::Up { unit } => (unit, RoundingMode::Up),
            CashRoundingPolicy::Down { unit } => (unit, RoundingMode::Down),
        };
        if unit <= 0 {
            return Err(CoreError::InvalidRoundingUnit { unit });
        }
        let quot = self.checked_div_round(unit, mode)?;
        let rounded = quot.checked_mul(unit)?;
        let delta = rounded.checked_sub(self)?;
        Ok((rounded, delta))
    }

    /// Convert to USD cents (integer) using an IQD-per-USD reference rate (e.g., `1310`).
    /// Returns whole cents so callers can format as `$X.YY` with zero floats.
    pub fn to_usd_cents(self, usd_rate_iqd: i64) -> Result<i64, CoreError> {
        if usd_rate_iqd <= 0 {
            return Err(CoreError::DivisionByZero {
                context: "usd_rate_iqd must be positive",
            });
        }
        let num = i128::from(self.0)
            .checked_mul(100)
            .ok_or(CoreError::Overflow {
                context: "to_usd_cents",
            })?;
        let cents = div_round_i128(num, i128::from(usd_rate_iqd), RoundingMode::HalfUp)?;
        i64::try_from(cents).map_err(|_| CoreError::Overflow {
            context: "to_usd_cents narrow",
        })
    }

    /// Format with ASCII thousands separators (e.g. `1,250,000`).
    pub fn format_plain(self) -> String {
        format_with_commas(self.0)
    }

    /// Format with currency label for English LTR (`IQD 1,250,000`).
    pub fn format_en(self) -> String {
        if self.0 < 0 {
            format!("-IQD {}", format_with_commas(self.0.saturating_abs()))
        } else {
            format!("IQD {}", format_with_commas(self.0))
        }
    }

    /// Format with currency label for Arabic RTL (`1,250,000 د.ع`), wrapped in LTR isolate
    /// so minus signs and thousands commas never visually invert inside RTL paragraphs.
    pub fn format_ar(self) -> String {
        format!("\u{2066}{}\u{2069} د.ع", format_with_commas(self.0))
    }
}

impl fmt::Display for Iqd {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.format_plain())
    }
}

impl Add for Iqd {
    type Output = Self;
    fn add(self, rhs: Self) -> Self::Output {
        Self(self.0.checked_add(rhs.0).expect("IQD addition overflow"))
    }
}

impl Sub for Iqd {
    type Output = Self;
    fn sub(self, rhs: Self) -> Self::Output {
        Self(self.0.checked_sub(rhs.0).expect("IQD subtraction overflow"))
    }
}

impl Neg for Iqd {
    type Output = Self;
    fn neg(self) -> Self::Output {
        Self(self.0.checked_neg().expect("IQD negation overflow"))
    }
}

/// Exact integer division on `i128` with explicit deterministic rounding.
fn div_round_i128(
    numerator: i128,
    denominator: i128,
    mode: RoundingMode,
) -> Result<i128, CoreError> {
    if denominator == 0 {
        return Err(CoreError::DivisionByZero {
            context: "div_round_i128",
        });
    }
    let sign = if (numerator < 0) ^ (denominator < 0) {
        -1_i128
    } else {
        1_i128
    };
    let n = numerator.unsigned_abs();
    let d = denominator.unsigned_abs();
    let q = n / d;
    let r = n % d;

    let adjusted_q = match mode {
        RoundingMode::Down => q,
        RoundingMode::Up => {
            if r > 0 {
                q + 1
            } else {
                q
            }
        }
        RoundingMode::HalfUp => {
            // Compare 2 * r >= d without overflow using q/r math
            let half = d / 2;
            let odd = d % 2;
            if r > half || (odd == 0 && r == half) {
                q + 1
            } else {
                q
            }
        }
    };

    let signed = i128::try_from(adjusted_q).map_err(|_| CoreError::Overflow {
        context: "div_round_i128 magnitude",
    })?;
    Ok(signed * sign)
}

/// Format an `i64` with ASCII thousands separators, safe for `i64::MIN`.
pub fn format_with_commas(value: i64) -> String {
    let neg = value < 0;
    let digits = value.unsigned_abs().to_string();
    let mut out = String::with_capacity(digits.len() + digits.len() / 3 + usize::from(neg));
    if neg {
        out.push('-');
    }
    for (idx, ch) in digits.chars().enumerate() {
        let rem = digits.len() - idx;
        if idx > 0 && rem % 3 == 0 {
            out.push(',');
        }
        out.push(ch);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bps_calculations_are_exact() {
        let basic = Iqd(1_000_000);
        assert_eq!(
            basic.mul_bps(500, RoundingMode::HalfUp).unwrap(),
            Iqd(50_000)
        );
        assert_eq!(
            basic.mul_bps(1_200, RoundingMode::HalfUp).unwrap(),
            Iqd(120_000)
        );
        // 1,250,000 * 5% = 62,500
        assert_eq!(
            Iqd(1_250_000).mul_bps(500, RoundingMode::HalfUp).unwrap(),
            Iqd(62_500)
        );
        // Half-up rounding: 105 * 500 bps = 5.25 -> 5; 110 * 500 bps = 5.5 -> 6
        assert_eq!(Iqd(105).mul_bps(500, RoundingMode::HalfUp).unwrap(), Iqd(5));
        assert_eq!(Iqd(110).mul_bps(500, RoundingMode::HalfUp).unwrap(), Iqd(6));
        assert_eq!(Iqd(110).mul_bps(500, RoundingMode::Down).unwrap(), Iqd(5));
        assert_eq!(Iqd(105).mul_bps(500, RoundingMode::Up).unwrap(), Iqd(6));
    }

    #[test]
    fn cash_rounding_250_balances_delta() {
        let (rounded, delta) = Iqd(1_250_130)
            .round_to_cash_policy(CashRoundingPolicy::Nearest { unit: 250 })
            .unwrap();
        assert_eq!(rounded, Iqd(1_250_250));
        assert_eq!(delta, Iqd(120));
        assert_eq!(Iqd(1_250_130).checked_add(delta).unwrap(), rounded);

        let (rounded2, delta2) = Iqd(1_250_120)
            .round_to_cash_policy(CashRoundingPolicy::Nearest { unit: 250 })
            .unwrap();
        assert_eq!(rounded2, Iqd(1_250_000));
        assert_eq!(delta2, Iqd(-120));
    }

    #[test]
    fn overflow_and_zero_division_guarded() {
        assert!(Iqd(i64::MAX).checked_add(Iqd(1)).is_err());
        assert!(Iqd(1000)
            .checked_div_round(0, RoundingMode::HalfUp)
            .is_err());
        assert!(Iqd(1000)
            .round_to_cash_policy(CashRoundingPolicy::Nearest { unit: 0 })
            .is_err());
    }

    #[test]
    fn formatting_and_usd_cents() {
        assert_eq!(Iqd(1_250_000).format_en(), "IQD 1,250,000");
        assert_eq!(Iqd(-25_000).format_plain(), "-25,000");
        assert_eq!(Iqd(1_310_000).to_usd_cents(1_310).unwrap(), 100_000); // $1,000.00
    }
}
