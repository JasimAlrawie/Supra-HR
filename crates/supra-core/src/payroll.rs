use serde::{Deserialize, Serialize};

use crate::error::CoreError;
use crate::models::ComplianceProfile;
use crate::money::{CashRoundingPolicy, Iqd, RoundingMode};

/// Input snapshot for calculating a single employee's monthly payroll item.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EmployeePayrollInput {
    pub employee_id: String,
    pub basic_salary_iqd: Iqd,
    pub fixed_allowances_iqd: Iqd,
    pub ss_enrolled: bool,
    pub overtime_weekday_minutes: i64,
    pub overtime_holiday_minutes: i64,
    pub unpaid_leave_days: i64,
    pub late_minutes: i64,
    pub active_loan_installment_iqd: Iqd,
    pub active_loan_remaining_iqd: Iqd,
    pub previous_net_iqd: Option<Iqd>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ComputedPayrollLine {
    pub code: String,
    pub amount_iqd: Iqd,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EmployeePayrollResult {
    pub employee_id: String,
    pub gross_iqd: Iqd,
    pub deductions_iqd: Iqd,
    pub rounding_delta_iqd: Iqd,
    pub net_iqd: Iqd,
    pub employee_ss_iqd: Iqd,
    pub employer_ss_iqd: Iqd,
    pub loan_deducted_iqd: Iqd,
    pub lines: Vec<ComputedPayrollLine>,
    pub anomaly_flag: Option<String>,
}

/// Computes an employee's monthly payroll using strict integer IQD math.
///
/// Follows configurable Iraqi defaults:
/// - Hourly rate = `basic_salary_iqd / (work_days_per_month * daily_hours)`
/// - Weekday overtime = `overtime_weekday_bps` (default 1.5x)
/// - Holiday/rest overtime = `overtime_holiday_bps` (default 2.0x)
/// - Social Security = `employee_ss_bps` (5%) & `employer_ss_bps` (12%) when enrolled
/// - Loan deduction is capped at `active_loan_remaining_iqd`
/// - Optional physical cash rounding (e.g. nearest 250 IQD) records exact `rounding_delta_iqd`
pub fn calculate_employee_payroll(
    input: &EmployeePayrollInput,
    profile: &ComplianceProfile,
) -> Result<EmployeePayrollResult, CoreError> {
    let monthly_hours = profile
        .standard_work_days_per_month
        .checked_mul(profile.standard_daily_hours)
        .ok_or(CoreError::Overflow {
            context: "monthly_hours",
        })?;
    let monthly_minutes = monthly_hours.checked_mul(60).ok_or(CoreError::Overflow {
        context: "monthly_minutes",
    })?;

    let mut lines = Vec::new();
    lines.push(ComputedPayrollLine {
        code: "BASIC".to_string(),
        amount_iqd: input.basic_salary_iqd,
    });

    if !input.fixed_allowances_iqd.is_zero() {
        lines.push(ComputedPayrollLine {
            code: "ALLOWANCES".to_string(),
            amount_iqd: input.fixed_allowances_iqd,
        });
    }

    // Overtime earnings: basic * minutes / monthly_minutes * multiplier_bps / 10000
    let ot_weekday = if input.overtime_weekday_minutes > 0 {
        let base = input.basic_salary_iqd.mul_ratio(
            input.overtime_weekday_minutes,
            monthly_minutes,
            RoundingMode::HalfUp,
        )?;
        base.mul_bps(profile.overtime_weekday_bps, RoundingMode::HalfUp)?
    } else {
        Iqd::ZERO
    };

    let ot_holiday = if input.overtime_holiday_minutes > 0 {
        let base = input.basic_salary_iqd.mul_ratio(
            input.overtime_holiday_minutes,
            monthly_minutes,
            RoundingMode::HalfUp,
        )?;
        base.mul_bps(profile.overtime_holiday_bps, RoundingMode::HalfUp)?
    } else {
        Iqd::ZERO
    };

    let total_ot = ot_weekday.checked_add(ot_holiday)?;
    if !total_ot.is_zero() {
        lines.push(ComputedPayrollLine {
            code: "OVERTIME".to_string(),
            amount_iqd: total_ot,
        });
    }

    let gross = input
        .basic_salary_iqd
        .checked_add(input.fixed_allowances_iqd)?
        .checked_add(total_ot)?;

    // Deductions
    let unpaid_deduct = if input.unpaid_leave_days > 0 {
        input.basic_salary_iqd.mul_ratio(
            input.unpaid_leave_days,
            profile.standard_work_days_per_month,
            RoundingMode::HalfUp,
        )?
    } else {
        Iqd::ZERO
    };
    if !unpaid_deduct.is_zero() {
        lines.push(ComputedPayrollLine {
            code: "UNPAID_LEAVE".to_string(),
            amount_iqd: unpaid_deduct,
        });
    }

    let late_deduct = if input.late_minutes > 0 {
        input.basic_salary_iqd.mul_ratio(
            input.late_minutes,
            monthly_minutes,
            RoundingMode::HalfUp,
        )?
    } else {
        Iqd::ZERO
    };
    if !late_deduct.is_zero() {
        lines.push(ComputedPayrollLine {
            code: "LATE_DEDUCTION".to_string(),
            amount_iqd: late_deduct,
        });
    }

    let (employee_ss, employer_ss) = if input.ss_enrolled {
        (
            input
                .basic_salary_iqd
                .mul_bps(profile.employee_ss_bps, RoundingMode::HalfUp)?,
            input
                .basic_salary_iqd
                .mul_bps(profile.employer_ss_bps, RoundingMode::HalfUp)?,
        )
    } else {
        (Iqd::ZERO, Iqd::ZERO)
    };
    if !employee_ss.is_zero() {
        lines.push(ComputedPayrollLine {
            code: "SS_EMPLOYEE".to_string(),
            amount_iqd: employee_ss,
        });
    }
    if !employer_ss.is_zero() {
        lines.push(ComputedPayrollLine {
            code: "SS_EMPLOYER".to_string(),
            amount_iqd: employer_ss,
        });
    }

    // Never deduct more than the remaining loan balance
    let loan_deduct = input
        .active_loan_installment_iqd
        .min(input.active_loan_remaining_iqd)
        .max(Iqd::ZERO);
    if !loan_deduct.is_zero() {
        lines.push(ComputedPayrollLine {
            code: "LOAN_INSTALL".to_string(),
            amount_iqd: loan_deduct,
        });
    }

    let deductions = unpaid_deduct
        .checked_add(late_deduct)?
        .checked_add(employee_ss)?
        .checked_add(loan_deduct)?;

    let raw_net = gross.checked_sub(deductions)?;
    let policy = CashRoundingPolicy::from_unit(profile.cash_rounding_unit)?;
    let (net, rounding_delta) = raw_net.round_to_cash_policy(policy)?;

    // Anomaly detection
    let mut anomaly_flag = None;
    if net.is_negative() {
        anomaly_flag = Some("negative_net".to_string());
    } else if let Some(prev) = input.previous_net_iqd {
        if prev.amount() > 0 {
            let diff = net.checked_sub(prev)?.amount().abs();
            // Flag if variance > 20%
            if i128::from(diff) * 100 > i128::from(prev.amount()) * 20 {
                anomaly_flag = Some("variance_over_20pct".to_string());
            }
        }
    }

    Ok(EmployeePayrollResult {
        employee_id: input.employee_id.clone(),
        gross_iqd: gross,
        deductions_iqd: deductions,
        rounding_delta_iqd: rounding_delta,
        net_iqd: net,
        employee_ss_iqd: employee_ss,
        employer_ss_iqd: employer_ss,
        loan_deducted_iqd: loan_deduct,
        lines,
        anomaly_flag,
    })
}

/// End-of-Service Gratuity calculator aligned with configurable Iraq Labour Law default:
/// `eos_weeks_per_year` (default: 2 weeks) per completed year after at least 1 full year.
pub fn calculate_end_of_service_gratuity(
    basic_salary_iqd: Iqd,
    completed_years: i64,
    profile: &ComplianceProfile,
) -> Result<Iqd, CoreError> {
    if completed_years < 1 || profile.eos_weeks_per_year <= 0 {
        return Ok(Iqd::ZERO);
    }
    // 1 month salary ≈ 4 weeks -> (basic * eos_weeks_per_year / 4) * completed_years
    let per_year =
        basic_salary_iqd.mul_ratio(profile.eos_weeks_per_year, 4, RoundingMode::HalfUp)?;
    per_year.checked_mul(completed_years)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn golden_payroll_calculation_iraq_defaults() {
        let profile = ComplianceProfile {
            cash_rounding_unit: 250,
            ..ComplianceProfile::default()
        };
        let input = EmployeePayrollInput {
            employee_id: "emp-1".into(),
            basic_salary_iqd: Iqd(1_000_000),
            fixed_allowances_iqd: Iqd(200_000),
            ss_enrolled: true,
            overtime_weekday_minutes: 0,
            overtime_holiday_minutes: 0,
            unpaid_leave_days: 0,
            late_minutes: 0,
            active_loan_installment_iqd: Iqd(100_000),
            active_loan_remaining_iqd: Iqd(75_000), // capped!
            previous_net_iqd: Some(Iqd(1_050_000)),
        };

        let res = calculate_employee_payroll(&input, &profile).unwrap();
        assert_eq!(res.gross_iqd, Iqd(1_200_000));
        assert_eq!(res.employee_ss_iqd, Iqd(50_000)); // 5% of basic
        assert_eq!(res.employer_ss_iqd, Iqd(120_000)); // 12% of basic
        assert_eq!(res.loan_deducted_iqd, Iqd(75_000)); // capped to remaining
        assert_eq!(res.deductions_iqd, Iqd(125_000));
        assert_eq!(res.net_iqd, Iqd(1_075_000));
        assert_eq!(res.rounding_delta_iqd, Iqd(0));
        assert!(res.anomaly_flag.is_none());
    }

    #[test]
    fn flags_negative_net_pay() {
        let profile = ComplianceProfile::default();
        let input = EmployeePayrollInput {
            employee_id: "emp-neg".into(),
            basic_salary_iqd: Iqd(300_000),
            fixed_allowances_iqd: Iqd::ZERO,
            ss_enrolled: true,
            overtime_weekday_minutes: 0,
            overtime_holiday_minutes: 0,
            unpaid_leave_days: 0,
            late_minutes: 0,
            active_loan_installment_iqd: Iqd(500_000),
            active_loan_remaining_iqd: Iqd(500_000),
            previous_net_iqd: None,
        };
        let res = calculate_employee_payroll(&input, &profile).unwrap();
        assert!(res.net_iqd.is_negative());
        assert_eq!(res.anomaly_flag.as_deref(), Some("negative_net"));
    }

    #[test]
    fn calculates_end_of_service_gratuity() {
        let profile = ComplianceProfile::default();
        assert_eq!(
            calculate_end_of_service_gratuity(Iqd(1_000_000), 0, &profile).unwrap(),
            Iqd::ZERO
        );
        // 4 years * (2/4 month) * 1,000,000 = 2,000,000
        assert_eq!(
            calculate_end_of_service_gratuity(Iqd(1_000_000), 4, &profile).unwrap(),
            Iqd(2_000_000)
        );
    }
}
