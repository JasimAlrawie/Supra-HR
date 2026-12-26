use std::path::Path;

use rust_xlsxwriter::{Color, Format, Workbook};
use supra_core::{Language, PayrollItemSummary, PayrollRun};

use crate::error::ReportError;

/// Exports a monthly Payroll Register to a native Excel `.xlsx` workbook
/// with automatic Right-to-Left worksheet layout when `lang == Language::Ar`.
pub fn export_payroll_xlsx(
    run: &PayrollRun,
    items: &[PayrollItemSummary],
    lang: Language,
    path: &Path,
) -> Result<(), ReportError> {
    let mut workbook = Workbook::new();
    let worksheet = workbook.add_worksheet();
    let sheet_title = format!("{}-{:02}", run.period_year, run.period_month);
    worksheet.set_name(&sheet_title)?;

    if lang.is_rtl() {
        worksheet.set_right_to_left(true);
    }

    let header_fmt = Format::new()
        .set_bold()
        .set_font_color(Color::White)
        .set_background_color(Color::RGB(0x0F1F2E));
    let money_fmt = Format::new().set_num_format("#,##0");
    let total_money_fmt = Format::new()
        .set_bold()
        .set_num_format("#,##0")
        .set_background_color(Color::RGB(0xE2E8F0));
    let total_label_fmt = Format::new()
        .set_bold()
        .set_background_color(Color::RGB(0xE2E8F0));

    let headers: &[&str] = match lang {
        Language::Ar => &[
            "الرمز الوظيفي",
            "اسم الموظف",
            "القسم",
            "الإجمالي (د.ع)",
            "الاستقطاعات (د.ع)",
            "فرق التقريب (د.ع)",
            "صافي الراتب (د.ع)",
            "ضمان صاحب العمل (د.ع)",
        ],
        Language::En => &[
            "Employee Code",
            "Employee Name",
            "Department",
            "Gross (IQD)",
            "Deductions (IQD)",
            "Rounding Delta (IQD)",
            "Net Pay (IQD)",
            "Employer SS (IQD)",
        ],
    };

    for (col, label) in headers.iter().enumerate() {
        worksheet.write_string_with_format(0, col as u16, *label, &header_fmt)?;
    }

    for (idx, item) in items.iter().enumerate() {
        let row = (idx + 1) as u32;
        let name = match lang {
            Language::Ar => &item.employee_name_ar,
            Language::En => {
                if !item.employee_name_en.trim().is_empty() {
                    &item.employee_name_en
                } else {
                    &item.employee_name_ar
                }
            }
        };
        let dept = match lang {
            Language::Ar => &item.department_name_ar,
            Language::En => {
                if !item.department_name_en.trim().is_empty() {
                    &item.department_name_en
                } else {
                    &item.department_name_ar
                }
            }
        };

        worksheet.write_string(row, 0, &item.employee_code)?;
        worksheet.write_string(row, 1, name)?;
        worksheet.write_string(row, 2, dept)?;
        worksheet.write_number_with_format(row, 3, item.gross_iqd.amount() as f64, &money_fmt)?;
        worksheet.write_number_with_format(
            row,
            4,
            item.deductions_iqd.amount() as f64,
            &money_fmt,
        )?;
        worksheet.write_number_with_format(
            row,
            5,
            item.rounding_delta_iqd.amount() as f64,
            &money_fmt,
        )?;
        worksheet.write_number_with_format(row, 6, item.net_iqd.amount() as f64, &money_fmt)?;
        worksheet.write_number_with_format(
            row,
            7,
            item.employer_ss_iqd.amount() as f64,
            &money_fmt,
        )?;
    }

    let total_row = (items.len() + 1) as u32;
    let total_label = if lang.is_rtl() {
        "الإجمالي"
    } else {
        "Total"
    };
    worksheet.write_string_with_format(total_row, 0, total_label, &total_label_fmt)?;
    worksheet.write_string_with_format(total_row, 1, "", &total_label_fmt)?;
    worksheet.write_string_with_format(total_row, 2, "", &total_label_fmt)?;
    worksheet.write_number_with_format(
        total_row,
        3,
        run.total_gross_iqd.amount() as f64,
        &total_money_fmt,
    )?;
    worksheet.write_number_with_format(
        total_row,
        4,
        run.total_deduct_iqd.amount() as f64,
        &total_money_fmt,
    )?;
    worksheet.write_number_with_format(total_row, 5, 0.0, &total_money_fmt)?;
    worksheet.write_number_with_format(
        total_row,
        6,
        run.total_net_iqd.amount() as f64,
        &total_money_fmt,
    )?;
    worksheet.write_number_with_format(
        total_row,
        7,
        run.total_er_ss_iqd.amount() as f64,
        &total_money_fmt,
    )?;

    worksheet.set_column_width(0, 16)?;
    worksheet.set_column_width(1, 28)?;
    worksheet.set_column_width(2, 22)?;
    for col in 3..=7 {
        worksheet.set_column_width(col, 18)?;
    }

    workbook.save(path)?;
    Ok(())
}
