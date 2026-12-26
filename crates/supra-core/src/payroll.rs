use crate::money::{Iqd, MoneyError, RoundingMode};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TaxBracket {
    /// Upper bound of the bracket in IQD; None = top bracket.
    pub up_to_iqd: Option<i64>,
    pub rate_bps: i64,
}

/// Configurable Iraqi defaults (non-oil private sector). Every value is
/// editable in Settings; nothing here is a hardcoded legal claim.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PayrollPolicy {
    pub employee_ss_bps: i64, // 5%  Social Security Law No. 18 of 2023
    pub employer_ss_bps: i64, // 12%
    pub cash_rounding_unit: i64, // 1 = exact, 250 = nearest banknote
    pub tax_brackets: Vec<TaxBracket>,
    pub tax_exemption_iqd: i64,
}

impl Default for PayrollPolicy {
    fn default() -> Self {
        Self {
            employee_ss_bps: 500,
            employer_ss_bps: 1200,
            cash_rounding_unit: 1,
            tax_brackets: Vec::new(),
            tax_exemption_iqd: 0,
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct PayrollInput {
    pub basic: Iqd,
    pub allowances: Iqd,
    pub overtime_pay: Iqd,
    pub bonus: Iqd,
    pub absence_deduction: Iqd,
    pub late_deduction: Iqd,
    pub unpaid_leave_deduction: Iqd,
    pub other_deductions: Iqd,
    pub loan_installment_due: Iqd,
    pub loan_remaining: Iqd,
    pub ss_enrolled: bool,
    /// Social-security wage base; None = basic + allowances.
    pub ss_base: Option<Iqd>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PayrollResult {
    pub gross: Iqd,
    pub ss_base: Iqd,
    pub employee_ss: Iqd,
    pub employer_ss: Iqd,
    pub tax: Iqd,
    pub loan_deduction: Iqd,
    pub total_deductions: Iqd,
    pub net_exact: Iqd,
    pub rounding_delta: Iqd,
    pub net_pay: Iqd,
    /// Machine-readable anomaly codes for the review panel.
    pub anomalies: Vec<String>,
}

pub fn progressive_tax(taxable: Iqd, brackets: &[TaxBracket]) -> Result<Iqd, MoneyError> {
    if taxable.amount() <= 0 || brackets.is_empty() {
        return Ok(Iqd::ZERO);
    }
    let mut tax = Iqd::ZERO;
    let mut lower: i64 = 0;
    for bracket in brackets {
        let upper = bracket.up_to_iqd.unwrap_or(i64::MAX);
        if taxable.amount() <= lower {
            break;
        }
        let in_bracket = taxable.amount().min(upper) - lower;
        if in_bracket > 0 {
            tax = tax.checked_add(Iqd(in_bracket).mul_bps(bracket.rate_bps, RoundingMode::HalfUp)?)?;
        }
        lower = upper;
    }
    Ok(tax)
}

pub fn calculate(input: &PayrollInput, policy: &PayrollPolicy) -> Result<PayrollResult, MoneyError> {
    let gross = Iqd::sum_checked(
        [input.basic, input.allowances, input.overtime_pay, input.bonus].into_iter(),
    )?;
    let ss_base = input.ss_base.unwrap_or(input.basic.checked_add(input.allowances)?);
    let (employee_ss, employer_ss) = if input.ss_enrolled {
        (
            ss_base.mul_bps(policy.employee_ss_bps, RoundingMode::HalfUp)?,
            ss_base.mul_bps(policy.employer_ss_bps, RoundingMode::HalfUp)?,
        )
    } else {
        (Iqd::ZERO, Iqd::ZERO)
    };
    let taxable = gross
        .checked_sub(employee_ss)?
        .checked_sub(Iqd(policy.tax_exemption_iqd))?;
    let tax = progressive_tax(taxable, &policy.tax_brackets)?;

    let non_loan_deductions = Iqd::sum_checked(
        [
            input.absence_deduction,
            input.late_deduction,
            input.unpaid_leave_deduction,
            input.other_deductions,
            employee_ss,
            tax,
        ]
        .into_iter(),
    )?;

    let mut anomalies = Vec::new();
    // A loan installment never exceeds the remaining balance and never
    // pushes net pay below zero on its own.
    let headroom = gross.checked_sub(non_loan_deductions)?.amount().max(0);
    let loan_deduction = Iqd(
        input
            .loan_installment_due
            .amount()
            .min(input.loan_remaining.amount())
            .min(headroom)
            .max(0),
    );
    if loan_deduction.amount() < input.loan_installment_due.amount()
        && input.loan_installment_due.amount() > 0
    {
        anomalies.push("LOAN_CAPPED".to_string());
    }

    let total_deductions = non_loan_deductions.checked_add(loan_deduction)?;
    let net_exact = gross.checked_sub(total_deductions)?;
    if net_exact.amount() < 0 {
        anomalies.push("NEGATIVE_NET".to_string());
    }
    if net_exact.amount() == 0 {
        anomalies.push("ZERO_NET".to_string());
    }
    let payable = Iqd(net_exact.amount().max(0));
    let (net_pay, rounding_delta) =
        payable.round_to_cash_unit(policy.cash_rounding_unit, RoundingMode::HalfUp)?;

    Ok(PayrollResult {
        gross,
        ss_base,
        employee_ss,
        employer_ss,
        tax,
        loan_deduction,
        total_deductions,
        net_exact,
        rounding_delta,
        net_pay,
        anomalies,
    })
}

/// Prorate a monthly amount for a mid-month joiner/leaver.
pub fn prorate(amount: Iqd, worked_days: i64, period_days: i64) -> Result<Iqd, MoneyError> {
    if period_days <= 0 {
        return Ok(Iqd::ZERO);
    }
    amount.mul_ratio(worked_days.max(0), period_days, RoundingMode::HalfUp)
}

/// Overtime pay from minutes: basic / monthly_hours * hours * multiplier.
pub fn overtime_pay(
    basic: Iqd,
    monthly_hours: i64,
    overtime_minutes: i64,
    multiplier_bps: i64,
) -> Result<Iqd, MoneyError> {
    if monthly_hours <= 0 || overtime_minutes <= 0 {
        return Ok(Iqd::ZERO);
    }
    // basic * minutes * multiplier_bps / (60 * monthly_hours * 10_000)
    let num = i128::from(basic.amount())
        * i128::from(overtime_minutes)
        * i128::from(multiplier_bps);
    let den = 60i128 * i128::from(monthly_hours) * 10_000;
    let v = crate::money::div_round(num, den, RoundingMode::HalfUp);
    i64::try_from(v).map(Iqd).map_err(|_| MoneyError::Overflow)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn golden_input() -> PayrollInput {
        PayrollInput {
            basic: Iqd(1_000_000),
            allowances: Iqd(250_000),
            loan_installment_due: Iqd(100_000),
            loan_remaining: Iqd(600_000),
            ss_enrolled: true,
            ..Default::default()
        }
    }

    #[test]
    fn golden_payroll_iqd() {
        let r = calculate(&golden_input(), &PayrollPolicy::default()).unwrap();
        assert_eq!(r.gross, Iqd(1_250_000));
        assert_eq!(r.employee_ss, Iqd(62_500)); // 5%
        assert_eq!(r.employer_ss, Iqd(150_000)); // 12%
        assert_eq!(r.loan_deduction, Iqd(100_000));
        assert_eq!(r.net_pay, Iqd(1_087_500));
        assert!(r.anomalies.is_empty());
    }

    #[test]
    fn loan_final_installment_is_capped_at_remaining() {
        let mut input = golden_input();
        input.loan_remaining = Iqd(40_000);
        let r = calculate(&input, &PayrollPolicy::default()).unwrap();
        assert_eq!(r.loan_deduction, Iqd(40_000));
        assert!(r.anomalies.contains(&"LOAN_CAPPED".to_string()));
    }

    #[test]
    fn cash_rounding_records_delta() {
        let mut input = golden_input();
        input.basic = Iqd(1_000_130);
        let policy = PayrollPolicy { cash_rounding_unit: 250, ..Default::default() };
        let r = calculate(&input, &policy).unwrap();
        assert_eq!(r.net_pay.amount() % 250, 0);
        assert_eq!(r.net_exact.checked_add(r.rounding_delta).unwrap(), r.net_pay);
    }

    #[test]
    fn negative_net_is_flagged_and_not_paid() {
        let input = PayrollInput {
            basic: Iqd(100_000),
            absence_deduction: Iqd(150_000),
            ss_enrolled: false,
            ..Default::default()
        };
        let r = calculate(&input, &PayrollPolicy::default()).unwrap();
        assert!(r.anomalies.contains(&"NEGATIVE_NET".to_string()));
        assert_eq!(r.net_pay, Iqd::ZERO);
    }

    #[test]
    fn prorate_and_overtime() {
        assert_eq!(prorate(Iqd(900_000), 10, 30).unwrap(), Iqd(300_000));
        // 1,040,000 basic, 208 monthly hours => 5,000/hour; 10h at 1.5x = 75,000
        assert_eq!(overtime_pay(Iqd(1_040_000), 208, 600, 15_000).unwrap(), Iqd(75_000));
    }

    #[test]
    fn progressive_tax_brackets() {
        let brackets = vec![
            TaxBracket { up_to_iqd: Some(500_000), rate_bps: 0 },
            TaxBracket { up_to_iqd: None, rate_bps: 1000 },
        ];
        assert_eq!(progressive_tax(Iqd(1_500_000), &brackets).unwrap(), Iqd(100_000));
    }
}
