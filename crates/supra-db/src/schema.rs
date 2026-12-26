//! SQLite schema (WAL, foreign keys on, INTEGER for all IQD amounts,
//! TEXT UUIDv7 ids and ISO-8601 dates). Blueprint tables plus settings,
//! roles, holidays, documents and extended-HR tables.

pub const SCHEMA: &str = r#"
CREATE TABLE IF NOT EXISTS app_settings (
    key TEXT PRIMARY KEY,
    value TEXT NOT NULL
);
CREATE TABLE IF NOT EXISTS compliance_profiles (
    id TEXT PRIMARY KEY,
    name_ar TEXT NOT NULL,
    name_en TEXT NOT NULL DEFAULT '',
    employee_ss_bps INTEGER NOT NULL DEFAULT 500,
    employer_ss_bps INTEGER NOT NULL DEFAULT 1200,
    annual_leave_days INTEGER NOT NULL DEFAULT 21,
    sick_leave_days INTEGER NOT NULL DEFAULT 30,
    standard_daily_hours INTEGER NOT NULL DEFAULT 8,
    overtime_weekday_bps INTEGER NOT NULL DEFAULT 15000,
    overtime_rest_bps INTEGER NOT NULL DEFAULT 20000,
    is_default INTEGER NOT NULL DEFAULT 0
);
CREATE TABLE IF NOT EXISTS branches (
    id TEXT PRIMARY KEY, code TEXT NOT NULL UNIQUE,
    name_ar TEXT NOT NULL, name_en TEXT NOT NULL DEFAULT '',
    governorate TEXT, address TEXT,
    is_active INTEGER NOT NULL DEFAULT 1,
    created_at TEXT NOT NULL, updated_at TEXT NOT NULL
);
CREATE TABLE IF NOT EXISTS departments (
    id TEXT PRIMARY KEY,
    branch_id TEXT REFERENCES branches(id),
    parent_id TEXT REFERENCES departments(id),
    code TEXT NOT NULL UNIQUE,
    name_ar TEXT NOT NULL, name_en TEXT NOT NULL DEFAULT '',
    cost_center TEXT, is_active INTEGER NOT NULL DEFAULT 1
);
CREATE TABLE IF NOT EXISTS job_titles (
    id TEXT PRIMARY KEY, code TEXT NOT NULL UNIQUE,
    name_ar TEXT NOT NULL, name_en TEXT NOT NULL DEFAULT '',
    min_salary_iqd INTEGER NOT NULL DEFAULT 0,
    max_salary_iqd INTEGER NOT NULL DEFAULT 0
);
CREATE TABLE IF NOT EXISTS employees (
    id TEXT PRIMARY KEY,
    employee_code TEXT NOT NULL UNIQUE,
    full_name_ar TEXT NOT NULL,
    full_name_en TEXT NOT NULL DEFAULT '',
    gender TEXT NOT NULL DEFAULT 'M' CHECK (gender IN ('M','F')),
    birth_date TEXT, marital_status TEXT,
    dependents_count INTEGER NOT NULL DEFAULT 0,
    national_id_no TEXT UNIQUE,
    social_security_no TEXT,
    phone_primary TEXT, email TEXT, address TEXT,
    branch_id TEXT REFERENCES branches(id),
    department_id TEXT REFERENCES departments(id),
    job_title_id TEXT REFERENCES job_titles(id),
    manager_id TEXT REFERENCES employees(id),
    hire_date TEXT NOT NULL,
    termination_date TEXT,
    employment_status TEXT NOT NULL DEFAULT 'active',
    payment_method TEXT NOT NULL DEFAULT 'cash',
    bank_account_ref TEXT, photo_path TEXT,
    custom_fields_json TEXT NOT NULL DEFAULT '{}',
    is_deleted INTEGER NOT NULL DEFAULT 0,
    created_at TEXT NOT NULL, updated_at TEXT NOT NULL
);
CREATE TABLE IF NOT EXISTS contracts (
    id TEXT PRIMARY KEY,
    employee_id TEXT NOT NULL REFERENCES employees(id),
    contract_type TEXT NOT NULL DEFAULT 'indefinite',
    start_date TEXT NOT NULL, end_date TEXT,
    basic_salary_iqd INTEGER NOT NULL,
    allowances_iqd INTEGER NOT NULL DEFAULT 0,
    work_hours_per_day INTEGER NOT NULL DEFAULT 8,
    work_days_per_week INTEGER NOT NULL DEFAULT 6,
    ss_enrolled INTEGER NOT NULL DEFAULT 1,
    is_current INTEGER NOT NULL DEFAULT 1,
    notes TEXT, created_at TEXT NOT NULL
);
CREATE TABLE IF NOT EXISTS employee_documents (
    id TEXT PRIMARY KEY,
    employee_id TEXT NOT NULL REFERENCES employees(id),
    category TEXT NOT NULL, file_path TEXT NOT NULL,
    issue_date TEXT, expiry_date TEXT, created_at TEXT NOT NULL
);
CREATE TABLE IF NOT EXISTS shifts (
    id TEXT PRIMARY KEY,
    name_ar TEXT NOT NULL, name_en TEXT NOT NULL DEFAULT '',
    start_minute INTEGER NOT NULL, end_minute INTEGER NOT NULL,
    grace_minutes INTEGER NOT NULL DEFAULT 15,
    break_minutes INTEGER NOT NULL DEFAULT 0,
    is_overnight INTEGER NOT NULL DEFAULT 0
);
CREATE TABLE IF NOT EXISTS attendance_logs (
    id TEXT PRIMARY KEY,
    employee_id TEXT NOT NULL REFERENCES employees(id),
    work_date TEXT NOT NULL,
    shift_id TEXT REFERENCES shifts(id),
    check_in_at TEXT, check_out_at TEXT,
    worked_minutes INTEGER NOT NULL DEFAULT 0,
    late_minutes INTEGER NOT NULL DEFAULT 0,
    overtime_minutes INTEGER NOT NULL DEFAULT 0,
    status TEXT NOT NULL,
    source TEXT NOT NULL DEFAULT 'manual',
    override_reason TEXT,
    UNIQUE(employee_id, work_date)
);
CREATE TABLE IF NOT EXISTS leave_types (
    id TEXT PRIMARY KEY, code TEXT NOT NULL UNIQUE,
    name_ar TEXT NOT NULL, name_en TEXT NOT NULL DEFAULT '',
    is_paid INTEGER NOT NULL DEFAULT 1,
    annual_days REAL NOT NULL DEFAULT 0,
    max_carry_over REAL NOT NULL DEFAULT 0,
    requires_doc INTEGER NOT NULL DEFAULT 0
);
CREATE TABLE IF NOT EXISTS leave_requests (
    id TEXT PRIMARY KEY,
    employee_id TEXT NOT NULL REFERENCES employees(id),
    leave_type_id TEXT NOT NULL REFERENCES leave_types(id),
    start_date TEXT NOT NULL, end_date TEXT NOT NULL,
    days_count REAL NOT NULL,
    status TEXT NOT NULL DEFAULT 'pending',
    approver_id TEXT, reason TEXT, attachment_path TEXT,
    created_at TEXT NOT NULL
);
CREATE TABLE IF NOT EXISTS public_holidays (
    id TEXT PRIMARY KEY, holiday_date TEXT NOT NULL UNIQUE,
    name_ar TEXT NOT NULL, name_en TEXT NOT NULL DEFAULT ''
);
CREATE TABLE IF NOT EXISTS pay_components (
    id TEXT PRIMARY KEY, code TEXT NOT NULL UNIQUE,
    name_ar TEXT NOT NULL, name_en TEXT NOT NULL DEFAULT '',
    kind TEXT NOT NULL CHECK (kind IN ('earning','deduction','employer_contribution')),
    formula_expr TEXT,
    is_taxable INTEGER NOT NULL DEFAULT 1,
    ss_included INTEGER NOT NULL DEFAULT 1,
    sort_order INTEGER NOT NULL DEFAULT 0
);
CREATE TABLE IF NOT EXISTS payroll_runs (
    id TEXT PRIMARY KEY,
    period_year INTEGER NOT NULL, period_month INTEGER NOT NULL,
    branch_id TEXT REFERENCES branches(id),
    status TEXT NOT NULL CHECK (status IN ('draft','review','approved','locked')),
    usd_rate_iqd INTEGER,
    cash_rounding_unit INTEGER NOT NULL DEFAULT 1,
    total_gross_iqd INTEGER NOT NULL DEFAULT 0,
    total_deduct_iqd INTEGER NOT NULL DEFAULT 0,
    total_net_iqd INTEGER NOT NULL DEFAULT 0,
    total_emp_ss_iqd INTEGER NOT NULL DEFAULT 0,
    total_er_ss_iqd INTEGER NOT NULL DEFAULT 0,
    approved_by TEXT, locked_at TEXT, created_at TEXT NOT NULL,
    UNIQUE(period_year, period_month, branch_id)
);
CREATE TABLE IF NOT EXISTS payroll_items (
    id TEXT PRIMARY KEY,
    run_id TEXT NOT NULL REFERENCES payroll_runs(id) ON DELETE CASCADE,
    employee_id TEXT NOT NULL REFERENCES employees(id),
    gross_iqd INTEGER NOT NULL,
    deductions_iqd INTEGER NOT NULL,
    employee_ss_iqd INTEGER NOT NULL DEFAULT 0,
    loan_deduction_iqd INTEGER NOT NULL DEFAULT 0,
    overtime_iqd INTEGER NOT NULL DEFAULT 0,
    rounding_delta_iqd INTEGER NOT NULL DEFAULT 0,
    net_iqd INTEGER NOT NULL,
    employer_ss_iqd INTEGER NOT NULL DEFAULT 0,
    anomalies_json TEXT NOT NULL DEFAULT '[]',
    UNIQUE(run_id, employee_id)
);
CREATE TABLE IF NOT EXISTS payroll_lines (
    id TEXT PRIMARY KEY,
    item_id TEXT NOT NULL REFERENCES payroll_items(id) ON DELETE CASCADE,
    component_id TEXT NOT NULL REFERENCES pay_components(id),
    amount_iqd INTEGER NOT NULL,
    meta_json TEXT NOT NULL DEFAULT '{}'
);
CREATE TABLE IF NOT EXISTS loans (
    id TEXT PRIMARY KEY,
    employee_id TEXT NOT NULL REFERENCES employees(id),
    principal_iqd INTEGER NOT NULL,
    monthly_install_iqd INTEGER NOT NULL,
    remaining_iqd INTEGER NOT NULL,
    start_period TEXT NOT NULL,
    status TEXT NOT NULL DEFAULT 'active',
    created_at TEXT NOT NULL
);
CREATE TABLE IF NOT EXISTS roles (
    id TEXT PRIMARY KEY, code TEXT NOT NULL UNIQUE,
    name_ar TEXT NOT NULL, name_en TEXT NOT NULL DEFAULT '',
    permissions_json TEXT NOT NULL DEFAULT '[]'
);
CREATE TABLE IF NOT EXISTS users (
    id TEXT PRIMARY KEY,
    username TEXT NOT NULL UNIQUE,
    display_name TEXT NOT NULL,
    password_hash TEXT NOT NULL,
    role_id TEXT NOT NULL,
    is_active INTEGER NOT NULL DEFAULT 1,
    last_login_at TEXT
);
CREATE TABLE IF NOT EXISTS audit_logs (
    id TEXT PRIMARY KEY,
    actor_user_id TEXT, action TEXT NOT NULL,
    entity_type TEXT NOT NULL, entity_id TEXT,
    before_json TEXT, after_json TEXT, created_at TEXT NOT NULL
);
CREATE TABLE IF NOT EXISTS candidates (
    id TEXT PRIMARY KEY, full_name_ar TEXT NOT NULL,
    full_name_en TEXT NOT NULL DEFAULT '', phone TEXT,
    stage TEXT NOT NULL DEFAULT 'applied',
    job_title_id TEXT REFERENCES job_titles(id),
    created_at TEXT NOT NULL
);
CREATE TABLE IF NOT EXISTS trainings (
    id TEXT PRIMARY KEY,
    employee_id TEXT NOT NULL REFERENCES employees(id),
    title TEXT NOT NULL, provider TEXT,
    cost_iqd INTEGER NOT NULL DEFAULT 0,
    completed_date TEXT, expiry_date TEXT
);
CREATE TABLE IF NOT EXISTS warnings (
    id TEXT PRIMARY KEY,
    employee_id TEXT NOT NULL REFERENCES employees(id),
    level TEXT NOT NULL, reason TEXT NOT NULL,
    issued_date TEXT NOT NULL, created_at TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_employees_branch_status ON employees(branch_id, employment_status);
CREATE INDEX IF NOT EXISTS idx_attendance_date ON attendance_logs(work_date);
CREATE INDEX IF NOT EXISTS idx_leave_dates ON leave_requests(start_date, end_date, status);
CREATE INDEX IF NOT EXISTS idx_payroll_period ON payroll_runs(period_year, period_month);
CREATE INDEX IF NOT EXISTS idx_audit_entity ON audit_logs(entity_type, entity_id, created_at);
"#;
