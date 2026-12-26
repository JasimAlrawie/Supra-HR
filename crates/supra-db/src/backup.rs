use std::path::Path;
use std::time::Duration;

use rusqlite::backup::Backup;
use rusqlite::Connection;

use crate::error::DbError;

/// Performs a safe online SQLite backup while the database is in WAL mode,
/// then runs `PRAGMA integrity_check` on the resulting backup file.
pub fn backup_and_verify(src_conn: &Connection, dest_path: &Path) -> Result<(), DbError> {
    if let Some(parent) = dest_path.parent() {
        if !parent.as_os_str().is_empty() {
            std::fs::create_dir_all(parent)?;
        }
    }

    let mut dst_conn = Connection::open(dest_path)?;
    {
        let backup = Backup::new(src_conn, &mut dst_conn)?;
        backup.run_to_completion(100, Duration::from_millis(25), None)?;
    }

    let result: String = dst_conn.query_row("PRAGMA integrity_check;", [], |row| row.get(0))?;
    if result.eq_ignore_ascii_case("ok") {
        Ok(())
    } else {
        Err(DbError::IntegrityFailed(result))
    }
}
