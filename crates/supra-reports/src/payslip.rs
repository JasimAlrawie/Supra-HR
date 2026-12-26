use std::path::Path;

use supra_core::{ComplianceProfile, PayrollItemSummary, PayrollRun};
use supra_i18n::{tafqeet_ar, tafqeet_en};

use crate::error::ReportError;

/// Generates a self-contained printable bilingual (Arabic RTL + English LTR) HTML payslip
/// ready for Microsoft Edge / Chrome Print-to-PDF with connected Arabic typography.
pub fn write_bilingual_payslip_html(
    profile: &ComplianceProfile,
    run: &PayrollRun,
    item: &PayrollItemSummary,
    path: &Path,
) -> Result<(), ReportError> {
    let words_ar = tafqeet_ar(item.net_iqd);
    let words_en = tafqeet_en(item.net_iqd);
    let period = format!("{}-{:02}", run.period_year, run.period_month);

    let html = format!(
        r#"<!DOCTYPE html>
<html lang="ar" dir="rtl">
<head>
  <meta charset="UTF-8">
  <title>Payslip - {code} - {period}</title>
  <style>
    body {{ font-family: 'IBM Plex Sans Arabic', 'Segoe UI', Tahoma, sans-serif; color: #0F172A; background: #fff; margin: 32px; }}
    .card {{ border: 1px solid #CBD5E1; border-radius: 8px; padding: 24px; max-width: 760px; margin: auto; }}
    .header {{ display: flex; justify-content: space-between; border-bottom: 2px solid #0F766E; padding-bottom: 12px; margin-bottom: 20px; }}
    .grid {{ display: grid; grid-template-columns: 1fr 1fr; gap: 12px; margin-bottom: 20px; font-size: 14px; }}
    table {{ width: 100%; border-collapse: collapse; margin-top: 12px; }}
    th, td {{ border: 1px solid #E2E8F0; padding: 10px 12px; text-align: right; }}
    th {{ background: #0F1F2E; color: #fff; }}
    .num {{ direction: ltr; text-align: left; font-variant-numeric: tabular-nums; }}
    .net {{ background: #F0FDFA; font-weight: bold; font-size: 16px; color: #0F766E; }}
    .words {{ margin-top: 16px; padding: 12px; background: #F8FAFC; border-radius: 6px; font-size: 13px; }}
    .en {{ direction: ltr; text-align: left; color: #475569; margin-top: 4px; }}
  </style>
</head>
<body>
  <div class="card">
    <div class="header">
      <div>
        <h2 style="margin:0;">{company_ar}</h2>
        <div class="en" style="margin:2px 0 0;">{company_en}</div>
      </div>
      <div style="text-align:left;">
        <strong>قسيمة الراتب / Payslip</strong>
        <div class="num">{period}</div>
      </div>
    </div>
    <div class="grid">
      <div><strong>الموظف:</strong> {name_ar}</div>
      <div class="en"><strong>Employee:</strong> {name_en}</div>
      <div><strong>الرمز الوظيفي:</strong> <span class="num">{code}</span></div>
      <div><strong>القسم:</strong> {dept_ar}</div>
    </div>
    <table>
      <thead>
        <tr><th>البيان / Description</th><th class="num">المبلغ (IQD)</th></tr>
      </thead>
      <tbody>
        <tr><td>الإجمالي / Gross Pay</td><td class="num">{gross}</td></tr>
        <tr><td>الاستقطاعات / Total Deductions</td><td class="num">{deduct}</td></tr>
        <tr><td>فرق التقريب النقدي / Rounding Delta</td><td class="num">{delta}</td></tr>
        <tr class="net"><td>صافي الراتب / Net Pay</td><td class="num">{net}</td></tr>
      </tbody>
    </table>
    <div class="words">
      <div><strong>المبلغ كتابةً:</strong> {words_ar}</div>
      <div class="en"><strong>Amount in Words:</strong> {words_en}</div>
    </div>
  </div>
</body>
</html>
"#,
        company_ar = escape_html(&profile.company_name_ar),
        company_en = escape_html(&profile.company_name_en),
        code = escape_html(&item.employee_code),
        name_ar = escape_html(&item.employee_name_ar),
        name_en = escape_html(&item.employee_name_en),
        dept_ar = escape_html(&item.department_name_ar),
        period = period,
        gross = item.gross_iqd.format_plain(),
        deduct = item.deductions_iqd.format_plain(),
        delta = item.rounding_delta_iqd.format_plain(),
        net = item.net_iqd.format_plain(),
        words_ar = words_ar,
        words_en = words_en,
    );

    std::fs::write(path, html)?;
    Ok(())
}

fn escape_html(input: &str) -> String {
    input
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#39;")
}
