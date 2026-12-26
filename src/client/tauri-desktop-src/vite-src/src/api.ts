import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import { getCurrentWindow } from '@tauri-apps/api/window';
import { BUILD_DATE, BUILD_HASH, BUILD_HASH_SHORT, BUILD_VERSION } from './generated/buildInfo';
import type {
  AppSettings,
  AppSnapshot,
  ChangePasswordRequest,
  ExportLogResult,
  LoginRequest,
  RegisterRequest,
  UpdateCheckResult,
  UpdateProgressEvent,
} from './types';

export const isTauri = (): boolean =>
  typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window;

const MOCK_SERVER = 'vpn.example.com:443';
const HISTORY_STORAGE_KEY = 'stannum.serverHistory';
const mockUsers = new Map<string, string>([['HuMoLix', '123456']]);

function loadBrowserHistory(): string[] {
  try {
    const raw = window.localStorage.getItem(HISTORY_STORAGE_KEY);
    if (!raw) return [];
    const parsed = JSON.parse(raw);
    return Array.isArray(parsed)
      ? parsed.filter((x): x is string => typeof x === 'string' && x.trim().length > 0).slice(0, 8)
      : [];
  } catch {
    return [];
  }
}

function saveBrowserHistory(list: string[]): void {
  try {
    window.localStorage.setItem(HISTORY_STORAGE_KEY, JSON.stringify(list));
  } catch {
    // ignore storage errors in restricted contexts
  }
}

const mockSnapshot: AppSnapshot = {
  authenticated: false,
  connection: {
    status: 'offline',
    serverAddress: MOCK_SERVER,
    virtualIp: '',
    username: '',
    uptimeSec: 0,
    rttMs: null,
    protocol: 'TLS 1.3 (AEAD)',
    mtu: 1420,
    packetLossPct: null,
    dnsServer: '',
    routeCount: 0,
    upBytes: 0,
    downBytes: 0,
    upKbps: 0,
    downKbps: 0,
    history: Array.from({ length: 20 }, () => ({ upKbps: 0, downKbps: 0 })),
  },
  profile: {
    username: 'HuMoLix',
    role: '普通用户',
    activatedAt: '2026-01-01_20-23-59',
    licenseKeyMasked: 'KEY-****-****-OKXU',
    licenseKeyFull: 'KEY-8F3A-92C1-OKXU',
    expiresAt: '2026-01-30_20-23-59',
    daysRemaining: 12,
    boundDeviceCount: 1,
    maxDeviceCount: 1,
    licenseHistory: [
      {
        index: 1,
        licenseKey: 'KEY-8F3A-92C1-OKXU',
        activatedAt: '2026-01-01_20-23-59',
        duration: '30 天',
      },
      {
        index: 2,
        licenseKey: 'KEY-4C1B-77E2-9MTP',
        activatedAt: '2025-12-01_14-10-08',
        duration: '30 天',
      },
      {
        index: 3,
        licenseKey: 'KEY-0A9D-51F8-3KQL',
        activatedAt: '2025-10-15_09-05-42',
        duration: '45 天',
      },
    ],
  },
  settings: {
    autoStart: false,
    autoReconnect: true,
    closeAction: 'tray',
    splitMode: 'split',
    networkOptimizeMtu: false,
    tlsVerify: true,
    debugMode: false,
  },
  device: {
    machineId: 'SN-WIN-4A9F-2026',
    bound: true,
    unbindRemaining: 1,
    unbindQuota: 1,
  },
  about: {
    appName: 'Stannum SSLVPN',
    version: BUILD_VERSION,
    buildDate: BUILD_DATE,
    buildHash: BUILD_HASH,
    buildHashShort: BUILD_HASH_SHORT,
    os: 'windows',
    arch: 'x86_64',
    buildMode: 'browser-mock',
    runtime: 'Vite Dev Preview',
  },
  loginPrefs: {
    savedServer: '',
    savedAccount: '',
    rememberPassword: false,
    autoLogin: false,
    agreedTerms: false,
    serverHistory: typeof window !== 'undefined' ? loadBrowserHistory() : [],
  },
  gateways: [{ host: MOCK_SERVER, label: '默认 Mock 网关', rttMs: 18 }],
};

function clone<T>(value: T): T {
  return JSON.parse(JSON.stringify(value)) as T;
}

export async function getSnapshot(): Promise<AppSnapshot> {
  if (isTauri()) return invoke<AppSnapshot>('get_snapshot');
  return clone(mockSnapshot);
}

export async function login(req: LoginRequest): Promise<AppSnapshot> {
  if (isTauri()) return invoke<AppSnapshot>('login', { req });
  const server = req.server.trim();
  const account = req.account.trim();
  if (!server) throw '请输入服务器地址';
  if (server.toLowerCase() !== MOCK_SERVER.toLowerCase()) {
    throw '服务器地址不正确，请检查网关地址';
  }
  if (!account) throw '请输入账号';
  if (!req.password) throw '请输入密码';
  if (!req.agreedTerms) throw '请先阅读并同意用户协议和隐私政策';
  if (mockUsers.get(account) !== req.password) {
    throw '账号或密码错误';
  }
  mockSnapshot.authenticated = true;
  mockSnapshot.loginPrefs.savedServer = server;
  mockSnapshot.loginPrefs.savedAccount = '';
  mockSnapshot.loginPrefs.serverHistory = [
    server,
    ...mockSnapshot.loginPrefs.serverHistory.filter(
      (h) => h.toLowerCase() !== server.toLowerCase(),
    ),
  ].slice(0, 8);
  saveBrowserHistory(mockSnapshot.loginPrefs.serverHistory);
  mockSnapshot.profile.username = account;
  mockSnapshot.connection = {
    ...mockSnapshot.connection,
    status: 'online',
    serverAddress: server,
    virtualIp: '10.10.10.1',
    username: account,
    rttMs: 18,
    packetLossPct: 0,
    dnsServer: '10.10.0.1',
    routeCount: mockSnapshot.settings.splitMode === 'split' ? 14 : 2,
    upKbps: 164.2,
    downKbps: 812.6,
    history: Array.from({ length: 20 }, (_, i) => ({
      upKbps: 40 + ((i * 23) % 180),
      downKbps: 180 + ((i * 97) % 860),
    })),
  };
  return clone(mockSnapshot);
}

export async function register(req: RegisterRequest): Promise<AppSnapshot> {
  if (isTauri()) return invoke<AppSnapshot>('register', { req });
  const server = req.server.trim();
  const account = req.account.trim();
  const code = req.activationCode.trim();
  if (!server) throw '请输入服务器地址';
  if (server.toLowerCase() !== MOCK_SERVER.toLowerCase()) {
    throw '服务器地址不正确，请检查网关地址';
  }
  if (!account) throw '请输入账号';
  if (account.length < 3) throw '账号长度至少为 3 位';
  if (mockUsers.has(account)) throw '该账号已存在，请直接登录';
  if (!code) throw '请输入激活码';
  if (!code.toUpperCase().startsWith('KEY-') || code.length < 8) {
    throw '激活码格式不正确（示例：KEY-2026-DEMO-0001）';
  }
  if (!req.agreedTerms) throw '请先阅读并同意用户协议和隐私政策';
  mockUsers.set(account, '123456');
  mockSnapshot.loginPrefs.savedServer = server;
  mockSnapshot.loginPrefs.savedAccount = '';
  mockSnapshot.loginPrefs.agreedTerms = true;
  return clone(mockSnapshot);
}

export async function removeServerHistory(host: string): Promise<AppSnapshot> {
  if (isTauri()) return invoke<AppSnapshot>('remove_server_history', { host });
  const target = host.trim().toLowerCase();
  mockSnapshot.loginPrefs.serverHistory = mockSnapshot.loginPrefs.serverHistory.filter(
    (h) => h.toLowerCase() !== target,
  );
  if (mockSnapshot.loginPrefs.savedServer.toLowerCase() === target) {
    mockSnapshot.loginPrefs.savedServer = '';
  }
  saveBrowserHistory(mockSnapshot.loginPrefs.serverHistory);
  return clone(mockSnapshot);
}

export async function logout(clearSavedPassword: boolean): Promise<AppSnapshot> {
  if (isTauri()) return invoke<AppSnapshot>('logout', { clearSavedPassword });
  mockSnapshot.authenticated = false;
  mockSnapshot.connection.status = 'offline';
  mockSnapshot.connection.virtualIp = '';
  if (clearSavedPassword) {
    mockSnapshot.loginPrefs.rememberPassword = false;
    mockSnapshot.loginPrefs.autoLogin = false;
  }
  return clone(mockSnapshot);
}

export async function connectVpn(): Promise<AppSnapshot> {
  if (isTauri()) return invoke<AppSnapshot>('connect_vpn');
  mockSnapshot.connection.status = 'online';
  mockSnapshot.connection.virtualIp = '10.10.10.1';
  mockSnapshot.connection.rttMs = 18;
  return clone(mockSnapshot);
}

export async function disconnectVpn(): Promise<AppSnapshot> {
  if (isTauri()) return invoke<AppSnapshot>('disconnect_vpn');
  mockSnapshot.connection.status = 'offline';
  mockSnapshot.connection.virtualIp = '';
  mockSnapshot.connection.rttMs = null;
  mockSnapshot.connection.upKbps = 0;
  mockSnapshot.connection.downKbps = 0;
  return clone(mockSnapshot);
}

export async function switchGateway(host: string): Promise<AppSnapshot> {
  if (isTauri()) return invoke<AppSnapshot>('switch_gateway', { host });
  mockSnapshot.connection.serverAddress = host;
  return clone(mockSnapshot);
}

export async function updateSettings(settings: AppSettings): Promise<AppSnapshot> {
  if (isTauri()) return invoke<AppSnapshot>('update_settings', { settings });
  mockSnapshot.settings = settings;
  mockSnapshot.connection.mtu = settings.networkOptimizeMtu ? 1380 : 1420;
  return clone(mockSnapshot);
}

export async function resetSettings(): Promise<AppSnapshot> {
  if (isTauri()) return invoke<AppSnapshot>('reset_settings');
  mockSnapshot.settings = {
    autoStart: false,
    autoReconnect: true,
    closeAction: 'tray',
    splitMode: 'split',
    networkOptimizeMtu: false,
    tlsVerify: true,
    debugMode: false,
  };
  return clone(mockSnapshot);
}

export async function changePassword(req: ChangePasswordRequest): Promise<void> {
  if (isTauri()) return invoke<void>('change_password', { req });
  if (req.newPassword.length < 8) throw '新密码长度至少为 8 位';
  if (req.newPassword !== req.confirmPassword) throw '两次输入的新密码不一致';
}

export async function unbindDevice(): Promise<AppSnapshot> {
  if (isTauri()) return invoke<AppSnapshot>('unbind_device');
  if (mockSnapshot.device.unbindRemaining === 0) throw '本月解绑次数已用完（限每月 1 次）';
  mockSnapshot.device.unbindRemaining -= 1;
  mockSnapshot.device.bound = false;
  mockSnapshot.connection.status = 'offline';
  return clone(mockSnapshot);
}

export async function exportLogs(): Promise<ExportLogResult> {
  if (isTauri()) return invoke<ExportLogResult>('export_logs');
  return { path: '(浏览器预览模式) stannum-diag-demo.log', lines: 12 };
}

export async function checkUpdate(): Promise<UpdateCheckResult> {
  if (isTauri()) return invoke<UpdateCheckResult>('check_update');
  return {
    hasUpdate: false,
    currentVersion: BUILD_VERSION,
    latestVersion: BUILD_VERSION,
    notes: '',
    pubDate: null,
    message: `浏览器预览模式不支持自动更新（构建 ${BUILD_VERSION}）`,
    configured: false,
  };
}

export async function installUpdate(): Promise<void> {
  if (isTauri()) return invoke<void>('install_update');
  throw '浏览器预览模式不支持安装更新';
}

export async function subscribeUpdaterProgress(
  cb: (ev: UpdateProgressEvent) => void,
): Promise<() => void> {
  if (!isTauri()) return () => {};
  return listen<UpdateProgressEvent>('updater://progress', (event) => {
    cb(event.payload);
  });
}

export async function subscribeState(
  cb: (snapshot: AppSnapshot) => void,
): Promise<() => void> {
  if (!isTauri()) return () => {};
  const unlisten = await listen<AppSnapshot>('state://updated', (event) => {
    cb(event.payload);
  });
  return unlisten;
}

export function minimizeWindow(): void {
  if (isTauri()) {
    getCurrentWindow().minimize().catch(() => {});
  }
}

export function closeWindow(): void {
  if (isTauri()) {
    getCurrentWindow().close().catch(() => {});
  }
}
