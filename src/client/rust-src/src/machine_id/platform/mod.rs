#[cfg(target_os = "windows")]
mod windows;
#[cfg(target_os = "windows")]
pub(super) use windows::collect;

#[cfg(target_os = "macos")]
mod macos;
#[cfg(target_os = "macos")]
pub(super) use macos::collect;

#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "linux")]
pub(super) use linux::collect;

#[cfg(not(any(target_os = "windows", target_os = "macos", target_os = "linux")))]
mod fallback;
#[cfg(not(any(target_os = "windows", target_os = "macos", target_os = "linux")))]
pub(super) use fallback::collect;
