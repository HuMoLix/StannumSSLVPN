use std::cmp::Ordering;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering as AtomicOrdering};
use std::time::Duration;

use futures_util::StreamExt;
use serde::{Deserialize, Serialize};
use stannum_core::build_info::APP_VERSION_TAG;
use stannum_core::state::AppState;
use stannum_core::tunnel::{download_server_package_to_file, fetch_server_update_version};
use stannum_core::version::{compare_versions, format_display_version};
use tauri::{AppHandle, Emitter, Manager};
use tokio::io::AsyncWriteExt;
use tokio::sync::Mutex;

use crate::i18n::AppLocale;
use crate::tunnel_runtime::{self, TunnelRuntime};

const GITHUB_MANIFEST_TIMEOUT: Duration = Duration::from_secs(10);
const GITHUB_START_DOWNLOAD_TIMEOUT: Duration = Duration::from_secs(10);
const GITHUB_CHUNK_TIMEOUT: Duration = Duration::from_secs(30);

#[derive(Debug, Clone)]
pub struct PendingUpdatePlan {
    pub server: String,
    pub target_version: String,
    pub is_downgrade: bool,
    pub github_url: Option<String>,
    pub server_download_available: bool,
}

#[derive(Default)]
pub struct UpdaterState {
    installing: AtomicBool,
    pending: Mutex<Option<PendingUpdatePlan>>,
}

struct InstallGuard<'a> {
    flag: &'a AtomicBool,
}

impl Drop for InstallGuard<'_> {
    fn drop(&mut self) {
        self.flag.store(false, AtomicOrdering::SeqCst);
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdaterCheckResult {
    pub action: String,
    pub should_close_modal: bool,
    pub has_update: bool,
    pub force_update: bool,
    pub force_update_reason: Option<String>,
    pub current_version: String,
    pub latest_version: String,
    pub required_version: String,
    pub server_version: String,
    pub server_download_available: bool,
    pub notes: String,
    pub pub_date: Option<String>,
    pub message: String,
    pub configured: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdaterProgressEvent {
    pub stage: String,
    pub source: String,
    pub downloaded: u64,
    pub total: Option<u64>,
    pub percent: Option<u8>,
    pub target_version: String,
    pub message: String,
}

#[derive(Debug, Deserialize)]
struct GithubPlatformEntry {
    url: String,
}

#[derive(Debug, Deserialize)]
struct GithubManifest {
    #[serde(default)]
    version: String,
    #[serde(default)]
    notes: String,
    #[serde(default)]
    pub_date: Option<String>,
    #[serde(default)]
    supported_server_versions: Vec<String>,
    #[serde(default)]
    platforms: HashMap<String, GithubPlatformEntry>,
}

fn push_app_log(app: &AppHandle, level: &str, msg: &str) {
    if let Ok(mut core) = app.state::<AppState>().inner.lock() {
        core.push_log(level, msg);
    }
}

fn emit_progress(app: &AppHandle, ev: UpdaterProgressEvent) {
    let _ = app.emit("updater://progress", ev);
}

fn extract_github_repo(app: &AppHandle) -> Option<String> {
    let endpoint = app
        .config()
        .plugins
        .0
        .get("updater")?
        .get("endpoints")?
        .as_array()?
        .first()?
        .as_str()?;
    let rest = endpoint.strip_prefix("https://github.com/")?;
    let mut parts = rest.split('/');
    let owner = parts.next()?;
    let repo = parts.next()?;
    if owner.is_empty() || repo.is_empty() || owner == "OWNER" || repo == "REPO" {
        return None;
    }
    Some(format!("{owner}/{repo}"))
}

async fn fetch_github_manifest(url: &str) -> Result<GithubManifest, String> {
    let client = reqwest::Client::builder()
        .timeout(GITHUB_MANIFEST_TIMEOUT)
        .user_agent(format!("Stannum-SSLVPN/{APP_VERSION_TAG}"))
        .build()
        .map_err(|e| format!("初始化 HTTP 客户端失败：{e}"))?;
    let resp = client
        .get(url)
        .send()
        .await
        .map_err(|e| format!("请求 GitHub 更新清单失败：{e}"))?;
    if !resp.status().is_success() {
        return Err(format!("GitHub 更新清单返回 HTTP {}", resp.status().as_u16()));
    }
    resp.json::<GithubManifest>()
        .await
        .map_err(|e| format!("解析 GitHub 更新清单失败：{e}"))
}

/// Checks `/api/update/version` first:
/// - `required == current`: close modal (`action: "none", should_close_modal: true`)
/// - `required > current`: resolve GitHub latest release manifest (fallback to server download)
/// - `required < current`: verify GitHub `supported_server_versions`; if unsupported, prepare downgrade
pub async fn check_for_update(
    app: &AppHandle,
    state: &UpdaterState,
    tunnel_rt: &TunnelRuntime,
    server_override: Option<String>,
) -> Result<UpdaterCheckResult, String> {
    let loc = AppLocale::from_app(app);
    let current_version = APP_VERSION_TAG.to_string();

    let (server, tls_policy, fp) = {
        let rt_srv = tunnel_rt.server_addr().await;
        let state_handle = app.state::<AppState>();
        let core = state_handle
            .inner
            .lock()
            .map_err(|_| loc.err_state_lock().to_string())?;
        let srv = server_override
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(String::from)
            .or(rt_srv)
            .or_else(|| {
                let saved = core.login_prefs.saved_server.trim();
                (!saved.is_empty()).then(|| saved.to_string())
            })
            .ok_or_else(|| loc.upd_need_server().to_string())?;
        let policy = tunnel_runtime::build_tls_policy_for_server(app, &core, &srv)?;
        (srv, policy, core.device.machine_id.clone())
    };

    let srv_info = match fetch_server_update_version(&server, &tls_policy, &current_version, &fp).await
    {
        Ok(info) => info,
        Err(err) => {
            push_app_log(app, "ERROR", &err);
            return Err(loc.upd_query_failed().to_string());
        }
    };

    let required_version = if srv_info.required_client_version.trim().is_empty() {
        srv_info.latest_client_version.clone()
    } else {
        srv_info.required_client_version.clone()
    };
    let cmp = compare_versions(&required_version, &current_version).unwrap_or(Ordering::Equal);

    match cmp {
        Ordering::Equal => {
            *state.pending.lock().await = None;
            push_app_log(
                app,
                "INFO",
                &format!("version matches server required={required_version}"),
            );
            Ok(UpdaterCheckResult {
                action: "none".to_string(),
                should_close_modal: true,
                has_update: false,
                force_update: false,
                force_update_reason: None,
                current_version: current_version.clone(),
                latest_version: current_version.clone(),
                required_version,
                server_version: srv_info.server_version,
                server_download_available: srv_info.download_available,
                notes: String::new(),
                pub_date: None,
                message: loc.upd_up_to_date(&current_version),
                configured: true,
            })
        }
        Ordering::Greater => {
            let repo = extract_github_repo(app);
            let gh_manifest = match &repo {
                Some(r) => {
                    let url = format!("https://github.com/{r}/releases/latest/download/latest.json");
                    fetch_github_manifest(&url).await.ok()
                }
                None => None,
            };
            let target_version = gh_manifest
                .as_ref()
                .map(|m| format_display_version(&m.version))
                .filter(|v| !v.is_empty())
                .unwrap_or_else(|| format_display_version(&required_version));
            let github_url = gh_manifest
                .as_ref()
                .and_then(|m| m.platforms.get("windows-x86_64"))
                .map(|p| p.url.clone());
            let notes = gh_manifest
                .as_ref()
                .map(|m| m.notes.clone())
                .filter(|n| !n.is_empty())
                .or(srv_info.release_notes)
                .unwrap_or_else(|| loc.upd_upgrade_notes(&target_version));
            let pub_date = gh_manifest.as_ref().and_then(|m| m.pub_date.clone());

            *state.pending.lock().await = Some(PendingUpdatePlan {
                server,
                target_version: target_version.clone(),
                is_downgrade: false,
                github_url,
                server_download_available: srv_info.download_available,
            });
            push_app_log(
                app,
                "INFO",
                &format!("upgrade required current={current_version} target={target_version}"),
            );
            Ok(UpdaterCheckResult {
                action: "upgrade".to_string(),
                should_close_modal: false,
                has_update: true,
                force_update: true,
                force_update_reason: Some("version_too_old".to_string()),
                current_version,
                latest_version: target_version.clone(),
                required_version,
                server_version: srv_info.server_version,
                server_download_available: srv_info.download_available,
                notes,
                pub_date,
                message: loc.upd_upgrade_required(&target_version),
                configured: true,
            })
        }
        Ordering::Less => {
            let repo = extract_github_repo(app);
            let current_manifest = match &repo {
                Some(r) => {
                    let url = format!(
                        "https://github.com/{r}/releases/download/{current_version}/latest.json"
                    );
                    fetch_github_manifest(&url).await.ok()
                }
                None => None,
            };
            let is_supported = current_manifest.as_ref().is_some_and(|m| {
                m.supported_server_versions
                    .iter()
                    .any(|v| v.trim().eq_ignore_ascii_case(srv_info.server_version.trim()))
            });
            if is_supported {
                tunnel_rt
                    .mark_server_compatible(&server, &srv_info.server_version)
                    .await;
                *state.pending.lock().await = None;
                push_app_log(
                    app,
                    "INFO",
                    &format!(
                        "client {current_version} confirmed compatible with server {}",
                        srv_info.server_version
                    ),
                );
                return Ok(UpdaterCheckResult {
                    action: "compatible".to_string(),
                    should_close_modal: true,
                    has_update: false,
                    force_update: false,
                    force_update_reason: None,
                    current_version,
                    latest_version: required_version.clone(),
                    required_version,
                    server_version: srv_info.server_version,
                    server_download_available: srv_info.download_available,
                    notes: String::new(),
                    pub_date: None,
                    message: loc.upd_compatible().to_string(),
                    configured: true,
                });
            }

            let target_version = format_display_version(&required_version);
            let req_manifest = match &repo {
                Some(r) => {
                    let url = format!(
                        "https://github.com/{r}/releases/download/{target_version}/latest.json"
                    );
                    fetch_github_manifest(&url).await.ok()
                }
                None => None,
            };
            let github_url = req_manifest
                .as_ref()
                .and_then(|m| m.platforms.get("windows-x86_64"))
                .map(|p| p.url.clone());
            let notes = req_manifest
                .as_ref()
                .map(|m| m.notes.clone())
                .filter(|n| !n.is_empty())
                .unwrap_or_else(|| {
                    loc.upd_downgrade_notes(
                        &current_version,
                        &srv_info.server_version,
                        &target_version,
                    )
                });
            let pub_date = req_manifest.as_ref().and_then(|m| m.pub_date.clone());

            *state.pending.lock().await = Some(PendingUpdatePlan {
                server,
                target_version: target_version.clone(),
                is_downgrade: true,
                github_url,
                server_download_available: srv_info.download_available,
            });
            push_app_log(
                app,
                "WARN",
                &format!(
                    "downgrade required current={current_version} server={} target={target_version}",
                    srv_info.server_version
                ),
            );
            Ok(UpdaterCheckResult {
                action: "downgrade".to_string(),
                should_close_modal: false,
                has_update: true,
                force_update: true,
                force_update_reason: Some("protocol_mismatch".to_string()),
                current_version,
                latest_version: target_version.clone(),
                required_version,
                server_version: srv_info.server_version,
                server_download_available: srv_info.download_available,
                notes,
                pub_date,
                message: loc.upd_downgrade_required(&target_version),
                configured: true,
            })
        }
    }
}

async fn try_download_from_github(
    app: &AppHandle,
    url: &str,
    dest_path: &PathBuf,
    target_version: &str,
    loc: AppLocale,
) -> Result<u64, String> {
    let client = reqwest::Client::builder()
        .user_agent(format!("Stannum-SSLVPN/{APP_VERSION_TAG}"))
        .build()
        .map_err(|e| format!("初始化下载客户端失败：{e}"))?;

    // Strict 10s budget to begin downloading (connect + HTTP 200 + first chunk).
    let (resp, first_chunk, total) = tokio::time::timeout(GITHUB_START_DOWNLOAD_TIMEOUT, async {
        let resp = client
            .get(url)
            .send()
            .await
            .map_err(|e| format!("连接 GitHub 失败：{e}"))?;
        if !resp.status().is_success() {
            return Err(format!("GitHub 返回 HTTP {}", resp.status().as_u16()));
        }
        let total = resp.content_length();
        let mut stream = resp.bytes_stream();
        let first = stream
            .next()
            .await
            .ok_or_else(|| "GitHub 响应为空".to_string())?
            .map_err(|e| format!("读取 GitHub 首包失败：{e}"))?;
        Ok::<_, String>((stream, first, total))
    })
    .await
    .map_err(|_| "GitHub 10 秒内未开始下载".to_string())??;

    let mut file = tokio::fs::File::create(dest_path)
        .await
        .map_err(|e| format!("创建临时安装包失败：{e}"))?;
    file.write_all(&first_chunk)
        .await
        .map_err(|e| format!("写入安装包失败：{e}"))?;
    let mut downloaded = first_chunk.len() as u64;
    let pct0 = total.filter(|&t| t > 0).map(|t| ((downloaded * 100) / t).min(100) as u8);
    let mut last_pct = pct0;
    emit_progress(
        app,
        UpdaterProgressEvent {
            stage: "downloading".to_string(),
            source: "github".to_string(),
            downloaded,
            total,
            percent: pct0,
            target_version: target_version.to_string(),
            message: loc.upd_downloading_github().to_string(),
        },
    );

    let mut stream = resp;
    loop {
        let next_item = tokio::time::timeout(GITHUB_CHUNK_TIMEOUT, stream.next())
            .await
            .map_err(|_| "GitHub 下载数据流超时".to_string())?;
        let Some(chunk_res) = next_item else {
            break;
        };
        let chunk = chunk_res.map_err(|e| format!("GitHub 下载中断：{e}"))?;
        file.write_all(&chunk)
            .await
            .map_err(|e| format!("写入安装包失败：{e}"))?;
        downloaded = downloaded.saturating_add(chunk.len() as u64);
        let pct = total.filter(|&t| t > 0).map(|t| ((downloaded * 100) / t).min(100) as u8);
        if pct != last_pct || total.is_none() {
            last_pct = pct;
            emit_progress(
                app,
                UpdaterProgressEvent {
                    stage: "downloading".to_string(),
                    source: "github".to_string(),
                    downloaded,
                    total,
                    percent: pct,
                    target_version: target_version.to_string(),
                    message: loc.upd_downloading_github().to_string(),
                },
            );
        }
    }
    file.flush()
        .await
        .map_err(|e| format!("刷新安装包失败：{e}"))?;
    Ok(downloaded)
}

#[cfg(any(target_os = "windows", test))]
fn ps_escape_single_quoted(raw: &str) -> String {
    raw.replace('\'', "''")
}

#[cfg(any(target_os = "windows", test))]
fn encode_powershell_utf16le_base64(script: &str) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut bytes = Vec::with_capacity(script.len() * 2);
    for unit in script.encode_utf16() {
        bytes.extend_from_slice(&unit.to_le_bytes());
    }
    let mut out = String::with_capacity(((bytes.len() + 2) / 3) * 4);
    for chunk in bytes.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = if chunk.len() > 1 { chunk[1] as u32 } else { 0 };
        let b2 = if chunk.len() > 2 { chunk[2] as u32 } else { 0 };
        let triple = (b0 << 16) | (b1 << 8) | b2;
        out.push(TABLE[((triple >> 18) & 0x3f) as usize] as char);
        out.push(TABLE[((triple >> 12) & 0x3f) as usize] as char);
        if chunk.len() > 1 {
            out.push(TABLE[((triple >> 6) & 0x3f) as usize] as char);
        } else {
            out.push('=');
        }
        if chunk.len() > 2 {
            out.push(TABLE[(triple & 0x3f) as usize] as char);
        } else {
            out.push('=');
        }
    }
    out
}

#[cfg(any(target_os = "windows", test))]
fn build_relaunch_installer_script(
    installer: &std::path::Path,
    current_exe: &std::path::Path,
    current_pid: u32,
) -> String {
    let inst = ps_escape_single_quoted(&installer.to_string_lossy());
    let fallback_exe = ps_escape_single_quoted(&current_exe.to_string_lossy());
    format!(
        "$ErrorActionPreference = 'SilentlyContinue'\n\
         $oldPid = {current_pid}\n\
         $installer = '{inst}'\n\
         $fallbackExe = '{fallback_exe}'\n\
         for ($i = 0; $i -lt 40; $i++) {{\n\
           if (-not (Get-Process -Id $oldPid -ErrorAction SilentlyContinue)) {{ break }}\n\
           Start-Sleep -Milliseconds 250\n\
         }}\n\
         if (Get-Process -Id $oldPid -ErrorAction SilentlyContinue) {{\n\
           Stop-Process -Id $oldPid -Force -ErrorAction SilentlyContinue\n\
           for ($j = 0; $j -lt 12; $j++) {{\n\
             if (-not (Get-Process -Id $oldPid -ErrorAction SilentlyContinue)) {{ break }}\n\
             Start-Sleep -Milliseconds 250\n\
           }}\n\
         }}\n\
         $proc = Start-Process -FilePath $installer -ArgumentList '/S' -Wait -PassThru\n\
         $exitCode = if ($proc) {{ $proc.ExitCode }} else {{ 1 }}\n\
         Remove-Item -LiteralPath $installer -Force -ErrorAction SilentlyContinue\n\
         if ($exitCode -eq 0) {{\n\
           $target = Join-Path $env:ProgramFiles 'Stannum SSLVPN\\stannum-sslvpn.exe'\n\
           if (-not (Test-Path -LiteralPath $target)) {{ $target = $fallbackExe }}\n\
           if ($target -and (Test-Path -LiteralPath $target)) {{\n\
             Start-Process -FilePath $target -WorkingDirectory (Split-Path -Parent $target)\n\
           }}\n\
         }}\n\
         exit $exitCode\n"
    )
}

#[cfg(target_os = "windows")]
fn launch_installer_elevated(path: &std::path::Path, loc: AppLocale) -> Result<(), String> {
    use std::ffi::c_void;

    #[link(name = "shell32")]
    extern "system" {
        fn ShellExecuteW(
            hwnd: *mut c_void,
            lp_operation: *const u16,
            lp_file: *const u16,
            lp_parameters: *const u16,
            lp_directory: *const u16,
            n_show_cmd: i32,
        ) -> isize;
    }

    let current_exe = std::env::current_exe().unwrap_or_else(|_| {
        PathBuf::from(r"C:\Program Files\Stannum SSLVPN\stannum-sslvpn.exe")
    });
    let script = build_relaunch_installer_script(path, &current_exe, std::process::id());
    let encoded = encode_powershell_utf16le_base64(&script);
    let params_str = format!(
        "-NoProfile -ExecutionPolicy Bypass -WindowStyle Hidden -EncodedCommand {encoded}"
    );

    let op: Vec<u16> = "runas\0".encode_utf16().collect();
    let file: Vec<u16> = "powershell.exe\0".encode_utf16().collect();
    let params: Vec<u16> = params_str
        .encode_utf16()
        .chain(std::iter::once(0))
        .collect();

    // SAFETY: valid null-terminated UTF-16 strings; SW_HIDE = 0; returns > 32 on success.
    let rc = unsafe {
        ShellExecuteW(
            std::ptr::null_mut(),
            op.as_ptr(),
            file.as_ptr(),
            params.as_ptr(),
            std::ptr::null(),
            0,
        )
    };
    if rc <= 32 {
        return Err(loc.upd_launch_failed(rc));
    }
    Ok(())
}

/// Downloads the pending upgrade/downgrade package from GitHub (10s start-download timeout),
/// automatically falling back to server `/api/update/download?platform=win&arch=amd64&version=...`,
/// destroys any active tunnel via `quit_check`, and launches the silent installer.
pub async fn install_pending_update(
    app: &AppHandle,
    state: &UpdaterState,
    tunnel_rt: &TunnelRuntime,
) -> Result<(), String> {
    let loc = AppLocale::from_app(app);
    if state
        .installing
        .compare_exchange(false, true, AtomicOrdering::SeqCst, AtomicOrdering::SeqCst)
        .is_err()
    {
        return Err(loc.upd_in_progress().to_string());
    }
    let _guard = InstallGuard {
        flag: &state.installing,
    };

    let plan = state
        .pending
        .lock()
        .await
        .clone()
        .ok_or_else(|| loc.upd_no_pending().to_string())?;

    let tls_policy = {
        let app_state = app.state::<AppState>();
        let core = app_state
            .inner
            .lock()
            .map_err(|_| loc.err_state_lock().to_string())?;
        tunnel_runtime::build_tls_policy_for_server(app, &core, &plan.server)?
    };

    let dest_path = std::env::temp_dir().join(format!(
        "stannum-update-{}-setup.exe",
        plan.target_version.replace(|c: char| !c.is_ascii_alphanumeric() && c != '.' && c != '-', "_")
    ));

    emit_progress(
        app,
        UpdaterProgressEvent {
            stage: "connecting".to_string(),
            source: "github".to_string(),
            downloaded: 0,
            total: None,
            percent: None,
            target_version: plan.target_version.clone(),
            message: loc.upd_connecting_github().to_string(),
        },
    );

    let github_result = match plan.github_url.as_deref() {
        Some(url) => try_download_from_github(app, url, &dest_path, &plan.target_version, loc).await,
        None => Err("no github url".to_string()),
    };

    if let Err(gh_err) = github_result {
        push_app_log(
            app,
            "WARN",
            &format!("github download failed/timeout ({gh_err}); falling back to server"),
        );
        if !plan.server_download_available && !plan.is_downgrade {
            let msg = loc.upd_no_server_pkg().to_string();
            emit_progress(
                app,
                UpdaterProgressEvent {
                    stage: "error".to_string(),
                    source: "server".to_string(),
                    downloaded: 0,
                    total: None,
                    percent: None,
                    target_version: plan.target_version.clone(),
                    message: msg.clone(),
                },
            );
            return Err(msg);
        }
        emit_progress(
            app,
            UpdaterProgressEvent {
                stage: "fallback".to_string(),
                source: "server".to_string(),
                downloaded: 0,
                total: None,
                percent: None,
                target_version: plan.target_version.clone(),
                message: loc.upd_fallback_server().to_string(),
            },
        );
        let version_param = if plan.is_downgrade {
            plan.target_version.as_str()
        } else {
            "latest"
        };
        let mut last_pct: Option<u8> = None;
        download_server_package_to_file(
            &plan.server,
            &tls_policy,
            "win",
            "amd64",
            version_param,
            &dest_path,
            |downloaded, total| {
                let pct = total
                    .filter(|&t| t > 0)
                    .map(|t| ((downloaded * 100) / t).min(100) as u8);
                if pct != last_pct || total.is_none() {
                    last_pct = pct;
                    emit_progress(
                        app,
                        UpdaterProgressEvent {
                            stage: "downloading".to_string(),
                            source: "server".to_string(),
                            downloaded,
                            total,
                            percent: pct,
                            target_version: plan.target_version.clone(),
                            message: loc.upd_downloading_server().to_string(),
                        },
                    );
                }
            },
        )
        .await
        .map_err(|srv_err| {
            emit_progress(
                app,
                UpdaterProgressEvent {
                    stage: "error".to_string(),
                    source: "server".to_string(),
                    downloaded: 0,
                    total: None,
                    percent: None,
                    target_version: plan.target_version.clone(),
                    message: srv_err.clone(),
                },
            );
            srv_err
        })?;
    }

    emit_progress(
        app,
        UpdaterProgressEvent {
            stage: "installing".to_string(),
            source: String::new(),
            downloaded: 0,
            total: None,
            percent: Some(100),
            target_version: plan.target_version.clone(),
            message: loc.upd_installing().to_string(),
        },
    );

    tunnel_rt.quit_check(app).await;
    emit_progress(
        app,
        UpdaterProgressEvent {
            stage: "restarting".to_string(),
            source: String::new(),
            downloaded: 0,
            total: None,
            percent: Some(100),
            target_version: plan.target_version.clone(),
            message: loc.upd_installing().to_string(),
        },
    );
    app.state::<AppState>()
        .quitting
        .store(true, AtomicOrdering::SeqCst);

    #[cfg(target_os = "windows")]
    {
        if let Err(err) = launch_installer_elevated(&dest_path, loc) {
            app.state::<AppState>()
                .quitting
                .store(false, AtomicOrdering::SeqCst);
            return Err(err);
        }
        app.exit(0);
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = dest_path;
        app.restart();
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn relaunch_script_escapes_quotes_and_covers_install_cleanup_restart() {
        let installer = std::path::Path::new(r"C:\Temp\User's Folder\stannum-setup.exe");
        let exe = std::path::Path::new(r"C:\Program Files\Stannum's SSLVPN\stannum-sslvpn.exe");
        let script = build_relaunch_installer_script(installer, exe, 4242);

        assert!(script.contains("$oldPid = 4242"));
        assert!(script.contains("C:\\Temp\\User''s Folder\\stannum-setup.exe"));
        assert!(script.contains("C:\\Program Files\\Stannum''s SSLVPN\\stannum-sslvpn.exe"));
        assert!(script.contains("Stop-Process -Id $oldPid -Force"));
        assert!(script.contains("Start-Process -FilePath $installer -ArgumentList '/S' -Wait -PassThru"));
        assert!(script.contains("Remove-Item -LiteralPath $installer -Force"));
        assert!(script.contains("Start-Process -FilePath $target -WorkingDirectory (Split-Path -Parent $target)"));
        assert!(script.contains("if ($exitCode -eq 0)"));
    }

    #[test]
    fn utf16le_base64_encodes_expected_powershell_value() {
        // "hi" in UTF-16LE is [0x68, 0x00, 0x69, 0x00] -> "aABpAA=="
        assert_eq!(encode_powershell_utf16le_base64("hi"), "aABpAA==");
        assert_eq!(encode_powershell_utf16le_base64("A"), "QQA=");
    }
}
