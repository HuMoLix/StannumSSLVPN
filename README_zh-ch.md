<div align="center">

<img src="src/client/tauri-desktop-src/desktop-src/icons/128x128.png" alt="Stannum SSLVPN" width="96" />

# Stannum SSLVPN

---

**基于 TLS 1.3 的跨平台内网穿透与加密隧道管理工具 — 专为受限封闭内网通过跳板机安全出网而设计。**

[![Version](https://img.shields.io/github/v/release/HuMoLix/StannumSSLVPN?color=blue&label=version)](https://github.com/HuMoLix/StannumSSLVPN/releases)
[![Platform](https://img.shields.io/badge/platform-Windows%20%7C%20Linux%20%7C%20macOS%20%7C%20Android-lightgrey.svg)](https://github.com/HuMoLix/StannumSSLVPN/releases)
[![Built With](https://img.shields.io/badge/built%20with-Rust%20%7C%20Tauri%202%20%7C%20Vue%203-orange.svg)](https://tauri.app/)
[![License](https://img.shields.io/github/license/HuMoLix/StannumSSLVPN)](LICENSE)

[English](README.md) | 简体中文 | [更新日志](CHANGELOG.md)

**[关于项目](#关于项目) · [为什么选择 Stannum？](#为什么选择-stannum) · [界面截图](#界面截图) · [下载与安装](#下载与安装) · [快速开始](#快速开始) · [核心特性](#核心特性) · [常见问题](#常见问题) · [许可证](#许可证)**

</div>

---

## 关于项目

**Stannum SSLVPN** 是一套可私有化自托管的跨平台内网穿透与加密隧道管理套件，采用 **Rust**、**Tauri 2**、**Vue 3** 与 **Kotlin（Jetpack Compose + UniFFI）** 构建。

项目由以下三个紧密协同的组件构成：
- **一体化网关服务端（`stannum-api` + `stannum-worker`）**：将 HTTPS REST 管理接口、SQLite 状态数据库、QUIC/H3 与 TLS 1.3 TCP/H2 隧道数据面、启动环境自检、实时系统探针与 RBAC 权限管理集成在单个二进制中。
- **桌面端客户端（Windows / Linux / macOS）**：基于 Tauri 2 + Vue 3，Windows MSVC 版内嵌 `wintun.dll`，支持双引擎切换、动态托盘状态图标、四语言界面，以及内置任务管理器风格行为审计的管理面板。
- **Android 客户端（`src/client/android-src/`）**：通过 UniFFI 复用 `stannum-core` 核心逻辑，结合 Android `VpnService` 实现加密隧道接入。

---

## 为什么选择 Stannum？

在严格隔离的封闭内网或实验环境中，内网主机通常位于无默认网关、无 DNS、无法直接访问外网的独立网段；但网内往往存在一台**可同时连通内网与外网的双网卡跳板机**。

传统明文特征明显的隧道协议（如裸 UDP WireGuard、OpenVPN 或 IPsec）容易被策略防火墙识别或直接丢弃。**Stannum SSLVPN** 利用这台跳板机，将受限内网主机的流量**全程封装在标准 TLS 1.3 信道中**转发至外网：

```mermaid
flowchart LR
  subgraph LAN["封闭内网（无默认网关/无外网）"]
    C["内网客户端<br/>TUN/Wintun 10.10.0.2"]
  end
  subgraph GW["双网卡跳板机"]
    S["stannum-api (0.0.0.0:4433)<br/>stannum0 10.10.0.1/16"]
    NAT["ip_forward = 1<br/>NAT MASQUERADE"]
    S --> NAT
  end
  subgraph WAN["外部网络"]
    I["互联网 / 目标服务"]
  end
  C -- "TLS 1.3 (QUIC h3 / TCP h2)<br/>STP 或 WG + 混淆" --> S
  NAT -- "外网出口网卡 (ens192)" --> I
```

### 核心技术逻辑

1. **标准 TLS 1.3 传输与 ALPN 伪装**：
   - 优先使用 **UDP 4433 QUIC** 传输并伪装 ALPN 为 `h3`；
   - 当网络环境屏蔽 UDP 时，自动回落至 **TCP 4433 TLS 1.3**（ALPN `h2`）并复用 HTTP/2 连接前言；
   - 控制帧与小包使用随机字节分桶填充，大包（`>= 512 B`）直通传输，兼顾抗检测与高吞吐。
2. **双轨隧道引擎（`STP` / `WG`）**：
   - **`STP`**：自研精简二进制帧协议（`postcard`），零拷贝批量收发，并内建进程级行为遥测上报（`PROTOCOL_VERSION = 5`）；
   - **`WG`**：在混淆 TLS 1.3 信道内承载 WireGuard Noise 协议（`boringtun`），未连接状态下可随时切换。
3. **全链路端到端加密与防中间人（Anti-MITM）**：
   - 全部 `/api/v1/*` 接口采用 **X25519 + ChaCha20-Poly1305** E2EE 信封加密，并绑定 **RFC 5705/9266 TLS 通道导出密钥** HMAC 校验、时间戳防重放与分片 Nonce 缓存。
   - 首次连接私有 CA 服务端时采用 **TOFU 证书验证**：弹窗展示证书主题、签发机构、有效期、SAN 与 SPKI SHA-256 指纹；用户确认后使用 **DPAPI + AEAD** 加密写入 `certs/`，后续证书一旦被篡改或替换立即硬拦截。
4. **故障安全回滚（Fail-Closed）**：
   - 修改系统路由与 DNS 前持久化恢复快照，Windows 下配套独立 watchdog 进程；即便客户端遭遇任务管理器强杀（`Stop-Process -Force`）、异常崩溃或关机，也会自动回滚路由与 DNS，恢复内网隔离状态。

---

## 界面截图

> 以下截图采集自英文桌面客户端界面（`v202701021952a`）。

<table>
  <tr>
    <td align="center" width="50%">
      <img src="docs/screenshots/login-en.png" alt="登录界面" width="100%" /><br />
      <sub><b>登录界面</b> — 历史服务器下拉、协议勾选与分阶段服务器校验</sub>
    </td>
    <td align="center" width="50%">
      <img src="docs/screenshots/connection-en.png" alt="连接信息" width="100%" /><br />
      <sub><b>连接信息</b> — 实时延迟/丢包、隧道引擎、虚拟 IP 与上下行速率遥测</sub>
    </td>
  </tr>
  <tr>
    <td align="center" width="50%">
      <img src="docs/screenshots/settings-en.png" alt="设置" width="100%" /><br />
      <sub><b>设置面板</b> — STP / WG 双引擎切换、路由模式、MTU 与证书验证</sub>
    </td>
    <td align="center" width="50%">
      <img src="docs/screenshots/admin-system-en.png" alt="管理面板 系统信息" width="100%" /><br />
      <sub><b>管理面板 · 系统信息</b> — 宿主机实时探针、DNS 管理、流量趋势图（1m–1y）与客户端流量占比</sub>
    </td>
  </tr>
  <tr>
    <td align="center" colspan="2">
      <img src="docs/screenshots/admin-behavior-en.png" alt="管理面板 行为审计" width="90%" /><br />
      <sub><b>管理面板 · 行为审计</b> — Windows 任务管理器风格视图，展示应用/PID、源与目标地址及热力底色的流量/CPU/内存列</sub>
    </td>
  </tr>
</table>

---

## 下载与安装

所有已签名客户端安装包与预编译服务端归档均发布在 [**GitHub Releases**](https://github.com/HuMoLix/StannumSSLVPN/releases/latest)。

### 系统要求

| 角色 | 支持系统 / 架构 | 关键环境要求 |
| --- | --- | --- |
| **服务端** | Linux（`x86_64`、`aarch64`）— Ubuntu 18.04–26.04、Debian、CentOS/Rocky/Alma<br/>Windows Server / 10 / 11（`x86_64`） | `/dev/net/tun`（Linux）或内嵌 Wintun（Windows MSVC）、`CAP_NET_ADMIN` / 管理员权限、`net.ipv4.ip_forward = 1`、NAT（`iptables`/`firewalld`），放行 **`4433/TCP` + `4433/UDP`** |
| **桌面客户端** | Windows 10/11（`x86_64`）<br/>Linux（`x86_64`）<br/>macOS（`arm64` & `x86_64`） | 需管理员 / root 权限创建虚拟网卡与管理路由；Windows 安装器自动引导 WebView2 |
| **Android 客户端** | Android 8.0+（`arm64-v8a`、`armeabi-v7a`、`x86_64`、`universal`） | `VpnService` 权限；GitHub Releases 提供预编译 APK（也可使用 JDK 17 + Android SDK/NDK + `cargo-ndk` + Gradle 8.11.1 从 `src/client/android-src/` 本地构建） |

### 客户端安装与更新方式

- **Windows（`x86-64`）**：
  - 下载 `Stannum.SSLVPN_<TAG>_client_windows_x86-64.exe` 并运行安装（MSVC 版内嵌 `wintun.dll`，自动在安装目录下创建并授权 `data/`、`logs/`、`langs/`、`certs/`）。
  - **更新**：内置更新器优先请求服务端 `/api/update/version`；需要升级/回退时优先从 GitHub 下载，若 10 秒超时则自动切换至服务端 `/api/update/download` 回落下载。
- **Linux（`x86-64`）**：
  - 下载并安装 `Stannum.SSLVPN_<TAG>_client_linux_x86-64.deb`（`sudo dpkg -i Stannum.SSLVPN_<TAG>_client_linux_x86-64.deb`），或赋予 `Stannum.SSLVPN_<TAG>_client_linux_x86-64.AppImage` 可执行权限后运行。
  - **更新**：下载与服务端 `required_client_version` 对应的新版本 `.deb` / `.AppImage` 覆盖安装。
- **macOS（`arm-64` Apple Silicon / `x86-64` Intel）**：
  - 下载 `Stannum.SSLVPN_<TAG>_client_macos_arm-64.dmg`（或 `x86-64.dmg`），将 **Stannum SSLVPN** 拖入 `/Applications`。
  - **更新**：安装与服务端版本匹配的 `.dmg`，或通过签名 `.app.tar.gz` 更新包升级。
- **Android**：
  - 从 GitHub Releases 下载对应架构的预编译 APK（可选配合 `.sha256` 校验）：
    - `Stannum.SSLVPN_<TAG>_client_android_arm-64.apk`（绝大多数现代手机推荐）
    - `Stannum.SSLVPN_<TAG>_client_android_arm-32.apk`（32 位 ARM 设备）
    - `Stannum.SSLVPN_<TAG>_client_android_x86-64.apk`（模拟器 / x86_64 平板）
    - `Stannum.SSLVPN_<TAG>_client_android_universal.apk`（通用安装包）
  - 也可在安装 JDK 17、Android SDK/NDK、Rust Android target、`cargo-ndk` 与 Gradle 8.11.1 后，通过 Android Studio 打开 `src/client/android-src/` 或执行 `scripts/build-android.ps1` 本地构建。

---

## 快速开始

GitHub Actions 会为每个标签直接发布预编译服务端归档（`linux_x86-64`、`linux_arm-64`、`windows_x86-64`），**目标服务器无需安装 Rust 编译环境**。

### 1. 下载并校验服务端预编译包（Linux）

```bash
VERSION_TAG="<RELEASE_TAG>"   # 例如 v202701021952a
ARCH="x86-64"                 # 或 arm-64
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

### 2. 开启 IPv4 转发与 NAT（跳板机出网）

将 `<WAN_IF>` 替换为具备外网出口的网卡名（如 `ens192` 或 `eth0`）：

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

*（CentOS/Rocky/AlmaLinux 请使用 `firewall-cmd --permanent --add-port=4433/{tcp,udp} --add-masquerade` 并重载。）*

### 3. 编写 `/etc/stannum/server.toml`

```bash
JWT_SECRET=$(openssl rand -hex 32)
PUBLIC_IP="<跳板机内网或公网IP/域名>"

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

### 4. 执行启动前自检并启动服务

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

空库首次启动时，`stannum-api` 会为 `admin` 生成随机 16 位初始密码并**仅打印一次**到系统日志（同时输出证书 `SPKI_SHA256`）。打开客户端输入 `<跳板机IP>:4433`，在“证书验证”弹窗确认信任后即可登录连接。

*（Windows 服务端请解压 `Stannum.SSLVPN_<TAG>_server_windows_x86-64.zip`，放行 `4433/TCP+UDP`，开启 `IPEnableRouter = 1` 并以管理员权限运行 `stannum-api.exe --config server.toml`。）*

---

## 核心特性

| 分类 | 功能特性 | 说明 |
| --- | --- | --- |
| **隧道与传输** | 双轨引擎（`STP` / `WG`） | 未连接状态下自由切换自研低开销 `STP` 与 WireGuard + 混淆（`WG`）引擎 |
| **隧道与传输** | QUIC/H3 + TLS-TCP/H2 回落 | 优先 UDP 4433 QUIC，UDP 被封禁时自动回落 TCP 4433 TLS 1.3 |
| **隧道与传输** | 路由模式与 DNS 下发 | 支持全局代理与按程序分流规则；管理员可热更新服务端下发的 DNS 列表 |
| **安全与防劫持** | E2EE API 信封加密 | X25519 + ChaCha20-Poly1305 请求/响应加密，绑定 TLS 1.3 通道导出密钥 HMAC |
| **安全与防劫持** | TOFU 加密证书钉扎 | 首次连接弹窗核验证书，DPAPI + AEAD 加密保存至 `certs/`，变更或篡改硬拦截 |
| **安全与防劫持** | 防重放与抗 DPI | 时间戳偏移校验、分片 Nonce 缓存、`h3`/`h2` ALPN 伪装、随机小包填充与大流直通 |
| **权限与管理** | 激活码与确定性账户模型 | 注册必须使用激活码；激活码仅追加时长/流量（支持 `9999 年` / `9999 TB`） |
| **权限与管理** | 角色配额与设备绑定 | 超级管理员（无限）、管理员（5 设备 / 100 MB/s）、VIP（3 设备 / 30 MB/s）、普通用户（1 设备 / 10 MB/s）、封禁（0）；登录即绑定，支持单独限速覆盖、撤回激活码（允许负天数）及独立重置 |
| **可观测与审计** | 实时系统探针与趋势图 | 真实采集主机 CPU/内存、运行时长、吞吐量与 `1m`–`1y` 流量趋势及客户端占比 |
| **可观测与审计** | 任务管理器风格行为审计 | 上报并存储五元组（应用/PID、协议、源/目标 IP:端口、双向字节、CPU%、内存 MB），支持 30 天保留、排序筛选与热力底色展示 |
| **跨端与运维** | 便携存储与自动更新 | `data/`、`logs/`、`langs/`、`certs/` 位于程序同级目录；四语言 i18n；GitHub 优先 + 服务端回落更新；强杀 watchdog 自动回滚 |

---

## 常见问题

<details>
<summary><b>为什么首次登录会弹出“证书验证”对话框？</b></summary>
<p>私有部署的跳板机通常会在首次启动时生成私有根 CA 证书。Stannum 不采用关闭校验的做法，而是通过 TLS 1.3 拉取证书链并展示主题、签发机构与 SPKI SHA-256 指纹供确认，信任后使用 DPAPI + AEAD 加密存入 <code>certs/</code>，后续任何证书变更都会被硬拦截。</p>
</details>

<details>
<summary><b>内网防火墙屏蔽了 UDP 4433 怎么办？</b></summary>
<p>QUIC/UDP 超时后客户端会自动回落至 TCP 4433 TLS 1.3（<code>h2</code> ALPN），<code>STP</code> 和 <code>WG</code> 引擎均可正常使用。</p>
</details>

<details>
<summary><b>升级服务端后为什么提示客户端强制更新？</b></summary>
<p><code>stannum-protocol</code> 严格保持版本对齐，不保留旧协议兜底兼容分支。当 <code>PROTOCOL_VERSION</code> 或 <code>min_client_version</code> 递增时，客户端需升级至同一发布标签。</p>
</details>

<details>
<summary><b>内网客户端无法直连 GitHub 时如何自动更新？</b></summary>
<p>将对应版本的客户端安装包与 <code>latest-win-amd64.json</code> 放入服务端 <code>client_packages_dir</code>（默认 <code>/var/lib/stannum/client-packages/</code>）。若 GitHub 下载在 10 秒内未开始，客户端会自动切换至服务端 <code>/api/update/download</code> 接口下载。</p>
</details>

<details>
<summary><b>连接状态下在任务管理器强杀客户端会导致断网或路由残留吗？</b></summary>
<p>不会。应用路由与 DNS 变更前客户端会落盘恢复状态并拉起 Windows watchdog 进程；主进程异常退出或被强杀时，watchdog 会自动回滚路由与 DNS，恢复原始内网隔离。</p>
</details>

<details>
<summary><b>客户端的日志、配置、语言文件和证书保存在哪里？</b></summary>
<p>全部运行数据统一便携地保存在程序安装目录下的 <code>data/</code>、<code>logs/</code>、<code>langs/</code> 与 <code>certs/</code> 子目录中。</p>
</details>

---

## 许可证

本项目基于 [MIT 许可证](LICENSE) 开源。
