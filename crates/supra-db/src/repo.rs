use std::collections::HashMap;
use std::path::Path;

use chrono::{Datelike, Utc};
use rusqlite::{params, OptionalExtension};
use supra_core::{
    calculate_employee_payroll, validate_new_employee, ComplianceProfile, DashboardSummary,
    Employee, EmployeePayrollInput, EmploymentStatus, Iqd, NewEmployeeInput, PayrollItemSummary,
    PayrollRun, PayrollStatus,
};
use uuid::Uuid;

use crate::audit::record_audit;
use crate::auth::verify_password;
use crate::backup::backup_and_verify;
use crate::connection::Database;
use crate::error::DbError;

impl Database {
    /// Authenticates a local user by username and Argon2id password.
    pub fn authenticate(
        &self,
        username: &str,
        password: &str,
    ) -> Result<Option<(String, String)>, DbError> {
        let row: Option<(String, String, String, i64)> = self
            .conn()
            .query_row(
                "SELECT id, display_name, password_hash, is_active FROM users WHERE username = ?1",
                params![username.trim()],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
            )
            .optional()?;

        if let Some((id, display_name, hash, is_active)) = row {
            if is_active == 1 && verify_password(password, &hash)? {
                let now = Utc::now().to_rfc3339();
                self.conn().execute(
                    "UPDATE users SET last_login_at = ?1 WHERE id = ?2",
                    params![now, id],
                )?;
                return Ok(Some((id, display_name)));
            }
        }
        Ok(None)
    }

    /// Loads the active company compliance profile.
    pub fn get_compliance_profile(&self) -> Result<ComplianceProfile, DbError> {
        let json: Option<String> = self
            .conn()
            .query_row(
                "SELECT config_json FROM compliance_profiles WHERE id = 'default'",
                [],
                |r| r.get(0),
            )
            .optional()?;
        match json {
            Some(j) => Ok(serde_json::from_str(&j)?),
            None => Ok(ComplianceProfile::default()),
        }
    }

    /// Saves the active company compliance profile and writes an audit entry.
    pub fn save_compliance_profile(
        &mut self,
        actor_user_id: Option<&str>,
        profile: &ComplianceProfile,
    ) -> Result<(), DbError> {
        let prev = self.get_compliance_profile()?;
        let json = serde_json::to_string(profile)?;
        let now = Utc::now().to_rfc3339();
        let tx = self.conn_mut().transaction()?;
        tx.execute(
            "INSERT INTO compliance_profiles (id, config_json, updated_at)
             VALUES ('default', ?1, ?2)
             ON CONFLICT(id) DO UPDATE SET config_json = excluded.config_json, updated_at = excluded.updated_at",
            params![json, now],
        )?;
        record_audit(
            &tx,
            actor_user_id,
            "settings.update_compliance",
            "compliance_profiles",
            Some("default"),
            Some(&prev),
            Some(profile),
        )?;
        tx.commit()?;
        Ok(())
    }

    /// Creates a new employee along with their initial active contract inside one transaction.
    pub fn create_employee(
        &mut self,
        actor_user_id: Option<&str>,
        input: &NewEmployeeInput,
    ) -> Result<String, DbError> {
        validate_new_employee(input)?;
        let emp_id = Uuid::now_v7().to_string();
        let contract_id = Uuid::now_v7().to_string();
        let now = Utc::now().to_rfc3339();

        let tx = self.conn_mut().transaction()?;
        let default_branch: Option<String> = tx
            .query_row("SELECT id FROM branches LIMIT 1", [], |r| r.get(0))
            .optional()?;

        tx.execute(
            "INSERT INTO employees (
                id, employee_code, full_name_ar, full_name_en, gender,
                national_id_no, phone_primary, branch_id, department_id, job_title_id,
                hire_date, employment_status, payment_method, is_deleted, created_at, updated_at
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, 'active', ?12, 0, ?13, ?13)",
            params![
                emp_id,
                input.employee_code.trim(),
                input.full_name_ar.trim(),
                input.full_name_en.trim(),
                input.gender,
                input
                    .national_id_no
                    .as_deref()
                    .filter(|s| !s.trim().is_empty()),
                input
                    .phone_primary
                    .as_deref()
                    .filter(|s| !s.trim().is_empty()),
                default_branch,
                input.department_id.as_deref(),
                input.job_title_id.as_deref(),
                input.hire_date.trim(),
                input.payment_method.trim(),
                now
            ],
        )?;

        tx.execute(
            "INSERT INTO contracts (
                id, employee_id, contract_type, start_date, basic_salary_iqd,
                work_hours_per_day, work_days_per_week, ss_enrolled, is_current, created_at
             ) VALUES (?1, ?2, 'indefinite', ?3, ?4, 8, 6, ?5, 1, ?6)",
            params![
                contract_id,
                emp_id,
                input.hire_date.trim(),
                input.basic_salary_iqd.amount(),
                i64::from(input.ss_enrolled),
                now
            ],
        )?;

        record_audit(
            &tx,
            actor_user_id,
            "employee.create",
            "employees",
            Some(&emp_id),
            None::<&NewEmployeeInput>,
            Some(input),
        )?;
        tx.commit()?;
        Ok(emp_id)
    }

    /// Searches active employees by code, Arabic name, English name, or national ID.
    pub fn list_employees(&self, search_query: &str) -> Result<Vec<Employee>, DbError> {
        let pattern = format!("%{}%", search_query.trim());
        let mut stmt = self.conn().prepare(
            "SELECT
                e.id, e.employee_code, e.full_name_ar, e.full_name_en, e.gender,
                e.birth_date, e.national_id_no, e.social_security_no, e.phone_primary, e.email,
                e.branch_id, e.department_id, e.job_title_id,
                COALESCE(d.name_ar, ''), COALESCE(d.name_en, ''),
                COALESCE(j.name_ar, ''), COALESCE(j.name_en, ''),
                COALESCE(c.basic_salary_iqd, 0), COALESCE(c.ss_enrolled, 1),
                e.hire_date, e.termination_date, e.employment_status,
                e.payment_method, e.bank_account_ref
             FROM employees e
             LEFT JOIN departments d ON d.id = e.department_id
             LEFT JOIN job_titles j ON j.id = e.job_title_id
             LEFT JOIN contracts c ON c.employee_id = e.id AND c.is_current = 1
             WHERE e.is_deleted = 0
               AND (?1 = '%%'
                    OR e.employee_code LIKE ?1
                    OR e.full_name_ar LIKE ?1
                    OR e.full_name_en LIKE ?1
                    OR COALESCE(e.national_id_no, '') LIKE ?1)
             ORDER BY e.employee_code ASC
             LIMIT 500",
        )?;

        let rows = stmt.query_map(params![pattern], |r| {
            Ok(Employee {
                id: r.get(0)?,
                employee_code: r.get(1)?,
                full_name_ar: r.get(2)?,
                full_name_en: r.get(3)?,
                gender: r.get(4)?,
                birth_date: r.get(5)?,
                national_id_no: r.get(6)?,
                social_security_no: r.get(7)?,
                phone_primary: r.get(8)?,
                email: r.get(9)?,
                branch_id: r.get(10)?,
                department_id: r.get(11)?,
                job_title_id: r.get(12)?,
                department_name_ar: r.get(13)?,
                department_name_en: r.get(14)?,
                job_title_ar: r.get(15)?,
                job_title_en: r.get(16)?,
                basic_salary_iqd: Iqd(r.get(17)?),
                ss_enrolled: r.get::<_, i64>(18)? == 1,
                hire_date: r.get(19)?,
                termination_date: r.get(20)?,
                employment_status: EmploymentStatus::from_db(&r.get::<_, String>(21)?),
                payment_method: r.get(22)?,
                bank_account_ref: r.get(23)?,
            })
        })?;

        let mut list = Vec::new();
        for item in rows {
            list.push(item?);
        }
        Ok(list)
    }

    /// Computes KPI metrics for the Executive Dashboard.
    pub fn dashboard_summary(&self) -> Result<DashboardSummary, DbError> {
        let today = Utc::now().format("%Y-%m-%d").to_string();
        let active_employees: i64 = self.conn().query_row(
            "SELECT COUNT(*) FROM employees WHERE is_deleted = 0 AND employment_status IN ('active','probation','on_leave')",
            [],
            |r| r.get(0),
        )?;
        let present_today: i64 = self.conn().query_row(
            "SELECT COUNT(*) FROM attendance_logs WHERE work_date = ?1 AND status = 'present'",
            params![today],
            |r| r.get(0),
        )?;
        let absent_or_late_today: i64 = self.conn().query_row(
            "SELECT COUNT(*) FROM attendance_logs WHERE work_date = ?1 AND status IN ('absent','late')",
            params![today],
            |r| r.get(0),
        )?;
        let pending_leave_requests: i64 = self.conn().query_row(
            "SELECT COUNT(*) FROM leave_requests WHERE status = 'pending'",
            [],
            |r| r.get(0),
        )?;
        let monthly_est: i64 = self.conn().query_row(
            "SELECT COALESCE(SUM(c.basic_salary_iqd), 0)
             FROM employees e
             JOIN contracts c ON c.employee_id = e.id AND c.is_current = 1
             WHERE e.is_deleted = 0 AND e.employment_status IN ('active','probation','on_leave')",
            [],
            |r| r.get(0),
        )?;
        let loans_rem: i64 = self.conn().query_row(
            "SELECT COALESCE(SUM(remaining_iqd), 0) FROM loans WHERE status = 'active'",
            [],
            |r| r.get(0),
        )?;

        Ok(DashboardSummary {
            active_employees,
            present_today,
            absent_or_late_today,
            pending_leave_requests,
            monthly_payroll_est_iqd: Iqd(monthly_est),
            active_loans_remaining_iqd: Iqd(loans_rem),
        })
    }

    /// Creates and calculates a new monthly payroll run inside a single ACID transaction.
    pub fn generate_payroll_run(
        &mut self,
        actor_user_id: Option<&str>,
        year: i32,
        month: u32,
    ) -> Result<PayrollRun, DbError> {
        let profile = self.get_compliance_profile()?;
        let employees = self.list_employees("")?;

        let run_id = Uuid::now_v7().to_string();
        let now = Utc::now().to_rfc3339();

        let tx = self.conn_mut().transaction()?;

        // Load pay_component code -> id map
        let mut comp_ids: HashMap<String, String> = HashMap::new();
        {
            let mut stmt = tx.prepare("SELECT code, id FROM pay_components")?;
            let rows =
                stmt.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))?;
            for row in rows {
                let (code, id) = row?;
                comp_ids.insert(code, id);
            }
        }

        let mut total_gross = Iqd::ZERO;
        let mut total_deduct = Iqd::ZERO;
        let mut total_net = Iqd::ZERO;
        let mut total_emp_ss = Iqd::ZERO;
        let mut total_er_ss = Iqd::ZERO;

        tx.execute(
            "INSERT INTO payroll_runs (
                id, period_year, period_month, status, usd_rate_iqd, cash_rounding_unit, created_at
             ) VALUES (?1, ?2, ?3, 'review', ?4, ?5, ?6)",
            params![
                run_id,
                year,
                i64::from(month),
                profile.usd_rate_iqd,
                profile.cash_rounding_unit,
                now
            ],
        )?;

        for emp in &employees {
            if emp.employment_status == EmploymentStatus::Terminated {
                continue;
            }
            // Fetch active loan installment if any
            let loan: Option<(i64, i64)> = tx
                .query_row(
                    "SELECT monthly_install_iqd, remaining_iqd
                     FROM loans
                     WHERE employee_id = ?1 AND status = 'active'
                     ORDER BY created_at ASC LIMIT 1",
                    params![emp.id],
                    |r| Ok((r.get(0)?, r.get(1)?)),
                )
                .optional()?;
            let (install, remaining) = loan.unwrap_or((0, 0));

            let input = EmployeePayrollInput {
                employee_id: emp.id.clone(),
                basic_salary_iqd: emp.basic_salary_iqd,
                fixed_allowances_iqd: Iqd::ZERO,
                ss_enrolled: emp.ss_enrolled,
                overtime_weekday_minutes: 0,
                overtime_holiday_minutes: 0,
                unpaid_leave_days: 0,
                late_minutes: 0,
                active_loan_installment_iqd: Iqd(install),
                active_loan_remaining_iqd: Iqd(remaining),
                previous_net_iqd: None,
            };

            let result = calculate_employee_payroll(&input, &profile)?;
            let item_id = Uuid::now_v7().to_string();

            tx.execute(
                "INSERT INTO payroll_items (
                    id, run_id, employee_id, gross_iqd, deductions_iqd,
                    rounding_delta_iqd, net_iqd, employer_ss_iqd, anomaly_flag
                 ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
                params![
                    item_id,
                    run_id,
                    emp.id,
                    result.gross_iqd.amount(),
                    result.deductions_iqd.amount(),
                    result.rounding_delta_iqd.amount(),
                    result.net_iqd.amount(),
                    result.employer_ss_iqd.amount(),
                    result.anomaly_flag
                ],
            )?;

            for line in &result.lines {
                if let Some(comp_id) = comp_ids.get(&line.code) {
                    tx.execute(
                        "INSERT INTO payroll_lines (id, item_id, component_id, amount_iqd, meta_json)
                         VALUES (?1, ?2, ?3, ?4, '{}')",
                        params![
                            Uuid::now_v7().to_string(),
                            item_id,
                            comp_id,
                            line.amount_iqd.amount()
                        ],
                    )?;
                }
            }

            total_gross = total_gross.checked_add(result.gross_iqd)?;
            total_deduct = total_deduct.checked_add(result.deductions_iqd)?;
            total_net = total_net.checked_add(result.net_iqd)?;
            total_emp_ss = total_emp_ss.checked_add(result.employee_ss_iqd)?;
            total_er_ss = total_er_ss.checked_add(result.employer_ss_iqd)?;
        }

        tx.execute(
            "UPDATE payroll_runs
             SET total_gross_iqd = ?1, total_deduct_iqd = ?2, total_net_iqd = ?3,
                 total_emp_ss_iqd = ?4, total_er_ss_iqd = ?5
             WHERE id = ?6",
            params![
                total_gross.amount(),
                total_deduct.amount(),
                total_net.amount(),
                total_emp_ss.amount(),
                total_er_ss.amount(),
                run_id
            ],
        )?;

        let run = PayrollRun {
            id: run_id.clone(),
            period_year: year,
            period_month: month,
            status: PayrollStatus::Review,
            usd_rate_iqd: Some(profile.usd_rate_iqd),
            cash_rounding_unit: profile.cash_rounding_unit,
            total_gross_iqd: total_gross,
            total_deduct_iqd: total_deduct,
            total_net_iqd: total_net,
            total_emp_ss_iqd: total_emp_ss,
            total_er_ss_iqd: total_er_ss,
            created_at: now,
        };

        record_audit(
            &tx,
            actor_user_id,
            "payroll.generate",
            "payroll_runs",
            Some(&run_id),
            None::<&PayrollRun>,
            Some(&run),
        )?;
        tx.commit()?;
        Ok(run)
    }

    /// Loads items for the latest payroll run, if one exists.
    pub fn latest_payroll_items(
        &self,
    ) -> Result<(Option<PayrollRun>, Vec<PayrollItemSummary>), DbError> {
        let run: Option<PayrollRun> = self
            .conn()
            .query_row(
                "SELECT id, period_year, period_month, status, usd_rate_iqd, cash_rounding_unit,
                        total_gross_iqd, total_deduct_iqd, total_net_iqd, total_emp_ss_iqd,
                        total_er_ss_iqd, created_at
                 FROM payroll_runs
                 ORDER BY created_at DESC LIMIT 1",
                [],
                |r| {
                    Ok(PayrollRun {
                        id: r.get(0)?,
                        period_year: r.get(1)?,
                        period_month: r.get::<_, i64>(2)? as u32,
                        status: PayrollStatus::from_db(&r.get::<_, String>(3)?),
                        usd_rate_iqd: r.get(4)?,
                        cash_rounding_unit: r.get(5)?,
                        total_gross_iqd: Iqd(r.get(6)?),
                        total_deduct_iqd: Iqd(r.get(7)?),
                        total_net_iqd: Iqd(r.get(8)?),
                        total_emp_ss_iqd: Iqd(r.get(9)?),
                        total_er_ss_iqd: Iqd(r.get(10)?),
                        created_at: r.get(11)?,
                    })
                },
            )
            .optional()?;

        let Some(run_val) = run else {
            return Ok((None, Vec::new()));
        };

        let mut stmt = self.conn().prepare(
            "SELECT
                pi.id, pi.run_id, pi.employee_id, e.employee_code,
                e.full_name_ar, e.full_name_en,
                COALESCE(d.name_ar, ''), COALESCE(d.name_en, ''),
                pi.gross_iqd, pi.deductions_iqd, pi.rounding_delta_iqd,
                pi.net_iqd, pi.employer_ss_iqd, pi.anomaly_flag
             FROM payroll_items pi
             JOIN employees e ON e.id = pi.employee_id
             LEFT JOIN departments d ON d.id = e.department_id
             WHERE pi.run_id = ?1
             ORDER BY e.employee_code ASC",
        )?;

        let rows = stmt.query_map(params![run_val.id], |r| {
            Ok(PayrollItemSummary {
                id: r.get(0)?,
                run_id: r.get(1)?,
                employee_id: r.get(2)?,
                employee_code: r.get(3)?,
                employee_name_ar: r.get(4)?,
                employee_name_en: r.get(5)?,
                department_name_ar: r.get(6)?,
                department_name_en: r.get(7)?,
                gross_iqd: Iqd(r.get(8)?),
                deductions_iqd: Iqd(r.get(9)?),
                rounding_delta_iqd: Iqd(r.get(10)?),
                net_iqd: Iqd(r.get(11)?),
                employer_ss_iqd: Iqd(r.get(12)?),
                anomaly_flag: r.get(13)?,
            })
        })?;

        let mut items = Vec::new();
        for item in rows {
            items.push(item?);
        }
        Ok((Some(run_val), items))
    }

    /// Creates a verified backup of the current WAL database.
    pub fn backup_to(&self, dest_path: &Path) -> Result<(), DbError> {
        backup_and_verify(self.conn(), dest_path)
    }

    /// Returns the current UTC year and month tuple.
    pub fn current_period() -> (i32, u32) {
        let now = Utc::now();
        (now.year(), now.month())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn migration_employee_and_payroll_roundtrip() {
        let mut db = Database::open_in_memory().unwrap();
        assert!(db.authenticate("admin", "ChangeMe!2026").unwrap().is_some());
        assert!(db.authenticate("admin", "bad").unwrap().is_none());

        db.create_employee(
            None,
            &NewEmployeeInput {
                employee_code: "EMP-101".into(),
                full_name_ar: "سارة محمد كريم".into(),
                full_name_en: "Sara Mohammed Karim".into(),
                gender: "F".into(),
                national_id_no: Some("199212345678".into()),
                phone_primary: Some("07701112233".into()),
                department_id: None,
                job_title_id: None,
                hire_date: "2024-05-01".into(),
                basic_salary_iqd: Iqd(1_500_000),
                ss_enrolled: true,
                payment_method: "bank".into(),
            },
        )
        .unwrap();

        let emps = db.list_employees("سارة").unwrap();
        assert_eq!(emps.len(), 1);
        assert_eq!(emps[0].basic_salary_iqd, Iqd(1_500_000));

        let run = db.generate_payroll_run(None, 2026, 12).unwrap();
        assert_eq!(run.total_gross_iqd, Iqd(1_500_000));
        assert_eq!(run.total_emp_ss_iqd, Iqd(75_000));
        assert_eq!(run.total_er_ss_iqd, Iqd(180_000));
        assert_eq!(run.total_net_iqd, Iqd(1_425_000));
    }
}
