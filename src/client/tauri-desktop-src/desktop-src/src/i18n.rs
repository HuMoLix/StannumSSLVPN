use stannum_core::models::normalize_language;
use stannum_core::state::AppState;
use tauri::{AppHandle, Manager};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AppLocale {
    ZhCn,
    ZhTw,
    EnUs,
    JaJp,
}

fn map_tag_to_locale(raw: &str) -> AppLocale {
    let tag = raw.trim().to_ascii_lowercase().replace('_', "-");
    if tag.starts_with("zh-tw")
        || tag.starts_with("zh-hk")
        || tag.starts_with("zh-mo")
        || tag.starts_with("zh-hant")
    {
        AppLocale::ZhTw
    } else if tag.starts_with("zh") {
        AppLocale::ZhCn
    } else if tag.starts_with("ja") {
        AppLocale::JaJp
    } else {
        AppLocale::EnUs
    }
}

pub fn detect_system_locale() -> AppLocale {
    #[cfg(target_os = "windows")]
    {
        const LOCALE_NAME_MAX_LENGTH: usize = 85;
        #[link(name = "kernel32")]
        extern "system" {
            fn GetUserDefaultLocaleName(lp_locale_name: *mut u16, cch_locale_name: i32) -> i32;
        }
        let mut buf = [0u16; LOCALE_NAME_MAX_LENGTH];
        // SAFETY: writable stack buffer of exact length passed to Win32 API.
        let len = unsafe { GetUserDefaultLocaleName(buf.as_mut_ptr(), buf.len() as i32) };
        if len > 1 {
            let tag = String::from_utf16_lossy(&buf[..(len as usize - 1)]);
            return map_tag_to_locale(&tag);
        }
    }
    #[cfg(not(target_os = "windows"))]
    {
        for key in ["LC_ALL", "LC_MESSAGES", "LANG"] {
            if let Ok(val) = std::env::var(key) {
                let clean = val.split('.').next().unwrap_or(&val);
                if !clean.is_empty() && !clean.eq_ignore_ascii_case("C") && !clean.eq_ignore_ascii_case("POSIX") {
                    return map_tag_to_locale(clean);
                }
            }
        }
    }
    AppLocale::EnUs
}

impl AppLocale {
    pub fn resolve(setting: &str) -> Self {
        match normalize_language(setting).as_str() {
            "zh-CN" => Self::ZhCn,
            "zh-TW" => Self::ZhTw,
            "en-US" => Self::EnUs,
            "ja-JP" => Self::JaJp,
            _ => detect_system_locale(),
        }
    }

    pub fn from_app(app: &AppHandle) -> Self {
        let lang = app
            .state::<AppState>()
            .inner
            .lock()
            .map(|c| c.settings.language.clone())
            .unwrap_or_else(|_| "system".to_string());
        Self::resolve(&lang)
    }

    // ===== Tray Menu =====
    pub fn tray_show(self) -> &'static str {
        match self {
            Self::ZhCn => "打开主窗口",
            Self::ZhTw => "開啟主視窗",
            Self::EnUs => "Open Window",
            Self::JaJp => "ウィンドウを開く",
        }
    }

    pub fn tray_connect(self) -> &'static str {
        match self {
            Self::ZhCn => "立即连接",
            Self::ZhTw => "立即連線",
            Self::EnUs => "Connect Now",
            Self::JaJp => "今すぐ接続",
        }
    }

    pub fn tray_connecting(self) -> &'static str {
        match self {
            Self::ZhCn => "正在连接...",
            Self::ZhTw => "正在連線...",
            Self::EnUs => "Connecting...",
            Self::JaJp => "接続中...",
        }
    }

    pub fn tray_disconnect(self) -> &'static str {
        match self {
            Self::ZhCn => "断开连接",
            Self::ZhTw => "中斷連線",
            Self::EnUs => "Disconnect",
            Self::JaJp => "切断",
        }
    }

    pub fn tray_tooltip(
        self,
        authenticated: bool,
        status: stannum_core::models::ConnectionStatus,
    ) -> &'static str {
        use stannum_core::models::ConnectionStatus;
        if authenticated && status == ConnectionStatus::Online {
            match self {
                Self::ZhCn => "Stannum SSLVPN · 已连接",
                Self::ZhTw => "Stannum SSLVPN · 已連線",
                Self::EnUs => "Stannum SSLVPN · Connected",
                Self::JaJp => "Stannum SSLVPN · 接続済み",
            }
        } else if authenticated && status == ConnectionStatus::Connecting {
            match self {
                Self::ZhCn => "Stannum SSLVPN · 连接中",
                Self::ZhTw => "Stannum SSLVPN · 連線中",
                Self::EnUs => "Stannum SSLVPN · Connecting",
                Self::JaJp => "Stannum SSLVPN · 接続中",
            }
        } else {
            "Stannum SSLVPN"
        }
    }

    pub fn tray_quit(self) -> &'static str {
        match self {
            Self::ZhCn => "退出程序",
            Self::ZhTw => "結束程式",
            Self::EnUs => "Quit",
            Self::JaJp => "終了",
        }
    }

    // ===== Child Window Titles =====
    pub fn win_title_split_rules(self) -> &'static str {
        match self {
            Self::ZhCn => "规则代理",
            Self::ZhTw => "規則代理",
            Self::EnUs => "Split Rules",
            Self::JaJp => "分割ルール",
        }
    }

    pub fn win_title_admin(self) -> &'static str {
        match self {
            Self::ZhCn => "管理面板",
            Self::ZhTw => "管理面板",
            Self::EnUs => "Admin Console",
            Self::JaJp => "管理パネル",
        }
    }

    // ===== Native File Pickers =====
    pub fn avatar_dialog_filter(self) -> &'static str {
        match self {
            Self::ZhCn => "图片文件 (*.png;*.jpg;*.jpeg;*.webp;*.bmp)\0*.png;*.jpg;*.jpeg;*.webp;*.bmp\0所有文件 (*.*)\0*.*\0\0",
            Self::ZhTw => "圖片檔案 (*.png;*.jpg;*.jpeg;*.webp;*.bmp)\0*.png;*.jpg;*.jpeg;*.webp;*.bmp\0所有檔案 (*.*)\0*.*\0\0",
            Self::EnUs => "Image Files (*.png;*.jpg;*.jpeg;*.webp;*.bmp)\0*.png;*.jpg;*.jpeg;*.webp;*.bmp\0All Files (*.*)\0*.*\0\0",
            Self::JaJp => "画像ファイル (*.png;*.jpg;*.jpeg;*.webp;*.bmp)\0*.png;*.jpg;*.jpeg;*.webp;*.bmp\0すべてのファイル (*.*)\0*.*\0\0",
        }
    }

    pub fn avatar_dialog_title(self) -> &'static str {
        match self {
            Self::ZhCn => "选择头像图片\0",
            Self::ZhTw => "選擇頭像圖片\0",
            Self::EnUs => "Choose Avatar Image\0",
            Self::JaJp => "アバター画像を選択\0",
        }
    }

    pub fn exe_dialog_filter(self) -> &'static str {
        match self {
            Self::ZhCn => "应用程序 (*.exe)\0*.exe\0所有文件 (*.*)\0*.*\0\0",
            Self::ZhTw => "應用程式 (*.exe)\0*.exe\0所有檔案 (*.*)\0*.*\0\0",
            Self::EnUs => "Applications (*.exe)\0*.exe\0All Files (*.*)\0*.*\0\0",
            Self::JaJp => "アプリケーション (*.exe)\0*.exe\0すべてのファイル (*.*)\0*.*\0\0",
        }
    }

    pub fn exe_dialog_title(self) -> &'static str {
        match self {
            Self::ZhCn => "选择应用程序\0",
            Self::ZhTw => "選擇應用程式\0",
            Self::EnUs => "Choose Application\0",
            Self::JaJp => "アプリケーションを選択\0",
        }
    }

    pub fn err_unsupported_image(self) -> &'static str {
        match self {
            Self::ZhCn => "请选择 PNG、JPG、WEBP 或 BMP 格式的图片",
            Self::ZhTw => "請選擇 PNG、JPG、WEBP 或 BMP 格式的圖片",
            Self::EnUs => "Please select a PNG, JPG, WEBP, or BMP image",
            Self::JaJp => "PNG・JPG・WEBP・BMP 形式の画像を選択してください",
        }
    }

    pub fn err_avatar_too_large(self) -> &'static str {
        match self {
            Self::ZhCn => "头像图片不能超过 5 MB",
            Self::ZhTw => "頭像圖片不能超過 5 MB",
            Self::EnUs => "Avatar image must not exceed 5 MB",
            Self::JaJp => "アバター画像は 5 MB 以下にしてください",
        }
    }

    pub fn err_avatar_empty(self) -> &'static str {
        match self {
            Self::ZhCn => "所选图片文件为空",
            Self::ZhTw => "所選圖片檔案為空",
            Self::EnUs => "Selected image file is empty",
            Self::JaJp => "選択された画像ファイルが空です",
        }
    }

    pub fn err_file_dialog_unsupported(self) -> &'static str {
        match self {
            Self::ZhCn => "当前平台暂不支持系统文件对话框",
            Self::ZhTw => "目前平台暫不支援系統檔案對話方塊",
            Self::EnUs => "Native file dialog is not supported on this platform",
            Self::JaJp => "このプラットフォームではファイルダイアログは非対応です",
        }
    }

    pub fn err_avatar_read_meta(self, err: &dyn std::fmt::Display) -> String {
        match self {
            Self::ZhCn => format!("读取图片信息失败：{err}"),
            Self::ZhTw => format!("讀取圖片資訊失敗：{err}"),
            Self::EnUs => format!("Failed to read image metadata: {err}"),
            Self::JaJp => format!("画像情報の読み取りに失敗しました：{err}"),
        }
    }

    pub fn err_avatar_read(self, err: &dyn std::fmt::Display) -> String {
        match self {
            Self::ZhCn => format!("读取图片失败：{err}"),
            Self::ZhTw => format!("讀取圖片失敗：{err}"),
            Self::EnUs => format!("Failed to read image: {err}"),
            Self::JaJp => format!("画像の読み込みに失敗しました：{err}"),
        }
    }

    pub fn err_avatar_save(self, err: &dyn std::fmt::Display) -> String {
        match self {
            Self::ZhCn => format!("保存头像失败：{err}"),
            Self::ZhTw => format!("儲存頭像失敗：{err}"),
            Self::EnUs => format!("Failed to save avatar: {err}"),
            Self::JaJp => format!("アバターの保存に失敗しました：{err}"),
        }
    }

    // ===== Login 3-Stage Labels =====
    pub fn login_stage_checking_server(self) -> &'static str {
        match self {
            Self::ZhCn => "正在校验服务器信息",
            Self::ZhTw => "正在校驗伺服器資訊",
            Self::EnUs => "Verifying server info",
            Self::JaJp => "サーバー情報を確認中",
        }
    }

    pub fn login_stage_checking_credentials(self) -> &'static str {
        match self {
            Self::ZhCn => "校验账户与密码",
            Self::ZhTw => "校驗帳號與密碼",
            Self::EnUs => "Verifying credentials",
            Self::JaJp => "アカウントとパスワードを確認中",
        }
    }

    pub fn login_stage_signing_in(self) -> &'static str {
        match self {
            Self::ZhCn => "正在登录服务器",
            Self::ZhTw => "正在登入伺服器",
            Self::EnUs => "Signing in to server",
            Self::JaJp => "サーバーにログイン中",
        }
    }

    // ===== Connect 5-Stage Labels =====
    pub fn connect_stage_checking_adapter(self) -> &'static str {
        match self {
            Self::ZhCn => "正在检查虚拟网卡",
            Self::ZhTw => "正在檢查虛擬網卡",
            Self::EnUs => "Checking virtual adapter",
            Self::JaJp => "仮想アダプターを確認中",
        }
    }

    pub fn connect_stage_fetching_config(self) -> &'static str {
        match self {
            Self::ZhCn => "正在获取配置",
            Self::ZhTw => "正在取得設定",
            Self::EnUs => "Fetching configuration",
            Self::JaJp => "設定を取得中",
        }
    }

    pub fn connect_stage_building_tunnel(self) -> &'static str {
        match self {
            Self::ZhCn => "正在建立隧道",
            Self::ZhTw => "正在建立通道",
            Self::EnUs => "Establishing tunnel",
            Self::JaJp => "トンネルを確立中",
        }
    }

    pub fn connect_stage_configuring_adapter(self) -> &'static str {
        match self {
            Self::ZhCn => "正在配置网卡",
            Self::ZhTw => "正在設定網卡",
            Self::EnUs => "Configuring adapter",
            Self::JaJp => "ネットワーク設定を適用中",
        }
    }

    pub fn connect_stage_connected(self) -> &'static str {
        match self {
            Self::ZhCn => "成功连接",
            Self::ZhTw => "連線成功",
            Self::EnUs => "Connected successfully",
            Self::JaJp => "接続に成功しました",
        }
    }

    // ===== Auth / Command Errors =====
    pub fn err_state_lock(self) -> &'static str {
        match self {
            Self::ZhCn => "后端状态锁不可用",
            Self::ZhTw => "後端狀態鎖不可用",
            Self::EnUs => "Backend state lock unavailable",
            Self::JaJp => "バックエンド状態ロックが利用できません",
        }
    }

    pub fn err_not_connected(self) -> &'static str {
        match self {
            Self::ZhCn => "尚未连接服务器，请重新登录",
            Self::ZhTw => "尚未連線伺服器，請重新登入",
            Self::EnUs => "Not connected to server. Please sign in again.",
            Self::JaJp => "サーバーに未接続です。再度ログインしてください",
        }
    }

    pub fn err_no_admin_access(self) -> &'static str {
        match self {
            Self::ZhCn => "无权访问管理面板",
            Self::ZhTw => "無權存取管理面板",
            Self::EnUs => "Access denied to Admin Console",
            Self::JaJp => "管理パネルへのアクセス権限がありません",
        }
    }

    pub fn err_engine_switch_connected(self) -> &'static str {
        match self {
            Self::ZhCn => "仅允许在未连接状态下切换隧道引擎",
            Self::ZhTw => "僅允許在未連線狀態下切換通道引擎",
            Self::EnUs => "Tunnel engine can only be switched while disconnected",
            Self::JaJp => "トンネルエンジンの切り替えは未接続時のみ可能です",
        }
    }

    pub fn err_missing_data(self) -> &'static str {
        match self {
            Self::ZhCn => "服务端响应缺少 data 字段",
            Self::ZhTw => "伺服器回應缺少 data 欄位",
            Self::EnUs => "Server response is missing data field",
            Self::JaJp => "サーバー応答に data フィールドがありません",
        }
    }

    pub fn err_request_failed(self, status: u16) -> String {
        match self {
            Self::ZhCn => format!("请求失败（HTTP {status}）"),
            Self::ZhTw => format!("請求失敗（HTTP {status}）"),
            Self::EnUs => format!("Request failed (HTTP {status})"),
            Self::JaJp => format!("リクエストに失敗しました（HTTP {status}）"),
        }
    }

    pub fn err_operation_failed(self, status: u16) -> String {
        match self {
            Self::ZhCn => format!("操作失败（HTTP {status}）"),
            Self::ZhTw => format!("操作失敗（HTTP {status}）"),
            Self::EnUs => format!("Operation failed (HTTP {status})"),
            Self::JaJp => format!("操作に失敗しました（HTTP {status}）"),
        }
    }

    pub fn err_enter_server(self) -> &'static str {
        match self {
            Self::ZhCn => "请输入服务器地址",
            Self::ZhTw => "請輸入伺服器位址",
            Self::EnUs => "Please enter the server address",
            Self::JaJp => "サーバーアドレスを入力してください",
        }
    }

    pub fn err_enter_account(self) -> &'static str {
        match self {
            Self::ZhCn => "请输入账号",
            Self::ZhTw => "請輸入帳號",
            Self::EnUs => "Please enter your account",
            Self::JaJp => "アカウントを入力してください",
        }
    }

    pub fn err_enter_password(self) -> &'static str {
        match self {
            Self::ZhCn => "请输入密码",
            Self::ZhTw => "請輸入密碼",
            Self::EnUs => "Please enter your password",
            Self::JaJp => "パスワードを入力してください",
        }
    }

    pub fn err_agree_terms(self) -> &'static str {
        match self {
            Self::ZhCn => "请先阅读并同意用户协议和隐私政策",
            Self::ZhTw => "請先閱讀並同意使用者條款與隱私權政策",
            Self::EnUs => "Please accept the Terms of Service and Privacy Policy",
            Self::JaJp => "利用規約とプライバシーポリシーに同意してください",
        }
    }

    pub fn err_account_too_short(self) -> &'static str {
        match self {
            Self::ZhCn => "账号长度至少为 3 位",
            Self::ZhTw => "帳號長度至少為 3 個字元",
            Self::EnUs => "Account must be at least 3 characters",
            Self::JaJp => "アカウントは 3 文字以上で入力してください",
        }
    }

    pub fn err_password_too_short(self) -> &'static str {
        match self {
            Self::ZhCn => "密码长度至少为 8 位",
            Self::ZhTw => "密碼長度至少為 8 個字元",
            Self::EnUs => "Password must be at least 8 characters",
            Self::JaJp => "パスワードは 8 文字以上で入力してください",
        }
    }

    pub fn err_enter_activation_code(self) -> &'static str {
        match self {
            Self::ZhCn => "请输入激活码",
            Self::ZhTw => "請輸入啟用碼",
            Self::EnUs => "Please enter an activation code",
            Self::JaJp => "アクティベーションコードを入力してください",
        }
    }

    pub fn err_invalid_server(self) -> &'static str {
        match self {
            Self::ZhCn => "输入的服务器地址错误，请重新输入或联系管理员",
            Self::ZhTw => "輸入的伺服器位址錯誤，請重新輸入或聯絡管理員",
            Self::EnUs => "Invalid server address. Please re-enter or contact your administrator.",
            Self::JaJp => "サーバーアドレスが正しくありません。再入力するか管理者に連絡してください",
        }
    }

    pub fn err_server_cert_mismatch(self) -> &'static str {
        match self {
            Self::ZhCn => "服务器证书与本地 certs/ 加密保存的证书不匹配，已拦截疑似中间人攻击；若服务端确已重装证书，请删除 certs/ 下对应记录后重试",
            Self::ZhTw => "伺服器憑證與本機 certs/ 加密儲存的憑證不符，已攔截疑似中間人攻擊；若伺服器確已重裝憑證，請刪除 certs/ 下對應紀錄後重試",
            Self::EnUs => "Server certificate does not match the encrypted certificate stored in certs/ (suspected MITM). If the server was reinstalled, delete the old entry under certs/ and retry.",
            Self::JaJp => "サーバー証明書が certs/ に暗号化保存された証明書と一致しません（中間者攻撃の可能性）。サーバー再構築時のみ certs/ 内の旧記録を削除してください",
        }
    }

    pub fn err_client_outdated(self) -> &'static str {
        match self {
            Self::ZhCn => "客户端版本过旧，请点击弹窗中的更新按钮进行更新",
            Self::ZhTw => "用戶端版本過舊，請點擊彈窗中的更新按鈕進行更新",
            Self::EnUs => "Client is outdated. Click the Update button in the popup to update.",
            Self::JaJp => "クライアントが古いです。ポップアップの更新ボタンを押して更新してください",
        }
    }

    pub fn err_auth_request_failed(self) -> &'static str {
        match self {
            Self::ZhCn => "账户校验请求失败，请检查网络或稍后重试",
            Self::ZhTw => "帳號校驗請求失敗，請檢查網路或稍後重試",
            Self::EnUs => "Credential check failed. Check your network and try again.",
            Self::JaJp => "認証リクエストに失敗しました。ネットワークを確認してください",
        }
    }

    pub fn err_invalid_credentials(self) -> &'static str {
        match self {
            Self::ZhCn => "账号或密码错误",
            Self::ZhTw => "帳號或密碼錯誤",
            Self::EnUs => "Invalid account or password",
            Self::JaJp => "アカウントまたはパスワードが正しくありません",
        }
    }

    pub fn err_user_banned(self) -> &'static str {
        match self {
            Self::ZhCn => "该用户已经在该服务器上被封禁，请联系管理员",
            Self::ZhTw => "該使用者已經在該伺服器上被封鎖，請聯絡管理員",
            Self::EnUs => "This account has been banned on this server. Please contact the administrator.",
            Self::JaJp => "このユーザーはこのサーバーで停止されています。管理者に連絡してください",
        }
    }

    pub fn err_register_failed(self, status: u16) -> String {
        match self {
            Self::ZhCn => format!("注册失败（HTTP {status}）"),
            Self::ZhTw => format!("註冊失敗（HTTP {status}）"),
            Self::EnUs => format!("Registration failed (HTTP {status})"),
            Self::JaJp => format!("登録に失敗しました（HTTP {status}）"),
        }
    }

    pub fn err_open_split_rules(self, err: &dyn std::fmt::Display) -> String {
        match self {
            Self::ZhCn => format!("打开规则代理窗口失败：{err}"),
            Self::ZhTw => format!("開啟規則代理視窗失敗：{err}"),
            Self::EnUs => format!("Failed to open Split Rules window: {err}"),
            Self::JaJp => format!("分割ルールウィンドウを開けません：{err}"),
        }
    }

    pub fn err_open_admin(self, err: &dyn std::fmt::Display) -> String {
        match self {
            Self::ZhCn => format!("打开管理面板窗口失败：{err}"),
            Self::ZhTw => format!("開啟管理面板視窗失敗：{err}"),
            Self::EnUs => format!("Failed to open Admin Console window: {err}"),
            Self::JaJp => format!("管理パネルウィンドウを開けません：{err}"),
        }
    }

    pub fn err_file_picker(self, err: &dyn std::fmt::Display) -> String {
        match self {
            Self::ZhCn => format!("调用系统文件选择器失败：{err}"),
            Self::ZhTw => format!("呼叫系統檔案選擇器失敗：{err}"),
            Self::EnUs => format!("Failed to open file picker: {err}"),
            Self::JaJp => format!("ファイル選択ダイアログを開けません：{err}"),
        }
    }

    pub fn err_config_dir(self, err: &dyn std::fmt::Display) -> String {
        match self {
            Self::ZhCn => format!("无法获取配置目录：{err}"),
            Self::ZhTw => format!("無法取得設定目錄：{err}"),
            Self::EnUs => format!("Failed to locate config directory: {err}"),
            Self::JaJp => format!("設定ディレクトリを取得できません：{err}"),
        }
    }

    // ===== Updater Messages =====
    pub fn upd_need_server(self) -> &'static str {
        match self {
            Self::ZhCn => "请先输入或连接服务器后再检查更新",
            Self::ZhTw => "請先輸入或連線伺服器後再檢查更新",
            Self::EnUs => "Enter or connect to a server before checking for updates",
            Self::JaJp => "更新確認の前にサーバーを入力または接続してください",
        }
    }

    pub fn upd_query_failed(self) -> &'static str {
        match self {
            Self::ZhCn => "无法向服务器查询版本要求，请检查连接或稍后重试",
            Self::ZhTw => "無法向伺服器查詢版本要求，請檢查連線或稍後重試",
            Self::EnUs => "Failed to query required version from server. Check connection and retry.",
            Self::JaJp => "サーバーから要求バージョンを取得できません。接続を確認してください",
        }
    }

    pub fn upd_up_to_date(self, version: &str) -> String {
        match self {
            Self::ZhCn => format!("当前已是服务端要求版本 {version}"),
            Self::ZhTw => format!("目前已是伺服器要求版本 {version}"),
            Self::EnUs => format!("Already on server-required version {version}"),
            Self::JaJp => format!("サーバー要求バージョン {version} と一致しています"),
        }
    }

    pub fn upd_upgrade_required(self, version: &str) -> String {
        match self {
            Self::ZhCn => format!("客户端版本过旧，请更新至 {version}"),
            Self::ZhTw => format!("用戶端版本過舊，請更新至 {version}"),
            Self::EnUs => format!("Client is outdated. Please update to {version}."),
            Self::JaJp => format!("クライアントが古いです。{version} へ更新してください"),
        }
    }

    pub fn upd_upgrade_notes(self, version: &str) -> String {
        match self {
            Self::ZhCn => format!("服务端要求更新至 {version}"),
            Self::ZhTw => format!("伺服器要求更新至 {version}"),
            Self::EnUs => format!("Server requires updating to {version}"),
            Self::JaJp => format!("サーバーにより {version} への更新が求められています"),
        }
    }

    pub fn upd_compatible(self) -> &'static str {
        match self {
            Self::ZhCn => "当前客户端版本兼容该服务器，无需回退",
            Self::ZhTw => "目前用戶端版本相容該伺服器，無需回退",
            Self::EnUs => "Current client version is compatible with this server.",
            Self::JaJp => "現在のバージョンはこのサーバーと互換性があります",
        }
    }

    pub fn upd_downgrade_required(self, version: &str) -> String {
        match self {
            Self::ZhCn => format!("当前版本高于服务端支持范围，需回退至 {version}"),
            Self::ZhTw => format!("目前版本高於伺服器支援範圍，需回退至 {version}"),
            Self::EnUs => format!("Client version is newer than server supports. Downgrade to {version}."),
            Self::JaJp => format!("サーバー対応範囲を超えているため {version} へのダウングレードが必要です"),
        }
    }

    pub fn upd_downgrade_notes(self, current: &str, server: &str, target: &str) -> String {
        match self {
            Self::ZhCn => format!("当前客户端 {current} 不支持服务器版本 {server}，需回退至 {target}"),
            Self::ZhTw => format!("目前用戶端 {current} 不支援伺服器版本 {server}，需回退至 {target}"),
            Self::EnUs => format!("Client {current} does not support server {server}. Downgrade to {target} required."),
            Self::JaJp => format!("クライアント {current} はサーバー {server} に非対応のため {target} へ戻す必要があります"),
        }
    }

    pub fn upd_in_progress(self) -> &'static str {
        match self {
            Self::ZhCn => "更新正在进行中，请稍候",
            Self::ZhTw => "更新正在進行中，請稍候",
            Self::EnUs => "Update is already in progress",
            Self::JaJp => "更新を実行中です。しばらくお待ちください",
        }
    }

    pub fn upd_no_pending(self) -> &'static str {
        match self {
            Self::ZhCn => "暂无待安装的更新任务，请先检查更新",
            Self::ZhTw => "暫無待安裝的更新任務，請先檢查更新",
            Self::EnUs => "No pending update. Please check for updates first.",
            Self::JaJp => "インストール待ちの更新がありません。先に確認してください",
        }
    }

    pub fn upd_connecting_github(self) -> &'static str {
        match self {
            Self::ZhCn => "正在连接 GitHub 下载更新...",
            Self::ZhTw => "正在連線 GitHub 下載更新...",
            Self::EnUs => "Connecting to GitHub...",
            Self::JaJp => "GitHub に接続してダウンロード中...",
        }
    }

    pub fn upd_downloading_github(self) -> &'static str {
        match self {
            Self::ZhCn => "正在从 GitHub 下载安装包",
            Self::ZhTw => "正在從 GitHub 下載安裝包",
            Self::EnUs => "Downloading installer from GitHub",
            Self::JaJp => "GitHub からインストーラーをダウンロード中",
        }
    }

    pub fn upd_fallback_server(self) -> &'static str {
        match self {
            Self::ZhCn => "GitHub 响应超时，正在切换至服务端下载...",
            Self::ZhTw => "GitHub 回應逾時，正在切換至伺服器下載...",
            Self::EnUs => "GitHub timed out. Switching to server download...",
            Self::JaJp => "GitHub がタイムアウトしました。サーバーに切り替えています...",
        }
    }

    pub fn upd_downloading_server(self) -> &'static str {
        match self {
            Self::ZhCn => "正在从服务端下载安装包",
            Self::ZhTw => "正在從伺服器下載安裝包",
            Self::EnUs => "Downloading installer from server",
            Self::JaJp => "サーバーからインストーラーをダウンロード中",
        }
    }

    pub fn upd_no_server_pkg(self) -> &'static str {
        match self {
            Self::ZhCn => "GitHub 下载超时，且服务端暂未存储可用的客户端安装包",
            Self::ZhTw => "GitHub 下載逾時，且伺服器暫未儲存可用的用戶端安裝包",
            Self::EnUs => "GitHub timed out and no fallback package is stored on the server",
            Self::JaJp => "GitHub がタイムアウトし、サーバーに予備パッケージがありません",
        }
    }

    pub fn upd_installing(self) -> &'static str {
        match self {
            Self::ZhCn => "下载完成，正在关闭隧道并启动安装程序...",
            Self::ZhTw => "下載完成，正在關閉通道並啟動安裝程式...",
            Self::EnUs => "Download complete. Closing tunnel and launching installer...",
            Self::JaJp => "ダウンロード完了。トンネルを閉じてインストーラーを起動中...",
        }
    }

    pub fn upd_launch_failed(self, rc: isize) -> String {
        match self {
            Self::ZhCn => format!("启动安装程序失败（ShellExecuteW 返回 {rc}）"),
            Self::ZhTw => format!("啟動安裝程式失敗（ShellExecuteW 回傳 {rc}）"),
            Self::EnUs => format!("Failed to launch installer (ShellExecuteW returned {rc})"),
            Self::JaJp => format!("インストーラー起動に失敗しました（ShellExecuteW={rc}）"),
        }
    }

    // ===== Formatting =====
    pub fn format_uptime(self, secs: u64) -> String {
        let days = secs / 86_400;
        let hours = (secs % 86_400) / 3600;
        let mins = (secs % 3600) / 60;
        match self {
            Self::ZhCn => format!("{days} 天 {hours:02} 小时 {mins:02} 分"),
            Self::ZhTw => format!("{days} 天 {hours:02} 小時 {mins:02} 分"),
            Self::EnUs => format!("{days}d {hours:02}h {mins:02}m"),
            Self::JaJp => format!("{days}日 {hours:02}時間 {mins:02}分"),
        }
    }
}
