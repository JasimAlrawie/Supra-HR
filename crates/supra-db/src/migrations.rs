use chrono::Utc;
use rusqlite::{params, Connection};
use supra_core::ComplianceProfile;
use uuid::Uuid;

use crate::auth::hash_password;
use crate::error::DbError;

const INITIAL_SCHEMA_SQL: &str = r#"
CREATE TABLE IF NOT EXISTS schema_migrations (
    version     INTEGER PRIMARY KEY,
    applied_at  TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS branches (
    id          TEXT PRIMARY KEY,
    code        TEXT NOT NULL UNIQUE,
    name_ar     TEXT NOT NULL,
    name_en     TEXT NOT NULL DEFAULT '',
    governorate TEXT,
    address     TEXT,
    is_active   INTEGER NOT NULL DEFAULT 1,
    created_at  TEXT NOT NULL,
    updated_at  TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS departments (
    id          TEXT PRIMARY KEY,
    branch_id   TEXT REFERENCES branches(id),
    parent_id   TEXT REFERENCES departments(id),
    code        TEXT NOT NULL UNIQUE,
    name_ar     TEXT NOT NULL,
    name_en     TEXT NOT NULL DEFAULT '',
    cost_center TEXT,
    is_active   INTEGER NOT NULL DEFAULT 1
);

CREATE TABLE IF NOT EXISTS job_titles (
    id              TEXT PRIMARY KEY,
    code            TEXT NOT NULL UNIQUE,
    name_ar         TEXT NOT NULL,
    name_en         TEXT NOT NULL DEFAULT '',
    min_salary_iqd  INTEGER NOT NULL DEFAULT 0,
    max_salary_iqd  INTEGER NOT NULL DEFAULT 0
);

CREATE TABLE IF NOT EXISTS employees (
    id                  TEXT PRIMARY KEY,
    employee_code       TEXT NOT NULL UNIQUE,
    full_name_ar        TEXT NOT NULL,
    full_name_en        TEXT NOT NULL DEFAULT '',
    gender              TEXT NOT NULL CHECK (gender IN ('M','F')),
    birth_date          TEXT,
    marital_status      TEXT,
    dependents_count    INTEGER NOT NULL DEFAULT 0,
    national_id_no      TEXT UNIQUE,
    social_security_no  TEXT,
    phone_primary       TEXT,
    email               TEXT,
    address             TEXT,
    branch_id           TEXT REFERENCES branches(id),
    department_id       TEXT REFERENCES departments(id),
    job_title_id        TEXT REFERENCES job_titles(id),
    manager_id          TEXT REFERENCES employees(id),
    hire_date           TEXT NOT NULL,
    termination_date    TEXT,
    employment_status   TEXT NOT NULL DEFAULT 'active',
    payment_method      TEXT NOT NULL DEFAULT 'cash',
    bank_account_ref    TEXT,
    photo_path          TEXT,
    custom_fields_json  TEXT NOT NULL DEFAULT '{}',
    is_deleted          INTEGER NOT NULL DEFAULT 0,
    created_at          TEXT NOT NULL,
    updated_at          TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS contracts (
    id                  TEXT PRIMARY KEY,
    employee_id         TEXT NOT NULL REFERENCES employees(id),
    contract_type       TEXT NOT NULL,
    start_date          TEXT NOT NULL,
    end_date            TEXT,
    basic_salary_iqd    INTEGER NOT NULL,
    work_hours_per_day  INTEGER NOT NULL DEFAULT 8,
    work_days_per_week  INTEGER NOT NULL DEFAULT 6,
    ss_enrolled         INTEGER NOT NULL DEFAULT 1,
    is_current          INTEGER NOT NULL DEFAULT 1,
    notes               TEXT,
    created_at          TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS shifts (
    id              TEXT PRIMARY KEY,
    name_ar         TEXT NOT NULL,
    name_en         TEXT NOT NULL DEFAULT '',
    start_minute    INTEGER NOT NULL,
    end_minute      INTEGER NOT NULL,
    grace_minutes   INTEGER NOT NULL DEFAULT 15,
    break_minutes   INTEGER NOT NULL DEFAULT 0,
    is_overnight    INTEGER NOT NULL DEFAULT 0
);

CREATE TABLE IF NOT EXISTS attendance_logs (
    id               TEXT PRIMARY KEY,
    employee_id      TEXT NOT NULL REFERENCES employees(id),
    work_date        TEXT NOT NULL,
    shift_id         TEXT REFERENCES shifts(id),
    check_in_at      TEXT,
    check_out_at     TEXT,
    worked_minutes   INTEGER NOT NULL DEFAULT 0,
    late_minutes     INTEGER NOT NULL DEFAULT 0,
    overtime_minutes INTEGER NOT NULL DEFAULT 0,
    status           TEXT NOT NULL,
    source           TEXT NOT NULL DEFAULT 'manual',
    override_reason  TEXT,
    UNIQUE(employee_id, work_date)
);

CREATE TABLE IF NOT EXISTS leave_types (
    id              TEXT PRIMARY KEY,
    code            TEXT NOT NULL UNIQUE,
    name_ar         TEXT NOT NULL,
    name_en         TEXT NOT NULL DEFAULT '',
    is_paid         INTEGER NOT NULL DEFAULT 1,
    annual_days     REAL NOT NULL DEFAULT 0,
    max_carry_over  REAL NOT NULL DEFAULT 0,
    requires_doc    INTEGER NOT NULL DEFAULT 0
);

CREATE TABLE IF NOT EXISTS users (
    id              TEXT PRIMARY KEY,
    username        TEXT NOT NULL UNIQUE,
    display_name    TEXT NOT NULL,
    password_hash   TEXT NOT NULL,
    role_id         TEXT NOT NULL,
    is_active       INTEGER NOT NULL DEFAULT 1,
    last_login_at   TEXT
);

CREATE TABLE IF NOT EXISTS leave_requests (
    id              TEXT PRIMARY KEY,
    employee_id     TEXT NOT NULL REFERENCES employees(id),
    leave_type_id   TEXT NOT NULL REFERENCES leave_types(id),
    start_date      TEXT NOT NULL,
    end_date        TEXT NOT NULL,
    days_count      REAL NOT NULL,
    status          TEXT NOT NULL DEFAULT 'pending',
    approver_id     TEXT REFERENCES users(id),
    reason          TEXT,
    attachment_path TEXT,
    created_at      TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS pay_components (
    id              TEXT PRIMARY KEY,
    code            TEXT NOT NULL UNIQUE,
    name_ar         TEXT NOT NULL,
    name_en         TEXT NOT NULL DEFAULT '',
    kind            TEXT NOT NULL CHECK (kind IN ('earning','deduction','employer_contribution')),
    formula_expr    TEXT,
    is_taxable      INTEGER NOT NULL DEFAULT 1,
    ss_included     INTEGER NOT NULL DEFAULT 1,
    sort_order      INTEGER NOT NULL DEFAULT 0
);

CREATE TABLE IF NOT EXISTS payroll_runs (
    id                  TEXT PRIMARY KEY,
    period_year         INTEGER NOT NULL,
    period_month        INTEGER NOT NULL,
    branch_id           TEXT REFERENCES branches(id),
    status              TEXT NOT NULL CHECK (status IN ('draft','review','approved','locked')),
    usd_rate_iqd        INTEGER,
    cash_rounding_unit  INTEGER NOT NULL DEFAULT 1,
    total_gross_iqd     INTEGER NOT NULL DEFAULT 0,
    total_deduct_iqd    INTEGER NOT NULL DEFAULT 0,
    total_net_iqd       INTEGER NOT NULL DEFAULT 0,
    total_emp_ss_iqd    INTEGER NOT NULL DEFAULT 0,
    total_er_ss_iqd     INTEGER NOT NULL DEFAULT 0,
    approved_by         TEXT REFERENCES users(id),
    locked_at           TEXT,
    created_at          TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS payroll_items (
    id                  TEXT PRIMARY KEY,
    run_id              TEXT NOT NULL REFERENCES payroll_runs(id) ON DELETE CASCADE,
    employee_id         TEXT NOT NULL REFERENCES employees(id),
    gross_iqd           INTEGER NOT NULL,
    deductions_iqd      INTEGER NOT NULL,
    rounding_delta_iqd  INTEGER NOT NULL DEFAULT 0,
    net_iqd             INTEGER NOT NULL,
    employer_ss_iqd     INTEGER NOT NULL DEFAULT 0,
    anomaly_flag        TEXT,
    UNIQUE(run_id, employee_id)
);

CREATE TABLE IF NOT EXISTS payroll_lines (
    id              TEXT PRIMARY KEY,
    item_id         TEXT NOT NULL REFERENCES payroll_items(id) ON DELETE CASCADE,
    component_id    TEXT NOT NULL REFERENCES pay_components(id),
    amount_iqd      INTEGER NOT NULL,
    meta_json       TEXT NOT NULL DEFAULT '{}'
);

CREATE TABLE IF NOT EXISTS loans (
    id                  TEXT PRIMARY KEY,
    employee_id         TEXT NOT NULL REFERENCES employees(id),
    principal_iqd       INTEGER NOT NULL,
    monthly_install_iqd INTEGER NOT NULL,
    remaining_iqd       INTEGER NOT NULL,
    start_period        TEXT NOT NULL,
    status              TEXT NOT NULL DEFAULT 'active',
    created_at          TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS compliance_profiles (
    id          TEXT PRIMARY KEY,
    config_json TEXT NOT NULL,
    updated_at  TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS audit_logs (
    id              TEXT PRIMARY KEY,
    actor_user_id   TEXT,
    action          TEXT NOT NULL,
    entity_type     TEXT NOT NULL,
    entity_id       TEXT,
    before_json     TEXT,
    after_json      TEXT,
    created_at      TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_employees_branch_status ON employees(branch_id, employment_status);
CREATE INDEX IF NOT EXISTS idx_attendance_date ON attendance_logs(work_date);
CREATE INDEX IF NOT EXISTS idx_leave_dates ON leave_requests(start_date, end_date, status);
CREATE INDEX IF NOT EXISTS idx_payroll_period ON payroll_runs(period_year, period_month);
CREATE INDEX IF NOT EXISTS idx_audit_entity ON audit_logs(entity_type, entity_id, created_at);
"#;

/// Applies pending versioned migrations and seeds realistic Iraqi defaults on first launch.
pub fn run_migrations(conn: &mut Connection) -> Result<(), DbError> {
    conn.execute_batch(INITIAL_SCHEMA_SQL)?;

    let applied: i64 = conn.query_row(
        "SELECT COUNT(*) FROM schema_migrations WHERE version = 1",
        [],
        |row| row.get(0),
    )?;

    if applied == 0 {
        let tx = conn.transaction()?;
        let now = Utc::now().to_rfc3339();

        // Default branch
        let branch_id = Uuid::now_v7().to_string();
        tx.execute(
            "INSERT INTO branches (id, code, name_ar, name_en, governorate, is_active, created_at, updated_at)
             VALUES (?1, 'HQ', 'المقر الرئيسي - بغداد', 'Head Office - Baghdad', 'Baghdad', 1, ?2, ?2)",
            params![branch_id, now],
        )?;

        // Default departments
        let depts = [
            ("HR", "الموارد البشرية", "Human Resources", "CC-100"),
            ("FIN", "المالية والمحاسبة", "Finance & Accounting", "CC-200"),
            ("OPS", "العمليات", "Operations", "CC-300"),
            ("IT", "تقنية المعلومات", "Information Technology", "CC-400"),
        ];
        for (code, ar, en, cc) in depts {
            tx.execute(
                "INSERT INTO departments (id, branch_id, code, name_ar, name_en, cost_center, is_active)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, 1)",
                params![Uuid::now_v7().to_string(), branch_id, code, ar, en, cc],
            )?;
        }

        // Default job titles
        let titles = [
            ("MGR", "مدير", "Manager", 1_500_000_i64, 4_000_000_i64),
            ("ACC", "محاسب", "Accountant", 800_000, 1_800_000),
            (
                "ENG",
                "مهندس برمجيات",
                "Software Engineer",
                1_200_000,
                3_500_000,
            ),
            (
                "HR_OFF",
                "موظف موارد بشرية",
                "HR Officer",
                750_000,
                1_600_000,
            ),
        ];
        for (code, ar, en, min_s, max_s) in titles {
            tx.execute(
                "INSERT INTO job_titles (id, code, name_ar, name_en, min_salary_iqd, max_salary_iqd)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                params![Uuid::now_v7().to_string(), code, ar, en, min_s, max_s],
            )?;
        }

        // Default shift (08:00 - 16:00)
        tx.execute(
            "INSERT INTO shifts (id, name_ar, name_en, start_minute, end_minute, grace_minutes, break_minutes, is_overnight)
             VALUES (?1, 'الدوام الصباحي الرسمي', 'Standard Morning Shift', 480, 960, 15, 0, 0)",
            params![Uuid::now_v7().to_string()],
        )?;

        // Iraqi Labour Law No. 37 of 2015 default leave types
        let leave_types = [
            ("ANNUAL", "إجازة سنوية", "Annual Leave", 1, 21.0, 21.0, 0),
            ("SICK", "إجازة مرضية", "Sick Leave", 1, 30.0, 180.0, 1),
            ("UNPAID", "إجازة بدون راتب", "Unpaid Leave", 0, 0.0, 0.0, 0),
            ("MISSION", "مهمة رسمية", "Official Mission", 1, 0.0, 0.0, 0),
        ];
        for (code, ar, en, paid, days, carry, req_doc) in leave_types {
            tx.execute(
                "INSERT INTO leave_types (id, code, name_ar, name_en, is_paid, annual_days, max_carry_over, requires_doc)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
                params![Uuid::now_v7().to_string(), code, ar, en, paid, days, carry, req_doc],
            )?;
        }

        // Standard pay components
        let components = [
            (
                "BASIC",
                "الراتب الأساسي",
                "Basic Salary",
                "earning",
                1,
                1,
                10,
            ),
            ("ALLOWANCES", "المخصصات", "Allowances", "earning", 1, 0, 20),
            ("OVERTIME", "العمل الإضافي", "Overtime", "earning", 1, 0, 30),
            (
                "UNPAID_LEAVE",
                "إجازة بدون راتب",
                "Unpaid Leave",
                "deduction",
                0,
                0,
                40,
            ),
            (
                "LATE_DEDUCTION",
                "استقطاع التأخير",
                "Late Deduction",
                "deduction",
                0,
                0,
                50,
            ),
            (
                "SS_EMPLOYEE",
                "الضمان الاجتماعي (الموظف)",
                "Social Security (Employee)",
                "deduction",
                0,
                1,
                60,
            ),
            (
                "LOAN_INSTALL",
                "قسط سلفة",
                "Loan Installment",
                "deduction",
                0,
                0,
                70,
            ),
            (
                "SS_EMPLOYER",
                "الضمان الاجتماعي (صاحب العمل)",
                "Social Security (Employer)",
                "employer_contribution",
                0,
                1,
                80,
            ),
        ];
        for (code, ar, en, kind, taxable, ss_inc, sort) in components {
            tx.execute(
                "INSERT INTO pay_components (id, code, name_ar, name_en, kind, is_taxable, ss_included, sort_order)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
                params![Uuid::now_v7().to_string(), code, ar, en, kind, taxable, ss_inc, sort],
            )?;
        }

        // Default compliance profile
        let default_profile = ComplianceProfile::default();
        let profile_json = serde_json::to_string(&default_profile)?;
        tx.execute(
            "INSERT INTO compliance_profiles (id, config_json, updated_at) VALUES ('default', ?1, ?2)",
            params![profile_json, now],
        )?;

        // Default local admin user (change password immediately in Settings)
        let admin_hash = hash_password("ChangeMe!2026")?;
        tx.execute(
            "INSERT INTO users (id, username, display_name, password_hash, role_id, is_active)
             VALUES (?1, 'admin', 'System Administrator', ?2, 'super_admin', 1)",
            params![Uuid::now_v7().to_string(), admin_hash],
        )?;

        tx.execute(
            "INSERT INTO schema_migrations (version, applied_at) VALUES (1, ?1)",
            params![now],
        )?;
        tx.commit()?;
    }

    Ok(())
}
