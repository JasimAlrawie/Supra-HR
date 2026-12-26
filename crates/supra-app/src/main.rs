// Supra HR desktop entry point. Release builds on Windows use the GUI
// subsystem (no console window); use --self-test / --version from CI.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use slint::{ModelRc, SharedString, VecModel};
use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;
use supra_core::Iqd;
use supra_db::{today_iso, Db, NewEmployee};
use supra_i18n::{tr, Lang};

slint::include_modules!();

struct State {
    db: Db,
    lang: Lang,
    dark: bool,
    data_dir: PathBuf,
}

fn data_dir() -> PathBuf {
    if let Ok(dir) = std::env::var("SUPRA_HR_DATA_DIR") {
        return PathBuf::from(dir);
    }
    if let Ok(local) = std::env::var("LOCALAPPDATA") {
        return PathBuf::from(local).join("SupraHR");
    }
    if let Ok(home) = std::env::var("HOME") {
        return PathBuf::from(home).join(".local/share/supra-hr");
    }
    PathBuf::from("supra-hr-data")
}

fn grouped(v: i64) -> String {
    Iqd(v).format_grouped()
}

fn row(id: &str, c1: String, c2: String, c3: String, c4: String, c5: String) -> RowData {
    RowData {
        id: id.into(),
        col1: c1.into(),
        col2: c2.into(),
        col3: c3.into(),
        col4: c4.into(),
        col5: c5.into(),
    }
}

fn set_rows(model: ModelRc<RowData>, rows: Vec<RowData>) -> ModelRc<RowData> {
    let _ = model;
    ModelRc::new(VecModel::from(rows))
}

fn refresh(ui: &MainWindow, state: &State) {
    let lang = state.lang;
    let db = &state.db;
    if let Ok(stats) = db.dashboard_stats(&today_iso()) {
        ui.set_kpi_employees(SharedString::from(stats.total_employees.to_string()));
        ui.set_kpi_present(SharedString::from(stats.present_today.to_string()));
        ui.set_kpi_pending_leave(SharedString::from(stats.pending_leave.to_string()));
        ui.set_kpi_payroll(SharedString::from(grouped(stats.estimated_payroll_iqd)));
    }
    let company_key = if lang.is_rtl() { "company_name_ar" } else { "company_name_en" };
    if let Ok(Some(name)) = db.get_setting(company_key) {
        ui.set_company_name(SharedString::from(name));
    }
    refresh_employees(ui, state, "");
    if let Ok(records) = db.list_attendance(200) {
        let rows = records
            .iter()
            .map(|r| {
                row(
                    &r.id,
                    r.employee_code.clone(),
                    r.full_name_ar.clone(),
                    r.work_date.clone(),
                    format!("{} - {}", r.check_in_at, r.check_out_at),
                    format!(
                        "{} · {}m / OT {}m",
                        tr(lang, &r.status),
                        r.late_minutes,
                        r.overtime_minutes
                    ),
                )
            })
            .collect();
        ui.set_attendance_rows(set_rows(ui.get_attendance_rows(), rows));
    }
    if let Ok(records) = db.list_leave(200) {
        let rows = records
            .iter()
            .map(|r| {
                row(
                    &r.id,
                    r.employee_code.clone(),
                    r.full_name_ar.clone(),
                    if lang.is_rtl() { r.leave_type_ar.clone() } else { r.leave_type_en.clone() },
                    format!("{} → {}", r.start_date, r.end_date),
                    format!("{} · {}", r.days_count, tr(lang, &r.status)),
                )
            })
            .collect();
        ui.set_leave_rows(set_rows(ui.get_leave_rows(), rows));
    }
    if let Ok(records) = db.list_loans(200) {
        let rows = records
            .iter()
            .map(|r| {
                row(
                    &r.id,
                    r.employee_code.clone(),
                    r.full_name_ar.clone(),
                    grouped(r.principal_iqd),
                    grouped(r.monthly_install_iqd),
                    format!("{} · {}", grouped(r.remaining_iqd), tr(lang, &r.status)),
                )
            })
            .collect();
        ui.set_loan_rows(set_rows(ui.get_loan_rows(), rows));
    }
    match db.latest_payroll() {
        Ok(Some(summary)) => {
            let rows = summary
                .items
                .iter()
                .map(|i| {
                    row(
                        &i.employee_id,
                        i.employee_code.clone(),
                        if lang.is_rtl() { i.full_name_ar.clone() } else { i.full_name_en.clone() },
                        grouped(i.gross_iqd),
                        grouped(i.deductions_iqd),
                        if i.anomalies.is_empty() {
                            grouped(i.net_iqd)
                        } else {
                            format!("{} ⚠ {}", grouped(i.net_iqd), i.anomalies.join(","))
                        },
                    )
                })
                .collect();
            ui.set_payroll_rows(set_rows(ui.get_payroll_rows(), rows));
            ui.set_payroll_summary(SharedString::from(format!(
                "{} {:04}-{:02} · {} · {}: {} · {}: {} · {}: {}",
                tr(lang, "payroll_run"),
                summary.period_year,
                summary.period_month,
                summary.status,
                tr(lang, "gross"),
                grouped(summary.total_gross_iqd),
                tr(lang, "net_pay"),
                grouped(summary.total_net_iqd),
                tr(lang, "employer_ss"),
                grouped(summary.total_er_ss_iqd),
            )));
        }
        _ => {
            ui.set_payroll_rows(set_rows(ui.get_payroll_rows(), Vec::new()));
            ui.set_payroll_summary(SharedString::from(""));
        }
    }
}

fn refresh_employees(ui: &MainWindow, state: &State, search: &str) {
    let lang = state.lang;
    if let Ok(employees) = state.db.list_employees(search, 500) {
        let rows = employees
            .iter()
            .map(|e| {
                row(
                    &e.id,
                    e.employee_code.clone(),
                    e.display_name(lang.is_rtl()).to_string(),
                    if lang.is_rtl() {
                        e.department_name_ar.clone()
                    } else {
                        e.department_name_en.clone()
                    },
                    grouped(e.basic_salary_iqd + e.allowances_iqd),
                    tr(lang, &e.employment_status).to_string(),
                )
            })
            .collect();
        ui.set_employees(set_rows(ui.get_employees(), rows));
    }
}

fn status_ok(ui: &MainWindow, state: &State) {
    ui.set_status(SharedString::from(tr(state.lang, "saved")));
}

fn status_err(ui: &MainWindow, state: &State, err: &dyn std::fmt::Display) {
    let text = err.to_string();
    let shown = if text.starts_with("error.") {
        tr(state.lang, &text).to_string()
    } else {
        text
    };
    ui.set_status(SharedString::from(shown));
}

fn parse_amount(text: &SharedString) -> i64 {
    Iqd::parse(text.as_str()).map(|v| v.amount()).unwrap_or(0)
}

fn self_test() -> Result<(), Box<dyn std::error::Error>> {
    let mut db = Db::open_in_memory()?;
    assert!(db.login("admin", "Admin@123")?.is_some());
    let seeded = db.seed_demo(&today_iso())?;
    assert_eq!(seeded, 12);
    let now = chrono::Local::now();
    use chrono::Datelike;
    let summary = db.run_payroll(now.year() as i64, now.month() as i64, 250)?;
    assert_eq!(summary.items.len(), 12);
    assert!(summary.total_net_iqd > 0);
    let csv = supra_reports::payroll_csv(&summary, Lang::Ar)?;
    assert!(csv.starts_with('\u{feff}'));
    let words = supra_i18n::tafqeet::tafqeet_ar(1_250_000);
    assert_eq!(words, "مليون ومئتان وخمسون ألفاً");
    assert_eq!(db.integrity_check()?, "ok");
    println!("SUPRA SELF-TEST OK");
    Ok(())
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().collect();
    if args.iter().any(|a| a == "--version") {
        println!("supra-hr {}", env!("CARGO_PKG_VERSION"));
        return Ok(());
    }
    if args.iter().any(|a| a == "--self-test") {
        return self_test();
    }
    if args.iter().any(|a| a == "--help") {
        println!("Supra HR\n  --self-test   run headless checks and exit\n  --version     print version");
        return Ok(());
    }

    let dir = data_dir();
    std::fs::create_dir_all(&dir)?;
    let db = Db::open(&dir.join("supra-hr.db"))?;
    let lang = Lang::from_code(
        db.get_setting("language")?.as_deref().unwrap_or("ar"),
    );
    let dark = db.get_setting("theme")?.as_deref() == Some("dark");
    let state = Rc::new(RefCell::new(State { db, lang, dark, data_dir: dir }));

    let ui = MainWindow::new()?;
    let _ = slint::select_bundled_translation(lang.code());
    ui.set_is_rtl(lang.is_rtl());
    ui.set_dark(dark);
    ui.set_att_date(SharedString::from(today_iso()));
    ui.set_leave_start(SharedString::from(today_iso()));
    ui.set_leave_end(SharedString::from(today_iso()));
    {
        use chrono::Datelike;
        let now = chrono::Local::now();
        ui.set_payroll_year(now.year());
        ui.set_payroll_month(now.month() as i32);
    }
    refresh(&ui, &state.borrow());

    // --- callbacks -------------------------------------------------------
    {
        let weak = ui.as_weak();
        let state = state.clone();
        ui.on_login(move |user, pass| {
            if let Some(ui) = weak.upgrade() {
                let mut st = state.borrow_mut();
                match st.db.login(user.as_str(), pass.as_str()) {
                    Ok(Some(_)) => {
                        ui.set_logged_in(true);
                        ui.set_status(SharedString::from(""));
                        refresh(&ui, &st);
                    }
                    Ok(None) => {
                        let msg = tr(st.lang, "error.login_failed").to_string();
                        ui.set_status(SharedString::from(msg));
                    }
                    Err(e) => status_err(&ui, &st, &e),
                }
            }
        });
    }
    {
        let weak = ui.as_weak();
        let state = state.clone();
        ui.on_toggle_language(move || {
            if let Some(ui) = weak.upgrade() {
                let mut st = state.borrow_mut();
                st.lang = st.lang.toggled();
                let _ = slint::select_bundled_translation(st.lang.code());
                ui.set_is_rtl(st.lang.is_rtl());
                let _ = st.db.set_setting("language", st.lang.code());
                refresh(&ui, &st);
            }
        });
    }
    {
        let weak = ui.as_weak();
        let state = state.clone();
        ui.on_toggle_theme(move || {
            if let Some(ui) = weak.upgrade() {
                let mut st = state.borrow_mut();
                st.dark = !st.dark;
                ui.set_dark(st.dark);
                let _ = st.db.set_setting("theme", if st.dark { "dark" } else { "light" });
            }
        });
    }
    {
        let weak = ui.as_weak();
        let state = state.clone();
        ui.on_refresh_data(move || {
            if let Some(ui) = weak.upgrade() {
                refresh(&ui, &state.borrow());
            }
        });
    }
    {
        let weak = ui.as_weak();
        let state = state.clone();
        ui.on_search_employees(move |query| {
            if let Some(ui) = weak.upgrade() {
                refresh_employees(&ui, &state.borrow(), query.as_str());
            }
        });
    }
    {
        let weak = ui.as_weak();
        let state = state.clone();
        ui.on_add_employee(move |code, name_ar, name_en, salary, allowances, dept| {
            if let Some(ui) = weak.upgrade() {
                let mut st = state.borrow_mut();
                let input = NewEmployee {
                    employee_code: code.to_string(),
                    full_name_ar: name_ar.to_string(),
                    full_name_en: name_en.to_string(),
                    department_code: dept.to_string(),
                    basic_salary_iqd: parse_amount(&salary),
                    allowances_iqd: parse_amount(&allowances),
                    ..Default::default()
                };
                match st.db.create_employee(&input) {
                    Ok(_) => {
                        refresh(&ui, &st);
                        status_ok(&ui, &st);
                    }
                    Err(e) => status_err(&ui, &st, &e),
                }
            }
        });
    }
    {
        let weak = ui.as_weak();
        let state = state.clone();
        ui.on_delete_employee(move |id| {
            if let Some(ui) = weak.upgrade() {
                let mut st = state.borrow_mut();
                match st.db.delete_employee(id.as_str()) {
                    Ok(_) => refresh(&ui, &st),
                    Err(e) => status_err(&ui, &st, &e),
                }
            }
        });
    }
    {
        let weak = ui.as_weak();
        let state = state.clone();
        ui.on_add_attendance(move |code, date, check_in, check_out| {
            if let Some(ui) = weak.upgrade() {
                let mut st = state.borrow_mut();
                let date = if date.is_empty() {
                    today_iso()
                } else {
                    date.to_string()
                };
                match st.db.record_attendance(
                    code.as_str(),
                    &date,
                    check_in.as_str(),
                    check_out.as_str(),
                ) {
                    Ok(_) => {
                        refresh(&ui, &st);
                        status_ok(&ui, &st);
                    }
                    Err(e) => status_err(&ui, &st, &e),
                }
            }
        });
    }
    {
        let weak = ui.as_weak();
        let state = state.clone();
        ui.on_add_leave(move |code, leave_type, start, end| {
            if let Some(ui) = weak.upgrade() {
                let mut st = state.borrow_mut();
                match st.db.create_leave(
                    code.as_str(),
                    leave_type.as_str(),
                    start.as_str(),
                    end.as_str(),
                    "",
                ) {
                    Ok(_) => {
                        refresh(&ui, &st);
                        status_ok(&ui, &st);
                    }
                    Err(e) => status_err(&ui, &st, &e),
                }
            }
        });
    }
    {
        let weak = ui.as_weak();
        let state = state.clone();
        ui.on_approve_leave(move |id| {
            if let Some(ui) = weak.upgrade() {
                let mut st = state.borrow_mut();
                match st.db.decide_leave(id.as_str(), true) {
                    Ok(_) => refresh(&ui, &st),
                    Err(e) => status_err(&ui, &st, &e),
                }
            }
        });
    }
    {
        let weak = ui.as_weak();
        let state = state.clone();
        ui.on_run_payroll(move |year, month, cash_rounding| {
            if let Some(ui) = weak.upgrade() {
                let mut st = state.borrow_mut();
                let unit = if cash_rounding { 250 } else { 1 };
                match st.db.run_payroll(year as i64, month as i64, unit) {
                    Ok(_) => {
                        refresh(&ui, &st);
                        status_ok(&ui, &st);
                    }
                    Err(e) => status_err(&ui, &st, &e),
                }
            }
        });
    }
    {
        let weak = ui.as_weak();
        let state = state.clone();
        ui.on_lock_payroll(move || {
            if let Some(ui) = weak.upgrade() {
                let mut st = state.borrow_mut();
                match st.db.lock_latest_payroll() {
                    Ok(_) => {
                        refresh(&ui, &st);
                        status_ok(&ui, &st);
                    }
                    Err(e) => status_err(&ui, &st, &e),
                }
            }
        });
    }
    {
        let weak = ui.as_weak();
        let state = state.clone();
        ui.on_add_loan(move |code, principal, installment| {
            if let Some(ui) = weak.upgrade() {
                let mut st = state.borrow_mut();
                match st.db.create_loan(
                    code.as_str(),
                    parse_amount(&principal),
                    parse_amount(&installment),
                ) {
                    Ok(_) => {
                        refresh(&ui, &st);
                        status_ok(&ui, &st);
                    }
                    Err(e) => status_err(&ui, &st, &e),
                }
            }
        });
    }
    {
        let weak = ui.as_weak();
        let state = state.clone();
        ui.on_export_report(move |kind| {
            if let Some(ui) = weak.upgrade() {
                let st = state.borrow();
                let result = (|| -> Result<PathBuf, Box<dyn std::error::Error>> {
                    let summary = st
                        .db
                        .latest_payroll()?
                        .ok_or("Run payroll first")?;
                    let exports = st.data_dir.join("exports");
                    std::fs::create_dir_all(&exports)?;
                    let stamp = format!("{:04}-{:02}", summary.period_year, summary.period_month);
                    match kind.as_str() {
                        "xlsx" => {
                            let path = exports.join(format!("payroll-{stamp}.xlsx"));
                            supra_reports::write_payroll_xlsx(&path, &summary, st.lang)?;
                            Ok(path)
                        }
                        "bank" => {
                            let path = exports.join(format!("bank-{stamp}.csv"));
                            let text = supra_reports::bank_export_csv(&summary)?;
                            supra_reports::write_text(&path, &text)?;
                            Ok(path)
                        }
                        "payslips" => {
                            let company = ui.get_company_name().to_string();
                            for item in &summary.items {
                                let path = exports
                                    .join(format!("payslip-{stamp}-{}.html", item.employee_code));
                                let html = supra_reports::payslip_html(
                                    &company, &summary, item, st.lang,
                                );
                                supra_reports::write_text(&path, &html)?;
                            }
                            Ok(exports)
                        }
                        _ => {
                            let path = exports.join(format!("payroll-{stamp}.csv"));
                            let text = supra_reports::payroll_csv(&summary, st.lang)?;
                            supra_reports::write_text(&path, &text)?;
                            Ok(path)
                        }
                    }
                })();
                match result {
                    Ok(path) => ui.set_status(SharedString::from(path.display().to_string())),
                    Err(e) => status_err(&ui, &st, &e),
                }
            }
        });
    }
    {
        let weak = ui.as_weak();
        let state = state.clone();
        ui.on_backup(move || {
            if let Some(ui) = weak.upgrade() {
                let st = state.borrow();
                let stamp = chrono::Local::now().format("%Y%m%d-%H%M%S");
                let path = st
                    .data_dir
                    .join("backups")
                    .join(format!("supra-hr-{stamp}.db"));
                match st.db.backup_to(&path) {
                    Ok(_) => ui.set_status(SharedString::from(path.display().to_string())),
                    Err(e) => status_err(&ui, &st, &e),
                }
            }
        });
    }
    {
        let weak = ui.as_weak();
        let state = state.clone();
        ui.on_load_demo(move || {
            if let Some(ui) = weak.upgrade() {
                let mut st = state.borrow_mut();
                match st.db.seed_demo(&today_iso()) {
                    Ok(_) => {
                        refresh(&ui, &st);
                        status_ok(&ui, &st);
                    }
                    Err(e) => status_err(&ui, &st, &e),
                }
            }
        });
    }
    {
        let weak = ui.as_weak();
        let state = state.clone();
        ui.on_save_company(move |name| {
            if let Some(ui) = weak.upgrade() {
                let st = state.borrow();
                let key = if st.lang.is_rtl() {
                    "company_name_ar"
                } else {
                    "company_name_en"
                };
                match st.db.set_setting(key, name.as_str()) {
                    Ok(_) => {
                        refresh(&ui, &st);
                        status_ok(&ui, &st);
                    }
                    Err(e) => status_err(&ui, &st, &e),
                }
            }
        });
    }
    {
        let weak = ui.as_weak();
        let state = state.clone();
        ui.on_change_password(move |current, new| {
            if let Some(ui) = weak.upgrade() {
                let mut st = state.borrow_mut();
                match st.db.change_password("admin", current.as_str(), new.as_str()) {
                    Ok(true) => status_ok(&ui, &st),
                    Ok(false) => {
                        let msg = tr(st.lang, "error.login_failed").to_string();
                        ui.set_status(SharedString::from(msg));
                    }
                    Err(e) => status_err(&ui, &st, &e),
                }
            }
        });
    }

    ui.run()?;
    Ok(())
}
