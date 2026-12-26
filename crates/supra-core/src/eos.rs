use crate::money::{Iqd, MoneyError, RoundingMode};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EosInput {
    pub basic: Iqd,
    pub completed_years: i64,
    pub unused_leave_milli_days: i64,
    pub pending_loans: Iqd,
    pub notice_shortfall_days: i64,
    /// Gratuity weeks per completed year (default 2, Iraq Labour Law No. 37 of 2015).
    pub gratuity_weeks_per_year: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EosResult {
    pub gratuity: Iqd,
    pub leave_encashment: Iqd,
    pub deductions: Iqd,
    pub net_settlement: Iqd,
}

pub fn calculate(input: &EosInput) -> Result<EosResult, MoneyError> {
    let gratuity = if input.completed_years >= 1 {
        // weeks/52 of annual basic per year == basic * weeks * years / 52 * ... 
        // Two weeks per year is half a monthly salary per year; keep exact:
        // basic * (weeks * years) / (52/12) is messy, so use basic*weeks*years/ (4*12/… )
        // Standard payroll practice: (basic / 2) * years for 2 weeks/year.
        input.basic.mul_ratio(
            input.gratuity_weeks_per_year * input.completed_years,
            4,
            RoundingMode::HalfUp,
        )?
    } else {
        Iqd::ZERO
    };
    let daily = input.basic.mul_ratio(1, 30, RoundingMode::HalfUp)?;
    let leave_encashment = daily.mul_ratio(input.unused_leave_milli_days, 1000, RoundingMode::HalfUp)?;
    let notice = daily.mul_ratio(input.notice_shortfall_days.max(0), 1, RoundingMode::HalfUp)?;
    let deductions = input.pending_loans.checked_add(notice)?;
    let net = gratuity.checked_add(leave_encashment)?.checked_sub(deductions)?;
    Ok(EosResult { gratuity, leave_encashment, deductions, net_settlement: net })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn two_weeks_per_year() {
        let r = calculate(&EosInput {
            basic: Iqd(1_200_000),
            completed_years: 4,
            unused_leave_milli_days: 10_000,
            pending_loans: Iqd(200_000),
            notice_shortfall_days: 0,
            gratuity_weeks_per_year: 2,
        })
        .unwrap();
        assert_eq!(r.gratuity, Iqd(2_400_000)); // 600k per year x 4
        assert_eq!(r.leave_encashment, Iqd(400_000)); // 40k/day x 10
        assert_eq!(r.net_settlement, Iqd(2_600_000));
    }
}
