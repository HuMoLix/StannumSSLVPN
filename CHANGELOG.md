# Changelog

All notable changes to Stannum SSLVPN will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project uses unified build tags (`vYYYYMMDDHHMM[a-z]`) mapped to reversible [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [v202701021952a] - 2027-01-02

Stannum SSLVPN ships its unified `STP` / `WG` dual-engine encrypted tunnel over QUIC/H3 and TLS 1.3 TCP/H2, a hexagonal SQLite-backed gateway server with strict Linux/Windows startup preflight, end-to-end encrypted API envelopes with TOFU DPAPI+AEAD certificate pinning, a Task Manager-style user behavior audit panel, synchronized desktop and Android clients, and automated cross-platform releases.

**Stats**: 5 commits | 295 files changed | +61614 insertions | -3544 deletions

### Added

- **Shared Protocol Crate & Dual-Engine Tunnel (`STP` / `WG`)** (`c4f9c86`, `a1bd4c9`): Introduced `src/protocol` (`PROTOCOL_VERSION = 5`) with `h3`/`h2` ALPN disguise, random small-packet padding with bulk passthrough, WireGuard + obfuscation engine alongside `STP`, zero-copy control frame batching, and encrypted client telemetry frame (`0x31`).
- **Hexagonal SQLite Gateway Server & Startup Preflight** (`263469e`, `a1bd4c9`): Implemented `stannum-domain`, `stannum-app`, `stannum-infra`, `stannum-tunnel`, `stannum-api`, and `stannum-worker` with SQLite persistence (zero mock data), Linux (Ubuntu 18.04–26.04, CentOS, Rocky) and Windows startup preflight (`platform_check`, `firewall_check`, `sysctl_check`), live host metrics probe, DNS hot-reload, traceable traffic analytics (`1m`–`1y`), and deterministic user/license/device/speed-limit RBAC management.
- **Task Manager-Style User Behavior Audit** (`a1bd4c9`): Added a cross-platform client flow and process telemetry collector (`src/client/rust-src/src/tunnel/audit.rs` using Win32 `iphlpapi`/`kernel32`, Linux `/proc`, and a safe macOS/Android fallback), server-side `behavior_audit_logs` storage with automatic retention pruning and `GET /api/v1/admin/audit-logs/behavior`, and a new `Behavior Audit` tab in the Admin Panel featuring sortable columns and heat-shaded Traffic, CPU, and Memory cells.
- **Android Client Foundation (Kotlin + Jetpack Compose + UniFFI)** (`a1bd4c9`): Added `src/client/android-src/` sharing `stannum-core` through `stannum-android-ffi` and `VpnService`.
- **Multi-Language i18n & System Tray Status** (`c715df1`, `a1bd4c9`): Added `zh-CN`, `zh-TW`, `en-US`, and `ja-JP` locales (437 keys), dynamic grayscale/green-ring tray icons reflecting connection state, and an NSIS post-install hook creating and granting `$INSTDIR\certs`.

### Changed

- **First-Connection Certificate Verification Modal** (`a1bd4c9`): Simplified the title to `证书验证` / `Certificate Verification` across Desktop and Android, removed the warning banner, verify-code box, storage hint, and post-trust success toast while keeping certificate details and explicit Reject/Trust actions.
- **Super Admin Activation Date** (`a1bd4c9`): Super Admin profile `activatedAt` now displays the account creation date instead of `-`.
- **Modular Client Core & Portable Storage** (`c715df1`, `a1bd4c9`): Split the monolithic `state.rs` into domain submodules, switched default routing mode to Global Proxy, stored runtime `data/`, `logs/`, `langs/`, and `certs/` beside the executable, and standardized UI icons on `@vicons/ionicons5`.

### Security

- **E2EE API Envelopes, Channel Binding & TOFU Encrypted Cert Pinning** (`263469e`, `a1bd4c9`): Added X25519 + ChaCha20-Poly1305 request/response envelopes, RFC 5705/9266 TLS channel binding HMAC signatures, timestamp and nonce replay protection, strict SPKI SHA-256 pinning, and DPAPI+AEAD encrypted `certs/` storage that hard-blocks MITM interception, tampering, and cross-server swaps.
- **Crash / Force-Kill Route & DNS Rollback** (`a1bd4c9`): Persisted active tunnel recovery state paired with a Windows watchdog so routes and DNS roll back automatically even after `Stop-Process -Force` or shutdown.

### Upgrade Notes

- `PROTOCOL_VERSION` is `5` with no legacy compatibility fallback: upgrade the server and all desktop/Android clients together to `v202701021952a`.
- SQLite automatically migrates new tables (`traffic_samples_fine`, `traffic_samples_hourly`, `behavior_audit_logs`) and `users.devices_json` on startup.
