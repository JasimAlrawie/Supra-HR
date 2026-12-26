use chrono::Utc;
use rusqlite::{params, Connection};
use serde::Serialize;
use uuid::Uuid;

use crate::error::DbError;

/// Writes an immutable audit trail entry inside the active connection or transaction.
pub fn record_audit<B: Serialize, A: Serialize>(
    conn: &Connection,
    actor_user_id: Option<&str>,
    action: &str,
    entity_type: &str,
    entity_id: Option<&str>,
    before: Option<&B>,
    after: Option<&A>,
) -> Result<(), DbError> {
    let id = Uuid::now_v7().to_string();
    let now = Utc::now().to_rfc3339();
    let before_json = match before {
        Some(v) => Some(serde_json::to_string(v)?),
        None => None,
    };
    let after_json = match after {
        Some(v) => Some(serde_json::to_string(v)?),
        None => None,
    };

    conn.execute(
        "INSERT INTO audit_logs (id, actor_user_id, action, entity_type, entity_id, before_json, after_json, created_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
        params![id, actor_user_id, action, entity_type, entity_id, before_json, after_json, now],
    )?;
    Ok(())
}
