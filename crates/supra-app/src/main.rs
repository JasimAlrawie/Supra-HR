#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod worker;

use std::path::PathBuf;
use std::rc::Rc;

use chrono::Utc;
use crossbeam_channel::bounded;
use directories::ProjectDirs;
use slint::{ModelRc, SharedString, VecModel};
use supra_core::{ComplianceProfile, Iqd, Language, NewEmployeeInput};
use supra_i18n::{employment_status_label, format_iqd, payroll_status_label};
use tracing_subscriber::EnvFilter;

use crate::worker::{spawn_worker, AppCommand, AppEvent};

slint::include_modules!();

fn app_data_paths() -> (PathBuf, PathBuf) {
    if let Some(proj) = ProjectDirs::from("com", "SupraHR", "SupraHR") {
        let data_dir = proj.data_local_dir().to_path_buf();
        let logs_dir = data_dir.join("logs");
        let _ = std::fs::create_dir_all(&logs_dir);
        (data_dir.join("supra_hr.db"), logs_dir)
    } else {
        (PathBuf::from("supra_hr.db"), PathBuf::from("logs"))
    }
}

fn current_language(ui: &MainWindow) -> Language {
    if ui.global::<Theme>().get_is_rtl() {
        Language::Ar
    } else {
        Language::En
    }
}

fn main() -> anyhow::Result<()> {
    let (db_path, logs_dir) = app_data_paths();
    let file_appender = tracing_appender::rolling::daily(logs_dir, "supra-hr.log");
    let (non_blocking, _guard) = tracing_appender::non_blocking(file_appender);
    tracing_subscriber::fmt()
        .with_env_filter(EnvFilter::from_default_env().add_directive("info".parse()?))
        .with_writer(non_blocking)
        .init();

    let ui = MainWindow::new()?;

    // Select Arabic RTL by default after creating the first component (per Slint API requirement).
    if let Err(err) = slint::select_bundled_translation("ar") {
        tracing::warn!(error = %err, "Failed to select bundled Arabic translation");
    }
    ui.global::<Theme>().set_is_rtl(true);

    let (tx, rx) = bounded::<AppCommand>(64);
    let ui_weak = ui.as_weak();

    spawn_worker(db_path, rx, move |event| {
        let handle = ui_weak.clone();
        let _ = slint::invoke_from_event_loop(move || {
            let Some(ui) = handle.upgrade() else {
                return;
            };
            let lang = current_language(&ui);
            let eastern = ui.get_cfg_eastern_digits();

            match event {
                AppEvent::AuthSucceeded {
                    user_id: _,
                    display_name,
                } => {
                    ui.set_auth_error(SharedString::default());
                    ui.set_current_user(display_name.into());
                    ui.set_is_authenticated(true);
                }
                AppEvent::AuthFailed { message } => {
                    ui.set_auth_error(message.into());
                }
                AppEvent::Toast { message } => {
                    ui.set_toast_message(message.into());
                }
                AppEvent::EmployeesUpdated { employees } => {
                    let rows: Vec<EmployeeRow> = employees
                        .into_iter()
                        .map(|e| EmployeeRow {
                            id: e.id.clone().into(),
                            code: e.employee_code.clone().into(),
                            name: e.display_name(lang).to_string().into(),
                            department: if lang.is_rtl() {
                                e.department_name_ar.into()
                            } else {
                                e.department_name_en.into()
                            },
                            salary: format_iqd(e.basic_salary_iqd, lang, eastern).into(),
                            status: employment_status_label(e.employment_status, lang).into(),
                        })
                        .collect();
                    ui.set_employees(ModelRc::from(Rc::new(VecModel::from(rows))));
                }
                AppEvent::DataRefreshed {
                    dashboard,
                    employees,
                    payroll_run,
                    payroll_items,
                    profile,
                } => {
                    ui.set_kpi_active_employees(dashboard.active_employees.to_string().into());
                    ui.set_kpi_present_today(dashboard.present_today.to_string().into());
                    ui.set_kpi_absent_late(dashboard.absent_or_late_today.to_string().into());
                    ui.set_kpi_pending_leaves(dashboard.pending_leave_requests.to_string().into());
                    ui.set_kpi_est_payroll(
                        format_iqd(dashboard.monthly_payroll_est_iqd, lang, eastern).into(),
                    );
                    ui.set_kpi_active_loans(
                        format_iqd(dashboard.active_loans_remaining_iqd, lang, eastern).into(),
                    );

                    ui.set_cfg_company_ar(profile.company_name_ar.into());
                    ui.set_cfg_company_en(profile.company_name_en.into());
                    ui.set_cfg_emp_ss_bps(profile.employee_ss_bps.to_string().into());
                    ui.set_cfg_er_ss_bps(profile.employer_ss_bps.to_string().into());
                    ui.set_cfg_cash_unit(profile.cash_rounding_unit.to_string().into());
                    ui.set_cfg_usd_rate(profile.usd_rate_iqd.to_string().into());
                    ui.set_cfg_eastern_digits(profile.eastern_digits);

                    let emp_rows: Vec<EmployeeRow> = employees
                        .into_iter()
                        .map(|e| EmployeeRow {
                            id: e.id.clone().into(),
                            code: e.employee_code.clone().into(),
                            name: e.display_name(lang).to_string().into(),
                            department: if lang.is_rtl() {
                                e.department_name_ar.into()
                            } else {
                                e.department_name_en.into()
                            },
                            salary: format_iqd(e.basic_salary_iqd, lang, profile.eastern_digits)
                                .into(),
                            status: employment_status_label(e.employment_status, lang).into(),
                        })
                        .collect();
                    ui.set_employees(ModelRc::from(Rc::new(VecModel::from(emp_rows))));

                    if let Some(run) = payroll_run {
                        ui.set_payroll_period_label(
                            format!("{}-{:02}", run.period_year, run.period_month).into(),
                        );
                        ui.set_payroll_status_label(
                            payroll_status_label(run.status, lang).into(),
                        );
                        ui.set_payroll_total_gross(
                            format_iqd(run.total_gross_iqd, lang, profile.eastern_digits).into(),
                        );
                        ui.set_payroll_total_deduct(
                            format_iqd(run.total_deduct_iqd, lang, profile.eastern_digits).into(),
                        );
                        ui.set_payroll_total_net(
                            format_iqd(run.total_net_iqd, lang, profile.eastern_digits).into(),
                        );
                    }

                    let pr_rows: Vec<PayrollRow> = payroll_items
                        .into_iter()
                        .map(|item| PayrollRow {
                            code: item.employee_code.into(),
                            name: if lang.is_rtl() {
                                item.employee_name_ar.into()
                            } else if !item.employee_name_en.trim().is_empty() {
                                item.employee_name_en.into()
                            } else {
                                item.employee_name_ar.into()
                            },
                            gross: format_iqd(item.gross_iqd, lang, profile.eastern_digits).into(),
                            deductions: format_iqd(
                                item.deductions_iqd,
                                lang,
                                profile.eastern_digits,
                            )
                            .into(),
                            net: format_iqd(item.net_iqd, lang, profile.eastern_digits).into(),
                            anomaly: item.anomaly_flag.unwrap_or_default().into(),
                        })
                        .collect();
                    ui.set_payroll_items(ModelRc::from(Rc::new(VecModel::from(pr_rows))));
                }
            }
        });
    });

    // Wire UI callbacks
    {
        let tx = tx.clone();
        let ui_weak = ui.as_weak();
        ui.on_login_submitted(move |username, password| {
            if let Some(ui) = ui_weak.upgrade() {
                let _ = tx.send(AppCommand::Login {
                    username: username.to_string(),
                    password: password.to_string(),
                    lang: current_language(&ui),
                });
            }
        });
    }

    {
        let tx = tx.clone();
        let ui_weak = ui.as_weak();
        ui.on_toggle_language(move || {
            if let Some(ui) = ui_weak.upgrade() {
                let next_rtl = !ui.global::<Theme>().get_is_rtl();
                let code = if next_rtl { "ar" } else { "en" };
                let _ = slint::select_bundled_translation(code);
                ui.global::<Theme>().set_is_rtl(next_rtl);
                if ui.get_is_authenticated() {
                    let _ = tx.send(AppCommand::RefreshAll);
                }
            }
        });
    }

    {
        let ui_weak = ui.as_weak();
        ui.on_toggle_theme(move || {
            if let Some(ui) = ui_weak.upgrade() {
                let dark = ui.global::<Theme>().get_is_dark();
                ui.global::<Theme>().set_is_dark(!dark);
            }
        });
    }

    {
        let tx = tx.clone();
        ui.on_search_employees(move |query| {
            let _ = tx.send(AppCommand::SearchEmployees {
                query: query.to_string(),
            });
        });
    }

    {
        let tx = tx.clone();
        let ui_weak = ui.as_weak();
        ui.on_submit_new_employee(move |code, name_ar, name_en, nid, phone, salary, ss| {
            if let Some(ui) = ui_weak.upgrade() {
                let parsed_salary = salary
                    .replace(',', "")
                    .trim()
                    .parse::<i64>()
                    .unwrap_or(0);
                let input = NewEmployeeInput {
                    employee_code: code.to_string(),
                    full_name_ar: name_ar.to_string(),
                    full_name_en: name_en.to_string(),
                    gender: "M".to_string(),
                    national_id_no: Some(nid.to_string()).filter(|s| !s.trim().is_empty()),
                    phone_primary: Some(phone.to_string()).filter(|s| !s.trim().is_empty()),
                    department_id: None,
                    job_title_id: None,
                    hire_date: Utc::now().format("%Y-%m-%d").to_string(),
                    basic_salary_iqd: Iqd(parsed_salary),
                    ss_enrolled: ss,
                    payment_method: "bank".to_string(),
                };
                let _ = tx.send(AppCommand::CreateEmployee {
                    input,
                    lang: current_language(&ui),
                });
                ui.set_show_add_employee(false);
            }
        });
    }

    {
        let tx = tx.clone();
        let ui_weak = ui.as_weak();
        ui.on_run_payroll_clicked(move || {
            if let Some(ui) = ui_weak.upgrade() {
                let _ = tx.send(AppCommand::RunPayroll {
                    lang: current_language(&ui),
                });
            }
        });
    }

    {
        let tx = tx.clone();
        let ui_weak = ui.as_weak();
        ui.on_export_xlsx_clicked(move || {
            if let Some(ui) = ui_weak.upgrade() {
                if let Some(path) = rfd::FileDialog::new()
                    .add_filter("Excel Workbook", &["xlsx"])
                    .set_file_name("supra-payroll.xlsx")
                    .save_file()
                {
                    let _ = tx.send(AppCommand::ExportPayrollXlsx {
                        path,
                        lang: current_language(&ui),
                    });
                }
            }
        });
    }

    {
        let tx = tx.clone();
        let ui_weak = ui.as_weak();
        ui.on_export_csv_clicked(move || {
            if let Some(ui) = ui_weak.upgrade() {
                if let Some(path) = rfd::FileDialog::new()
                    .add_filter("CSV (UTF-8 BOM)", &["csv"])
                    .set_file_name("supra-payroll.csv")
                    .save_file()
                {
                    let _ = tx.send(AppCommand::ExportPayrollCsv {
                        path,
                        lang: current_language(&ui),
                    });
                }
            }
        });
    }

    {
        let tx = tx.clone();
        let ui_weak = ui.as_weak();
        ui.on_backup_db_clicked(move || {
            if let Some(ui) = ui_weak.upgrade() {
                if let Some(path) = rfd::FileDialog::new()
                    .add_filter("SQLite Backup", &["db"])
                    .set_file_name("supra-hr-backup.db")
                    .save_file()
                {
                    let _ = tx.send(AppCommand::BackupDatabase {
                        path,
                        lang: current_language(&ui),
                    });
                }
            }
        });
    }

    {
        let tx = tx.clone();
        let ui_weak = ui.as_weak();
        ui.on_save_settings_clicked(
            move |company_ar, company_en, emp_ss, er_ss, cash_unit, usd_rate, eastern| {
                if let Some(ui) = ui_weak.upgrade() {
                    let defaults = ComplianceProfile::default();
                    let profile = ComplianceProfile {
                        company_name_ar: company_ar.to_string(),
                        company_name_en: company_en.to_string(),
                        employee_ss_bps: emp_ss.trim().parse().unwrap_or(defaults.employee_ss_bps),
                        employer_ss_bps: er_ss.trim().parse().unwrap_or(defaults.employer_ss_bps),
                        cash_rounding_unit: cash_unit
                            .trim()
                            .parse()
                            .unwrap_or(defaults.cash_rounding_unit),
                        usd_rate_iqd: usd_rate.trim().parse().unwrap_or(defaults.usd_rate_iqd),
                        eastern_digits: eastern,
                        ..defaults
                    };
                    let _ = tx.send(AppCommand::SaveSettings {
                        profile,
                        lang: current_language(&ui),
                    });
                }
            },
        );
    }

    ui.run()?;
    Ok(())
}
