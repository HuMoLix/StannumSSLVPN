# Stannum SSLVPN Server

采用六角架构分层的 Rust 服务端工作区，**所有对外 HTTP/HTTPS API 统一收敛在 `crates/stannum-api`**，并与 `crates/stannum-tunnel` 的 STP-1 隧道数据面通过 **TLS 1.3 ALPN** 复用同一端口（`h2` / `http/1.1` ↔ `h3` QUIC，已移除旧 `stannum-stp1` 兼容分支）。所有 `/api/v1/*` 请求均强制校验 `x-stannum-timestamp` 时间戳新鲜度，`/api/hi` 要求携带 `x-stannum-fp`、`x-stannum-client-version`、`x-stannum-protocol-version`、`x-stannum-timestamp` 并统一裁决 `forceUpdate` 与 `clockSkewSecs`。

## 目录结构

```text
src/server/
├── Cargo.toml                 # 6-crate 工作区
├── config/                    # default.toml / development.toml / production.toml
├── docs/openapi.json          # OpenAPI 3.1 文档（实时版本见 GET /openapi.json）
├── tests/                     # 跨 crate 集成测试（auth_flow / license_and_device / rbac_permissions / session_lifecycle）
└── crates/
    ├── stannum-domain/        # 领域实体、RBAC 策略与错误模型
    ├── stannum-app/           # 用例服务与端口 traits（Auth/Profile/Device/License/Rbac/Gateway/Session/Audit/Release）
    ├── stannum-infra/         # 仓储适配器（内存/JSON 持久化）、HMAC 令牌、TOTP、限流、分层配置
    ├── stannum-tunnel/        # 纯 STP-1 数据面（QUIC UDP + TLS 1.3 TCP 回落、IPAM、防欺骗路由、令牌桶限速）
    ├── stannum-api/           # 全部对外 API（/api/hi、/healthz、/readyz、/openapi.json、/api/v1/*、/api/v1/admin/*）及统一网关入口
    └── stannum-worker/        # 后台维护任务（过期会话/令牌清理、配额巡检、网关健康刷新、审计归档）
```

## 快速启动

```powershell
# 启动统一网关（含全部 HTTPS API + QUIC/TLS 1.3 STP-1 隧道）
cargo run --manifest-path src/server/Cargo.toml --bin stannum-api -- --dev

# 仅执行启动预检（init -> platform_check -> env_check_init -> firewall_check / sysctl_check）
cargo run --manifest-path src/server/Cargo.toml --bin stannum-api -- --dev --check-only
cargo run --manifest-path src/server/Cargo.toml --bin stannum-api -- --dev --tun --check-only

# 严格预检模式启动（production.toml 默认开启 strict_init_check = true）
cargo run --manifest-path src/server/Cargo.toml --bin stannum-api -- --env production --strict-init

# 跳过预检（仅用于特殊调试/容器构建验证）
cargo run --manifest-path src/server/Cargo.toml --bin stannum-api -- --dev --skip-init-check

# 启动后台维护进程（可选）
cargo run --manifest-path src/server/Cargo.toml --bin stannum-worker

# 运行全部单元测试与集成测试
cargo test --manifest-path src/server/Cargo.toml
```

### 启动预检链路（`stannum-tunnel::init`）

启动时自动依次执行 `init() -> platform_check() -> env_check_init() -> firewall_check() & sysctl_check()`：
- **Linux**：识别 CentOS（7 / 8 / Stream 9 / 10 与 RHEL/Rocky/AlmaLinux）及 Ubuntu 18.04–26.04 等发行版，检查 `firewalld`、`iptables`（版本/后端/NAT MASQUERADE）、`nftables`、`ufw`、端口放行规则、`net.ipv4.ip_forward`、`rmem_max`/`wmem_max`、`rp_filter`、root/`CAP_NET_ADMIN` 权限与 `/dev/net/tun`。
- **Windows**：识别 Windows 10/11 与 Server 2019/2022/2025、管理员提权状态、内置 Wintun、Windows Defender Firewall（`MpsSvc` / 三类配置文件 / 入站 TCP·UDP 端口规则）、`IPEnableRouter`、`RemoteAccess`（RRAS）及 `WinNat`/`SharedAccess`（NAT/ICS）。
- **配置与环境变量**：`strict_init_check` / `skip_init_check`（对应 `STANNUM_STRICT_INIT` / `STANNUM_SKIP_INIT_CHECK`）；预检摘要会随 `GET /readyz` 的 `init` 字段返回。

默认开发环境监听：
- 统一 TLS 1.3 + QUIC 端口：`127.0.0.1:4433`（`GET https://127.0.0.1:4433/api/hi`、`POST /api/v1/auth/login`、STP-1 隧道）
- 本机明文 HTTP 调试端口：`http://127.0.0.1:18443`（仅 `development.toml` 开启）
- 默认账号：`HuMoLix`（超级管理员）/ `admin` / `vip` / `demo`（密码 `123456`），`zhangsan`（已封禁）
