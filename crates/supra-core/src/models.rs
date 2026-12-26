use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Employee {
    pub id: String,
    pub employee_code: String,
    pub full_name_ar: String,
    pub full_name_en: String,
    pub gender: String,
    pub national_id_no: Option<String>,
    pub phone_primary: Option<String>,
    pub email: Option<String>,
    pub department_name_ar: String,
    pub department_name_en: String,
    pub job_title_ar: String,
    pub job_title_en: String,
    pub hire_date: String,
    pub employment_status: String,
    pub basic_salary_iqd: i64,
    pub allowances_iqd: i64,
    pub bank_account_ref: Option<String>,
}

impl Employee {
    pub fn display_name(&self, arabic: bool) -> &str {
        if arabic {
            if self.full_name_ar.is_empty() { &self.full_name_en } else { &self.full_name_ar }
        } else if self.full_name_en.is_empty() {
            &self.full_name_ar
        } else {
            &self.full_name_en
        }
    }
}
