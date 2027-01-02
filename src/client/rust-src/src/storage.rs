use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::Path;

use serde::de::DeserializeOwned;
use serde::Serialize;

use crate::models::{AppSettings, ExportLogResult};
use crate::utils::now_unix_secs;

const SETTINGS_FILE: &str = "settings.json";
const SERVER_HISTORY_FILE: &str = "server_history.json";
const RUNTIME_LOG_FILE: &str = "stannum-runtime.log";
const RUNTIME_LOG_OLD_FILE: &str = "stannum-runtime.old.log";
const MAX_RUNTIME_LOG_BYTES: u64 = 5 * 1024 * 1024;

fn load_json<T: DeserializeOwned>(path: &Path) -> Option<T> {
    let raw = fs::read_to_string(path).ok()?;
    serde_json::from_str::<T>(&raw).ok()
}

fn save_json<T: Serialize>(dir: &Path, file_name: &str, value: &T) -> Result<(), String> {
    fs::create_dir_all(dir).map_err(|err| format!("failed to create config dir: {err}"))?;
    let json = serde_json::to_string_pretty(value)
        .map_err(|err| format!("failed to serialize {file_name}: {err}"))?;
    fs::write(dir.join(file_name), json)
        .map_err(|err| format!("failed to write {file_name}: {err}"))
}

pub fn load_settings(config_dir: &Path) -> Option<AppSettings> {
    load_json(&config_dir.join(SETTINGS_FILE))
}

pub fn save_settings(config_dir: &Path, settings: &AppSettings) -> Result<(), String> {
    save_json(config_dir, SETTINGS_FILE, settings)
}

pub fn load_server_history(config_dir: &Path, max_entries: usize) -> Option<Vec<String>> {
    let mut list: Vec<String> = load_json(&config_dir.join(SERVER_HISTORY_FILE))?;
    list.retain(|s| !s.trim().is_empty());
    list.truncate(max_entries);
    Some(list)
}

pub fn save_server_history(config_dir: &Path, history: &[String]) -> Result<(), String> {
    save_json(config_dir, SERVER_HISTORY_FILE, &history)
}

pub fn append_runtime_log(log_dir: &Path, line: &str) {
    if fs::create_dir_all(log_dir).is_err() {
        return;
    }
    let path = log_dir.join(RUNTIME_LOG_FILE);
    if let Ok(meta) = fs::metadata(&path) {
        if meta.len() >= MAX_RUNTIME_LOG_BYTES {
            let old = log_dir.join(RUNTIME_LOG_OLD_FILE);
            let _ = fs::remove_file(&old);
            let _ = fs::rename(&path, &old);
        }
    }
    if let Ok(mut file) = OpenOptions::new().create(true).append(true).open(&path) {
        let _ = writeln!(file, "{line}");
    }
}

pub fn write_diagnostic_log(
    log_dir: Option<&Path>,
    lines: &[String],
) -> Result<ExportLogResult, String> {
    let dir = log_dir
        .map(Path::to_path_buf)
        .unwrap_or_else(crate::paths::logs_dir);
    fs::create_dir_all(&dir).map_err(|e| format!("无法创建日志目录：{e}"))?;

    let file_name = format!("stannum-diag-{}.log", now_unix_secs());
    let path = dir.join(file_name);
    fs::write(&path, lines.join("\n")).map_err(|e| format!("日志写入失败：{e}"))?;

    Ok(ExportLogResult {
        path: path.display().to_string(),
        lines: lines.len(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;
    use std::time::{SystemTime, UNIX_EPOCH};

    struct TempDirGuard(PathBuf);

    impl TempDirGuard {
        fn new(label: &str) -> Self {
            let nanos = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0);
            let dir = std::env::temp_dir().join(format!(
                "stannum-core-storage-{label}-{}-{nanos}",
                std::process::id()
            ));
            Self(dir)
        }
    }

    impl Drop for TempDirGuard {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn settings_round_trip_through_disk() {
        let tmp = TempDirGuard::new("settings");
        assert!(load_settings(&tmp.0).is_none());

        let mut settings = AppSettings::default();
        settings.auto_reconnect = true;
        settings.network_optimize_mtu = true;
        save_settings(&tmp.0, &settings).expect("save settings");

        let loaded = load_settings(&tmp.0).expect("load settings");
        assert!(loaded.auto_reconnect);
        assert!(loaded.network_optimize_mtu);
    }

    #[test]
    fn server_history_filters_blank_entries_and_truncates() {
        let tmp = TempDirGuard::new("history");
        let raw = vec![
            "a.example.com:443".to_string(),
            "   ".to_string(),
            "b.example.com:443".to_string(),
            "c.example.com:443".to_string(),
        ];
        save_server_history(&tmp.0, &raw).expect("save history");

        let loaded = load_server_history(&tmp.0, 2).expect("load history");
        assert_eq!(loaded, vec!["a.example.com:443", "b.example.com:443"]);
    }

    #[test]
    fn writes_diagnostic_log_file() {
        let tmp = TempDirGuard::new("logs");
        let lines = vec!["line 1".to_string(), "line 2".to_string()];
        let res = write_diagnostic_log(Some(&tmp.0), &lines).expect("write log");
        assert_eq!(res.lines, 2);
        let content = fs::read_to_string(&res.path).expect("read exported log");
        assert_eq!(content, "line 1\nline 2");
    }
}
