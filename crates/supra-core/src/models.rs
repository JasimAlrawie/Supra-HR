use serde::{Deserialize, Serialize};

use crate::money::Iqd;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Language {
    Ar,
    En,
}

impl Language {
    pub fn code(self) -> &'static str {
        match self {
            Self::Ar => "ar",
            Self::En => "en",
        }
    }

    pub fn is_rtl(self) -> bool {
        matches!(self, Self::Ar)
    }

    pub fn from_code(code: &str) -> Self {
        if code.starts_with("ar") {
            Self::Ar
        } else {
            Self::En
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EmploymentStatus {
    Active,
    Probation,
    OnLeave,
    Suspended,
    Terminated,
}

impl EmploymentStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Active => "active",
            Self::Probation => "probation",
            Self::OnLeave => "on_leave",
            Self::Suspended => "suspended",
            Self::Terminated => "terminated",
        }
    }

    pub fn from_db(s: &str) -> Self {
        match s {
            "probation" => Self::Probation,
            "on_leave" => Self::OnLeave,
            "suspended" => Self::Suspended,
            "terminated" => Self::Terminated,
            _ => Self::Active,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PayrollStatus {
    Draft,
    Review,
    Approved,
    Locked,
}

impl PayrollStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Draft => "draft",
            Self::Review => "review",
            Self::Approved => "approved",
            Self::Locked => "locked",
        }
    }

    pub fn from_db(s: &str) -> Self {
        match s {
            "review" => Self::Review,
            "approved" => Self::Approved,
            "locked" => Self::Locked,
            _ => Self::Draft,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ComponentKind {
    Earning,
    Deduction,
    EmployerContribution,
}

impl ComponentKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Earning => "earning",
            Self::Deduction => "deduction",
            Self::EmployerContribution => "employer_contribution",
        }
    }

    pub fn from_db(s: &str) -> Self {
        match s {
            "deduction" => Self::Deduction,
            "employer_contribution" => Self::EmployerContribution,
            _ => Self::Earning,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Branch {
    pub id: String,
    pub code: String,
    pub name_ar: String,
    pub name_en: String,
    pub governorate: Option<String>,
    pub is_active: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Department {
    pub id: String,
    pub branch_id: Option<String>,
    pub code: String,
    pub name_ar: String,
    pub name_en: String,
    pub cost_center: Option<String>,
    pub is_active: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct JobTitle {
    pub id: String,
    pub code: String,
    pub name_ar: String,
    pub name_en: String,
    pub min_salary_iqd: Iqd,
    pub max_salary_iqd: Iqd,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Employee {
    pub id: String,
    pub employee_code: String,
    pub full_name_ar: String,
    pub full_name_en: String,
    pub gender: String,
    pub birth_date: Option<String>,
    pub national_id_no: Option<String>,
    pub social_security_no: Option<String>,
    pub phone_primary: Option<String>,
    pub email: Option<String>,
    pub branch_id: Option<String>,
    pub department_id: Option<String>,
    pub job_title_id: Option<String>,
    pub department_name_ar: String,
    pub department_name_en: String,
    pub job_title_ar: String,
    pub job_title_en: String,
    pub basic_salary_iqd: Iqd,
    pub ss_enrolled: bool,
    pub hire_date: String,
    pub termination_date: Option<String>,
    pub employment_status: EmploymentStatus,
    pub payment_method: String,
    pub bank_account_ref: Option<String>,
}

impl Employee {
    /// Returns localized full name with graceful fallback.
    pub fn display_name(&self, lang: Language) -> &str {
        match lang {
            Language::Ar => {
                if !self.full_name_ar.trim().is_empty() {
                    &self.full_name_ar
                } else {
                    &self.full_name_en
                }
            }
            Language::En => {
                if !self.full_name_en.trim().is_empty() {
                    &self.full_name_en
                } else {
                    &self.full_name_ar
                }
            }
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NewEmployeeInput {
    pub employee_code: String,
    pub full_name_ar: String,
    pub full_name_en: String,
    pub gender: String,
    pub national_id_no: Option<String>,
    pub phone_primary: Option<String>,
    pub department_id: Option<String>,
    pub job_title_id: Option<String>,
    pub hire_date: String,
    pub basic_salary_iqd: Iqd,
    pub ss_enrolled: bool,
    pub payment_method: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AttendanceSummaryRow {
    pub employee_id: String,
    pub employee_name_ar: String,
    pub employee_name_en: String,
    pub work_date: String,
    pub status: String,
    pub worked_minutes: i64,
    pub late_minutes: i64,
    pub overtime_minutes: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LeaveRequestRow {
    pub id: String,
    pub employee_id: String,
    pub employee_name_ar: String,
    pub employee_name_en: String,
    pub leave_type_ar: String,
    pub leave_type_en: String,
    pub start_date: String,
    pub end_date: String,
    pub days_count: f64,
    pub status: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Loan {
    pub id: String,
    pub employee_id: String,
    pub principal_iqd: Iqd,
    pub monthly_install_iqd: Iqd,
    pub remaining_iqd: Iqd,
    pub start_period: String,
    pub status: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PayComponent {
    pub id: String,
    pub code: String,
    pub name_ar: String,
    pub name_en: String,
    pub kind: ComponentKind,
    pub formula_expr: Option<String>,
    pub is_taxable: bool,
    pub ss_included: bool,
    pub sort_order: i32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PayrollRun {
    pub id: String,
    pub period_year: i32,
    pub period_month: u32,
    pub status: PayrollStatus,
    pub usd_rate_iqd: Option<i64>,
    pub cash_rounding_unit: i64,
    pub total_gross_iqd: Iqd,
    pub total_deduct_iqd: Iqd,
    pub total_net_iqd: Iqd,
    pub total_emp_ss_iqd: Iqd,
    pub total_er_ss_iqd: Iqd,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PayrollItemSummary {
    pub id: String,
    pub run_id: String,
    pub employee_id: String,
    pub employee_code: String,
    pub employee_name_ar: String,
    pub employee_name_en: String,
    pub department_name_ar: String,
    pub department_name_en: String,
    pub gross_iqd: Iqd,
    pub deductions_iqd: Iqd,
    pub rounding_delta_iqd: Iqd,
    pub net_iqd: Iqd,
    pub employer_ss_iqd: Iqd,
    pub anomaly_flag: Option<String>,
}

/// Configurable compliance profile aligned with Iraq Labour Law No. 37 of 2015
/// and Social Security Law No. 18 of 2023 (non-oil private sector defaults).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ComplianceProfile {
    pub company_name_ar: String,
    pub company_name_en: String,
    pub standard_daily_hours: i64,
    pub standard_work_days_per_month: i64,
    pub annual_leave_days: i64,
    pub employer_ss_bps: i64,       // default 1200 = 12%
    pub employee_ss_bps: i64,       // default 500 = 5%
    pub overtime_weekday_bps: i64,  // default 15000 = 1.5x
    pub overtime_holiday_bps: i64,  // default 20000 = 2.0x
    pub eos_weeks_per_year: i64,    // default 2 weeks per completed year
    pub cash_rounding_unit: i64,    // 1 = exact, 250 = nearest 250 IQD
    pub usd_rate_iqd: i64,          // default 1310 IQD / USD reference
    pub eastern_digits: bool,
}

impl Default for ComplianceProfile {
    fn default() -> Self {
        Self {
            company_name_ar: "شركة سوبرا للأعمال".to_string(),
            company_name_en: "Supra Business Co.".to_string(),
            standard_daily_hours: 8,
            standard_work_days_per_month: 26,
            annual_leave_days: 21,
            employer_ss_bps: 1200,
            employee_ss_bps: 500,
            overtime_weekday_bps: 15_000,
            overtime_holiday_bps: 20_000,
            eos_weeks_per_year: 2,
            cash_rounding_unit: 250,
            usd_rate_iqd: 1310,
            eastern_digits: false,
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct DashboardSummary {
    pub active_employees: i64,
    pub present_today: i64,
    pub absent_or_late_today: i64,
    pub pending_leave_requests: i64,
    pub monthly_payroll_est_iqd: Iqd,
    pub active_loans_remaining_iqd: Iqd,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AuditLogEntry {
    pub id: String,
    pub actor_user_id: Option<String>,
    pub action: String,
    pub entity_type: String,
    pub entity_id: Option<String>,
    pub created_at: String,
}
