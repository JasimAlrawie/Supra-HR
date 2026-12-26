//! Exports and imports. CSV files carry a UTF-8 BOM so Arabic opens
//! correctly in Excel; XLSX sheets are RTL in Arabic mode; payslips are
//! print-ready bilingual HTML (Ctrl+P -> PDF) with tafqeet, which shapes
//! Arabic correctly in every browser, unlike a naive PDF text dump.

use std::path::Path;
use supra_core::models::Employee;
use supra_db::{PayrollItemRecord, PayrollSummary};
use supra_i18n::{tafqeet::tafqeet_iqd, tr, Lang};
use thiserror::Error;

#[derive(Debug, Error)]
pub enum ReportError {
    #[error(transparent)]
    Io(#[from] std::io::Error),
    #[error(transparent)]
    Csv(#[from] csv::Error),
    #[error(transparent)]
    Xlsx(#[from] rust_xlsxwriter::XlsxError),
    #[error("{0}")]
    Message(String),
}
pub type Result<T> = std::result::Result<T, ReportError>;

fn csv_bytes(headers: &[&str], rows: &[Vec<String>]) -> Result<String> {
    let mut writer = csv::Writer::from_writer(Vec::new());
    writer.write_record(headers)?;
    for row in rows {
        writer.write_record(row)?;
    }
    let bytes = writer
        .into_inner()
        .map_err(|e| ReportError::Message(e.to_string()))?;
    Ok(format!(
        "\u{feff}{}",
        String::from_utf8(bytes).map_err(|e| ReportError::Message(e.to_string()))?
    ))
}

pub fn payroll_csv(summary: &PayrollSummary, lang: Lang) -> Result<String> {
    let headers = [
        tr(lang, "employee_code"),
        tr(lang, "full_name"),
        tr(lang, "gross"),
        tr(lang, "employee_ss"),
        tr(lang, "loan_deduction"),
        tr(lang, "deductions"),
        tr(lang, "net_pay"),
        tr(lang, "employer_ss"),
    ];
    let rows: Vec<Vec<String>> = summary
        .items
        .iter()
        .map(|i| {
            vec![
                i.employee_code.clone(),
                if lang.is_rtl() { i.full_name_ar.clone() } else { i.full_name_en.clone() },
                i.gross_iqd.to_string(),
                i.employee_ss_iqd.to_string(),
                i.loan_deduction_iqd.to_string(),
                i.deductions_iqd.to_string(),
                i.net_iqd.to_string(),
                i.employer_ss_iqd.to_string(),
            ]
        })
        .collect();
    csv_bytes(&headers, &rows)
}

pub fn employees_csv(employees: &[Employee], lang: Lang) -> Result<String> {
    let headers = [
        tr(lang, "employee_code"),
        tr(lang, "full_name"),
        tr(lang, "department"),
        tr(lang, "basic_salary"),
        tr(lang, "allowances"),
        tr(lang, "status"),
    ];
    let rows: Vec<Vec<String>> = employees
        .iter()
        .map(|e| {
            vec![
                e.employee_code.clone(),
                e.display_name(lang.is_rtl()).to_string(),
                if lang.is_rtl() { e.department_name_ar.clone() } else { e.department_name_en.clone() },
                e.basic_salary_iqd.to_string(),
                e.allowances_iqd.to_string(),
                e.employment_status.clone(),
            ]
        })
        .collect();
    csv_bytes(&headers, &rows)
}

/// Generic bank transfer file: account, beneficiary, amount, reference.
pub fn bank_export_csv(summary: &PayrollSummary) -> Result<String> {
    let rows: Vec<Vec<String>> = summary
        .items
        .iter()
        .filter(|i| !i.bank_account_ref.is_empty() && i.net_iqd > 0)
        .map(|i| {
            vec![
                i.bank_account_ref.clone(),
                i.full_name_ar.clone(),
                i.net_iqd.to_string(),
                format!(
                    "SALARY-{:04}-{:02}-{}",
                    summary.period_year, summary.period_month, i.employee_code
                ),
            ]
        })
        .collect();
    csv_bytes(&["account", "beneficiary_name", "amount_iqd", "reference"], &rows)
}

pub fn write_text(path: &Path, text: &str) -> Result<()> {
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            std::fs::create_dir_all(parent)?;
        }
    }
    std::fs::write(path, text)?;
    Ok(())
}

pub fn write_payroll_xlsx(path: &Path, summary: &PayrollSummary, lang: Lang) -> Result<()> {
    use rust_xlsxwriter::Workbook;
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            std::fs::create_dir_all(parent)?;
        }
    }
    let mut workbook = Workbook::new();
    let worksheet = workbook.add_worksheet();
    worksheet.set_name(if lang.is_rtl() { "الرواتب" } else { "Payroll" })?;
    worksheet.set_right_to_left(lang.is_rtl());
    let headers = [
        tr(lang, "employee_code"),
        tr(lang, "full_name"),
        tr(lang, "gross"),
        tr(lang, "employee_ss"),
        tr(lang, "loan_deduction"),
        tr(lang, "net_pay"),
        tr(lang, "employer_ss"),
    ];
    for (col, header) in headers.iter().enumerate() {
        worksheet.write(0, col as u16, *header)?;
        worksheet.set_column_width(col as u16, 22.0)?;
    }
    for (idx, item) in summary.items.iter().enumerate() {
        let row = (idx + 1) as u32;
        let name = if lang.is_rtl() { &item.full_name_ar } else { &item.full_name_en };
        worksheet.write(row, 0, item.employee_code.as_str())?;
        worksheet.write(row, 1, name.as_str())?;
        worksheet.write(row, 2, item.gross_iqd)?;
        worksheet.write(row, 3, item.employee_ss_iqd)?;
        worksheet.write(row, 4, item.loan_deduction_iqd)?;
        worksheet.write(row, 5, item.net_iqd)?;
        worksheet.write(row, 6, item.employer_ss_iqd)?;
    }
    let total_row = (summary.items.len() + 1) as u32;
    worksheet.write(total_row, 1, if lang.is_rtl() { "المجموع" } else { "Total" })?;
    worksheet.write(total_row, 2, summary.total_gross_iqd)?;
    worksheet.write(total_row, 5, summary.total_net_iqd)?;
    workbook.save(path)?;
    Ok(())
}

pub fn escape_html(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

/// Print-ready payslip. Open in a browser and print / save as PDF;
/// Arabic shaping and RTL are handled by the browser text engine.
pub fn payslip_html(
    company_name: &str,
    summary: &PayrollSummary,
    item: &PayrollItemRecord,
    lang: Lang,
) -> String {
    let dir = if lang.is_rtl() { "rtl" } else { "ltr" };
    let name = if lang.is_rtl() { &item.full_name_ar } else { &item.full_name_en };
    let fmt = |v: i64| supra_core::Iqd(v).format_grouped();
    format!(
        r#"<!DOCTYPE html>
<html lang="{code}" dir="{dir}">
<head><meta charset="utf-8">
<title>{payslip} - {code_emp}</title>
<style>
body{{font-family:'Segoe UI',Tahoma,Arial,sans-serif;margin:40px;color:#14202b}}
.card{{max-width:720px;margin:auto;border:1px solid #d7dee6;border-radius:12px;padding:32px}}
h1{{font-size:22px;margin:0 0 4px}} .muted{{color:#64748b}}
table{{width:100%;border-collapse:collapse;margin-top:20px}}
td{{padding:10px 8px;border-bottom:1px solid #e6ebf0}}
td.amount{{text-align:end;font-variant-numeric:tabular-nums}}
tr.net td{{font-weight:700;font-size:18px;border-top:2px solid #0f766e}}
.words{{margin-top:18px;background:#f4f6f9;border-radius:8px;padding:14px}}
@media print{{body{{margin:0}}.card{{border:none}}}}
</style></head>
<body><div class="card">
<h1>{company}</h1>
<div class="muted">{payslip} · {period}: {year}-{month:02}</div>
<table>
<tr><td>{employee}</td><td class="amount">{name} ({code_emp})</td></tr>
<tr><td>{gross}</td><td class="amount">{gross_v} IQD</td></tr>
<tr><td>{overtime}</td><td class="amount">{overtime_v} IQD</td></tr>
<tr><td>{emp_ss}</td><td class="amount">-{emp_ss_v} IQD</td></tr>
<tr><td>{loan}</td><td class="amount">-{loan_v} IQD</td></tr>
<tr><td>{deductions}</td><td class="amount">-{ded_v} IQD</td></tr>
<tr class="net"><td>{net}</td><td class="amount">{net_v} IQD</td></tr>
</table>
<div class="words"><strong>{words_label}:</strong> {words}</div>
<p class="muted">{signature}: ____________________</p>
</div></body></html>"#,
        code = lang.code(),
        dir = dir,
        company = escape_html(company_name),
        payslip = tr(lang, "payslip"),
        period = tr(lang, "period"),
        year = summary.period_year,
        month = summary.period_month,
        employee = tr(lang, "employee"),
        name = escape_html(name),
        code_emp = escape_html(&item.employee_code),
        gross = tr(lang, "gross"),
        gross_v = fmt(item.gross_iqd),
        overtime = tr(lang, "overtime"),
        overtime_v = fmt(item.overtime_iqd),
        emp_ss = tr(lang, "employee_ss"),
        emp_ss_v = fmt(item.employee_ss_iqd),
        loan = tr(lang, "loan_deduction"),
        loan_v = fmt(item.loan_deduction_iqd),
        deductions = tr(lang, "deductions"),
        ded_v = fmt(item.deductions_iqd),
        net = tr(lang, "net_pay"),
        net_v = fmt(item.net_iqd),
        words_label = tr(lang, "amount_in_words"),
        words = escape_html(&tafqeet_iqd(lang, item.net_iqd)),
        signature = tr(lang, "signature"),
    )
}

#[derive(Debug, Clone, PartialEq)]
pub struct AttendanceImportRow {
    pub employee_code: String,
    pub work_date: String,
    pub check_in: String,
    pub check_out: String,
}

/// Parse a generic biometric-device CSV export. Accepted headers:
/// employee_code|code, date|work_date, check_in|in, check_out|out.
pub fn parse_attendance_csv(text: &str) -> Result<Vec<AttendanceImportRow>> {
    let mut reader = csv::ReaderBuilder::new()
        .flexible(true)
        .trim(csv::Trim::All)
        .from_reader(text.trim_start_matches('\u{feff}').as_bytes());
    let headers = reader.headers()?.clone();
    let find = |names: &[&str]| {
        headers.iter().position(|h| {
            names.contains(&h.trim().to_ascii_lowercase().as_str())
        })
    };
    let code_i = find(&["employee_code", "code", "emp_code"])
        .ok_or_else(|| ReportError::Message("missing employee_code column".into()))?;
    let date_i = find(&["date", "work_date"])
        .ok_or_else(|| ReportError::Message("missing date column".into()))?;
    let in_i = find(&["check_in", "in", "checkin"]);
    let out_i = find(&["check_out", "out", "checkout"]);
    let mut rows = Vec::new();
    for record in reader.records() {
        let record = record?;
        let get = |i: Option<usize>| {
            i.and_then(|idx| record.get(idx)).unwrap_or("").trim().to_string()
        };
        let code = get(Some(code_i));
        if code.is_empty() {
            continue;
        }
        rows.push(AttendanceImportRow {
            employee_code: code,
            work_date: get(Some(date_i)),
            check_in: get(in_i),
            check_out: get(out_i),
        });
    }
    Ok(rows)
}

#[derive(Debug, Clone, PartialEq)]
pub struct EmployeeImportRow {
    pub employee_code: String,
    pub full_name_ar: String,
    pub full_name_en: String,
    pub department_code: String,
    pub basic_salary_iqd: i64,
    pub allowances_iqd: i64,
}

pub fn parse_employees_csv(text: &str) -> Result<Vec<EmployeeImportRow>> {
    let mut reader = csv::ReaderBuilder::new()
        .flexible(true)
        .trim(csv::Trim::All)
        .from_reader(text.trim_start_matches('\u{feff}').as_bytes());
    let headers = reader.headers()?.clone();
    let find = |names: &[&str]| {
        headers.iter().position(|h| names.contains(&h.trim().to_ascii_lowercase().as_str()))
    };
    let code_i = find(&["employee_code", "code"])
        .ok_or_else(|| ReportError::Message("missing employee_code column".into()))?;
    let ar_i = find(&["full_name_ar", "name_ar", "name"]);
    let en_i = find(&["full_name_en", "name_en"]);
    let dept_i = find(&["department_code", "department", "dept"]);
    let basic_i = find(&["basic_salary_iqd", "basic_salary", "basic"]);
    let allow_i = find(&["allowances_iqd", "allowances"]);
    let mut rows = Vec::new();
    for record in reader.records() {
        let record = record?;
        let get = |i: Option<usize>| {
            i.and_then(|idx| record.get(idx)).unwrap_or("").trim().to_string()
        };
        let code = get(Some(code_i));
        if code.is_empty() {
            continue;
        }
        let parse_money = |s: String| {
            supra_core::Iqd::parse(&s).map(|v| v.amount()).unwrap_or(0)
        };
        rows.push(EmployeeImportRow {
            employee_code: code,
            full_name_ar: get(ar_i),
            full_name_en: get(en_i),
            department_code: get(dept_i),
            basic_salary_iqd: parse_money(get(basic_i)),
            allowances_iqd: parse_money(get(allow_i)),
        });
    }
    Ok(rows)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn summary() -> PayrollSummary {
        PayrollSummary {
            run_id: "r1".into(),
            period_year: 2026,
            period_month: 12,
            status: "draft".into(),
            total_gross_iqd: 1_250_000,
            total_deduct_iqd: 162_500,
            total_net_iqd: 1_087_500,
            total_emp_ss_iqd: 62_500,
            total_er_ss_iqd: 150_000,
            items: vec![PayrollItemRecord {
                employee_id: "e1".into(),
                employee_code: "E001".into(),
                full_name_ar: "أحمد محمد".into(),
                full_name_en: "Ahmed Mohammed".into(),
                bank_account_ref: "IQ1000".into(),
                gross_iqd: 1_250_000,
                deductions_iqd: 162_500,
                employee_ss_iqd: 62_500,
                loan_deduction_iqd: 100_000,
                overtime_iqd: 0,
                rounding_delta_iqd: 0,
                net_iqd: 1_087_500,
                employer_ss_iqd: 150_000,
                anomalies: vec![],
            }],
        }
    }

    #[test]
    fn csv_has_bom_and_arabic() {
        let csv = payroll_csv(&summary(), Lang::Ar).unwrap();
        assert!(csv.starts_with('\u{feff}'));
        assert!(csv.contains("أحمد محمد"));
        assert!(csv.contains("1087500"));
    }
    #[test]
    fn payslip_rtl_with_tafqeet() {
        let s = summary();
        let html = payslip_html("شركتي", &s, &s.items[0], Lang::Ar);
        assert!(html.contains("dir=\"rtl\""));
        assert!(html.contains("دينار عراقي فقط لا غير"));
    }
    #[test]
    fn attendance_import_aliases() {
        let rows = parse_attendance_csv(
            "code,date,in,out\nE001,2026-12-26,08:00,16:00\n",
        )
        .unwrap();
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].check_in, "08:00");
    }
    #[test]
    fn xlsx_writes_file() {
        let path = std::env::temp_dir().join("supra-test-payroll.xlsx");
        write_payroll_xlsx(&path, &summary(), Lang::Ar).unwrap();
        assert!(std::fs::metadata(&path).unwrap().len() > 1000);
        let _ = std::fs::remove_file(&path);
    }
}
