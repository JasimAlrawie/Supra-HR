use argon2::password_hash::{PasswordHash, PasswordHasher, PasswordVerifier, SaltString};
use argon2::Argon2;
use rand_core::OsRng;

use crate::error::DbError;

/// Hashes a plaintext password using Argon2id with a unique random salt.
pub fn hash_password(password: &str) -> Result<String, DbError> {
    let salt = SaltString::generate(&mut OsRng);
    let argon2 = Argon2::default();
    argon2
        .hash_password(password.as_bytes(), &salt)
        .map(|h| h.to_string())
        .map_err(|e| DbError::Auth(e.to_string()))
}

/// Verifies a plaintext password against a stored Argon2id PHC string.
pub fn verify_password(password: &str, phc_hash: &str) -> Result<bool, DbError> {
    let parsed = PasswordHash::new(phc_hash).map_err(|e| DbError::Auth(e.to_string()))?;
    Ok(Argon2::default()
        .verify_password(password.as_bytes(), &parsed)
        .is_ok())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hashes_and_verifies_argon2id_password() {
        let hash = hash_password("Supra!2026").unwrap();
        assert!(verify_password("Supra!2026", &hash).unwrap());
        assert!(!verify_password("wrong-password", &hash).unwrap());
    }
}
