use supra_core::{EmploymentStatus, Language, PayrollStatus};

/// Localized display label for employment status.
pub fn employment_status_label(status: EmploymentStatus, lang: Language) -> &'static str {
    match (status, lang) {
        (EmploymentStatus::Active, Language::Ar) => "نشط",
        (EmploymentStatus::Active, Language::En) => "Active",
        (EmploymentStatus::Probation, Language::Ar) => "تحت التجربة",
        (EmploymentStatus::Probation, Language::En) => "Probation",
        (EmploymentStatus::OnLeave, Language::Ar) => "في إجازة",
        (EmploymentStatus::OnLeave, Language::En) => "On Leave",
        (EmploymentStatus::Suspended, Language::Ar) => "موقوف",
        (EmploymentStatus::Suspended, Language::En) => "Suspended",
        (EmploymentStatus::Terminated, Language::Ar) => "منتهي الخدمة",
        (EmploymentStatus::Terminated, Language::En) => "Terminated",
    }
}

/// Localized display label for payroll run lifecycle status.
pub fn payroll_status_label(status: PayrollStatus, lang: Language) -> &'static str {
    match (status, lang) {
        (PayrollStatus::Draft, Language::Ar) => "مسودة",
        (PayrollStatus::Draft, Language::En) => "Draft",
        (PayrollStatus::Review, Language::Ar) => "قيد المراجعة",
        (PayrollStatus::Review, Language::En) => "In Review",
        (PayrollStatus::Approved, Language::Ar) => "معتمد",
        (PayrollStatus::Approved, Language::En) => "Approved",
        (PayrollStatus::Locked, Language::Ar) => "مقفل / مدفوع",
        (PayrollStatus::Locked, Language::En) => "Locked / Paid",
    }
}

/// Localized display label for payroll component codes.
pub fn component_label(code: &str, lang: Language) -> &'static str {
    match (code, lang) {
        ("BASIC", Language::Ar) => "الراتب الأساسي",
        ("BASIC", Language::En) => "Basic Salary",
        ("ALLOWANCES", Language::Ar) => "المخصصات",
        ("ALLOWANCES", Language::En) => "Allowances",
        ("OVERTIME", Language::Ar) => "العمل الإضافي",
        ("OVERTIME", Language::En) => "Overtime",
        ("UNPAID_LEAVE", Language::Ar) => "إجازة بدون راتب",
        ("UNPAID_LEAVE", Language::En) => "Unpaid Leave",
        ("LATE_DEDUCTION", Language::Ar) => "استقطاع التأخير",
        ("LATE_DEDUCTION", Language::En) => "Late Deduction",
        ("SS_EMPLOYEE", Language::Ar) => "الضمان الاجتماعي (الموظف)",
        ("SS_EMPLOYEE", Language::En) => "Social Security (Employee)",
        ("SS_EMPLOYER", Language::Ar) => "الضمان الاجتماعي (صاحب العمل)",
        ("SS_EMPLOYER", Language::En) => "Social Security (Employer)",
        ("LOAN_INSTALL", Language::Ar) => "قسط سلفة",
        ("LOAN_INSTALL", Language::En) => "Loan Installment",
        _ => "Component",
    }
}

/// Localized toast / status message lookup by key.
pub fn msg(key: &str, lang: Language) -> &'static str {
    match (key, lang) {
        ("auth.invalid", Language::Ar) => "اسم المستخدم أو كلمة المرور غير صحيحة",
        ("auth.invalid", Language::En) => "Invalid username or password",
        ("employee.saved", Language::Ar) => "تم حفظ بيانات الموظف بنجاح",
        ("employee.saved", Language::En) => "Employee saved successfully",
        ("payroll.calculated", Language::Ar) => "تم احتساب مسير الرواتب بنجاح",
        ("payroll.calculated", Language::En) => "Payroll calculated successfully",
        ("payroll.locked", Language::Ar) => "تم اعتماد وقفل مسير الرواتب",
        ("payroll.locked", Language::En) => "Payroll run approved and locked",
        ("backup.done", Language::Ar) => "تم إنشاء النسخة الاحتياطية والتحقق منها",
        ("backup.done", Language::En) => "Backup created and integrity verified",
        ("settings.saved", Language::Ar) => "تم حفظ الإعدادات بنجاح",
        ("settings.saved", Language::En) => "Settings saved successfully",
        ("export.done", Language::Ar) => "تم تصدير التقرير بنجاح",
        ("export.done", Language::En) => "Report exported successfully",
        _ => "",
    }
}
