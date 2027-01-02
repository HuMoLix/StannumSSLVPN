pub mod repos;

use std::collections::{BTreeMap, HashMap};
use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, MutexGuard};

use rand::distributions::Alphanumeric;
use rand::Rng;
use rusqlite::types::ValueRef;
use rusqlite::{params, Connection, OptionalExtension};
use stannum_domain::{
    default_roles, effective_speed_limit_mbs, format_datetime_from_unix_secs, format_datetime_now,
    is_infinite_duration, is_infinite_traffic, now_unix_secs, role_max_devices_dto,
    BehaviorAuditClientSummary, BehaviorAuditRecord, BehaviorAuditResponse, ClientTrafficShare,
    DomainError, DomainResult, TrafficAnalytics, TrafficPoint, User, UserDeviceRecord, UserStatus,
    ROLE_SUPER_ADMIN, SUPER_ADMIN_TRAFFIC_BYTES, UNLIMITED_DURATION_DAYS,
};
use stannum_protocol::{derive_password_key, ClientTelemetryReport};
use tracing::warn;

use crate::config::ServerConfig;

#[derive(Debug, Clone)]
pub struct BootstrapAdminNotice {
    pub username: String,
    pub generated_password: Option<String>,
}

pub struct Database {
    conn: Mutex<Connection>,
    path: Option<PathBuf>,
    audit_seq: AtomicU64,
    bootstrap_notice: Option<BootstrapAdminNotice>,
}

pub(crate) fn u64_to_i64(val: u64) -> i64 {
    val.min(i64::MAX as u64) as i64
}

pub(crate) fn i64_to_u64(val: i64) -> u64 {
    val.max(0) as u64
}

fn generate_initial_password(len: usize) -> String {
    rand::thread_rng()
        .sample_iter(&Alphanumeric)
        .take(len)
        .map(char::from)
        .collect()
}

pub(crate) fn parse_i128_col(row: &rusqlite::Row<'_>, idx: usize) -> rusqlite::Result<i128> {
    match row.get_ref(idx)? {
        ValueRef::Integer(v) => Ok(v as i128),
        ValueRef::Real(v) => Ok(v as i128),
        ValueRef::Text(bytes) => Ok(std::str::from_utf8(bytes)
            .ok()
            .and_then(|s| s.trim().parse::<i128>().ok())
            .unwrap_or(0)),
        _ => Ok(0),
    }
}

pub(crate) fn parse_devices_json(raw: &str) -> Vec<UserDeviceRecord> {
    serde_json::from_str::<Vec<UserDeviceRecord>>(raw).unwrap_or_default()
}

pub(crate) fn parse_user_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<User> {
    let pw_blob: Vec<u8> = row.get(1)?;
    let mut pw_key = [0u8; 32];
    if pw_blob.len() == 32 {
        pw_key.copy_from_slice(&pw_blob);
    }
    let status_str: String = row.get(3)?;
    let status = if status_str == "disabled" {
        UserStatus::Disabled
    } else {
        UserStatus::Active
    };
    let unlimited_i: i64 = row.get(4)?;
    let remaining_bytes = parse_i128_col(row, 5)?;
    let speed_opt: Option<i64> = row.get(8)?;
    let max_dev: i64 = row.get(9)?;
    let bound_dev: i64 = row.get(10)?;
    let unbind_q: i64 = row.get(11)?;
    let unbind_r: i64 = row.get(12)?;
    let devices_raw: String = row.get(15).unwrap_or_else(|_| "[]".to_string());
    let devices = parse_devices_json(&devices_raw);
    let role: String = row.get(2)?;
    let days_remaining: i32 = row.get(6)?;

    Ok(User {
        username: row.get(0)?,
        pw_key,
        role: role.clone(),
        status,
        unlimited: unlimited_i != 0 || is_infinite_traffic(remaining_bytes),
        remaining_bytes,
        days_remaining,
        expires_at: row.get(7)?,
        speed_limit_override_mbs: speed_opt.map(|v| v.max(0) as u32),
        max_device_count: if max_dev <= 0 && role == ROLE_SUPER_ADMIN {
            0
        } else {
            role_max_devices_dto(&role)
        },
        bound_device_count: if !devices.is_empty() {
            devices.len() as u32
        } else {
            bound_dev.max(0) as u32
        },
        unbind_quota: unbind_q.max(0) as u32,
        unbind_remaining: unbind_r.max(0) as u32,
        devices,
        totp_secret: row.get(13)?,
        created_at: row.get(14)?,
    })
}

pub(crate) fn status_to_str(status: UserStatus) -> &'static str {
    match status {
        UserStatus::Active => "active",
        UserStatus::Disabled => "disabled",
    }
}

impl Database {
    pub fn open(config: &ServerConfig) -> Result<Self, String> {
        let path = config.database_path.clone();
        let conn = match &path {
            Some(p) => {
                if let Some(parent) = p.parent() {
                    if !parent.as_os_str().is_empty() {
                        fs::create_dir_all(parent).map_err(|e| {
                            format!("failed to create sqlite dir {}: {e}", parent.display())
                        })?;
                    }
                }
                let c = Connection::open(p)
                    .map_err(|e| format!("failed to open sqlite db {}: {e}", p.display()))?;
                c.execute_batch(
                    "PRAGMA journal_mode = WAL;
                     PRAGMA synchronous = NORMAL;
                     PRAGMA foreign_keys = ON;
                     PRAGMA busy_timeout = 5000;",
                )
                .map_err(|e| format!("failed to configure sqlite pragmas: {e}"))?;
                c
            }
            None => {
                let c = Connection::open_in_memory()
                    .map_err(|e| format!("failed to open in-memory sqlite db: {e}"))?;
                c.execute_batch("PRAGMA foreign_keys = ON; PRAGMA busy_timeout = 5000;")
                    .map_err(|e| format!("failed to configure in-memory sqlite pragmas: {e}"))?;
                c
            }
        };

        Self::init_schema(&conn)?;
        let bootstrap_notice = Self::seed_system_metadata(&conn, config)?;
        let max_seq: i64 = conn
            .query_row("SELECT COALESCE(MAX(seq), 0) FROM audit_logs", [], |r| {
                r.get(0)
            })
            .unwrap_or(0);

        Ok(Self {
            conn: Mutex::new(conn),
            path,
            audit_seq: AtomicU64::new(i64_to_u64(max_seq)),
            bootstrap_notice,
        })
    }

    pub fn new(config: &ServerConfig) -> Self {
        Self::open(config).expect("failed to initialize SQLite database")
    }

    pub fn lock_conn(&self) -> DomainResult<MutexGuard<'_, Connection>> {
        self.conn
            .lock()
            .map_err(|_| DomainError::Internal("sqlite lock poisoned".to_string()))
    }

    pub fn next_audit_id(&self) -> String {
        let next = self.audit_seq.fetch_add(1, Ordering::Relaxed) + 1;
        format!("audit-{next}")
    }

    pub fn bootstrap_notice(&self) -> Option<&BootstrapAdminNotice> {
        self.bootstrap_notice.as_ref()
    }

    pub fn db_path_display(&self) -> String {
        self.path
            .as_ref()
            .map(|p| p.display().to_string())
            .unwrap_or_else(|| ":memory:".to_string())
    }

    fn init_schema(conn: &Connection) -> Result<(), String> {
        conn.execute_batch(
            "CREATE TABLE IF NOT EXISTS users (
                username TEXT PRIMARY KEY,
                pw_key BLOB NOT NULL,
                role TEXT NOT NULL,
                status TEXT NOT NULL,
                unlimited INTEGER NOT NULL,
                remaining_bytes INTEGER NOT NULL,
                days_remaining INTEGER NOT NULL,
                expires_at TEXT NOT NULL,
                speed_limit_mbps INTEGER,
                max_device_count INTEGER NOT NULL,
                bound_device_count INTEGER NOT NULL,
                unbind_quota INTEGER NOT NULL,
                unbind_remaining INTEGER NOT NULL,
                totp_secret TEXT,
                created_at TEXT NOT NULL,
                devices_json TEXT NOT NULL DEFAULT '[]'
            );
            CREATE TABLE IF NOT EXISTS roles (
                name TEXT PRIMARY KEY,
                description TEXT NOT NULL,
                unlimited INTEGER NOT NULL,
                unbind_quota INTEGER NOT NULL,
                is_admin INTEGER NOT NULL
            );
            CREATE TABLE IF NOT EXISTS licenses (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                code TEXT NOT NULL UNIQUE COLLATE NOCASE,
                duration_days INTEGER NOT NULL,
                quota_gb INTEGER NOT NULL,
                unlimited_duration INTEGER NOT NULL DEFAULT 0,
                unlimited_traffic INTEGER NOT NULL DEFAULT 0,
                speed_limit_enabled INTEGER NOT NULL DEFAULT 0,
                speed_limit_mbps INTEGER,
                status TEXT NOT NULL,
                used_by TEXT,
                used_at TEXT,
                revoked_at TEXT,
                created_at TEXT NOT NULL
            );
            CREATE TABLE IF NOT EXISTS devices (
                username TEXT NOT NULL,
                machine_id TEXT NOT NULL,
                bound INTEGER NOT NULL,
                last_seen_at TEXT NOT NULL,
                PRIMARY KEY (username, machine_id)
            );
            CREATE TABLE IF NOT EXISTS gateways (
                host TEXT PRIMARY KEY COLLATE NOCASE,
                label TEXT NOT NULL,
                rtt_ms INTEGER NOT NULL,
                status TEXT NOT NULL,
                protocol TEXT NOT NULL,
                last_checked_unix INTEGER NOT NULL
            );
            CREATE TABLE IF NOT EXISTS sessions (
                session_id TEXT PRIMARY KEY,
                username TEXT NOT NULL,
                virtual_ip TEXT NOT NULL,
                transport TEXT NOT NULL,
                status TEXT NOT NULL,
                rx_bytes INTEGER NOT NULL,
                tx_bytes INTEGER NOT NULL,
                connected_at_unix INTEGER NOT NULL,
                last_active_unix INTEGER NOT NULL
            );
            CREATE TABLE IF NOT EXISTS audit_logs (
                seq INTEGER PRIMARY KEY AUTOINCREMENT,
                id TEXT NOT NULL UNIQUE,
                time TEXT NOT NULL,
                operator TEXT NOT NULL,
                action TEXT NOT NULL,
                target TEXT NOT NULL,
                detail TEXT NOT NULL
            );
            CREATE TABLE IF NOT EXISTS revoked_tokens (
                jti TEXT PRIMARY KEY,
                expires_at_unix INTEGER NOT NULL
            );
            CREATE TABLE IF NOT EXISTS server_settings (
                key TEXT PRIMARY KEY,
                value TEXT NOT NULL
            );
            CREATE TABLE IF NOT EXISTS traffic_samples_fine (
                ts_unix INTEGER NOT NULL,
                username TEXT NOT NULL,
                machine_id TEXT NOT NULL,
                rx_bytes INTEGER NOT NULL,
                tx_bytes INTEGER NOT NULL,
                PRIMARY KEY (ts_unix, username, machine_id)
            );
            CREATE TABLE IF NOT EXISTS traffic_samples_hourly (
                hour_ts INTEGER NOT NULL,
                username TEXT NOT NULL,
                machine_id TEXT NOT NULL,
                rx_bytes INTEGER NOT NULL,
                tx_bytes INTEGER NOT NULL,
                PRIMARY KEY (hour_ts, username, machine_id)
            );
            CREATE TABLE IF NOT EXISTS behavior_audit_logs (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                ts_unix INTEGER NOT NULL,
                time_text TEXT NOT NULL,
                username TEXT NOT NULL,
                machine_id TEXT NOT NULL,
                device_name TEXT NOT NULL,
                app_name TEXT NOT NULL,
                pid INTEGER NOT NULL,
                protocol TEXT NOT NULL,
                src_ip TEXT NOT NULL,
                dst_ip TEXT NOT NULL,
                rx_bytes INTEGER NOT NULL,
                tx_bytes INTEGER NOT NULL,
                cpu_tenths INTEGER NOT NULL,
                mem_mb INTEGER NOT NULL,
                client_cpu_tenths INTEGER NOT NULL,
                client_mem_used_mb INTEGER NOT NULL,
                client_mem_total_mb INTEGER NOT NULL
            );
            CREATE INDEX IF NOT EXISTS idx_licenses_used_by ON licenses(used_by);
            CREATE INDEX IF NOT EXISTS idx_devices_username ON devices(username);
            CREATE INDEX IF NOT EXISTS idx_sessions_username ON sessions(username);
            CREATE INDEX IF NOT EXISTS idx_revoked_tokens_exp ON revoked_tokens(expires_at_unix);
            CREATE INDEX IF NOT EXISTS idx_traffic_fine_ts ON traffic_samples_fine(ts_unix);
            CREATE INDEX IF NOT EXISTS idx_traffic_hourly_ts ON traffic_samples_hourly(hour_ts);
            CREATE INDEX IF NOT EXISTS idx_behavior_audit_ts ON behavior_audit_logs(ts_unix);
            CREATE INDEX IF NOT EXISTS idx_behavior_audit_user_ts ON behavior_audit_logs(username, ts_unix);",
        )
        .map_err(|e| format!("failed to initialize sqlite schema: {e}"))?;

        Self::migrate_licenses_columns(conn)?;
        Self::migrate_users_columns(conn)?;
        Ok(())
    }

    fn migrate_licenses_columns(conn: &Connection) -> Result<(), String> {
        let mut stmt = conn
            .prepare("PRAGMA table_info(licenses)")
            .map_err(|e| format!("failed to inspect licenses table schema: {e}"))?;
        let existing: std::collections::HashSet<String> = stmt
            .query_map([], |r| r.get::<_, String>(1))
            .map_err(|e| format!("failed to read licenses table_info: {e}"))?
            .collect::<Result<_, _>>()
            .map_err(|e| format!("failed to parse licenses column name: {e}"))?;
        drop(stmt);

        for (col, ddl) in [
            (
                "unlimited_duration",
                "ALTER TABLE licenses ADD COLUMN unlimited_duration INTEGER NOT NULL DEFAULT 0",
            ),
            (
                "unlimited_traffic",
                "ALTER TABLE licenses ADD COLUMN unlimited_traffic INTEGER NOT NULL DEFAULT 0",
            ),
            ("used_at", "ALTER TABLE licenses ADD COLUMN used_at TEXT"),
            ("revoked_at", "ALTER TABLE licenses ADD COLUMN revoked_at TEXT"),
        ] {
            if !existing.contains(col) {
                conn.execute(ddl, [])
                    .map_err(|e| format!("failed to migrate licenses.{col}: {e}"))?;
            }
        }
        Ok(())
    }

    fn migrate_users_columns(conn: &Connection) -> Result<(), String> {
        let mut stmt = conn
            .prepare("PRAGMA table_info(users)")
            .map_err(|e| format!("failed to inspect users table schema: {e}"))?;
        let existing: std::collections::HashSet<String> = stmt
            .query_map([], |r| r.get::<_, String>(1))
            .map_err(|e| format!("failed to read users table_info: {e}"))?
            .collect::<Result<_, _>>()
            .map_err(|e| format!("failed to parse users column name: {e}"))?;
        drop(stmt);

        if !existing.contains("devices_json") {
            conn.execute(
                "ALTER TABLE users ADD COLUMN devices_json TEXT NOT NULL DEFAULT '[]'",
                [],
            )
            .map_err(|e| format!("failed to migrate users.devices_json: {e}"))?;
        }

        // Normalize existing Super Admin accounts to 9999 Years / 9999 PB / unlimited devices / unlimited speed.
        let super_rows: Vec<(String, i32, i128, i64)> = {
            let mut s = conn
                .prepare("SELECT username, days_remaining, remaining_bytes, max_device_count FROM users WHERE role = ?1")
                .map_err(|e| format!("failed to query super-admins: {e}"))?;
            let rows = s
                .query_map(params![ROLE_SUPER_ADMIN], |r| {
                    Ok((r.get(0)?, r.get(1)?, parse_i128_col(r, 2)?, r.get(3)?))
                })
                .map_err(|e| format!("failed to map super-admins: {e}"))?;
            rows.collect::<Result<Vec<_>, _>>()
                .map_err(|e| format!("failed to collect super-admins: {e}"))?
        };
        for (uname, days, bytes, max_dev) in super_rows {
            if !is_infinite_duration(days) || !is_infinite_traffic(bytes) || max_dev != 0 {
                conn.execute(
                    "UPDATE users
                     SET unlimited = 1,
                         remaining_bytes = ?1,
                         days_remaining = ?2,
                         expires_at = '永久有效',
                         max_device_count = 0,
                         speed_limit_mbps = NULL
                     WHERE username = ?3",
                    params![
                        SUPER_ADMIN_TRAFFIC_BYTES.to_string(),
                        UNLIMITED_DURATION_DAYS,
                        uname
                    ],
                )
                .map_err(|e| format!("failed to migrate super-admin {uname}: {e}"))?;
            }
        }
        Ok(())
    }

    fn seed_system_metadata(
        conn: &Connection,
        config: &ServerConfig,
    ) -> Result<Option<BootstrapAdminNotice>, String> {
        let role_count: i64 = conn
            .query_row("SELECT COUNT(*) FROM roles", [], |r| r.get(0))
            .map_err(|e| format!("failed to query roles count: {e}"))?;
        if role_count == 0 {
            for role in default_roles() {
                conn.execute(
                    "INSERT OR IGNORE INTO roles (name, description, unlimited, unbind_quota, is_admin)
                     VALUES (?1, ?2, ?3, ?4, ?5)",
                    params![
                        role.name,
                        role.description,
                        i64::from(role.unlimited),
                        i64::from(role.unbind_quota),
                        i64::from(role.is_admin),
                    ],
                )
                .map_err(|e| format!("failed to seed role {}: {e}", role.name))?;
            }
        }

        let gw_count: i64 = conn
            .query_row("SELECT COUNT(*) FROM gateways", [], |r| r.get(0))
            .map_err(|e| format!("failed to query gateways count: {e}"))?;
        if gw_count == 0 {
            conn.execute(
                "INSERT OR IGNORE INTO gateways (host, label, rtt_ms, status, protocol, last_checked_unix)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                params![
                    config.listen_addr.to_string(),
                    config.server_name,
                    1i64,
                    "healthy",
                    "STP + WG (QUIC / TLS 1.3)",
                    u64_to_i64(now_unix_secs()),
                ],
            )
            .map_err(|e| format!("failed to seed local gateway: {e}"))?;
        }

        let user_count: i64 = conn
            .query_row("SELECT COUNT(*) FROM users", [], |r| r.get(0))
            .map_err(|e| format!("failed to query users count: {e}"))?;
        if user_count > 0 {
            return Ok(None);
        }

        let now = format_datetime_now();
        if !config.users.is_empty() {
            for u in &config.users {
                let pw_key = derive_password_key(&u.username, &u.password);
                let status = if u.banned { "disabled" } else { "active" };
                let bound_cnt = if u.banned { 0i64 } else { 1i64 };
                conn.execute(
                    "INSERT INTO users (
                        username, pw_key, role, status, unlimited, remaining_bytes, days_remaining,
                        expires_at, speed_limit_mbps, max_device_count, bound_device_count,
                        unbind_quota, unbind_remaining, totp_secret, created_at, devices_json
                    ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, NULL, ?14, '[]')",
                    params![
                        u.username,
                        pw_key.as_slice(),
                        u.role,
                        status,
                        i64::from(u.unlimited),
                        (u.quota_bytes as i128).to_string(),
                        u.days_remaining,
                        u.expires_at,
                        u.speed_limit_mbps.map(i64::from),
                        i64::from(role_max_devices_dto(&u.role)),
                        bound_cnt,
                        i64::from(u.unbind_quota),
                        i64::from(u.unbind_quota),
                        now,
                    ],
                )
                .map_err(|e| format!("failed to insert configured user {}: {e}", u.username))?;
            }
            return Ok(None);
        }

        let username = config
            .init_admin_username
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or("admin")
            .to_string();
        let (password, generated_password) = match config
            .init_admin_password
            .as_deref()
            .filter(|s| !s.is_empty())
        {
            Some(pwd) => (pwd.to_string(), None),
            None => {
                let gen = generate_initial_password(16);
                (gen.clone(), Some(gen))
            }
        };
        let pw_key = derive_password_key(&username, &password);
        conn.execute(
            "INSERT INTO users (
                username, pw_key, role, status, unlimited, remaining_bytes, days_remaining,
                expires_at, speed_limit_mbps, max_device_count, bound_device_count,
                unbind_quota, unbind_remaining, totp_secret, created_at, devices_json
            ) VALUES (?1, ?2, ?3, 'active', 1, ?4, ?5, '永久有效', NULL, 0, 0, 10, 10, NULL, ?6, '[]')",
            params![
                username,
                pw_key.as_slice(),
                ROLE_SUPER_ADMIN,
                SUPER_ADMIN_TRAFFIC_BYTES.to_string(),
                UNLIMITED_DURATION_DAYS,
                now
            ],
        )
        .map_err(|e| format!("failed to bootstrap initial super-admin: {e}"))?;

        if let Some(ref pwd) = generated_password {
            warn!(
                username = %username,
                password = %pwd,
                "bootstrapped initial super-admin account on empty SQLite database; change this password immediately"
            );
        }
        Ok(Some(BootstrapAdminNotice {
            username,
            generated_password,
        }))
    }

    pub fn find_user_sync(&self, username: &str) -> Result<Option<User>, String> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| "sqlite lock poisoned".to_string())?;
        conn.query_row(
            "SELECT username, pw_key, role, status, unlimited, remaining_bytes, days_remaining,
                    expires_at, speed_limit_mbps, max_device_count, bound_device_count,
                    unbind_quota, unbind_remaining, totp_secret, created_at, devices_json
             FROM users WHERE username = ?1",
            params![username],
            parse_user_row,
        )
        .optional()
        .map_err(|e| format!("sqlite find_user failed: {e}"))
    }

    pub fn get_setting(&self, key: &str) -> DomainResult<Option<String>> {
        let conn = self.lock_conn()?;
        conn.query_row(
            "SELECT value FROM server_settings WHERE key = ?1",
            params![key],
            |r| r.get(0),
        )
        .optional()
        .map_err(|e| DomainError::Internal(format!("sqlite get_setting failed: {e}")))
    }

    pub fn set_setting(&self, key: &str, value: &str) -> DomainResult<()> {
        let conn = self.lock_conn()?;
        conn.execute(
            "INSERT INTO server_settings (key, value) VALUES (?1, ?2)
             ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            params![key, value],
        )
        .map_err(|e| DomainError::Internal(format!("sqlite set_setting failed: {e}")))?;
        Ok(())
    }

    pub fn set_user_device_active_sync(&self, username: &str, device_hash: &str, active: bool) {
        let Ok(conn) = self.conn.lock() else {
            return;
        };
        let Ok(Some(raw)) = conn
            .query_row(
                "SELECT devices_json FROM users WHERE username = ?1",
                params![username],
                |r| r.get::<_, String>(0),
            )
            .optional()
        else {
            return;
        };
        let mut devices = parse_devices_json(&raw);
        let mut changed = false;
        for d in &mut devices {
            if d.device_hash == device_hash && d.is_actived != active {
                d.is_actived = active;
                d.last_seen_at = format_datetime_now();
                changed = true;
            }
        }
        if changed {
            if let Ok(json) = serde_json::to_string(&devices) {
                let _ = conn.execute(
                    "UPDATE users SET devices_json = ?1 WHERE username = ?2",
                    params![json, username],
                );
            }
        }
    }

    pub fn record_traffic_delta_sync(
        &self,
        ts_unix: u64,
        username: &str,
        machine_id: &str,
        rx_bytes: u64,
        tx_bytes: u64,
    ) {
        if rx_bytes == 0 && tx_bytes == 0 {
            return;
        }
        let Ok(conn) = self.conn.lock() else {
            return;
        };
        let ts_i = u64_to_i64(ts_unix);
        let hour_i = u64_to_i64((ts_unix / 3600) * 3600);
        let rx_i = u64_to_i64(rx_bytes);
        let tx_i = u64_to_i64(tx_bytes);
        let _ = conn.execute(
            "INSERT INTO traffic_samples_fine (ts_unix, username, machine_id, rx_bytes, tx_bytes)
             VALUES (?1, ?2, ?3, ?4, ?5)
             ON CONFLICT(ts_unix, username, machine_id) DO UPDATE SET
                rx_bytes = rx_bytes + excluded.rx_bytes,
                tx_bytes = tx_bytes + excluded.tx_bytes",
            params![ts_i, username, machine_id, rx_i, tx_i],
        );
        let _ = conn.execute(
            "INSERT INTO traffic_samples_hourly (hour_ts, username, machine_id, rx_bytes, tx_bytes)
             VALUES (?1, ?2, ?3, ?4, ?5)
             ON CONFLICT(hour_ts, username, machine_id) DO UPDATE SET
                rx_bytes = rx_bytes + excluded.rx_bytes,
                tx_bytes = tx_bytes + excluded.tx_bytes",
            params![hour_i, username, machine_id, rx_i, tx_i],
        );
    }

    pub fn prune_traffic_samples_sync(&self, now_unix: u64) {
        let Ok(conn) = self.conn.lock() else {
            return;
        };
        let fine_cutoff = u64_to_i64(now_unix.saturating_sub(86_400 + 3600));
        let hourly_cutoff = u64_to_i64(now_unix.saturating_sub(366 * 86_400));
        let _ = conn.execute(
            "DELETE FROM traffic_samples_fine WHERE ts_unix < ?1",
            params![fine_cutoff],
        );
        let _ = conn.execute(
            "DELETE FROM traffic_samples_hourly WHERE hour_ts < ?1",
            params![hourly_cutoff],
        );
    }

    pub fn query_traffic_analytics(&self, range: &str, now_unix: u64) -> DomainResult<TrafficAnalytics> {
        let (canonical_range, span_secs, bucket_secs, use_hourly) = match range.trim() {
            "1m" => ("1m", 60u64, 5u64, false),
            "15m" => ("15m", 900u64, 15u64, false),
            "1h" => ("1h", 3600u64, 60u64, false),
            "24h" => ("24h", 86_400u64, 1800u64, false),
            "7d" => ("7d", 7 * 86_400u64, 6 * 3600u64, true),
            "30d" => ("30d", 30 * 86_400u64, 86_400u64, true),
            "1y" => ("1y", 365 * 86_400u64, 7 * 86_400u64, true),
            _ => ("1h", 3600u64, 60u64, false),
        };
        let start_ts = now_unix.saturating_sub(span_secs);
        let aligned_start = (start_ts / bucket_secs) * bucket_secs;
        let aligned_end = (now_unix / bucket_secs) * bucket_secs;

        let conn = self.lock_conn()?;
        let mut device_names: HashMap<(String, String), String> = HashMap::new();
        if let Ok(mut stmt) = conn.prepare("SELECT username, devices_json FROM users") {
            if let Ok(rows) = stmt.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))) {
                for row in rows.flatten() {
                    for d in parse_devices_json(&row.1) {
                        device_names.insert((row.0.clone(), d.device_hash), d.device_name);
                    }
                }
            }
        }

        let (table, ts_col) = if use_hourly {
            ("traffic_samples_hourly", "hour_ts")
        } else {
            ("traffic_samples_fine", "ts_unix")
        };
        let sql = format!(
            "SELECT {ts_col}, username, machine_id, rx_bytes, tx_bytes
             FROM {table} WHERE {ts_col} >= ?1 ORDER BY {ts_col} ASC"
        );
        let mut stmt = conn
            .prepare(&sql)
            .map_err(|e| DomainError::Internal(format!("sqlite prepare traffic query: {e}")))?;

        let mut buckets: BTreeMap<u64, (u64, u64)> = BTreeMap::new();
        let mut t = aligned_start;
        while t <= aligned_end {
            buckets.insert(t, (0, 0));
            t = t.saturating_add(bucket_secs);
        }

        let mut per_client: HashMap<(String, String), (u64, u64)> = HashMap::new();
        let mut total_rx = 0u64;
        let mut total_tx = 0u64;

        let rows = stmt
            .query_map(params![u64_to_i64(start_ts)], |r| {
                Ok((
                    i64_to_u64(r.get(0)?),
                    r.get::<_, String>(1)?,
                    r.get::<_, String>(2)?,
                    i64_to_u64(r.get(3)?),
                    i64_to_u64(r.get(4)?),
                ))
            })
            .map_err(|e| DomainError::Internal(format!("sqlite query traffic rows: {e}")))?;

        for row in rows {
            let (ts, user, mid, rx, tx) =
                row.map_err(|e| DomainError::Internal(format!("sqlite read traffic row: {e}")))?;
            let b = ((ts / bucket_secs) * bucket_secs).max(aligned_start).min(aligned_end);
            let entry = buckets.entry(b).or_insert((0, 0));
            entry.0 = entry.0.saturating_add(rx);
            entry.1 = entry.1.saturating_add(tx);
            let c_entry = per_client.entry((user, mid)).or_insert((0, 0));
            c_entry.0 = c_entry.0.saturating_add(rx);
            c_entry.1 = c_entry.1.saturating_add(tx);
            total_rx = total_rx.saturating_add(rx);
            total_tx = total_tx.saturating_add(tx);
        }

        let points: Vec<TrafficPoint> = buckets
            .into_iter()
            .map(|(ts_unix, (rx_bytes, tx_bytes))| TrafficPoint {
                ts_unix,
                rx_bytes,
                tx_bytes,
            })
            .collect();

        let grand_total = total_rx.saturating_add(total_tx);
        let mut top_clients: Vec<ClientTrafficShare> = per_client
            .into_iter()
            .map(|((username, machine_id), (rx_bytes, tx_bytes))| {
                let total_bytes = rx_bytes.saturating_add(tx_bytes);
                let device_name = device_names
                    .get(&(username.clone(), machine_id.clone()))
                    .cloned()
                    .filter(|s| !s.is_empty())
                    .unwrap_or_else(|| {
                        if machine_id.is_empty() {
                            "Unknown".to_string()
                        } else {
                            machine_id.chars().take(12).collect()
                        }
                    });
                let share_pct = if grand_total > 0 {
                    (total_bytes as f64) * 100.0 / (grand_total as f64)
                } else {
                    0.0
                };
                ClientTrafficShare {
                    username,
                    machine_id,
                    device_name,
                    rx_bytes,
                    tx_bytes,
                    total_bytes,
                    share_pct,
                }
            })
            .collect();
        top_clients.sort_by(|a, b| b.total_bytes.cmp(&a.total_bytes));
        top_clients.truncate(12);

        Ok(TrafficAnalytics {
            range: canonical_range.to_string(),
            bucket_secs,
            total_rx_bytes: total_rx,
            total_tx_bytes: total_tx,
            points,
            top_clients,
        })
    }

    /// Atomically flushes a batched byte deduction and returns fresh DB quota + ban state.
    pub fn deduct_user_quota_batch_sync(
        &self,
        username: &str,
        bytes: u64,
    ) -> Option<(i128, bool, Option<u32>, bool)> {
        let conn = self.conn.lock().ok()?;
        let row: (i128, i64, Option<i64>, String, String) = conn
            .query_row(
                "SELECT remaining_bytes, unlimited, speed_limit_mbps, role, status
                 FROM users WHERE username = ?1",
                params![username],
                |r| {
                    Ok((
                        parse_i128_col(r, 0)?,
                        r.get(1)?,
                        r.get(2)?,
                        r.get(3)?,
                        r.get(4)?,
                    ))
                },
            )
            .optional()
            .ok()
            .flatten()?;
        let (cur_rem, _unl_i, speed_override_i, role, status) = row;
        let banned = role == stannum_domain::ROLE_BANNED || status == "disabled";
        let next_rem = if bytes > 0 {
            let v = cur_rem.saturating_sub(bytes as i128);
            let next_unl = i64::from(is_infinite_traffic(v));
            let _ = conn.execute(
                "UPDATE users SET remaining_bytes = ?1, unlimited = ?2 WHERE username = ?3",
                params![v.to_string(), next_unl, username],
            );
            v
        } else {
            cur_rem
        };
        let eff_speed =
            effective_speed_limit_mbs(&role, speed_override_i.map(|v| v.max(0) as u32));
        Some((next_rem, is_infinite_traffic(next_rem), eff_speed, banned))
    }

    pub fn get_user_quota_sync(&self, username: &str) -> (i128, bool, Option<u32>) {
        let Ok(conn) = self.conn.lock() else {
            return (0, false, None);
        };
        conn.query_row(
            "SELECT remaining_bytes, speed_limit_mbps, role FROM users WHERE username = ?1",
            params![username],
            |r| {
                let rem = parse_i128_col(r, 0)?;
                let speed_override: Option<i64> = r.get(1)?;
                let role: String = r.get(2)?;
                Ok((
                    rem,
                    is_infinite_traffic(rem),
                    effective_speed_limit_mbs(&role, speed_override.map(|v| v.max(0) as u32)),
                ))
            },
        )
        .optional()
        .ok()
        .flatten()
        .unwrap_or((0, false, None))
    }

    /// Persists a client behavior audit telemetry report and trims history (30d / 50,000 rows).
    pub fn record_behavior_audit_sync(
        &self,
        username: &str,
        machine_id: &str,
        report: &ClientTelemetryReport,
    ) {
        if report.flows.is_empty() {
            return;
        }
        let Ok(mut conn) = self.conn.lock() else {
            return;
        };
        let device_name: String = conn
            .query_row(
                "SELECT devices_json FROM users WHERE username = ?1",
                params![username],
                |r| r.get::<_, String>(0),
            )
            .optional()
            .ok()
            .flatten()
            .and_then(|raw| serde_json::from_str::<Vec<UserDeviceRecord>>(&raw).ok())
            .and_then(|devs| {
                devs.into_iter()
                    .find(|d| d.device_hash.eq_ignore_ascii_case(machine_id))
                    .map(|d| d.device_name)
            })
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| {
                if machine_id.is_empty() {
                    "Unknown".to_string()
                } else {
                    machine_id.chars().take(16).collect()
                }
            });

        let now = now_unix_secs();
        let client_cpu = report.client_cpu_tenths.min(1000) as i64;
        let client_mem_used = report.client_mem_used_mb as i64;
        let client_mem_total = report.client_mem_total_mb as i64;

        let Ok(tx) = conn.transaction() else {
            return;
        };
        {
            let Ok(mut stmt) = tx.prepare(
                "INSERT INTO behavior_audit_logs (
                    ts_unix, time_text, username, machine_id, device_name, app_name, pid,
                    protocol, src_ip, dst_ip, rx_bytes, tx_bytes, cpu_tenths, mem_mb,
                    client_cpu_tenths, client_mem_used_mb, client_mem_total_mb
                ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17)",
            ) else {
                return;
            };
            for f in report.flows.iter().take(64) {
                if f.rx_bytes == 0 && f.tx_bytes == 0 {
                    continue;
                }
                let ts = if f.ts_unix > 0 { f.ts_unix } else if report.ts_unix > 0 { report.ts_unix } else { now };
                let time_text = format_datetime_from_unix_secs(ts);
                let app_name: String = f.app_name.trim().chars().take(128).collect();
                let app_final = if app_name.is_empty() {
                    "Unknown".to_string()
                } else {
                    app_name
                };
                let proto: String = f.protocol.trim().chars().take(16).collect();
                let src_ip: String = f.src_ip.trim().chars().take(64).collect();
                let dst_ip: String = f.dst_ip.trim().chars().take(64).collect();
                let _ = stmt.execute(params![
                    u64_to_i64(ts),
                    time_text,
                    username,
                    machine_id,
                    device_name,
                    app_final,
                    f.pid as i64,
                    proto,
                    src_ip,
                    dst_ip,
                    u64_to_i64(f.rx_bytes),
                    u64_to_i64(f.tx_bytes),
                    f.cpu_tenths.min(1000) as i64,
                    f.mem_mb as i64,
                    client_cpu,
                    client_mem_used,
                    client_mem_total,
                ]);
            }
        }
        let cutoff = u64_to_i64(now.saturating_sub(30 * 86_400));
        let _ = tx.execute(
            "DELETE FROM behavior_audit_logs WHERE ts_unix < ?1",
            params![cutoff],
        );
        let _ = tx.execute(
            "DELETE FROM behavior_audit_logs WHERE id NOT IN (
                SELECT id FROM behavior_audit_logs ORDER BY id DESC LIMIT 50000
            )",
            [],
        );
        let _ = tx.commit();
    }

    /// Queries user behavior audit samples and merges live client CPU/RAM telemetry.
    pub fn query_behavior_audit(
        &self,
        username_filter: Option<&str>,
        range: &str,
        search_filter: Option<&str>,
        limit: usize,
        online_telemetry: &[(String, String, f64, u32, u32)],
    ) -> DomainResult<BehaviorAuditResponse> {
        let now = now_unix_secs();
        let (canonical_range, window_secs) = match range.trim() {
            "5m" => ("5m", 300u64),
            "1h" => ("1h", 3_600u64),
            "24h" => ("24h", 86_400u64),
            "7d" => ("7d", 7 * 86_400u64),
            "30d" => ("30d", 30 * 86_400u64),
            _ => ("1h", 3_600u64),
        };
        let since = u64_to_i64(now.saturating_sub(window_secs));
        let user_opt = username_filter
            .map(str::trim)
            .filter(|s| !s.is_empty() && *s != "all");
        let query_lower = search_filter
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(|s| s.to_lowercase());
        let max_rows = limit.clamp(1, 500);

        let conn = self.lock_conn()?;
        let mut device_names: HashMap<(String, String), String> = HashMap::new();
        if let Ok(mut u_stmt) = conn.prepare("SELECT username, devices_json FROM users") {
            if let Ok(rows) = u_stmt.query_map([], |r| {
                Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))
            }) {
                for row in rows.flatten() {
                    if let Ok(devs) = serde_json::from_str::<Vec<UserDeviceRecord>>(&row.1) {
                        for d in devs {
                            device_names.insert((row.0.clone(), d.device_hash), d.device_name);
                        }
                    }
                }
            }
        }

        let mut stmt = conn
            .prepare(
                "SELECT id, ts_unix, time_text, username, machine_id, device_name, app_name, pid,
                        protocol, src_ip, dst_ip, rx_bytes, tx_bytes, cpu_tenths, mem_mb,
                        client_cpu_tenths, client_mem_used_mb, client_mem_total_mb
                 FROM behavior_audit_logs
                 WHERE ts_unix >= ?1
                 ORDER BY ts_unix DESC, id DESC
                 LIMIT 4000",
            )
            .map_err(|e| DomainError::Internal(format!("sqlite prepare behavior audit: {e}")))?;

        let rows = stmt
            .query_map(params![since], |r| {
                Ok(BehaviorAuditRecord {
                    id: r.get(0)?,
                    ts_unix: i64_to_u64(r.get(1)?),
                    time_text: r.get(2)?,
                    username: r.get(3)?,
                    machine_id: r.get(4)?,
                    device_name: r.get(5)?,
                    app_name: r.get(6)?,
                    pid: r.get::<_, i64>(7)?.max(0) as u32,
                    protocol: r.get(8)?,
                    src_ip: r.get(9)?,
                    dst_ip: r.get(10)?,
                    rx_bytes: i64_to_u64(r.get(11)?),
                    tx_bytes: i64_to_u64(r.get(12)?),
                    cpu_pct: r.get::<_, i64>(13)?.max(0) as f64 / 10.0,
                    mem_mb: r.get::<_, i64>(14)?.max(0) as u32,
                    client_cpu_pct: r.get::<_, i64>(15)?.max(0) as f64 / 10.0,
                    client_mem_used_mb: r.get::<_, i64>(16)?.max(0) as u32,
                    client_mem_total_mb: r.get::<_, i64>(17)?.max(0) as u32,
                })
            })
            .map_err(|e| DomainError::Internal(format!("sqlite query behavior audit: {e}")))?;

        let mut total_records = 0u64;
        let mut total_rx = 0u64;
        let mut total_tx = 0u64;
        let mut records = Vec::with_capacity(max_rows);
        let mut client_map: HashMap<(String, String), BehaviorAuditClientSummary> = HashMap::new();

        for row in rows {
            let rec =
                row.map_err(|e| DomainError::Internal(format!("sqlite read behavior row: {e}")))?;
            if let Some(target_user) = user_opt {
                if !rec.username.eq_ignore_ascii_case(target_user) {
                    continue;
                }
            }
            if let Some(ref q) = query_lower {
                let hit = rec.app_name.to_lowercase().contains(q)
                    || rec.src_ip.to_lowercase().contains(q)
                    || rec.dst_ip.to_lowercase().contains(q)
                    || rec.protocol.to_lowercase().contains(q)
                    || rec.username.to_lowercase().contains(q)
                    || rec.device_name.to_lowercase().contains(q);
                if !hit {
                    continue;
                }
            }
            total_records = total_records.saturating_add(1);
            total_rx = total_rx.saturating_add(rec.rx_bytes);
            total_tx = total_tx.saturating_add(rec.tx_bytes);

            let key = (rec.username.clone(), rec.machine_id.clone());
            let entry = client_map
                .entry(key)
                .or_insert_with(|| BehaviorAuditClientSummary {
                    username: rec.username.clone(),
                    machine_id: rec.machine_id.clone(),
                    device_name: rec.device_name.clone(),
                    online: false,
                    total_rx_bytes: 0,
                    total_tx_bytes: 0,
                    client_cpu_pct: rec.client_cpu_pct,
                    client_mem_used_mb: rec.client_mem_used_mb,
                    client_mem_total_mb: rec.client_mem_total_mb,
                    last_seen_unix: rec.ts_unix,
                });
            entry.total_rx_bytes = entry.total_rx_bytes.saturating_add(rec.rx_bytes);
            entry.total_tx_bytes = entry.total_tx_bytes.saturating_add(rec.tx_bytes);
            if rec.ts_unix > entry.last_seen_unix {
                entry.last_seen_unix = rec.ts_unix;
                entry.client_cpu_pct = rec.client_cpu_pct;
                entry.client_mem_used_mb = rec.client_mem_used_mb;
                entry.client_mem_total_mb = rec.client_mem_total_mb;
            }

            if records.len() < max_rows {
                records.push(rec);
            }
        }

        for (user, mid, cpu_pct, mem_used, mem_total) in online_telemetry {
            if let Some(target_user) = user_opt {
                if !user.eq_ignore_ascii_case(target_user) {
                    continue;
                }
            }
            let key = (user.clone(), mid.clone());
            let dev_name = device_names
                .get(&key)
                .cloned()
                .filter(|s| !s.is_empty())
                .unwrap_or_else(|| mid.chars().take(16).collect());
            let entry = client_map
                .entry(key)
                .or_insert_with(|| BehaviorAuditClientSummary {
                    username: user.clone(),
                    machine_id: mid.clone(),
                    device_name: dev_name,
                    online: true,
                    total_rx_bytes: 0,
                    total_tx_bytes: 0,
                    client_cpu_pct: *cpu_pct,
                    client_mem_used_mb: *mem_used,
                    client_mem_total_mb: *mem_total,
                    last_seen_unix: now,
                });
            entry.online = true;
            if *mem_total > 0 {
                entry.client_cpu_pct = *cpu_pct;
                entry.client_mem_used_mb = *mem_used;
                entry.client_mem_total_mb = *mem_total;
            }
        }

        let mut clients: Vec<BehaviorAuditClientSummary> = client_map.into_values().collect();
        clients.sort_by(|a, b| {
            b.online
                .cmp(&a.online)
                .then_with(|| {
                    (b.total_rx_bytes + b.total_tx_bytes)
                        .cmp(&(a.total_rx_bytes + a.total_tx_bytes))
                })
        });

        let (avg_cpu_pct, avg_mem_mb) = if !clients.is_empty() {
            let cpu_sum: f64 = clients.iter().map(|c| c.client_cpu_pct).sum();
            let mem_sum: u64 = clients.iter().map(|c| c.client_mem_used_mb as u64).sum();
            (
                ((cpu_sum / clients.len() as f64) * 10.0).round() / 10.0,
                (mem_sum / clients.len() as u64) as u32,
            )
        } else {
            (0.0, 0)
        };

        Ok(BehaviorAuditResponse {
            range: canonical_range.to_string(),
            total_records,
            total_rx_bytes: total_rx,
            total_tx_bytes: total_tx,
            avg_cpu_pct,
            avg_mem_mb,
            clients,
            records,
        })
    }
}

#[cfg(test)]
mod migration_tests {
    use super::*;

    #[test]
    fn migrates_legacy_licenses_table_with_unlimited_columns() {
        let tmp_db = std::env::temp_dir().join(format!(
            "stannum-lic-mig-{}.db",
            stannum_protocol::now_unix_ms()
        ));
        {
            let conn = Connection::open(&tmp_db).unwrap();
            conn.execute_batch(
                "CREATE TABLE licenses (
                    id INTEGER PRIMARY KEY AUTOINCREMENT,
                    code TEXT NOT NULL UNIQUE COLLATE NOCASE,
                    duration_days INTEGER NOT NULL,
                    quota_gb INTEGER NOT NULL,
                    speed_limit_enabled INTEGER NOT NULL,
                    speed_limit_mbps INTEGER,
                    status TEXT NOT NULL,
                    used_by TEXT,
                    created_at TEXT NOT NULL
                );
                INSERT INTO licenses (code, duration_days, quota_gb, speed_limit_enabled, speed_limit_mbps, status, used_by, created_at)
                VALUES ('KEY-OLD1-OLD2-OLD3', 30, 50, 0, NULL, 'unused', NULL, '2026-01-01 00:00');",
            )
            .unwrap();
        }

        let mut cfg = ServerConfig::default();
        cfg.database_path = Some(tmp_db.clone());
        let db = Database::open(&cfg).unwrap();
        let conn = db.lock_conn().unwrap();
        let (days, quota, unl_d, unl_t): (i64, i64, i64, i64) = conn
            .query_row(
                "SELECT duration_days, quota_gb, unlimited_duration, unlimited_traffic FROM licenses WHERE code = 'KEY-OLD1-OLD2-OLD3'",
                [],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
            )
            .unwrap();
        assert_eq!((days, quota, unl_d, unl_t), (30, 50, 0, 0));
        drop(conn);
        drop(db);
        let _ = fs::remove_file(&tmp_db);
        let _ = fs::remove_file(tmp_db.with_extension("db-wal"));
        let _ = fs::remove_file(tmp_db.with_extension("db-shm"));
    }

    #[test]
    fn migrates_legacy_users_devices_json_and_normalizes_super_admin() {
        let tmp_db = std::env::temp_dir().join(format!(
            "stannum-usr-mig-{}.db",
            stannum_protocol::now_unix_ms()
        ));
        {
            let conn = Connection::open(&tmp_db).unwrap();
            conn.execute_batch(
                "CREATE TABLE users (
                    username TEXT PRIMARY KEY,
                    pw_key BLOB NOT NULL,
                    role TEXT NOT NULL,
                    status TEXT NOT NULL,
                    unlimited INTEGER NOT NULL,
                    remaining_bytes INTEGER NOT NULL,
                    days_remaining INTEGER NOT NULL,
                    expires_at TEXT NOT NULL,
                    speed_limit_mbps INTEGER,
                    max_device_count INTEGER NOT NULL,
                    bound_device_count INTEGER NOT NULL,
                    unbind_quota INTEGER NOT NULL,
                    unbind_remaining INTEGER NOT NULL,
                    totp_secret TEXT,
                    created_at TEXT NOT NULL
                );
                INSERT INTO users VALUES (
                    'root', X'0000000000000000000000000000000000000000000000000000000000000000',
                    '超级管理员', 'active', 1, 0, 0, '永久有效', NULL, 5, 0, 10, 10, NULL, '2026-01-01 00:00'
                );",
            )
            .unwrap();
        }
        let mut cfg = ServerConfig::default();
        cfg.database_path = Some(tmp_db.clone());
        let db = Database::open(&cfg).unwrap();
        let root = db.find_user_sync("root").unwrap().unwrap();
        assert_eq!(root.role, ROLE_SUPER_ADMIN);
        assert_eq!(root.remaining_bytes, SUPER_ADMIN_TRAFFIC_BYTES);
        assert_eq!(root.days_remaining, UNLIMITED_DURATION_DAYS);
        assert_eq!(root.max_device_count, 0);
        assert!(root.devices.is_empty());
        drop(db);
        let _ = fs::remove_file(&tmp_db);
        let _ = fs::remove_file(tmp_db.with_extension("db-wal"));
        let _ = fs::remove_file(tmp_db.with_extension("db-shm"));
    }
}
