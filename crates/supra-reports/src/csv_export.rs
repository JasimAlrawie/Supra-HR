use std::fs::File;
use std::io::Write;
use std::path::Path;

use supra_core::{Language, PayrollItemSummary};

use crate::error::ReportError;

/// Exports payroll items to CSV encoded in **UTF-8 with BOM** (`EF BB BF`)
/// so Arabic text opens correctly in Microsoft Excel on Windows.
pub fn export_payroll_csv_utf8_bom(
    items: &[PayrollItemSummary],
    lang: Language,
    path: &Path,
) -> Result<(), ReportError> {
    let mut file = File::create(path)?;
    file.write_all(&[0xEF, 0xBB, 0xBF])?;

    let mut wtr = csv::Writer::from_writer(file);
    if lang.is_rtl() {
        wtr.write_record([
            "الرمز الوظيفي",
            "اسم الموظف",
            "الإجمالي (د.ع)",
            "الاستقطاعات (د.ع)",
            "فرق التقريب (د.ع)",
            "صافي الراتب (د.ع)",
        ])?;
    } else {
        wtr.write_record([
            "Employee Code",
            "Employee Name",
            "Gross (IQD)",
            "Deductions (IQD)",
            "Rounding Delta (IQD)",
            "Net Pay (IQD)",
        ])?;
    }

    for item in items {
        let name = if lang.is_rtl() {
            &item.employee_name_ar
        } else if !item.employee_name_en.trim().is_empty() {
            &item.employee_name_en
        } else {
            &item.employee_name_ar
        };
        wtr.write_record([
            item.employee_code.as_str(),
            name,
            &item.gross_iqd.amount().to_string(),
            &item.deductions_iqd.amount().to_string(),
            &item.rounding_delta_iqd.amount().to_string(),
            &item.net_iqd.amount().to_string(),
        ])?;
    }

    wtr.flush()?;
    Ok(())
}
