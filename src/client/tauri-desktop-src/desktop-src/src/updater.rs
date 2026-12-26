use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::Duration;

use serde::Serialize;
use stannum_core::state::AppState;
use stannum_core::version::format_display_version;
use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_updater::UpdaterExt;

const CHECK_TIMEOUT: Duration = Duration::from_secs(15);
const DOWNLOAD_TIMEOUT: Duration = Duration::from_secs(180);

pub struct UpdaterState {
    installing: AtomicBool,
}

impl Default for UpdaterState {
    fn default() -> Self {
        Self {
            installing: AtomicBool::new(false),
        }
    }
}

struct InstallGuard<'a> {
    flag: &'a AtomicBool,
}

impl Drop for InstallGuard<'_> {
    fn drop(&mut self) {
        self.flag.store(false, Ordering::SeqCst);
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdaterCheckResult {
    pub has_update: bool,
    pub current_version: String,
    pub latest_version: String,
    pub notes: String,
    pub pub_date: Option<String>,
    pub message: String,
    pub configured: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdaterProgressEvent {
    pub stage: String,
    pub downloaded: u64,
    pub total: Option<u64>,
    pub percent: Option<u8>,
}

fn push_app_log(app: &AppHandle, level: &str, msg: &str) {
    if let Ok(mut core) = app.state::<AppState>().inner.lock() {
        core.push_log(level, msg);
    }
}

fn validate_endpoints(app: &AppHandle) -> Result<(), String> {
    let Some(cfg) = app.config().plugins.0.get("updater") else {
        return Err("尚未配置自动更新插件参数".to_string());
    };
    let Some(endpoints) = cfg.get("endpoints").and_then(|v| v.as_array()) else {
        return Err("尚未配置更新仓库地址（endpoints 缺失）".to_string());
    };
    if endpoints.is_empty() {
        return Err("尚未配置更新仓库地址（endpoints 为空）".to_string());
    }
    for item in endpoints {
        let Some(url) = item.as_str() else {
            return Err("更新地址格式不正确".to_string());
        };
        if url.contains("github.com/OWNER/REPO") {
            return Err(
                "尚未配置更新仓库地址（请将 tauri.conf.json 中的 OWNER/REPO 替换为真实 GitHub 仓库）"
                    .to_string(),
            );
        }
        if !url.starts_with("https://") {
            return Err("更新地址必须使用 HTTPS 协议".to_string());
        }
    }
    Ok(())
}

fn format_updater_error(action: &str, err: &dyn std::fmt::Display) -> String {
    let raw = err.to_string();
    let lower = raw.to_ascii_lowercase();
    if lower.contains("404") || lower.contains("not found") {
        format!("{action}失败：暂未找到已发布的更新清单（latest.json）")
    } else if lower.contains("timed out") || lower.contains("timeout") {
        format!("{action}失败：连接更新服务器超时，请检查网络后重试")
    } else if lower.contains("signature") || lower.contains("minisign") {
        format!("{action}失败：更新包签名校验未通过")
    } else if lower.contains("dns")
        || lower.contains("failed to lookup")
        || lower.contains("connect")
        || lower.contains("network")
    {
        format!("{action}失败：无法连接更新服务器，请检查网络或代理设置")
    } else {
        format!("{action}失败：{raw}")
    }
}

pub async fn check_for_update(
    app: &AppHandle,
    _state: &UpdaterState,
) -> Result<UpdaterCheckResult, String> {
    let current_version = format_display_version(&app.package_info().version.to_string());

    if let Err(reason) = validate_endpoints(app) {
        push_app_log(app, "WARN", &format!("updater disabled: {reason}"));
        return Ok(UpdaterCheckResult {
            has_update: false,
            current_version: current_version.clone(),
            latest_version: current_version,
            notes: String::new(),
            pub_date: None,
            message: reason,
            configured: false,
        });
    }

    let updater = app
        .updater_builder()
        .timeout(CHECK_TIMEOUT)
        .build()
        .map_err(|e| {
            push_app_log(app, "ERROR", &format!("updater init failed: {e}"));
            format_updater_error("初始化更新器", &e)
        })?;

    match updater.check().await {
        Ok(Some(update)) => {
            let latest_version = format_display_version(&update.version.to_string());
            let notes = update.body.clone().unwrap_or_default();
            let pub_date = update.date.map(|d| d.to_string());

            push_app_log(
                app,
                "INFO",
                &format!("update available: {current_version} -> {latest_version}"),
            );

            Ok(UpdaterCheckResult {
                has_update: true,
                current_version,
                latest_version: latest_version.clone(),
                notes,
                pub_date,
                message: format!("发现新版本 {latest_version}"),
                configured: true,
            })
        }
        Ok(None) => {
            push_app_log(
                app,
                "INFO",
                &format!("updater check: already latest ({current_version})"),
            );
            Ok(UpdaterCheckResult {
                has_update: false,
                current_version: current_version.clone(),
                latest_version: current_version.clone(),
                notes: String::new(),
                pub_date: None,
                message: format!("当前已是最新版本 {current_version}"),
                configured: true,
            })
        }
        Err(err) => {
            push_app_log(app, "WARN", &format!("updater check failed: {err}"));
            Err(format_updater_error("检查更新", &err))
        }
    }
}

pub async fn install_pending_update(
    app: &AppHandle,
    state: &UpdaterState,
) -> Result<(), String> {
    if let Err(reason) = validate_endpoints(app) {
        return Err(reason);
    }

    if state
        .installing
        .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
        .is_err()
    {
        return Err("更新正在进行中，请稍候".to_string());
    }
    let _guard = InstallGuard {
        flag: &state.installing,
    };

    // Re-fetch with a download-sized timeout and exit hook so retries never use stale metadata.
    let updater = app
        .updater_builder()
        .timeout(DOWNLOAD_TIMEOUT)
        .on_before_exit({
            let app = app.clone();
            move || {
                app.state::<AppState>()
                    .quitting
                    .store(true, Ordering::SeqCst);
            }
        })
        .build()
        .map_err(|e| {
            push_app_log(app, "ERROR", &format!("updater init failed: {e}"));
            format_updater_error("初始化更新器", &e)
        })?;

    let update = updater
        .check()
        .await
        .map_err(|e| {
            push_app_log(app, "WARN", &format!("updater re-check failed: {e}"));
            format_updater_error("检查更新", &e)
        })?
        .ok_or_else(|| "当前已是最新版本".to_string())?;

    let target_version = format_display_version(&update.version.to_string());
    push_app_log(app, "INFO", &format!("downloading update {target_version}"));

    let _ = app.emit(
        "updater://progress",
        UpdaterProgressEvent {
            stage: "downloading".to_string(),
            downloaded: 0,
            total: None,
            percent: Some(0),
        },
    );

    let app_for_chunk = app.clone();
    let app_for_finish = app.clone();
    let downloaded_acc = AtomicU64::new(0);
    let last_percent = AtomicU64::new(u64::MAX);

    let result = update
        .download_and_install(
            move |chunk_length, content_length| {
                let done = downloaded_acc.fetch_add(chunk_length as u64, Ordering::Relaxed)
                    + chunk_length as u64;
                let pct = content_length
                    .filter(|&total| total > 0)
                    .map(|total| ((done.saturating_mul(100)) / total).min(100) as u8);
                let pct_key = pct.map(u64::from).unwrap_or(done / (64 * 1024));
                let prev = last_percent.swap(pct_key, Ordering::Relaxed);
                if prev != pct_key {
                    let _ = app_for_chunk.emit(
                        "updater://progress",
                        UpdaterProgressEvent {
                            stage: "downloading".to_string(),
                            downloaded: done,
                            total: content_length,
                            percent: pct,
                        },
                    );
                }
            },
            move || {
                app_for_finish
                    .state::<AppState>()
                    .quitting
                    .store(true, Ordering::SeqCst);
                let _ = app_for_finish.emit(
                    "updater://progress",
                    UpdaterProgressEvent {
                        stage: "installing".to_string(),
                        downloaded: 0,
                        total: None,
                        percent: Some(100),
                    },
                );
            },
        )
        .await;

    if let Err(err) = result {
        app.state::<AppState>()
            .quitting
            .store(false, Ordering::SeqCst);
        push_app_log(
            app,
            "ERROR",
            &format!("update {target_version} failed: {err}"),
        );
        return Err(format_updater_error("下载或安装更新", &err));
    }

    // On Windows, `download_and_install` launches the NSIS installer and calls `exit(0)`.
    #[cfg(not(windows))]
    {
        let _ = app.emit(
            "updater://progress",
            UpdaterProgressEvent {
                stage: "restarting".to_string(),
                downloaded: 0,
                total: None,
                percent: Some(100),
            },
        );
        app.state::<AppState>()
            .quitting
            .store(true, Ordering::SeqCst);
        app.restart();
    }

    #[cfg(windows)]
    Ok(())
}
