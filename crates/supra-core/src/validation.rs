use crate::error::CoreError;
use crate::models::NewEmployeeInput;

/// Validates an Iraqi Unified National Card ID (12 numeric digits) when provided.
pub fn validate_national_id(id: &str) -> Result<(), CoreError> {
    let trimmed = id.trim();
    if trimmed.is_empty() {
        return Ok(());
    }
    if trimmed.len() != 12 || !trimmed.chars().all(|c| c.is_ascii_digit()) {
        return Err(CoreError::Validation {
            field: "national_id_no",
            message: "must be exactly 12 ASCII digits".to_string(),
        });
    }
    Ok(())
}

/// Validates input before inserting a new employee record.
pub fn validate_new_employee(input: &NewEmployeeInput) -> Result<(), CoreError> {
    if input.employee_code.trim().is_empty() {
        return Err(CoreError::Validation {
            field: "employee_code",
            message: "employee code is required".to_string(),
        });
    }
    if input.full_name_ar.trim().is_empty() && input.full_name_en.trim().is_empty() {
        return Err(CoreError::Validation {
            field: "full_name_ar",
            message: "at least one name (Arabic or English) is required".to_string(),
        });
    }
    if input.basic_salary_iqd.is_negative() {
        return Err(CoreError::Validation {
            field: "basic_salary_iqd",
            message: "basic salary cannot be negative".to_string(),
        });
    }
    if input.gender != "M" && input.gender != "F" {
        return Err(CoreError::Validation {
            field: "gender",
            message: "gender must be 'M' or 'F'".to_string(),
        });
    }
    if let Some(ref nid) = input.national_id_no {
        validate_national_id(nid)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::money::Iqd;

    #[test]
    fn validates_unified_national_id() {
        assert!(validate_national_id("199012345678").is_ok());
        assert!(validate_national_id("").is_ok());
        assert!(validate_national_id("12345").is_err());
        assert!(validate_national_id("19901234567A").is_err());
    }

    #[test]
    fn validates_employee_input() {
        let valid = NewEmployeeInput {
            employee_code: "EMP-001".into(),
            full_name_ar: "أحمد علي حسن".into(),
            full_name_en: "Ahmed Ali Hassan".into(),
            gender: "M".into(),
            national_id_no: Some("199012345678".into()),
            phone_primary: Some("07701234567".into()),
            department_id: None,
            job_title_id: None,
            hire_date: "2025-01-15".into(),
            basic_salary_iqd: Iqd(1_000_000),
            ss_enrolled: true,
            payment_method: "bank".into(),
        };
        assert!(validate_new_employee(&valid).is_ok());
    }
}
