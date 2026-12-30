use crate::build_info::{APP_VERSION_TAG, BUILD_HASH};
use crate::models::{ExportLogResult, UpdateCheckResult};
use crate::storage;
use crate::utils::now_unix_secs;

use super::seed::MAX_LOGS;
use super::CoreState;

impl CoreState {
    pub fn push_log(&mut self, level: &str, message: &str) {
        let entry = format!("[{}] {level} {message}", now_unix_secs());
        if self.logs.len() >= MAX_LOGS {
            self.logs.pop_front();
        }
        self.logs.push_back(entry);
    }

    pub fn export_logs(&mut self) -> Result<ExportLogResult, String> {
        let mut lines: Vec<String> = vec![
            format!("Stannum SSLVPN Diagnostic Log {APP_VERSION_TAG} ({BUILD_HASH})"),
            format!("OS: {} / {}", self.about.os, self.about.arch),
            format!("Debug mode: {}", self.settings.debug_mode),
            format!("TLS verify: {}", self.settings.tls_verify),
            format!("Tunnel mode: {:?}", self.settings.tunnel_mode),
            "---".to_string(),
        ];
        lines.extend(self.logs.iter().cloned());

        let result = storage::write_diagnostic_log(self.log_dir.as_deref(), &lines)?;
        self.push_log(
            "INFO",
            &format!("diagnostic log exported lines={}", result.lines),
        );
        Ok(result)
    }

    pub fn check_update(&self) -> UpdateCheckResult {
        UpdateCheckResult {
            has_update: false,
            latest_version: APP_VERSION_TAG.to_string(),
            message: format!("当前已是最新版本 {APP_VERSION_TAG}"),
        }
    }
}
