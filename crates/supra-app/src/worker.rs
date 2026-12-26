use std::path::PathBuf;

use chrono::Utc;
use crossbeam_channel::Receiver;
use supra_core::{
    ComplianceProfile, DashboardSummary, Employee, Language, NewEmployeeInput, PayrollItemSummary,
    PayrollRun,
};
use supra_db::Database;
use supra_i18n::msg;
use supra_reports::{export_payroll_csv_utf8_bom, export_payroll_xlsx};

/// Commands sent from the Slint UI thread to the background SQLite worker thread.
pub enum AppCommand {
    Login {
        username: String,
        password: String,
        lang: Language,
    },
    RefreshAll,
    SearchEmployees {
        query: String,
    },
    CreateEmployee {
        input: NewEmployeeInput,
        lang: Language,
    },
    RunPayroll {
        lang: Language,
    },
    ExportPayrollXlsx {
        path: PathBuf,
        lang: Language,
    },
    ExportPayrollCsv {
        path: PathBuf,
        lang: Language,
    },
    SaveSettings {
        profile: ComplianceProfile,
        lang: Language,
    },
    BackupDatabase {
        path: PathBuf,
        lang: Language,
    },
}

/// Events posted back from the worker thread to the Slint UI event loop.
pub enum AppEvent {
    AuthSucceeded {
        user_id: String,
        display_name: String,
    },
    AuthFailed {
        message: String,
    },
    DataRefreshed {
        dashboard: DashboardSummary,
        employees: Vec<Employee>,
        payroll_run: Option<PayrollRun>,
        payroll_items: Vec<PayrollItemSummary>,
        profile: ComplianceProfile,
    },
    EmployeesUpdated {
        employees: Vec<Employee>,
    },
    Toast {
        message: String,
    },
}

pub fn spawn_worker<F>(db_path: PathBuf, rx: Receiver<AppCommand>, on_event: F)
where
    F: Fn(AppEvent) + Send + Sync + 'static,
{
    std::thread::Builder::new()
        .name("supra-db-worker".to_string())
        .spawn(move || {
            let mut db = match Database::open(&db_path) {
                Ok(db) => db,
                Err(err) => {
                    tracing::error!(error = %err, "Failed to open SQLite database");
                    on_event(AppEvent::Toast {
                        message: format!("DB error: {err}"),
                    });
                    return;
                }
            };

            let mut active_user_id: Option<String> = None;

            while let Ok(cmd) = rx.recv() {
                match cmd {
                    AppCommand::Login {
                        username,
                        password,
                        lang,
                    } => match db.authenticate(&username, &password) {
                        Ok(Some((user_id, display_name))) => {
                            active_user_id = Some(user_id.clone());
                            on_event(AppEvent::AuthSucceeded {
                                user_id,
                                display_name,
                            });
                            emit_refresh(&db, &on_event);
                        }
                        Ok(None) => {
                            on_event(AppEvent::AuthFailed {
                                message: msg("auth.invalid", lang).to_string(),
                            });
                        }
                        Err(e) => {
                            on_event(AppEvent::AuthFailed {
                                message: e.to_string(),
                            });
                        }
                    },
                    AppCommand::RefreshAll => {
                        emit_refresh(&db, &on_event);
                    }
                    AppCommand::SearchEmployees { query } => match db.list_employees(&query) {
                        Ok(employees) => on_event(AppEvent::EmployeesUpdated { employees }),
                        Err(e) => on_event(AppEvent::Toast {
                            message: e.to_string(),
                        }),
                    },
                    AppCommand::CreateEmployee { input, lang } => {
                        match db.create_employee(active_user_id.as_deref(), &input) {
                            Ok(_) => {
                                on_event(AppEvent::Toast {
                                    message: msg("employee.saved", lang).to_string(),
                                });
                                emit_refresh(&db, &on_event);
                            }
                            Err(e) => on_event(AppEvent::Toast {
                                message: e.to_string(),
                            }),
                        }
                    }
                    AppCommand::RunPayroll { lang } => {
                        let (year, month) = Database::current_period();
                        match db.generate_payroll_run(active_user_id.as_deref(), year, month) {
                            Ok(_) => {
                                on_event(AppEvent::Toast {
                                    message: msg("payroll.calculated", lang).to_string(),
                                });
                                emit_refresh(&db, &on_event);
                            }
                            Err(e) => on_event(AppEvent::Toast {
                                message: e.to_string(),
                            }),
                        }
                    }
                    AppCommand::ExportPayrollXlsx { path, lang } => {
                        match db.latest_payroll_items() {
                            Ok((Some(run), items)) => {
                                match export_payroll_xlsx(&run, &items, lang, &path) {
                                    Ok(()) => on_event(AppEvent::Toast {
                                        message: msg("export.done", lang).to_string(),
                                    }),
                                    Err(e) => on_event(AppEvent::Toast {
                                        message: e.to_string(),
                                    }),
                                }
                            }
                            Ok((None, _)) => on_event(AppEvent::Toast {
                                message: "No payroll run found".to_string(),
                            }),
                            Err(e) => on_event(AppEvent::Toast {
                                message: e.to_string(),
                            }),
                        }
                    }
                    AppCommand::ExportPayrollCsv { path, lang } => {
                        match db.latest_payroll_items() {
                            Ok((Some(_), items)) => {
                                match export_payroll_csv_utf8_bom(&items, lang, &path) {
                                    Ok(()) => on_event(AppEvent::Toast {
                                        message: msg("export.done", lang).to_string(),
                                    }),
                                    Err(e) => on_event(AppEvent::Toast {
                                        message: e.to_string(),
                                    }),
                                }
                            }
                            Ok((None, _)) => on_event(AppEvent::Toast {
                                message: "No payroll run found".to_string(),
                            }),
                            Err(e) => on_event(AppEvent::Toast {
                                message: e.to_string(),
                            }),
                        }
                    }
                    AppCommand::SaveSettings { profile, lang } => {
                        match db.save_compliance_profile(active_user_id.as_deref(), &profile) {
                            Ok(()) => {
                                on_event(AppEvent::Toast {
                                    message: msg("settings.saved", lang).to_string(),
                                });
                                emit_refresh(&db, &on_event);
                            }
                            Err(e) => on_event(AppEvent::Toast {
                                message: e.to_string(),
                            }),
                        }
                    }
                    AppCommand::BackupDatabase { path, lang } => match db.backup_to(&path) {
                        Ok(()) => on_event(AppEvent::Toast {
                            message: format!(
                                "{} ({})",
                                msg("backup.done", lang),
                                Utc::now().format("%H:%M")
                            ),
                        }),
                        Err(e) => on_event(AppEvent::Toast {
                            message: e.to_string(),
                        }),
                    },
                }
            }
        })
        .expect("Failed to spawn background worker thread");
}

fn emit_refresh<F>(db: &Database, on_event: &F)
where
    F: Fn(AppEvent),
{
    let dashboard = match db.dashboard_summary() {
        Ok(d) => d,
        Err(e) => {
            on_event(AppEvent::Toast {
                message: e.to_string(),
            });
            return;
        }
    };
    let employees = db.list_employees("").unwrap_or_default();
    let (payroll_run, payroll_items) = db.latest_payroll_items().unwrap_or((None, Vec::new()));
    let profile = db.get_compliance_profile().unwrap_or_default();

    on_event(AppEvent::DataRefreshed {
        dashboard,
        employees,
        payroll_run,
        payroll_items,
        profile,
    });
}
