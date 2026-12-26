use supra_core::CoreError;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum DbError {
    #[error("database error: {0}")]
    Sql(#[from] rusqlite::Error),

    #[error("domain error: {0}")]
    Core(#[from] CoreError),

    #[error("serialization error: {0}")]
    Json(#[from] serde_json::Error),

    #[error("password hashing error: {0}")]
    Auth(String),

    #[error("backup integrity check failed: {0}")]
    IntegrityFailed(String),

    #[error("record not found: {0}")]
    NotFound(String),

    #[error("io error: {0}")]
    Io(#[from] std::io::Error),
}
