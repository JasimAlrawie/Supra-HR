//! Bundled Arabic/English catalog for Rust-side strings, BiDi-safe IQD
//! formatting, numeral conversion, and amount-in-words (tafqeet / التفقيط).
//! Slint UI strings live in translations/ and switch at runtime; this
//! catalog covers validation messages, reports and enum labels.

pub mod tafqeet;

use serde::{Deserialize, Serialize};
use supra_core::Iqd;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum Lang {
    #[default]
    Ar,
    En,
}

impl Lang {
    pub fn code(self) -> &'static str {
        match self { Lang::Ar => "ar", Lang::En => "en" }
    }
    pub fn is_rtl(self) -> bool {
        matches!(self, Lang::Ar)
    }
    pub fn toggled(self) -> Self {
        match self { Lang::Ar => Lang::En, Lang::En => Lang::Ar }
    }
    pub fn from_code(code: &str) -> Self {
        if code.starts_with("en") { Lang::En } else { Lang::Ar }
    }
}

/// Rust-side translation lookup. Unknown keys fall back to English, then
/// to the key itself so a missing string is visible, never blank.
pub fn tr<'a>(lang: Lang, key: &'a str) -> &'a str {
    let ar = match key {
        "app.name" => "سوبرا للموارد البشرية",
        "employee" => "الموظف",
        "employee_code" => "الرقم الوظيفي",
        "full_name" => "الاسم الكامل",
        "department" => "القسم",
        "job_title" => "المسمى الوظيفي",
        "status" => "الحالة",
        "basic_salary" => "الراتب الأساسي",
        "allowances" => "المخصصات",
        "deductions" => "الاستقطاعات",
        "gross" => "إجمالي الراتب",
        "net_pay" => "صافي الراتب",
        "payslip" => "قسيمة الراتب",
        "payroll_run" => "مسير الرواتب",
        "social_security" => "الضمان الاجتماعي",
        "employee_ss" => "ضمان الموظف (5%)",
        "employer_ss" => "ضمان صاحب العمل (12%)",
        "loan" => "سلفة",
        "loan_deduction" => "استقطاع السلفة",
        "overtime" => "العمل الإضافي",
        "annual_leave" => "الإجازة السنوية",
        "sick_leave" => "الإجازة المرضية",
        "attendance" => "الحضور والانصراف",
        "present" => "حاضر",
        "late" => "متأخر",
        "absent" => "غائب",
        "pending" => "قيد الانتظار",
        "approved" => "معتمد",
        "rejected" => "مرفوض",
        "active" => "نشط",
        "amount_in_words" => "المبلغ كتابةً",
        "period" => "الفترة",
        "company" => "الشركة",
        "signature" => "التوقيع",
        "bank_account" => "الحساب المصرفي",
        "saved" => "تم الحفظ بنجاح",
        "error.required" => "هذا الحقل مطلوب",
        "error.invalid_amount" => "مبلغ غير صالح",
        "error.employee_not_found" => "الموظف غير موجود",
        "error.login_failed" => "اسم المستخدم أو كلمة المرور غير صحيحة",
        "error.payroll_locked" => "مسير الرواتب مقفل ولا يمكن تعديله",
        _ => "",
    };
    let en = match key {
        "app.name" => "Supra HR",
        "employee" => "Employee",
        "employee_code" => "Employee Code",
        "full_name" => "Full Name",
        "department" => "Department",
        "job_title" => "Job Title",
        "status" => "Status",
        "basic_salary" => "Basic Salary",
        "allowances" => "Allowances",
        "deductions" => "Deductions",
        "gross" => "Gross Pay",
        "net_pay" => "Net Pay",
        "payslip" => "Payslip",
        "payroll_run" => "Payroll Run",
        "social_security" => "Social Security",
        "employee_ss" => "Employee SS (5%)",
        "employer_ss" => "Employer SS (12%)",
        "loan" => "Loan / Advance",
        "loan_deduction" => "Loan Deduction",
        "overtime" => "Overtime",
        "annual_leave" => "Annual Leave",
        "sick_leave" => "Sick Leave",
        "attendance" => "Attendance",
        "present" => "Present",
        "late" => "Late",
        "absent" => "Absent",
        "pending" => "Pending",
        "approved" => "Approved",
        "rejected" => "Rejected",
        "active" => "Active",
        "amount_in_words" => "Amount in Words",
        "period" => "Period",
        "company" => "Company",
        "signature" => "Signature",
        "bank_account" => "Bank Account",
        "saved" => "Saved successfully",
        "error.required" => "This field is required",
        "error.invalid_amount" => "Invalid amount",
        "error.employee_not_found" => "Employee not found",
        "error.login_failed" => "Incorrect username or password",
        "error.payroll_locked" => "Payroll run is locked and cannot be changed",
        _ => "",
    };
    match lang {
        Lang::Ar if !ar.is_empty() => ar,
        _ if !en.is_empty() => en,
        _ => key,
    }
}

pub fn to_arabic_digits(text: &str) -> String {
    text.chars()
        .map(|c| match c {
            '0'..='9' => char::from_u32('٠' as u32 + (c as u32 - '0' as u32)).unwrap_or(c),
            ',' => '٬',
            _ => c,
        })
        .collect()
}

pub fn to_western_digits(text: &str) -> String {
    text.chars()
        .map(|c| match c {
            '٠'..='٩' => char::from_digit((c as u32) - ('٠' as u32), 10).unwrap_or(c),
            '٬' => ',',
            _ => c,
        })
        .collect()
}

/// BiDi-safe IQD display. The number is wrapped in Unicode isolates
/// (FSI/PDI) in Arabic so commas and the minus sign never flip.
pub fn format_iqd(lang: Lang, amount: Iqd, arabic_digits: bool) -> String {
    let grouped = amount.format_grouped();
    let grouped = if arabic_digits { to_arabic_digits(&grouped) } else { grouped };
    match lang {
        Lang::Ar => format!("\u{2068}{grouped}\u{2069} د.ع"),
        Lang::En => format!("IQD {grouped}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn catalog_and_digits() {
        assert_eq!(tr(Lang::Ar, "net_pay"), "صافي الراتب");
        assert_eq!(tr(Lang::En, "net_pay"), "Net Pay");
        assert_eq!(tr(Lang::Ar, "unknown.key"), "unknown.key");
        assert_eq!(to_arabic_digits("1,250"), "١٬٢٥٠");
        assert_eq!(to_western_digits("١٬٢٥٠"), "1,250");
        assert!(format_iqd(Lang::Ar, Iqd(1250), false).contains("1,250"));
        assert_eq!(format_iqd(Lang::En, Iqd(1250), false), "IQD 1,250");
    }
}
