use std::fs;
use std::path::PathBuf;

/// Returns the installation root directory (the folder containing the running executable).
pub fn install_root_dir() -> PathBuf {
    if let Ok(exe) = std::env::current_exe() {
        if let Some(parent) = exe.parent() {
            if !parent.as_os_str().is_empty() {
                return parent.to_path_buf();
            }
        }
    }
    std::env::current_dir().unwrap_or_else(|_| std::env::temp_dir())
}

/// Persistent client data directory (`<install_dir>/data`).
pub fn data_dir() -> PathBuf {
    install_root_dir().join("data")
}

/// Client runtime and diagnostic logs directory (`<install_dir>/logs`).
pub fn logs_dir() -> PathBuf {
    install_root_dir().join("logs")
}

/// External JSON language packs directory (`<install_dir>/langs`).
pub fn langs_dir() -> PathBuf {
    install_root_dir().join("langs")
}

/// Encrypted trusted server certificates directory (`<install_dir>/certs`).
pub fn certs_dir() -> PathBuf {
    install_root_dir().join("certs")
}

/// Ensures `data/`, `logs/`, `langs/`, and `certs/` exist under the installation directory.
pub fn ensure_runtime_dirs() {
    let _ = fs::create_dir_all(data_dir());
    let _ = fs::create_dir_all(logs_dir());
    let _ = fs::create_dir_all(langs_dir());
    let _ = fs::create_dir_all(certs_dir());
}
