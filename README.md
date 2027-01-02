<div align="center">

<img src="src/client/tauri-desktop-src/desktop-src/icons/128x128.png" alt="Stannum SSLVPN" width="96" />

# Stannum SSLVPN

---

**Cross-platform intranet penetration & encrypted tunnel management suite built on TLS 1.3 — designed to bridge isolated internal networks through an internet-reachable jump host.**

[![Version](https://img.shields.io/github/v/release/HuMoLix/StannumSSLVPN?color=blue&label=version)](https://github.com/HuMoLix/StannumSSLVPN/releases)
[![Platform](https://img.shields.io/badge/platform-Windows%20%7C%20Linux%20%7C%20macOS%20%7C%20Android-lightgrey.svg)](https://github.com/HuMoLix/StannumSSLVPN/releases)
[![Built With](https://img.shields.io/badge/built%20with-Rust%20%7C%20Tauri%202%20%7C%20Vue%203-orange.svg)](https://tauri.app/)
[![License](https://img.shields.io/github/license/HuMoLix/StannumSSLVPN)](LICENSE)

English | [简体中文](README_zh-ch.md) | [Changelog](CHANGELOG.md)

**[About](#about) · [Why Stannum?](#why-stannum) · [Screenshots](#screenshots) · [Downloads & Installation](#downloads--installation) · [Quick Start](#quick-start) · [Features](#features) · [FAQ](#faq) · [License](#license)**

</div>

---

## About

**Stannum SSLVPN** is a self-hosted, cross-platform intranet penetration and encrypted tunnel management platform written in **Rust**, **Tauri 2**, **Vue 3**, and **Kotlin (Jetpack Compose + UniFFI)**.

It ships as a tightly coupled suite:
- **Unified Gateway Server (`stannum-api` + `stannum-worker`)**: Combines the HTTPS REST control API, SQLite state database, QUIC/H3 and TLS 1.3 TCP/H2 tunnel data planes, startup environment preflight, live host metrics probe, and RBAC admin backend in a single deployable binary.
- **Desktop Client (Windows / Linux / macOS)**: Native Tauri 2 + Vue 3 GUI with embedded Wintun (on Windows MSVC), dual-engine switching, dynamic tray icons, 4-language i18n, and an integrated Admin Console featuring a Task Manager-style behavior audit view.
- **Android Client (`src/client/android-src/`)**: Shares `stannum-core` via UniFFI on top of Android `VpnService`.

---

## Why Stannum?

In closed or strictly firewalled enterprise/lab intranets, internal workstations often sit on an isolated VLAN or Host-Only subnet with **no default gateway, no DNS, and no direct internet egress**. Yet a single dual-NIC jump host (or bastion server reachable from both the intranet and the internet) can bridge traffic outward.

Traditional raw VPN protocols (plain UDP WireGuard, OpenVPN, IPsec) expose recognizable packet signatures or get dropped outright by restrictive firewalls. **Stannum SSLVPN** tunnels isolated intranet traffic through that jump host **strictly over standard TLS 1.3**:

```mermaid
flowchart LR
  subgraph LAN["Closed Intranet (No Default Gateway)"]
    C["Client Host<br/>TUN/Wintun 10.10.0.2"]
  end
  subgraph GW["Dual-NIC Jump Host"]
    S["stannum-api (0.0.0.0:4433)<br/>stannum0 10.10.0.1/16"]
    NAT["ip_forward = 1<br/>NAT MASQUERADE"]
    S --> NAT
  end
  subgraph WAN["External Network"]
    I["Internet / Target Services"]
  end
  C -- "TLS 1.3 (QUIC h3 / TCP h2)<br/>STP or WG + Obfs" --> S
  NAT -- "WAN Interface (ens192)" --> I
```

### Technical Design Highlights

1. **Standard TLS 1.3 Transport & ALPN Disguise**:
   - Primary data plane runs **QUIC over UDP 4433** advertising ALPN `h3`.
   - When UDP is blocked or throttled, clients automatically fall back to **TLS 1.3 over TCP 4433** advertising ALPN `h2` with HTTP/2 preface multiplexing.
   - Control and small data frames apply random-byte bucket padding; bulk packets (`>= 512 B`) pass through unpadded for high wire efficiency.
2. **Dual Tunnel Engine (`STP` / `WG`)**:
   - **`STP`**: Custom binary framing (`postcard`) with zero-copy batch I/O, low overhead, and built-in per-flow telemetry reporting (`PROTOCOL_VERSION = 5`).
   - **`WG`**: WireGuard Noise encryption (`boringtun`) encapsulated inside the obfuscated TLS 1.3 transport. Users switch engines freely while disconnected.
3. **End-to-End Encrypted Control Plane & Anti-MITM**:
   - Every `/api/v1/*` request and response uses **X25519 + ChaCha20-Poly1305** envelopes bound to the **RFC 5705/9266 TLS channel binding** exporter via HMAC, plus timestamp skew checks and a sharded nonce replay cache.
   - First-time private-CA connections use **TOFU Certificate Verification**: the client displays the server certificate subject, issuer, validity, SANs, and SPKI SHA-256; once trusted, the chain is encrypted with **DPAPI + AEAD** under `certs/` and hard-blocks any future certificate swap or tampering.
4. **Fail-Closed Route & DNS Rollback**:
   - Active tunnel routes and DNS overrides are persisted before applying OS changes. A dedicated watchdog (on Windows) automatically rolls back routes and DNS if the client is force-killed (`Stop-Process -Force`), crashes, or shuts down — restoring clean intranet isolation.

---

## Screenshots

> Captured from the English desktop UI (`v202701021952a`).

<table>
  <tr>
    <td align="center" width="50%">
      <img src="docs/screenshots/login-en.png" alt="Login Screen" width="100%" /><br />
      <sub><b>Login Screen</b> — Server history, agreement check, and staged server verification</sub>
    </td>
    <td align="center" width="50%">
      <img src="docs/screenshots/connection-en.png" alt="Connection Dashboard" width="100%" /><br />
      <sub><b>Connection Dashboard</b> — Live RTT/loss, tunnel engine, virtual IP, and traffic telemetry</sub>
    </td>
  </tr>
  <tr>
    <td align="center" width="50%">
      <img src="docs/screenshots/settings-en.png" alt="Settings" width="100%" /><br />
      <sub><b>Settings</b> — Dual-engine switch (STP / WG), routing mode, MTU, and certificate verification</sub>
    </td>
    <td align="center" width="50%">
      <img src="docs/screenshots/admin-system-en.png" alt="Admin Console System" width="100%" /><br />
      <sub><b>Admin Console · System</b> — Host probe, DNS management, traffic trend chart (1m–1y), and client share</sub>
    </td>
  </tr>
  <tr>
    <td align="center" colspan="2">
      <img src="docs/screenshots/admin-behavior-en.png" alt="Admin Console Behavior Audit" width="90%" /><br />
      <sub><b>Admin Console · Behavior Audit</b> — Windows Task Manager-style view with owning app/PID, source &amp; destination endpoints, and heat-shaded Traffic, CPU, and Memory columns</sub>
    </td>
  </tr>
</table>

---

## Downloads & Installation

All signed client installers and prebuilt server archives are published on [**GitHub Releases**](https://github.com/HuMoLix/StannumSSLVPN/releases/latest).

### System Requirements

| Role | Supported OS / Arch | Key Requirements |
| --- | --- | --- |
| **Server** | Linux (`x86_64`, `aarch64`) — Ubuntu 18.04–26.04, Debian, CentOS/Rocky/Alma<br/>Windows Server / 10 / 11 (`x86_64`) | `/dev/net/tun` (Linux) or embedded Wintun (Windows MSVC), `CAP_NET_ADMIN` / Administrator, `net.ipv4.ip_forward = 1`, NAT (`iptables`/`firewalld`), open **`4433/TCP` + `4433/UDP`** |
| **Desktop Client** | Windows 10/11 (`x86_64`)<br/>Linux (`x86_64`)<br/>macOS (`arm64` & `x86_64`) | Administrator / root privileges to create TUN/Wintun and manage routes; WebView2 on Windows (bootstrapped automatically by installer) |
| **Android Client** | Android 8.0+ (`arm64-v8a`, `armeabi-v7a`, `x86_64`, `universal`) | `VpnService` permission; prebuilt APKs published on GitHub Releases (or build locally from `src/client/android-src/` with JDK 17 + Android SDK/NDK + `cargo-ndk` + Gradle 8.11.1) |

### Client Installation & Updates

- **Windows (`x64`)**:
  - Download `Stannum.SSLVPN_<TAG>_client_windows_x86-64.exe` and run the NSIS installer (embeds `wintun.dll` automatically and creates writable `data/`, `logs/`, `langs/`, and `certs/` folders beside the executable).
  - **Updating**: Built-in updater checks `/api/update/version` on the server first. If the required version differs, it downloads from GitHub Releases and automatically falls back to the server's `/api/update/download` endpoint if GitHub times out after 10 seconds.
- **Linux (`x86-64`)**:
  - Download `Stannum.SSLVPN_<TAG>_client_linux_x86-64.deb` (`sudo dpkg -i Stannum.SSLVPN_<TAG>_client_linux_x86-64.deb`) or make `Stannum.SSLVPN_<TAG>_client_linux_x86-64.AppImage` executable (`chmod +x ...`).
  - **Updating**: Replace with the newer `.deb` / `.AppImage` matching the server's `required_client_version`.
- **macOS (`arm-64` Apple Silicon / `x86-64` Intel)**:
  - Download `Stannum.SSLVPN_<TAG>_client_macos_arm-64.dmg` (or `x86-64.dmg`) and drag **Stannum SSLVPN** into `/Applications`.
  - **Updating**: Install the new `.dmg` matching the server's `required_client_version`, or use the signed `.app.tar.gz` updater bundle.
- **Android**:
  - Download the architecture-matched APK from GitHub Releases and verify its optional `.sha256` checksum:
    - `Stannum.SSLVPN_<TAG>_client_android_arm-64.apk` (recommended for most modern phones)
    - `Stannum.SSLVPN_<TAG>_client_android_arm-32.apk` (32-bit ARM devices)
    - `Stannum.SSLVPN_<TAG>_client_android_x86-64.apk` (emulators / x86_64 tablets)
    - `Stannum.SSLVPN_<TAG>_client_android_universal.apk` (universal fallback)
  - Alternatively, build locally from `src/client/android-src/` with Android Studio or `scripts/build-android.ps1` (requires JDK 17, Android SDK/NDK, Rust Android targets, `cargo-ndk`, and Gradle 8.11.1).

---

## Quick Start

Prebuilt server archives (`Stannum.SSLVPN_<TAG>_server_linux_x86-64.tar.gz`, `linux_arm-64.tar.gz`, and `windows_x86-64.zip`) are built directly by GitHub Actions — **no Rust compiler is required on the target server**.

### 1. Download & Extract Server Binary (Linux)

```bash
VERSION_TAG="<RELEASE_TAG>"   # e.g. v202701021952a
ARCH="x86-64"                 # or arm-64
BASE_URL="https://github.com/HuMoLix/StannumSSLVPN/releases/download/${VERSION_TAG}"
ARCHIVE="Stannum.SSLVPN_${VERSION_TAG}_server_linux_${ARCH}.tar.gz"

curl -fL "${BASE_URL}/${ARCHIVE}" -o "/tmp/${ARCHIVE}"
curl -fL "${BASE_URL}/${ARCHIVE}.sha256" -o "/tmp/${ARCHIVE}.sha256"
(cd /tmp && sha256sum -c "${ARCHIVE}.sha256")

sudo mkdir -p /usr/local/bin /etc/stannum /var/lib/stannum/certs /var/lib/stannum/client-packages /tmp/stannum-srv
sudo tar -xzf "/tmp/${ARCHIVE}" -C /tmp/stannum-srv
sudo install -m 0755 /tmp/stannum-srv/stannum-api /usr/local/bin/stannum-api
sudo install -m 0755 /tmp/stannum-srv/stannum-worker /usr/local/bin/stannum-worker
sudo rm -rf /tmp/stannum-srv "/tmp/${ARCHIVE}" "/tmp/${ARCHIVE}.sha256"
```

### 2. Enable IPv4 Forwarding & NAT (Jump Host Egress)

Replace `<WAN_IF>` with your internet-facing NIC (e.g. `ens192` or `eth0`):

```bash
sudo tee /etc/sysctl.d/99-stannum-sslvpn.conf >/dev/null <<'EOF'
net.ipv4.ip_forward = 1
net.core.rmem_max = 7500000
net.core.wmem_max = 7500000
EOF
sudo sysctl --system

sudo iptables -I INPUT -p tcp --dport 4433 -j ACCEPT
sudo iptables -I INPUT -p udp --dport 4433 -j ACCEPT
sudo iptables -I FORWARD -s 10.10.0.0/16 -j ACCEPT
sudo iptables -I FORWARD -d 10.10.0.0/16 -m conntrack --ctstate ESTABLISHED,RELATED -j ACCEPT
sudo iptables -t nat -A POSTROUTING -s 10.10.0.0/16 -o <WAN_IF> -j MASQUERADE
```

*(On CentOS/Rocky/AlmaLinux, use `firewall-cmd --permanent --add-port=4433/{tcp,udp} --add-masquerade` and reload.)*

### 3. Configure `/etc/stannum/server.toml`

```bash
JWT_SECRET=$(openssl rand -hex 32)
PUBLIC_IP="<JUMP_HOST_IP_OR_DOMAIN>"

sudo tee /etc/stannum/server.toml >/dev/null <<EOF
server_name = "stannum-gw-1"
listen_addr = "0.0.0.0:4433"
enable_quic = true
enable_tls_tcp = true

subnet_cidr = "10.10.0.0/16"
gateway_ip = "10.10.0.1"
dns_servers = ["1.1.1.1", "8.8.8.8"]
mtu = 1420
enable_padding = true

auto_generate_cert = true
cert_sans = ["localhost", "127.0.0.1", "${PUBLIC_IP}"]
cert_storage_dir = "/var/lib/stannum/certs"
public_host = "${PUBLIC_IP}"

tun_enabled = true
tun_name = "stannum0"
strict_init_check = true

jwt_secret = "${JWT_SECRET}"
server_version = "${VERSION_TAG}"
min_client_version = "${VERSION_TAG}"
latest_client_version = "${VERSION_TAG}"
required_client_version = "${VERSION_TAG}"
client_packages_dir = "/var/lib/stannum/client-packages"
database_path = "/var/lib/stannum/stannum.db"
EOF
sudo chmod 600 /etc/stannum/server.toml
```

### 4. Preflight Check & Start Service

```bash
sudo /usr/local/bin/stannum-api --config /etc/stannum/server.toml --check-only

sudo tee /etc/systemd/system/stannum-api.service >/dev/null <<'EOF'
[Unit]
Description=Stannum SSLVPN API & Tunnel Server
After=network-online.target
Wants=network-online.target

[Service]
Type=simple
ExecStart=/usr/local/bin/stannum-api --config /etc/stannum/server.toml
Restart=always
RestartSec=3
LimitNOFILE=65536
CapabilityBoundingSet=CAP_NET_ADMIN CAP_NET_BIND_SERVICE CAP_NET_RAW
AmbientCapabilities=CAP_NET_ADMIN CAP_NET_BIND_SERVICE CAP_NET_RAW

[Install]
WantedBy=multi-user.target
EOF

sudo systemctl daemon-reload
sudo systemctl enable --now stannum-api
sudo journalctl -u stannum-api -n 50 --no-pager
```

On first boot with an empty SQLite database, `stannum-api` generates a random 16-character bootstrap password for `admin` and prints it **once** in the journal along with the certificate `SPKI_SHA256`. Launch the client, enter `<JUMP_HOST_IP>:4433`, confirm the certificate in the **Certificate Verification** dialog, and sign in.

*(Windows Server users can extract `Stannum.SSLVPN_<TAG>_server_windows_x86-64.zip`, open ports `4433/TCP+UDP`, enable `IPEnableRouter = 1`, and run `stannum-api.exe --config server.toml` as Administrator.)*

---

## Features

| Category | Capability | Details |
| --- | --- | --- |
| **Tunnel & Transport** | Dual Engine (`STP` / `WG`) | Switch between custom low-overhead `STP` and WireGuard + obfuscation (`WG`) while disconnected |
| **Tunnel & Transport** | QUIC/H3 + TLS-TCP/H2 Fallback | Primary UDP 4433 QUIC transport with automatic TCP 4433 TLS 1.3 fallback when UDP is blocked |
| **Tunnel & Transport** | Routing & DNS Push | Global Proxy or per-app Split Rules, server-pushed DNS with live admin hot-reload |
| **Security & Anti-MITM** | E2EE API Envelopes | X25519 + ChaCha20-Poly1305 request/response encryption bound to TLS 1.3 channel binding HMAC |
| **Security & Anti-MITM** | TOFU Encrypted Cert Store | First-use verification modal; pins chains with DPAPI + AEAD under `certs/` (blocks swaps & tampering) |
| **Security & Anti-MITM** | Anti-Replay & Anti-DPI | Timestamp skew checks, sharded nonce cache, `h3`/`h2` ALPN disguise, random small-packet padding |
| **Access Control & RBAC** | Deterministic User/License Model | Registration requires an activation code; licenses add duration/traffic (supports `9999y` / `9999 TB`) |
| **Access Control & RBAC** | Role Limits & Device Binding | Super Admin (unlimited), Admin (5 dev / 100 MB/s), VIP (3 dev / 30 MB/s), User (1 dev / 10 MB/s), Banned (0); login binds device; per-user speed overrides, license revoke (negative allowed), and independent resets |
| **Observability & Audit** | Live System Probe & Charts | Real-time host CPU/RAM, uptime, throughput, cumulative traffic, and `1m`–`1y` traffic trend charts |
| **Observability & Audit** | Task Manager Behavior Audit | Per-5-tuple telemetry (`app_name`, `PID`, protocol, src/dst IP:port, up/down bytes, CPU%, RAM MB) with 30-day retention, sortable grid, and heat-shaded cells |
| **Cross-Platform & Ops** | Portable & Auto-Updating | Runtime `data/`, `logs/`, `langs/`, `certs/` stored beside app; 4-language i18n (`zh-CN`, `zh-TW`, `en-US`, `ja-JP`); GitHub Releases + server fallback updater; crash/force-kill watchdog rollback |

---

## FAQ

<details>
<summary><b>Why does the client prompt "Certificate Verification" on first login?</b></summary>
<p>Self-hosted jump hosts normally generate a private Root CA certificate on first boot. Rather than disabling TLS verification, Stannum fetches the server certificate chain over TLS 1.3 on first use, shows its details and SPKI SHA-256 for you to confirm, encrypts it with DPAPI + AEAD inside <code>certs/</code>, and hard-blocks any future certificate change.</p>
</details>

<details>
<summary><b>What if my intranet firewall blocks UDP 4433?</b></summary>
<p>Stannum automatically falls back to TLS 1.3 over TCP 4433 (<code>h2</code> ALPN) after QUIC/UDP times out, so both <code>STP</code> and <code>WG</code> engines remain usable in TCP-only environments.</p>
</details>

<details>
<summary><b>Why do I see a forced update prompt after upgrading the server?</b></summary>
<p><code>stannum-protocol</code> enforces strict version matching with no legacy fallback branches. When <code>PROTOCOL_VERSION</code> or <code>min_client_version</code> advances, clients must upgrade to the matching release tag to avoid protocol mismatches.</p>
</details>

<details>
<summary><b>Can clients download updates if they cannot reach GitHub?</b></summary>
<p>Yes. Place the release installer and <code>latest-win-amd64.json</code> inside <code>client_packages_dir</code> (default <code>/var/lib/stannum/client-packages/</code>). If GitHub does not start downloading within 10 seconds, clients automatically fall back to the jump host's <code>/api/update/download</code> endpoint.</p>
</details>

<details>
<summary><b>What happens if the client is force-killed from Task Manager while connected?</b></summary>
<p>Before installing routes or DNS overrides, Stannum writes an active recovery record and spawns a watchdog process on Windows. If the main client exits unexpectedly or is terminated forcefully, routes and DNS are rolled back automatically to restore clean intranet isolation.</p>
</details>

<details>
<summary><b>Where are client logs, settings, languages, and certificates stored?</b></summary>
<p>All runtime files are kept portably alongside the executable under <code>data/</code>, <code>logs/</code>, <code>langs/</code>, and <code>certs/</code>.</p>
</details>

---

## License

This project is licensed under the [MIT License](LICENSE).
