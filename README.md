# Stannum SSLVPN

基于 **Rust（逻辑后端）+ Tauri 2（原生壳与 NSIS 安装包）+ Vite + Vue 3 + Naive UI + TypeScript（前端）** 的 Windows SSLVPN 桌面客户端。

> 界面严格对齐 Figma `sH4iautMNiToyfwOKJ4cQ2`（`Page 1`），使用 Naive UI 组件化构建并定制与原稿一致的 `themeOverrides`；登录页状态条初始化隐藏，仅在用户点击登录或触发校验/跳转提示时动画出现。

## 项目结构

```text
Stannum-SSLVPN/
├─ README.md
├─ .gitignore                              # 已忽略 scripts/、node_modules/、dist/、target/ 等
├─ LICENSE                                 # MIT License
├─ scripts/                                # 本地构建脚本（不上传 GitHub）
│  ├─ build-tauri.ps1                      # 一键构建 NSIS 安装包脚本
│  ├─ gen-build-info.mjs                   # 生成构建版本与哈希
│  └─ gen-latest-json.mjs                  # 生成自动更新清单 latest.json
└─ src/
   ├─ client/
   │  ├─ tauri-desktop-src/
   │  │  ├─ vite-src/                      # Vite + Vue 3 + Naive UI + TypeScript 前端工程
   │  │  │  ├─ package.json
   │  │  │  ├─ vite.config.ts
   │  │  │  ├─ tsconfig.json
   │  │  │  ├─ index.html
   │  │  │  └─ src/
   │  │  │     ├─ theme.ts                 # Naive UI themeOverrides（对齐 Figma 色板与圆角）
   │  │  │     ├─ styles/tokens.css        # Figma 布局变量与全局样式
   │  │  │     ├─ assets/figma/            # 原版头像与 SVG 图标
   │  │  │     ├─ components/              # UI 组件
   │  │  │     ├─ views/                   # LoginView / ConnectionView / ProfileView / AboutView / SettingsView 等
   │  │  │     ├─ generated/buildInfo.ts   # 构建信息
   │  │  │     ├─ api.ts                   # Tauri invoke/event 封装（浏览器模式下自动回退 mock）
   │  │  │     ├─ types.ts                 # 与 Rust serde 对齐的 TS 类型
   │  │  │     ├─ App.vue                  # NConfigProvider + NMessageProvider
   │  │  │     └─ AppShell.vue             # 主窗口外壳与状态调度
   │  │  └─ desktop-src/                   # Tauri 2 桌面壳与 NSIS 安装包配置
   │  │     ├─ src/
   │  │     │  ├─ commands.rs              # Tauri command
   │  │     │  ├─ autostart.rs             # Windows 提权开机自启（schtasks）
   │  │     │  ├─ updater.rs               # 自动更新封装
   │  │     │  └─ lib.rs                   # 单实例、系统托盘、关窗隐藏托盘、每秒遥测推送
   │  │     ├─ icons/source.svg            # 统一 #0B57D0 品牌图标源（用于生成 ICO/PNG/ICNS）
   │  │     ├─ windows-app-manifest.xml    # requireAdministrator UAC 清单
   │  │     ├─ capabilities/default.json
   │  │     ├─ Cargo.toml
   │  │     └─ tauri.conf.json             # Vite + NSIS 原生安装包配置
   │  └─ rust-src/                         # 纯 Rust 逻辑核心（无 UAC 清单，可直接 cargo test）
   │     ├─ Cargo.toml
   │     └─ src/
   │        ├─ build_info.rs               # 构建信息
   │        ├─ models.rs                   # 数据模型（camelCase serde）
   │        └─ state.rs                    # 核心状态机、参数校验、日志脱敏、配置持久化与单元测试
   └─ server/                              # 服务端源码预留目录
```

## 常用命令

```powershell
# 安装前端与 Tauri CLI 依赖
npm --prefix .\src\client\tauri-desktop-src\vite-src install

# 仅浏览器调试前端（自动使用 mock 数据）
npm --prefix .\src\client\tauri-desktop-src\vite-src run dev

# 启动桌面应用开发模式（需要 UAC 提权）
npm --prefix .\src\client\tauri-desktop-src\vite-src run tauri:dev

# 运行纯 Rust 逻辑核心单元测试（无需管理员权限）
cargo test --manifest-path .\src\client\rust-src\Cargo.toml

# 构建前端 + 桌面安装包（本地存在 scripts/ 时）
.\scripts\build-tauri.ps1
# 或直接通过 npm 调用 Tauri 构建
npm --prefix .\src\client\tauri-desktop-src\vite-src run tauri:build
```

## 安装包产物

构建完成后会在 `src\client\tauri-desktop-src\desktop-src\target\release\bundle\nsis\` 生成原生 Windows NSIS 安装包（`Stannum SSLVPN_1.0.0_x64-setup.exe`）。

- `installMode`: `perMachine`（默认安装到 `C:\Program Files\Stannum SSLVPN\`）
- `webviewInstallMode`: `downloadBootstrapper`（Windows 11 和绝大多数 Windows 10 已内置 WebView2）
- 窗口行为：关闭按钮可在「设置 → 关闭窗口时」切换“隐藏到托盘 / 直接退出”，托盘右键提供「打开主窗口」「断开连接」「退出程序」。
- 权限说明：应用清单声明 `requireAdministrator`（用于后续 Wintun / 路由表 / NRPT 接管），构建过程本身不需要管理员权限。

## 后续接入真实 SSLVPN 后端

在 `src/client/rust-src/src/state.rs` 中替换以下逻辑即可：

- `CoreState::login`：对接实际认证网关、MFA/OTP、凭据安全存储（如 Windows Credential Manager）
- `CoreState::connect` / `disconnect` / `switch_gateway`：对接 Wintun/TUN 隧道、路由表与 Split DNS（NRPT）
- `CoreState::tick`：读取真实网卡/隧道收发字节数与延迟
- `CoreState::change_password` / `unbind_device` / `check_update`：对接服务端 HTTPS API
