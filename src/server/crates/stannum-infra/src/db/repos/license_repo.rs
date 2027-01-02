use std::sync::Arc;

use async_trait::async_trait;
use rusqlite::{params, OptionalExtension};
use stannum_app::LicenseRepo;
use stannum_domain::{format_datetime_now, DomainError, DomainResult, License, LicenseStatus};

use crate::db::Database;

pub struct SqliteLicenseRepo(pub Arc<Database>);

fn status_to_str(status: LicenseStatus) -> &'static str {
    match status {
        LicenseStatus::Unused => "unused",
        LicenseStatus::Used => "used",
        LicenseStatus::Revoked => "revoked",
    }
}

fn str_to_status(raw: &str) -> LicenseStatus {
    match raw {
        "used" => LicenseStatus::Used,
        "revoked" => LicenseStatus::Revoked,
        _ => LicenseStatus::Unused,
    }
}

fn parse_license_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<License> {
    let status_raw: String = row.get(2)?;
    let unl_dur: i64 = row.get(6)?;
    let unl_traf: i64 = row.get(7)?;
    Ok(License {
        code: row.get(0)?,
        duration_days: row.get::<_, i64>(1)?.max(0) as u32,
        quota_gb: row.get::<_, i64>(4)?.max(0) as u32,
        unlimited_duration: unl_dur != 0,
        unlimited_traffic: unl_traf != 0,
        status: str_to_status(&status_raw),
        used_by: row.get(3)?,
        used_at: row.get(8)?,
        revoked_at: row.get(9)?,
        created_at: row.get(5)?,
    })
}

#[async_trait]
impl LicenseRepo for SqliteLicenseRepo {
    async fn find_by_code(&self, code: &str) -> DomainResult<Option<License>> {
        let conn = self.0.lock_conn()?;
        conn.query_row(
            "SELECT code, duration_days, status, used_by, quota_gb, created_at, unlimited_duration, unlimited_traffic, used_at, revoked_at
             FROM licenses WHERE code = ?1 COLLATE NOCASE",
            params![code],
            parse_license_row,
        )
        .optional()
        .map_err(|e| DomainError::Internal(format!("sqlite query license failed: {e}")))
    }

    async fn list_all(&self) -> DomainResult<Vec<License>> {
        let conn = self.0.lock_conn()?;
        let mut stmt = conn
            .prepare(
                "SELECT code, duration_days, status, used_by, quota_gb, created_at, unlimited_duration, unlimited_traffic, used_at, revoked_at
                 FROM licenses ORDER BY id DESC",
            )
            .map_err(|e| DomainError::Internal(format!("sqlite prepare list licenses failed: {e}")))?;
        let rows = stmt
            .query_map([], parse_license_row)
            .map_err(|e| DomainError::Internal(format!("sqlite list licenses failed: {e}")))?;
        let mut out = Vec::new();
        for row in rows {
            out.push(
                row.map_err(|e| {
                    DomainError::Internal(format!("sqlite read license row failed: {e}"))
                })?,
            );
        }
        Ok(out)
    }

    async fn list_by_user(&self, username: &str) -> DomainResult<Vec<License>> {
        let conn = self.0.lock_conn()?;
        let mut stmt = conn
            .prepare(
                "SELECT code, duration_days, status, used_by, quota_gb, created_at, unlimited_duration, unlimited_traffic, used_at, revoked_at
                 FROM licenses WHERE used_by = ?1 ORDER BY id DESC",
            )
            .map_err(|e| {
                DomainError::Internal(format!("sqlite prepare list user licenses failed: {e}"))
            })?;
        let rows = stmt
            .query_map(params![username], parse_license_row)
            .map_err(|e| DomainError::Internal(format!("sqlite list user licenses failed: {e}")))?;
        let mut out = Vec::new();
        for row in rows {
            out.push(
                row.map_err(|e| {
                    DomainError::Internal(format!("sqlite read license row failed: {e}"))
                })?,
            );
        }
        Ok(out)
    }

    async fn insert_front(&self, license: License) -> DomainResult<()> {
        let conn = self.0.lock_conn()?;
        conn.execute(
            "INSERT INTO licenses (code, duration_days, quota_gb, unlimited_duration, unlimited_traffic, speed_limit_enabled, speed_limit_mbps, status, used_by, used_at, revoked_at, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, 0, NULL, ?6, ?7, ?8, ?9, ?10)",
            params![
                license.code,
                i64::from(license.duration_days),
                i64::from(license.quota_gb),
                i64::from(license.unlimited_duration),
                i64::from(license.unlimited_traffic),
                status_to_str(license.status),
                license.used_by,
                license.used_at,
                license.revoked_at,
                license.created_at,
            ],
        )
        .map_err(|e| DomainError::Internal(format!("sqlite insert license failed: {e}")))?;
        Ok(())
    }

    async fn update(&self, license: License) -> DomainResult<()> {
        let conn = self.0.lock_conn()?;
        conn.execute(
            "UPDATE licenses
             SET duration_days = ?1,
                 quota_gb = ?2,
                 unlimited_duration = ?3,
                 unlimited_traffic = ?4,
                 speed_limit_enabled = 0,
                 speed_limit_mbps = NULL,
                 status = ?5,
                 used_by = ?6,
                 used_at = ?7,
                 revoked_at = ?8,
                 created_at = ?9
             WHERE code = ?10 COLLATE NOCASE",
            params![
                i64::from(license.duration_days),
                i64::from(license.quota_gb),
                i64::from(license.unlimited_duration),
                i64::from(license.unlimited_traffic),
                status_to_str(license.status),
                license.used_by,
                license.used_at,
                license.revoked_at,
                license.created_at,
                license.code,
            ],
        )
        .map_err(|e| DomainError::Internal(format!("sqlite update license failed: {e}")))?;
        Ok(())
    }

    async fn claim_unused(&self, code: &str, username: &str) -> DomainResult<Option<License>> {
        let conn = self.0.lock_conn()?;
        let now = format_datetime_now();
        let affected = conn
            .execute(
                "UPDATE licenses
                 SET status = 'used', used_by = ?1, used_at = ?2
                 WHERE code = ?3 COLLATE NOCASE AND status = 'unused'",
                params![username, now, code],
            )
            .map_err(|e| DomainError::Internal(format!("sqlite claim license failed: {e}")))?;
        if affected == 0 {
            return Ok(None);
        }
        conn.query_row(
            "SELECT code, duration_days, status, used_by, quota_gb, created_at, unlimited_duration, unlimited_traffic, used_at, revoked_at
             FROM licenses WHERE code = ?1 COLLATE NOCASE",
            params![code],
            parse_license_row,
        )
        .optional()
        .map_err(|e| DomainError::Internal(format!("sqlite query claimed license failed: {e}")))
    }

    async fn release_claim(&self, code: &str, username: &str) -> DomainResult<()> {
        let conn = self.0.lock_conn()?;
        conn.execute(
            "UPDATE licenses
             SET status = 'unused', used_by = NULL, used_at = NULL
             WHERE code = ?1 COLLATE NOCASE AND status = 'used' AND used_by = ?2",
            params![code, username],
        )
        .map_err(|e| DomainError::Internal(format!("sqlite release license failed: {e}")))?;
        Ok(())
    }

    async fn delete_by_code(&self, code: &str) -> DomainResult<bool> {
        let conn = self.0.lock_conn()?;
        let affected = conn
            .execute(
                "DELETE FROM licenses WHERE code = ?1 COLLATE NOCASE",
                params![code],
            )
            .map_err(|e| DomainError::Internal(format!("sqlite delete license failed: {e}")))?;
        Ok(affected > 0)
    }
}
