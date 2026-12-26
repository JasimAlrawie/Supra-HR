//! SQLite persistence: WAL mode, migrations, repositories, Argon2id auth,
//! audit log, online backup, and the payroll run that ties core math to data.

pub mod schema;

use argon2::{
    password_hash::{PasswordHash, PasswordHasher, PasswordVerifier, SaltString},
    Argon2,
};
use rand_core::OsRng;
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use std::path::Path;
use std::time::Duration;
use supra_core::attendance::{compute as compute_attendance, parse_hhmm, Shift};
use supra_core::models::Employee;
use supra_core::payroll::{calculate, overtime_pay, PayrollInput, PayrollPolicy};
use supra_core::{Iqd, MoneyError};
use thiserror::Error;
use uuid::Uuid;

#[derive(Debug, Error)]
pub enum DbError {
    #[error(transparent)]
    Sqlite(#[from] rusqlite::Error),
    #[error(transparent)]
    Money(#[from] MoneyError),
    #[error("{0}")]
    Message(String),
}
pub type Result<T> = std::result::Result<T, DbError>;

fn msg(s: &str) -> DbError {
    DbError::Message(s.to_string())
}
pub fn now_iso() -> String {
    chrono::Utc::now().to_rfc3339()
}
pub fn today_iso() -> String {
    chrono::Local::now().format("%Y-%m-%d").to_string()
}
fn new_id() -> String {
    Uuid::now_v7().to_string()
}

pub fn hash_password(password: &str) -> Result<String> {
    let salt = SaltString::generate(&mut OsRng);
    Argon2::default()
        .hash_password(password.as_bytes(), &salt)
        .map(|h| h.to_string())
        .map_err(|e| DbError::Message(e.to_string()))
}
pub fn verify_password(password: &str, hash: &str) -> bool {
    match PasswordHash::new(hash) {
        Ok(parsed) => Argon2::default()
            .verify_password(password.as_bytes(), &parsed)
            .is_ok(),
        Err(_) => false,
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UserRecord {
    pub id: String,
    pub username: String,
    pub display_name: String,
    pub role_code: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct NewEmployee {
    pub employee_code: String,
    pub full_name_ar: String,
    pub full_name_en: String,
    pub gender: String,
    pub phone_primary: String,
    pub department_code: String,
    pub basic_salary_iqd: i64,
    pub allowances_iqd: i64,
    pub hire_date: String,
    pub bank_account_ref: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct DashboardStats {
    pub total_employees: i64,
    pub present_today: i64,
    pub late_or_absent_today: i64,
    pub pending_leave: i64,
    pub estimated_payroll_iqd: i64,
    pub expiring_documents: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AttendanceRecord {
    pub id: String,
    pub employee_code: String,
    pub full_name_ar: String,
    pub work_date: String,
    pub check_in_at: String,
    pub check_out_at: String,
    pub worked_minutes: i64,
    pub late_minutes: i64,
    pub overtime_minutes: i64,
    pub status: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LeaveRecord {
    pub id: String,
    pub employee_code: String,
    pub full_name_ar: String,
    pub leave_type_ar: String,
    pub leave_type_en: String,
    pub start_date: String,
    pub end_date: String,
    pub days_count: f64,
    pub status: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LoanRecord {
    pub id: String,
    pub employee_code: String,
    pub full_name_ar: String,
    pub principal_iqd: i64,
    pub monthly_install_iqd: i64,
    pub remaining_iqd: i64,
    pub status: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PayrollItemRecord {
    pub employee_id: String,
    pub employee_code: String,
    pub full_name_ar: String,
    pub full_name_en: String,
    pub bank_account_ref: String,
    pub gross_iqd: i64,
    pub deductions_iqd: i64,
    pub employee_ss_iqd: i64,
    pub loan_deduction_iqd: i64,
    pub overtime_iqd: i64,
    pub rounding_delta_iqd: i64,
    pub net_iqd: i64,
    pub employer_ss_iqd: i64,
    pub anomalies: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PayrollSummary {
    pub run_id: String,
    pub period_year: i64,
    pub period_month: i64,
    pub status: String,
    pub total_gross_iqd: i64,
    pub total_deduct_iqd: i64,
    pub total_net_iqd: i64,
    pub total_emp_ss_iqd: i64,
    pub total_er_ss_iqd: i64,
    pub items: Vec<PayrollItemRecord>,
}

pub struct Db {
    conn: Connection,
}

impl Db {
    pub fn open(path: &Path) -> Result<Self> {
        if let Some(parent) = path.parent() {
            if !parent.as_os_str().is_empty() {
                std::fs::create_dir_all(parent)
                    .map_err(|e| DbError::Message(e.to_string()))?;
            }
        }
        let conn = Connection::open(path)?;
        Self::init(conn)
    }

    pub fn open_in_memory() -> Result<Self> {
        Self::init(Connection::open_in_memory()?)
    }

    fn init(conn: Connection) -> Result<Self> {
        conn.execute_batch(
            "PRAGMA foreign_keys = ON;
             PRAGMA journal_mode = WAL;
             PRAGMA synchronous = NORMAL;
             PRAGMA busy_timeout = 5000;",
        )?;
        conn.execute_batch(schema::SCHEMA)?;
        let mut db = Db { conn };
        db.seed_defaults()?;
        Ok(db)
    }

    fn seed_defaults(&mut self) -> Result<()> {
        let now = now_iso();
        let tx = self.conn.transaction()?;
        tx.execute(
            "INSERT OR IGNORE INTO branches(id,code,name_ar,name_en,governorate,created_at,updated_at)
             VALUES('branch-hq','HQ','المقر الرئيسي','Head Office','Baghdad',?1,?1)",
            params![now],
        )?;
        for (id, code, ar, en) in [
            ("dept-admin", "ADMIN", "الإدارة", "Administration"),
            ("dept-hr", "HR", "الموارد البشرية", "Human Resources"),
            ("dept-fin", "FIN", "المالية", "Finance"),
            ("dept-ops", "OPS", "العمليات", "Operations"),
            ("dept-sales", "SALES", "المبيعات", "Sales"),
        ] {
            tx.execute(
                "INSERT OR IGNORE INTO departments(id,branch_id,code,name_ar,name_en)
                 VALUES(?1,'branch-hq',?2,?3,?4)",
                params![id, code, ar, en],
            )?;
        }
        for (id, code, ar, en) in [
            ("job-mgr", "MGR", "مدير", "Manager"),
            ("job-emp", "EMP", "موظف", "Employee"),
            ("job-acct", "ACCT", "محاسب", "Accountant"),
            ("job-tech", "TECH", "فني", "Technician"),
        ] {
            tx.execute(
                "INSERT OR IGNORE INTO job_titles(id,code,name_ar,name_en) VALUES(?1,?2,?3,?4)",
                params![id, code, ar, en],
            )?;
        }
        for (id, code, ar, en, paid, days) in [
            ("leave-annual", "ANNUAL", "إجازة سنوية", "Annual Leave", 1, 21.0),
            ("leave-sick", "SICK", "إجازة مرضية", "Sick Leave", 1, 30.0),
            ("leave-unpaid", "UNPAID", "إجازة بدون راتب", "Unpaid Leave", 0, 0.0),
            ("leave-maternity", "MATERNITY", "إجازة أمومة", "Maternity Leave", 1, 0.0),
        ] {
            tx.execute(
                "INSERT OR IGNORE INTO leave_types(id,code,name_ar,name_en,is_paid,annual_days)
                 VALUES(?1,?2,?3,?4,?5,?6)",
                params![id, code, ar, en, paid, days],
            )?;
        }
        for (id, code, ar, en, kind, sort) in [
            ("comp-basic", "BASIC", "الراتب الأساسي", "Basic Salary", "earning", 10),
            ("comp-allow", "ALLOW", "المخصصات", "Allowances", "earning", 20),
            ("comp-overtime", "OVERTIME", "العمل الإضافي", "Overtime", "earning", 30),
            ("comp-bonus", "BONUS", "مكافأة", "Bonus", "earning", 40),
            ("comp-ss-emp", "SS_EMP", "ضمان الموظف", "Employee SS", "deduction", 50),
            ("comp-loan", "LOAN", "استقطاع سلفة", "Loan Deduction", "deduction", 60),
            ("comp-absence", "ABSENCE", "استقطاع غياب", "Absence Deduction", "deduction", 70),
            ("comp-tax", "TAX", "ضريبة الدخل", "Income Tax", "deduction", 80),
            ("comp-ss-er", "SS_ER", "ضمان صاحب العمل", "Employer SS", "employer_contribution", 90),
        ] {
            tx.execute(
                "INSERT OR IGNORE INTO pay_components(id,code,name_ar,name_en,kind,sort_order)
                 VALUES(?1,?2,?3,?4,?5,?6)",
                params![id, code, ar, en, kind, sort],
            )?;
        }
        for (id, code, ar, en, perms) in [
            ("role-admin", "super_admin", "مدير النظام", "Super Admin", "[\"*\"]"),
            ("role-hr", "hr_manager", "مدير الموارد البشرية", "HR Manager",
             "[\"employee.view\",\"employee.create\",\"employee.edit\",\"leave.approve\",\"salary.reveal\"]"),
            ("role-payroll", "payroll_officer", "مسؤول الرواتب", "Payroll Officer",
             "[\"payroll.view\",\"payroll.lock\",\"salary.reveal\"]"),
            ("role-auditor", "auditor", "مدقق", "Read-Only Auditor",
             "[\"employee.view\",\"payroll.view\",\"audit.view\"]"),
        ] {
            tx.execute(
                "INSERT OR IGNORE INTO roles(id,code,name_ar,name_en,permissions_json)
                 VALUES(?1,?2,?3,?4,?5)",
                params![id, code, ar, en, perms],
            )?;
        }
        tx.execute(
            "INSERT OR IGNORE INTO shifts(id,name_ar,name_en,start_minute,end_minute,grace_minutes)
             VALUES('shift-default','الدوام الصباحي','Morning Shift',480,960,15)",
            [],
        )?;
        tx.execute(
            "INSERT OR IGNORE INTO compliance_profiles
             (id,name_ar,name_en,employee_ss_bps,employer_ss_bps,is_default)
             VALUES('profile-iq-private','القطاع الخاص العراقي','Iraq Private Sector',500,1200,1)",
            [],
        )?;
        for (key, value) in [
            ("company_name_ar", "شركتي"),
            ("company_name_en", "My Company"),
            ("language", "ar"),
            ("theme", "light"),
            ("cash_rounding_unit", "1"),
        ] {
            tx.execute(
                "INSERT OR IGNORE INTO app_settings(key,value) VALUES(?1,?2)",
                params![key, value],
            )?;
        }
        tx.commit()?;

        let user_count: i64 =
            self.conn.query_row("SELECT COUNT(*) FROM users", [], |r| r.get(0))?;
        if user_count == 0 {
            // First-run administrator. The UI and README instruct changing
            // this password immediately in Settings.
            let hash = hash_password("Admin@123")?;
            self.conn.execute(
                "INSERT INTO users(id,username,display_name,password_hash,role_id)
                 VALUES(?1,'admin','Administrator',?2,'role-admin')",
                params![new_id(), hash],
            )?;
        }
        Ok(())
    }

    pub fn audit(
        &self,
        actor: Option<&str>,
        action: &str,
        entity_type: &str,
        entity_id: Option<&str>,
        after_json: Option<&str>,
    ) -> Result<()> {
        self.conn.execute(
            "INSERT INTO audit_logs(id,actor_user_id,action,entity_type,entity_id,after_json,created_at)
             VALUES(?1,?2,?3,?4,?5,?6,?7)",
            params![new_id(), actor, action, entity_type, entity_id, after_json, now_iso()],
        )?;
        Ok(())
    }

    pub fn login(&mut self, username: &str, password: &str) -> Result<Option<UserRecord>> {
        let row = self
            .conn
            .query_row(
                "SELECT u.id,u.username,u.display_name,u.password_hash,r.code
                 FROM users u JOIN roles r ON r.id=u.role_id
                 WHERE u.username=?1 AND u.is_active=1",
                params![username.trim()],
                |r| {
                    Ok((
                        r.get::<_, String>(0)?,
                        r.get::<_, String>(1)?,
                        r.get::<_, String>(2)?,
                        r.get::<_, String>(3)?,
                        r.get::<_, String>(4)?,
                    ))
                },
            )
            .optional()?;
        let Some((id, username, display_name, hash, role_code)) = row else {
            return Ok(None);
        };
        if !verify_password(password, &hash) {
            return Ok(None);
        }
        self.conn.execute(
            "UPDATE users SET last_login_at=?1 WHERE id=?2",
            params![now_iso(), id],
        )?;
        Ok(Some(UserRecord { id, username, display_name, role_code }))
    }

    pub fn change_password(&mut self, username: &str, current: &str, new: &str) -> Result<bool> {
        if new.len() < 8 {
            return Err(msg("password_too_short"));
        }
        if self.login(username, current)?.is_none() {
            return Ok(false);
        }
        let hash = hash_password(new)?;
        self.conn.execute(
            "UPDATE users SET password_hash=?1 WHERE username=?2",
            params![hash, username.trim()],
        )?;
        Ok(true)
    }

    pub fn get_setting(&self, key: &str) -> Result<Option<String>> {
        Ok(self
            .conn
            .query_row("SELECT value FROM app_settings WHERE key=?1", params![key], |r| {
                r.get(0)
            })
            .optional()?)
    }
    pub fn set_setting(&self, key: &str, value: &str) -> Result<()> {
        self.conn.execute(
            "INSERT INTO app_settings(key,value) VALUES(?1,?2)
             ON CONFLICT(key) DO UPDATE SET value=excluded.value",
            params![key, value],
        )?;
        Ok(())
    }

    pub fn create_employee(&mut self, input: &NewEmployee) -> Result<String> {
        if input.employee_code.trim().is_empty() || input.full_name_ar.trim().is_empty() {
            return Err(msg("error.required"));
        }
        if input.basic_salary_iqd < 0 || input.allowances_iqd < 0 {
            return Err(msg("error.invalid_amount"));
        }
        let dept_id: Option<String> = self
            .conn
            .query_row(
                "SELECT id FROM departments WHERE code=?1",
                params![input.department_code.trim().to_ascii_uppercase()],
                |r| r.get(0),
            )
            .optional()?;
        let id = new_id();
        let now = now_iso();
        let hire = if input.hire_date.trim().is_empty() {
            today_iso()
        } else {
            input.hire_date.trim().to_string()
        };
        let gender = if input.gender.eq_ignore_ascii_case("F") { "F" } else { "M" };
        let tx = self.conn.transaction()?;
        tx.execute(
            "INSERT INTO employees(id,employee_code,full_name_ar,full_name_en,gender,
             phone_primary,branch_id,department_id,job_title_id,hire_date,
             employment_status,bank_account_ref,created_at,updated_at)
             VALUES(?1,?2,?3,?4,?5,?6,'branch-hq',?7,'job-emp',?8,'active',?9,?10,?10)",
            params![
                id,
                input.employee_code.trim(),
                input.full_name_ar.trim(),
                input.full_name_en.trim(),
                gender,
                input.phone_primary.trim(),
                dept_id,
                hire,
                input.bank_account_ref.trim(),
                now
            ],
        )?;
        tx.execute(
            "INSERT INTO contracts(id,employee_id,start_date,basic_salary_iqd,allowances_iqd,created_at)
             VALUES(?1,?2,?3,?4,?5,?6)",
            params![new_id(), id, hire, input.basic_salary_iqd, input.allowances_iqd, now],
        )?;
        tx.commit()?;
        self.audit(None, "employee.create", "employee", Some(&id), None)?;
        Ok(id)
    }

    pub fn list_employees(&self, search: &str, limit: i64) -> Result<Vec<Employee>> {
        let pattern = format!("%{}%", search.trim());
        let mut stmt = self.conn.prepare(
            "SELECT e.id,e.employee_code,e.full_name_ar,e.full_name_en,e.gender,
                    e.national_id_no,e.phone_primary,e.email,
                    COALESCE(d.name_ar,''),COALESCE(d.name_en,''),
                    COALESCE(j.name_ar,''),COALESCE(j.name_en,''),
                    e.hire_date,e.employment_status,
                    COALESCE(c.basic_salary_iqd,0),COALESCE(c.allowances_iqd,0),
                    e.bank_account_ref
             FROM employees e
             LEFT JOIN departments d ON d.id=e.department_id
             LEFT JOIN job_titles j ON j.id=e.job_title_id
             LEFT JOIN contracts c ON c.employee_id=e.id AND c.is_current=1
             WHERE e.is_deleted=0 AND (?1='%%' OR e.full_name_ar LIKE ?1
                    OR e.full_name_en LIKE ?1 OR e.employee_code LIKE ?1)
             ORDER BY e.employee_code LIMIT ?2",
        )?;
        let rows = stmt.query_map(params![pattern, limit], |r| {
            Ok(Employee {
                id: r.get(0)?,
                employee_code: r.get(1)?,
                full_name_ar: r.get(2)?,
                full_name_en: r.get(3)?,
                gender: r.get(4)?,
                national_id_no: r.get(5)?,
                phone_primary: r.get(6)?,
                email: r.get(7)?,
                department_name_ar: r.get(8)?,
                department_name_en: r.get(9)?,
                job_title_ar: r.get(10)?,
                job_title_en: r.get(11)?,
                hire_date: r.get(12)?,
                employment_status: r.get(13)?,
                basic_salary_iqd: r.get(14)?,
                allowances_iqd: r.get(15)?,
                bank_account_ref: r.get(16)?,
            })
        })?;
        let mut out = Vec::new();
        for row in rows {
            out.push(row?);
        }
        Ok(out)
    }

    pub fn delete_employee(&mut self, id: &str) -> Result<()> {
        self.conn.execute(
            "UPDATE employees SET is_deleted=1,employment_status='terminated',updated_at=?1 WHERE id=?2",
            params![now_iso(), id],
        )?;
        self.audit(None, "employee.delete", "employee", Some(id), None)
    }

    fn employee_id_by_code(&self, code: &str) -> Result<String> {
        self.conn
            .query_row(
                "SELECT id FROM employees WHERE employee_code=?1 AND is_deleted=0",
                params![code.trim()],
                |r| r.get(0),
            )
            .optional()?
            .ok_or_else(|| msg("error.employee_not_found"))
    }

    pub fn dashboard_stats(&self, today: &str) -> Result<DashboardStats> {
        let one = |sql: &str, p: &str| -> Result<i64> {
            Ok(self.conn.query_row(sql, params![p], |r| r.get(0))?)
        };
        Ok(DashboardStats {
            total_employees: self.conn.query_row(
                "SELECT COUNT(*) FROM employees WHERE is_deleted=0 AND employment_status='active'",
                [],
                |r| r.get(0),
            )?,
            present_today: one(
                "SELECT COUNT(*) FROM attendance_logs WHERE work_date=?1 AND status IN ('present','late')",
                today,
            )?,
            late_or_absent_today: one(
                "SELECT COUNT(*) FROM attendance_logs WHERE work_date=?1 AND status IN ('late','absent')",
                today,
            )?,
            pending_leave: self.conn.query_row(
                "SELECT COUNT(*) FROM leave_requests WHERE status='pending'",
                [],
                |r| r.get(0),
            )?,
            estimated_payroll_iqd: self.conn.query_row(
                "SELECT COALESCE(SUM(c.basic_salary_iqd+c.allowances_iqd),0)
                 FROM contracts c JOIN employees e ON e.id=c.employee_id
                 WHERE c.is_current=1 AND e.is_deleted=0 AND e.employment_status='active'",
                [],
                |r| r.get(0),
            )?,
            expiring_documents: self.conn.query_row(
                "SELECT COUNT(*) FROM employee_documents
                 WHERE expiry_date IS NOT NULL AND expiry_date BETWEEN date('now') AND date('now','+60 days')",
                [],
                |r| r.get(0),
            )?,
        })
    }

    pub fn record_attendance(
        &mut self,
        employee_code: &str,
        work_date: &str,
        check_in: &str,
        check_out: &str,
    ) -> Result<AttendanceRecord> {
        let employee_id = self.employee_id_by_code(employee_code)?;
        let calc = compute_attendance(
            &Shift::default(),
            parse_hhmm(check_in),
            parse_hhmm(check_out),
        );
        let id = new_id();
        self.conn.execute(
            "INSERT INTO attendance_logs(id,employee_id,work_date,shift_id,check_in_at,check_out_at,
             worked_minutes,late_minutes,overtime_minutes,status,source)
             VALUES(?1,?2,?3,'shift-default',?4,?5,?6,?7,?8,?9,'manual')
             ON CONFLICT(employee_id,work_date) DO UPDATE SET
             check_in_at=excluded.check_in_at,check_out_at=excluded.check_out_at,
             worked_minutes=excluded.worked_minutes,late_minutes=excluded.late_minutes,
             overtime_minutes=excluded.overtime_minutes,status=excluded.status",
            params![
                id, employee_id, work_date, check_in, check_out,
                calc.worked_minutes, calc.late_minutes, calc.overtime_minutes, calc.status
            ],
        )?;
        self.audit(None, "attendance.record", "attendance", Some(&employee_id), None)?;
        Ok(AttendanceRecord {
            id,
            employee_code: employee_code.to_string(),
            full_name_ar: String::new(),
            work_date: work_date.to_string(),
            check_in_at: check_in.to_string(),
            check_out_at: check_out.to_string(),
            worked_minutes: calc.worked_minutes,
            late_minutes: calc.late_minutes,
            overtime_minutes: calc.overtime_minutes,
            status: calc.status,
        })
    }

    pub fn list_attendance(&self, limit: i64) -> Result<Vec<AttendanceRecord>> {
        let mut stmt = self.conn.prepare(
            "SELECT a.id,e.employee_code,e.full_name_ar,a.work_date,
                    COALESCE(a.check_in_at,''),COALESCE(a.check_out_at,''),
                    a.worked_minutes,a.late_minutes,a.overtime_minutes,a.status
             FROM attendance_logs a JOIN employees e ON e.id=a.employee_id
             ORDER BY a.work_date DESC,e.employee_code LIMIT ?1",
        )?;
        let rows = stmt.query_map(params![limit], |r| {
            Ok(AttendanceRecord {
                id: r.get(0)?, employee_code: r.get(1)?, full_name_ar: r.get(2)?,
                work_date: r.get(3)?, check_in_at: r.get(4)?, check_out_at: r.get(5)?,
                worked_minutes: r.get(6)?, late_minutes: r.get(7)?,
                overtime_minutes: r.get(8)?, status: r.get(9)?,
            })
        })?;
        let mut out = Vec::new();
        for row in rows { out.push(row?); }
        Ok(out)
    }

    pub fn create_leave(
        &mut self,
        employee_code: &str,
        leave_type_code: &str,
        start_date: &str,
        end_date: &str,
        reason: &str,
    ) -> Result<String> {
        let employee_id = self.employee_id_by_code(employee_code)?;
        let type_id: String = self
            .conn
            .query_row(
                "SELECT id FROM leave_types WHERE code=?1",
                params![leave_type_code.trim().to_ascii_uppercase()],
                |r| r.get(0),
            )
            .optional()?
            .ok_or_else(|| msg("leave_type_not_found"))?;
        let days = supra_core::leave::inclusive_days(start_date, end_date)
            .ok_or_else(|| msg("invalid_date_range"))?;
        let id = new_id();
        self.conn.execute(
            "INSERT INTO leave_requests(id,employee_id,leave_type_id,start_date,end_date,
             days_count,status,reason,created_at)
             VALUES(?1,?2,?3,?4,?5,?6,'pending',?7,?8)",
            params![id, employee_id, type_id, start_date, end_date, days as f64, reason, now_iso()],
        )?;
        self.audit(None, "leave.create", "leave_request", Some(&id), None)?;
        Ok(id)
    }

    pub fn list_leave(&self, limit: i64) -> Result<Vec<LeaveRecord>> {
        let mut stmt = self.conn.prepare(
            "SELECT l.id,e.employee_code,e.full_name_ar,t.name_ar,t.name_en,
                    l.start_date,l.end_date,l.days_count,l.status
             FROM leave_requests l
             JOIN employees e ON e.id=l.employee_id
             JOIN leave_types t ON t.id=l.leave_type_id
             ORDER BY l.created_at DESC LIMIT ?1",
        )?;
        let rows = stmt.query_map(params![limit], |r| {
            Ok(LeaveRecord {
                id: r.get(0)?, employee_code: r.get(1)?, full_name_ar: r.get(2)?,
                leave_type_ar: r.get(3)?, leave_type_en: r.get(4)?,
                start_date: r.get(5)?, end_date: r.get(6)?,
                days_count: r.get(7)?, status: r.get(8)?,
            })
        })?;
        let mut out = Vec::new();
        for row in rows { out.push(row?); }
        Ok(out)
    }

    pub fn decide_leave(&mut self, id: &str, approved: bool) -> Result<()> {
        let status = if approved { "approved" } else { "rejected" };
        self.conn.execute(
            "UPDATE leave_requests SET status=?1 WHERE id=?2 AND status='pending'",
            params![status, id],
        )?;
        self.audit(None, "leave.decide", "leave_request", Some(id), Some(status))
    }

    pub fn create_loan(
        &mut self,
        employee_code: &str,
        principal_iqd: i64,
        monthly_install_iqd: i64,
    ) -> Result<String> {
        if principal_iqd <= 0 || monthly_install_iqd <= 0 {
            return Err(msg("error.invalid_amount"));
        }
        let employee_id = self.employee_id_by_code(employee_code)?;
        let id = new_id();
        let period = chrono::Local::now().format("%Y-%m").to_string();
        self.conn.execute(
            "INSERT INTO loans(id,employee_id,principal_iqd,monthly_install_iqd,remaining_iqd,start_period,created_at)
             VALUES(?1,?2,?3,?4,?3,?5,?6)",
            params![id, employee_id, principal_iqd, monthly_install_iqd, period, now_iso()],
        )?;
        self.audit(None, "loan.create", "loan", Some(&id), None)?;
        Ok(id)
    }

    pub fn list_loans(&self, limit: i64) -> Result<Vec<LoanRecord>> {
        let mut stmt = self.conn.prepare(
            "SELECT l.id,e.employee_code,e.full_name_ar,l.principal_iqd,
                    l.monthly_install_iqd,l.remaining_iqd,l.status
             FROM loans l JOIN employees e ON e.id=l.employee_id
             ORDER BY l.created_at DESC LIMIT ?1",
        )?;
        let rows = stmt.query_map(params![limit], |r| {
            Ok(LoanRecord {
                id: r.get(0)?, employee_code: r.get(1)?, full_name_ar: r.get(2)?,
                principal_iqd: r.get(3)?, monthly_install_iqd: r.get(4)?,
                remaining_iqd: r.get(5)?, status: r.get(6)?,
            })
        })?;
        let mut out = Vec::new();
        for row in rows { out.push(row?); }
        Ok(out)
    }

    fn payroll_policy(&self, cash_rounding_unit: i64) -> Result<PayrollPolicy> {
        let (emp, er): (i64, i64) = self.conn.query_row(
            "SELECT employee_ss_bps,employer_ss_bps FROM compliance_profiles WHERE is_default=1",
            [],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )?;
        Ok(PayrollPolicy {
            employee_ss_bps: emp,
            employer_ss_bps: er,
            cash_rounding_unit: if cash_rounding_unit > 1 { cash_rounding_unit } else { 1 },
            ..Default::default()
        })
    }

    /// Calculate (or recalculate a draft) payroll for a period.
    /// Locked runs are never edited in place.
    pub fn run_payroll(
        &mut self,
        year: i64,
        month: i64,
        cash_rounding_unit: i64,
    ) -> Result<PayrollSummary> {
        if !(1..=12).contains(&month) {
            return Err(msg("invalid_month"));
        }
        let existing: Option<(String, String)> = self
            .conn
            .query_row(
                "SELECT id,status FROM payroll_runs WHERE period_year=?1 AND period_month=?2",
                params![year, month],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()?;
        if let Some((_, status)) = &existing {
            if status == "locked" {
                return Err(msg("error.payroll_locked"));
            }
        }
        let policy = self.payroll_policy(cash_rounding_unit)?;
        let period_prefix = format!("{year:04}-{month:02}");
        let employees = self.list_employees("", 100_000)?;
        let active: Vec<&Employee> = employees
            .iter()
            .filter(|e| e.employment_status == "active")
            .collect();

        struct Prepared {
            item: PayrollItemRecord,
            basic: i64,
            allowances: i64,
        }
        let mut prepared = Vec::new();
        for emp in &active {
            let (overtime_minutes, absent_days): (i64, i64) = self.conn.query_row(
                "SELECT COALESCE(SUM(overtime_minutes),0),
                        COALESCE(SUM(CASE WHEN status='absent' THEN 1 ELSE 0 END),0)
                 FROM attendance_logs WHERE employee_id=?1 AND work_date LIKE ?2",
                params![emp.id, format!("{period_prefix}%")],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )?;
            let (loan_due, loan_remaining): (i64, i64) = self.conn.query_row(
                "SELECT COALESCE(SUM(monthly_install_iqd),0),COALESCE(SUM(remaining_iqd),0)
                 FROM loans WHERE employee_id=?1 AND status='active'",
                params![emp.id],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )?;
            let ss_enrolled: i64 = self.conn.query_row(
                "SELECT COALESCE(MAX(ss_enrolled),1) FROM contracts
                 WHERE employee_id=?1 AND is_current=1",
                params![emp.id],
                |r| r.get(0),
            )?;
            let overtime = overtime_pay(Iqd(emp.basic_salary_iqd), 208, overtime_minutes, 15_000)?;
            let absence = Iqd(emp.basic_salary_iqd)
                .mul_ratio(absent_days, 30, supra_core::RoundingMode::HalfUp)?;
            let result = calculate(
                &PayrollInput {
                    basic: Iqd(emp.basic_salary_iqd),
                    allowances: Iqd(emp.allowances_iqd),
                    overtime_pay: overtime,
                    absence_deduction: absence,
                    loan_installment_due: Iqd(loan_due),
                    loan_remaining: Iqd(loan_remaining),
                    ss_enrolled: ss_enrolled != 0,
                    ..Default::default()
                },
                &policy,
            )?;
            let mut anomalies = result.anomalies.clone();
            if emp.bank_account_ref.as_deref().unwrap_or("").is_empty() {
                anomalies.push("MISSING_BANK".to_string());
            }
            prepared.push(Prepared {
                basic: emp.basic_salary_iqd,
                allowances: emp.allowances_iqd,
                item: PayrollItemRecord {
                    employee_id: emp.id.clone(),
                    employee_code: emp.employee_code.clone(),
                    full_name_ar: emp.full_name_ar.clone(),
                    full_name_en: emp.full_name_en.clone(),
                    bank_account_ref: emp.bank_account_ref.clone().unwrap_or_default(),
                    gross_iqd: result.gross.amount(),
                    deductions_iqd: result.total_deductions.amount(),
                    employee_ss_iqd: result.employee_ss.amount(),
                    loan_deduction_iqd: result.loan_deduction.amount(),
                    overtime_iqd: overtime.amount(),
                    rounding_delta_iqd: result.rounding_delta.amount(),
                    net_iqd: result.net_pay.amount(),
                    employer_ss_iqd: result.employer_ss.amount(),
                    anomalies,
                },
            });
        }

        let run_id = new_id();
        let total_gross: i64 = prepared.iter().map(|p| p.item.gross_iqd).sum();
        let total_deduct: i64 = prepared.iter().map(|p| p.item.deductions_iqd).sum();
        let total_net: i64 = prepared.iter().map(|p| p.item.net_iqd).sum();
        let total_emp: i64 = prepared.iter().map(|p| p.item.employee_ss_iqd).sum();
        let total_er: i64 = prepared.iter().map(|p| p.item.employer_ss_iqd).sum();

        let tx = self.conn.transaction()?;
        if let Some((old_id, _)) = &existing {
            tx.execute("DELETE FROM payroll_runs WHERE id=?1", params![old_id])?;
        }
        tx.execute(
            "INSERT INTO payroll_runs(id,period_year,period_month,status,cash_rounding_unit,
             total_gross_iqd,total_deduct_iqd,total_net_iqd,total_emp_ss_iqd,total_er_ss_iqd,created_at)
             VALUES(?1,?2,?3,'draft',?4,?5,?6,?7,?8,?9,?10)",
            params![
                run_id, year, month, policy.cash_rounding_unit,
                total_gross, total_deduct, total_net, total_emp, total_er, now_iso()
            ],
        )?;
        for p in &prepared {
            let item_id = new_id();
            tx.execute(
                "INSERT INTO payroll_items(id,run_id,employee_id,gross_iqd,deductions_iqd,
                 employee_ss_iqd,loan_deduction_iqd,overtime_iqd,rounding_delta_iqd,
                 net_iqd,employer_ss_iqd,anomalies_json)
                 VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12)",
                params![
                    item_id, run_id, p.item.employee_id, p.item.gross_iqd,
                    p.item.deductions_iqd, p.item.employee_ss_iqd,
                    p.item.loan_deduction_iqd, p.item.overtime_iqd,
                    p.item.rounding_delta_iqd, p.item.net_iqd, p.item.employer_ss_iqd,
                    serde_json::to_string(&p.item.anomalies).unwrap_or_else(|_| "[]".to_string())
                ],
            )?;
            for (component, amount) in [
                ("comp-basic", p.basic),
                ("comp-allow", p.allowances),
                ("comp-overtime", p.item.overtime_iqd),
                ("comp-ss-emp", p.item.employee_ss_iqd),
                ("comp-loan", p.item.loan_deduction_iqd),
                ("comp-ss-er", p.item.employer_ss_iqd),
            ] {
                if amount != 0 {
                    tx.execute(
                        "INSERT INTO payroll_lines(id,item_id,component_id,amount_iqd)
                         VALUES(?1,?2,?3,?4)",
                        params![new_id(), item_id, component, amount],
                    )?;
                }
            }
        }
        tx.commit()?;
        self.audit(None, "payroll.run", "payroll_run", Some(&run_id), None)?;

        Ok(PayrollSummary {
            run_id,
            period_year: year,
            period_month: month,
            status: "draft".to_string(),
            total_gross_iqd: total_gross,
            total_deduct_iqd: total_deduct,
            total_net_iqd: total_net,
            total_emp_ss_iqd: total_emp,
            total_er_ss_iqd: total_er,
            items: prepared.into_iter().map(|p| p.item).collect(),
        })
    }

    pub fn latest_payroll(&self) -> Result<Option<PayrollSummary>> {
        let run = self
            .conn
            .query_row(
                "SELECT id,period_year,period_month,status,total_gross_iqd,
                        total_deduct_iqd,total_net_iqd,total_emp_ss_iqd,total_er_ss_iqd
                 FROM payroll_runs ORDER BY period_year DESC,period_month DESC,created_at DESC LIMIT 1",
                [],
                |r| {
                    Ok((
                        r.get::<_, String>(0)?, r.get::<_, i64>(1)?, r.get::<_, i64>(2)?,
                        r.get::<_, String>(3)?, r.get::<_, i64>(4)?, r.get::<_, i64>(5)?,
                        r.get::<_, i64>(6)?, r.get::<_, i64>(7)?, r.get::<_, i64>(8)?,
                    ))
                },
            )
            .optional()?;
        let Some((run_id, year, month, status, tg, td, tn, temp, ter)) = run else {
            return Ok(None);
        };
        let mut stmt = self.conn.prepare(
            "SELECT i.employee_id,e.employee_code,e.full_name_ar,e.full_name_en,
                    COALESCE(e.bank_account_ref,''),i.gross_iqd,i.deductions_iqd,
                    i.employee_ss_iqd,i.loan_deduction_iqd,i.overtime_iqd,
                    i.rounding_delta_iqd,i.net_iqd,i.employer_ss_iqd,i.anomalies_json
             FROM payroll_items i JOIN employees e ON e.id=i.employee_id
             WHERE i.run_id=?1 ORDER BY e.employee_code",
        )?;
        let rows = stmt.query_map(params![run_id], |r| {
            let anomalies_json: String = r.get(13)?;
            Ok(PayrollItemRecord {
                employee_id: r.get(0)?, employee_code: r.get(1)?,
                full_name_ar: r.get(2)?, full_name_en: r.get(3)?,
                bank_account_ref: r.get(4)?, gross_iqd: r.get(5)?,
                deductions_iqd: r.get(6)?, employee_ss_iqd: r.get(7)?,
                loan_deduction_iqd: r.get(8)?, overtime_iqd: r.get(9)?,
                rounding_delta_iqd: r.get(10)?, net_iqd: r.get(11)?,
                employer_ss_iqd: r.get(12)?,
                anomalies: serde_json::from_str(&anomalies_json).unwrap_or_default(),
            })
        })?;
        let mut items = Vec::new();
        for row in rows { items.push(row?); }
        Ok(Some(PayrollSummary {
            run_id, period_year: year, period_month: month, status,
            total_gross_iqd: tg, total_deduct_iqd: td, total_net_iqd: tn,
            total_emp_ss_iqd: temp, total_er_ss_iqd: ter, items,
        }))
    }

    /// Lock the latest draft payroll and apply loan deductions exactly once.
    pub fn lock_latest_payroll(&mut self) -> Result<Option<PayrollSummary>> {
        let Some(summary) = self.latest_payroll()? else {
            return Ok(None);
        };
        if summary.status == "locked" {
            return Ok(Some(summary));
        }
        let tx = self.conn.transaction()?;
        for item in &summary.items {
            let mut remaining_deduction = item.loan_deduction_iqd;
            if remaining_deduction <= 0 {
                continue;
            }
            let mut stmt = tx.prepare(
                "SELECT id,remaining_iqd FROM loans
                 WHERE employee_id=?1 AND status='active' ORDER BY created_at",
            )?;
            let loans: Vec<(String, i64)> = stmt
                .query_map(params![item.employee_id], |r| Ok((r.get(0)?, r.get(1)?)))?
                .collect::<std::result::Result<_, _>>()?;
            drop(stmt);
            for (loan_id, remaining) in loans {
                if remaining_deduction <= 0 {
                    break;
                }
                let applied = remaining.min(remaining_deduction);
                let new_remaining = remaining - applied;
                tx.execute(
                    "UPDATE loans SET remaining_iqd=?1,status=?2 WHERE id=?3",
                    params![
                        new_remaining,
                        if new_remaining == 0 { "paid" } else { "active" },
                        loan_id
                    ],
                )?;
                remaining_deduction -= applied;
            }
        }
        tx.execute(
            "UPDATE payroll_runs SET status='locked',locked_at=?1 WHERE id=?2",
            params![now_iso(), summary.run_id],
        )?;
        tx.commit()?;
        self.audit(None, "payroll.lock", "payroll_run", Some(&summary.run_id), None)?;
        self.latest_payroll()
    }

    pub fn backup_to(&self, path: &Path) -> Result<()> {
        if let Some(parent) = path.parent() {
            if !parent.as_os_str().is_empty() {
                std::fs::create_dir_all(parent)
                    .map_err(|e| DbError::Message(e.to_string()))?;
            }
        }
        let mut dst = Connection::open(path)?;
        let backup = rusqlite::backup::Backup::new(&self.conn, &mut dst)?;
        backup.run_to_completion(100, Duration::from_millis(10), None)?;
        Ok(())
    }

    pub fn integrity_check(&self) -> Result<String> {
        Ok(self.conn.query_row("PRAGMA integrity_check", [], |r| r.get(0))?)
    }

    /// Realistic Iraqi demo company so the app is explorable on first run.
    pub fn seed_demo(&mut self, today: &str) -> Result<usize> {
        let existing: i64 = self.conn.query_row(
            "SELECT COUNT(*) FROM employees WHERE is_deleted=0", [], |r| r.get(0),
        )?;
        if existing > 0 {
            return Ok(0);
        }
        let people = [
            ("E001", "أحمد محمد علي", "Ahmed Mohammed Ali", "HR", 1_500_000, 300_000),
            ("E002", "فاطمة الزهراء حسن", "Fatima Al-Zahra Hassan", "FIN", 1_200_000, 250_000),
            ("E003", "علي حسين كاظم", "Ali Hussein Kadhim", "OPS", 900_000, 200_000),
            ("E004", "مريم خالد إبراهيم", "Maryam Khalid Ibrahim", "ADMIN", 1_000_000, 200_000),
            ("E005", "يوسف عمر سامي", "Yusuf Omar Sami", "SALES", 850_000, 150_000),
            ("E006", "زينب عبد الله محمد", "Zainab Abdullah Mohammed", "HR", 1_100_000, 220_000),
            ("E007", "حسن رضا جاسم", "Hassan Ridha Jasim", "OPS", 950_000, 180_000),
            ("E008", "نور الهدى كريم", "Noor Al-Huda Kareem", "FIN", 1_300_000, 260_000),
            ("E009", "محمد باقر صادق", "Mohammed Baqir Sadiq", "OPS", 800_000, 120_000),
            ("E010", "هدى سامر وليد", "Huda Samer Waleed", "SALES", 920_000, 160_000),
            ("E011", "كرار حيدر عباس", "Karrar Haider Abbas", "OPS", 780_000, 100_000),
            ("E012", "سارة ليث ناصر", "Sara Laith Nasser", "ADMIN", 1_050_000, 210_000),
        ];
        for (i, (code, ar, en, dept, basic, allow)) in people.iter().enumerate() {
            self.create_employee(&NewEmployee {
                employee_code: code.to_string(),
                full_name_ar: ar.to_string(),
                full_name_en: en.to_string(),
                gender: if [1, 3, 5, 7, 9, 11].contains(&i) { "F".into() } else { "M".into() },
                department_code: dept.to_string(),
                basic_salary_iqd: *basic,
                allowances_iqd: *allow,
                hire_date: "2024-01-15".to_string(),
                bank_account_ref: format!("IQ{:04}", 1000 + i),
                ..Default::default()
            })?;
            if i < 10 {
                let (cin, cout) = if i == 2 { ("08:40", "16:00") } else if i == 4 {
                    ("08:00", "17:30")
                } else {
                    ("07:55", "16:05")
                };
                self.record_attendance(code, today, cin, cout)?;
            }
        }
        self.create_loan("E003", 600_000, 100_000)?;
        self.create_leave("E006", "ANNUAL", today, today, "Demo leave request")?;
        Ok(people.len())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn admin_login_and_wrong_password() {
        let mut db = Db::open_in_memory().unwrap();
        assert!(db.login("admin", "Admin@123").unwrap().is_some());
        assert!(db.login("admin", "wrong").unwrap().is_none());
    }

    #[test]
    fn employee_payroll_loan_lock_flow() {
        let mut db = Db::open_in_memory().unwrap();
        db.create_employee(&NewEmployee {
            employee_code: "E100".into(),
            full_name_ar: "موظف اختبار".into(),
            full_name_en: "Test Employee".into(),
            department_code: "HR".into(),
            basic_salary_iqd: 1_000_000,
            allowances_iqd: 250_000,
            bank_account_ref: "IQ1234".into(),
            ..Default::default()
        })
        .unwrap();
        db.create_loan("E100", 600_000, 100_000).unwrap();
        let summary = db.run_payroll(2026, 12, 1).unwrap();
        assert_eq!(summary.items.len(), 1);
        assert_eq!(summary.items[0].net_iqd, 1_087_500);
        assert_eq!(summary.total_er_ss_iqd, 150_000);
        db.lock_latest_payroll().unwrap();
        let loans = db.list_loans(10).unwrap();
        assert_eq!(loans[0].remaining_iqd, 500_000);
        // Locked payroll cannot be recalculated.
        assert!(db.run_payroll(2026, 12, 1).is_err());
    }

    #[test]
    fn attendance_leave_and_demo_seed() {
        let mut db = Db::open_in_memory().unwrap();
        assert_eq!(db.seed_demo("2026-12-26").unwrap(), 12);
        assert_eq!(db.seed_demo("2026-12-26").unwrap(), 0);
        let stats = db.dashboard_stats("2026-12-26").unwrap();
        assert_eq!(stats.total_employees, 12);
        assert_eq!(stats.present_today, 10);
        assert_eq!(stats.pending_leave, 1);
        let leave = db.list_leave(10).unwrap();
        db.decide_leave(&leave[0].id, true).unwrap();
        assert_eq!(db.list_leave(10).unwrap()[0].status, "approved");
    }

    #[test]
    fn backup_restores_with_integrity() {
        let mut db = Db::open_in_memory().unwrap();
        db.seed_demo("2026-12-26").unwrap();
        let path = std::env::temp_dir().join(format!("supra-backup-{}.db", new_id()));
        db.backup_to(&path).unwrap();
        let restored = Db::open(&path).unwrap();
        assert_eq!(restored.integrity_check().unwrap(), "ok");
        assert_eq!(restored.list_employees("", 100).unwrap().len(), 12);
        let _ = std::fs::remove_file(&path);
    }
}
