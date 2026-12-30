import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import { getCurrentWindow } from '@tauri-apps/api/window';
import { BUILD_DATE, BUILD_HASH, BUILD_HASH_SHORT, BUILD_VERSION } from './generated/buildInfo';
import type {
  AdminSnapshot,
  AppSettings,
  AppSnapshot,
  AppSplitRule,
  ChangePasswordRequest,
  CloseAction,
  EditUserRequest,
  ExportLogResult,
  GenerateLicensesRequest,
  LoginRequest,
  RegisterRequest,
  UpdateCheckResult,
  UpdateProgressEvent,
} from './types';

export const DEFAULT_SPLIT_RULES: AppSplitRule[] = [
  {
    id: 'rule-ssh-rdp',
    name: '远程运维终端',
    applications: 'ssh.exe; mstsc.exe',
    action: 'proxy',
    enabled: true,
  },
  {
    id: 'rule-im-direct',
    name: '本地通讯软件',
    applications: 'WeChat.exe; QQ.exe',
    action: 'direct',
    enabled: true,
  },
];

export const isTauri = (): boolean =>
  typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window;

const MOCK_SERVER = 'vpn.example.com:443';
const HISTORY_STORAGE_KEY = 'stannum.serverHistory';
const MOCK_SETTINGS_STORAGE_KEY = 'stannum.mockSettings';
const mockUsers = new Map<string, string>([
  ['HuMoLix', '123456'],
  ['admin', '123456'],
  ['vip', '123456'],
  ['demo', '123456'],
  ['zhangsan', '123456'],
]);

const mockAdminSnapshot: AdminSnapshot = {
  operator: 'HuMoLix',
  operatorRole: '超级管理员',
  licenses: [
    {
      code: 'KEY-7A2E-91BC-4F0D',
      durationDays: 30,
      quotaGb: 50,
      speedLimitEnabled: true,
      speedLimitMbps: 50,
      status: 'unused',
      usedBy: null,
      createdAt: '2026-12-28 18:20',
    },
    {
      code: 'KEY-3D8F-52KA-8Q1M',
      durationDays: 90,
      quotaGb: 200,
      speedLimitEnabled: false,
      speedLimitMbps: null,
      status: 'unused',
      usedBy: null,
      createdAt: '2026-12-28 18:20',
    },
    {
      code: 'KEY-8F3A-92C1-OKXU',
      durationDays: 120,
      quotaGb: 200,
      speedLimitEnabled: false,
      speedLimitMbps: null,
      status: 'used',
      usedBy: 'vip',
      createdAt: '2026-01-01 20:23',
    },
    {
      code: 'KEY-5P4W-61NZ-2R7C',
      durationDays: 30,
      quotaGb: 50,
      speedLimitEnabled: true,
      speedLimitMbps: 100,
      status: 'used',
      usedBy: 'demo',
      createdAt: '2026-12-10 10:15',
    },
    {
      code: 'KEY-0X9Q-11VE-7T2B',
      durationDays: 30,
      quotaGb: 50,
      speedLimitEnabled: false,
      speedLimitMbps: null,
      status: 'revoked',
      usedBy: null,
      createdAt: '2026-11-22 14:40',
    },
  ],
  users: [
    {
      username: 'HuMoLix',
      role: '超级管理员',
      status: 'active',
      online: true,
      virtualIp: '10.10.10.1',
      expiresAt: '永久有效',
      daysRemaining: 0,
      remainingBytes: 0,
      unlimited: true,
      unbindQuota: 10,
      boundDeviceCount: 1,
      maxDeviceCount: 5,
    },
    {
      username: 'admin',
      role: '管理员',
      status: 'active',
      online: true,
      virtualIp: '10.10.10.2',
      expiresAt: '永久有效',
      daysRemaining: 0,
      remainingBytes: 0,
      unlimited: true,
      unbindQuota: 10,
      boundDeviceCount: 1,
      maxDeviceCount: 3,
    },
    {
      username: 'vip',
      role: 'VIP',
      status: 'active',
      online: true,
      virtualIp: '10.10.10.6',
      expiresAt: '2027-04-28 23:59',
      daysRemaining: 120,
      remainingBytes: 200 * 1024 * 1024 * 1024,
      unlimited: false,
      unbindQuota: 10,
      boundDeviceCount: 1,
      maxDeviceCount: 2,
    },
    {
      username: 'demo',
      role: '普通用户',
      status: 'active',
      online: true,
      virtualIp: '10.10.10.8',
      expiresAt: '2027-01-03 18:00',
      daysRemaining: 5,
      remainingBytes: 14 * 1024 * 1024 * 1024,
      unlimited: false,
      unbindQuota: 1,
      boundDeviceCount: 1,
      maxDeviceCount: 1,
    },
    {
      username: 'zhangsan',
      role: '封禁',
      status: 'disabled',
      online: false,
      virtualIp: '',
      expiresAt: '2026-12-20 12:00',
      daysRemaining: 0,
      remainingBytes: 0,
      unlimited: false,
      unbindQuota: 1,
      boundDeviceCount: 0,
      maxDeviceCount: 1,
    },
  ],
  system: {
    gatewayHost: MOCK_SERVER,
    protocol: 'TLS 1.3 (AEAD)',
    uptimeText: '14 天 08 小时 22 分',
    cpuUsagePct: 17.8,
    memoryUsedMb: 738,
    memoryTotalMb: 4096,
    onlineTunnels: 4,
    peakTunnels: 6,
    totalUpKbps: 805.7,
    totalDownKbps: 3480.8,
    todayUpBytes: 12 * 1024 ** 3,
    todayDownBytes: 64 * 1024 ** 3,
  },
  auditLogs: [
    {
      id: 'audit-1',
      time: '2026-12-29 01:15',
      operator: 'HuMoLix',
      action: '生成激活码',
      target: '2 个激活码',
      detail: '30/90 天配额批量生成',
    },
    {
      id: 'audit-2',
      time: '2026-12-28 16:40',
      operator: 'admin',
      action: '封禁账号',
      target: 'zhangsan',
      detail: '授权已到期，已封禁登录权限',
    },
    {
      id: 'audit-3',
      time: '2026-12-26 09:30',
      operator: 'HuMoLix',
      action: '编辑用户',
      target: 'admin',
      detail: '角色设为管理员',
    },
  ],
};

function loadBrowserSettings(): Partial<AppSettings & { splitMode?: string }> | null {
  try {
    const raw = window.localStorage.getItem(MOCK_SETTINGS_STORAGE_KEY);
    if (!raw) return null;
    const parsed = JSON.parse(raw);
    return parsed && typeof parsed === 'object'
      ? (parsed as Partial<AppSettings & { splitMode?: string }>)
      : null;
  } catch {
    return null;
  }
}

function saveBrowserSettings(settings: AppSettings): void {
  try {
    window.localStorage.setItem(MOCK_SETTINGS_STORAGE_KEY, JSON.stringify(settings));
  } catch {
    // ignore storage errors in restricted contexts
  }
}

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
    remainingBytes: 0,
    unlimitedTraffic: true,
    upKbps: 0,
    downKbps: 0,
    history: Array.from({ length: 20 }, () => ({ upKbps: 0, downKbps: 0 })),
  },
  profile: {
    username: 'HuMoLix',
    role: '超级管理员',
    unlimitedAccess: true,
    activatedAt: '免激活',
    licenseKeyMasked: '',
    licenseKeyFull: '',
    expiresAt: '永久有效',
    daysRemaining: 0,
    boundDeviceCount: 1,
    maxDeviceCount: 5,
    licenseHistory: [],
  },
  settings: {
    autoStart: false,
    autoReconnect: false,
    closeAction: 'tray',
    rememberCloseAction: false,
    tunnelMode: 'rule',
    splitDefaultAction: 'direct',
    splitRules: DEFAULT_SPLIT_RULES.map((r) => ({ ...r })),
    networkOptimizeMtu: false,
    tlsVerify: true,
    debugMode: false,
  },
  device: {
    machineId: 'SN-WIN-7F8A3C91E204B65D109A4E82C37F1B60',
    bound: true,
    unbindRemaining: 10,
    unbindQuota: 10,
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
    savedPassword: '',
    rememberPassword: false,
    autoLogin: false,
    agreedTerms: false,
    serverHistory: typeof window !== 'undefined' ? loadBrowserHistory() : [],
  },
  gateways: [{ host: MOCK_SERVER, label: '默认网关', rttMs: 18 }],
};

function clone<T>(value: T): T {
  return JSON.parse(JSON.stringify(value)) as T;
}

if (typeof window !== 'undefined' && !isTauri()) {
  const persisted = loadBrowserSettings();
  if (persisted) {
    const legacyTunnel =
      persisted.splitMode === 'global'
        ? 'global'
        : persisted.splitMode === 'split'
          ? 'rule'
          : undefined;
    mockSnapshot.settings = {
      ...mockSnapshot.settings,
      ...persisted,
      tunnelMode: persisted.tunnelMode ?? legacyTunnel ?? mockSnapshot.settings.tunnelMode,
      splitRules: Array.isArray(persisted.splitRules)
        ? persisted.splitRules
        : mockSnapshot.settings.splitRules,
    };
  }
}

export async function getSnapshot(): Promise<AppSnapshot> {
  if (isTauri()) return invoke<AppSnapshot>('get_snapshot');
  return clone(mockSnapshot);
}

function isMockUnlimitedRole(role: string): boolean {
  return role === '超级管理员' || role === '管理员';
}

function mockRoleUnbindQuota(role: string): number {
  return role === 'VIP' || isMockUnlimitedRole(role) ? 10 : 1;
}

function mockFormatExpiryAfterDays(days: number): string {
  if (days <= 0) return '已到期';
  const d = new Date(Date.now() + days * 86_400_000);
  const y = d.getFullYear();
  const m = String(d.getMonth() + 1).padStart(2, '0');
  const day = String(d.getDate()).padStart(2, '0');
  return `${y}-${m}-${day} 23:59`;
}

function syncMockSession(username: string, resetUnbind: boolean): void {
  const u = mockAdminSnapshot.users.find((item) => item.username === username);
  if (!u) return;
  const unlimited = isMockUnlimitedRole(u.role);
  const oldQuota = mockSnapshot.device.unbindQuota;
  const newQuota = mockRoleUnbindQuota(u.role);
  mockSnapshot.profile.role = u.role;
  mockSnapshot.profile.unlimitedAccess = unlimited;
  mockSnapshot.profile.boundDeviceCount = u.boundDeviceCount;
  mockSnapshot.profile.maxDeviceCount = u.maxDeviceCount;
  mockSnapshot.connection.unlimitedTraffic = unlimited;
  mockSnapshot.device.unbindQuota = newQuota;
  if (resetUnbind) {
    mockSnapshot.device.unbindRemaining = newQuota;
  } else if (newQuota > oldQuota) {
    mockSnapshot.device.unbindRemaining = Math.min(
      newQuota,
      mockSnapshot.device.unbindRemaining + (newQuota - oldQuota),
    );
  } else {
    mockSnapshot.device.unbindRemaining = Math.min(mockSnapshot.device.unbindRemaining, newQuota);
  }
  if (unlimited) {
    mockSnapshot.profile.activatedAt = '免激活';
    mockSnapshot.profile.expiresAt = '永久有效';
    mockSnapshot.profile.daysRemaining = 0;
    mockSnapshot.profile.licenseKeyFull = '';
    mockSnapshot.profile.licenseKeyMasked = '';
    mockSnapshot.profile.licenseHistory = [];
    mockSnapshot.connection.remainingBytes = 0;
  } else {
    mockSnapshot.profile.daysRemaining = u.daysRemaining;
    mockSnapshot.profile.expiresAt = u.expiresAt;
    mockSnapshot.connection.remainingBytes = u.remainingBytes;
    const used = mockAdminSnapshot.licenses
      .filter((l) => l.usedBy === username)
      .map((l, idx) => ({
        index: idx + 1,
        licenseKey: l.code,
        activatedAt: l.createdAt,
        duration: `${l.durationDays} 天`,
      }));
    if (used.length > 0) {
      const first = used[0];
      mockSnapshot.profile.activatedAt = first.activatedAt;
      mockSnapshot.profile.licenseKeyFull = first.licenseKey;
      mockSnapshot.profile.licenseKeyMasked = `KEY-****-****-${first.licenseKey.split('-').pop() ?? ''}`;
      mockSnapshot.profile.licenseHistory = used;
    } else {
      mockSnapshot.profile.activatedAt = '2026-12-01 14:10';
      mockSnapshot.profile.licenseKeyFull = 'KEY-4C1B-77E2-9MTP';
      mockSnapshot.profile.licenseKeyMasked = 'KEY-****-****-9MTP';
      mockSnapshot.profile.licenseHistory = [
        {
          index: 1,
          licenseKey: 'KEY-4C1B-77E2-9MTP',
          activatedAt: '2026-12-01 14:10',
          duration: '30 天',
        },
      ];
    }
  }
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
  const userEntry = mockAdminSnapshot.users.find((u) => u.username === account);
  if (userEntry && (userEntry.role === '封禁' || userEntry.status === 'disabled')) {
    throw '该账号已被封禁';
  }
  const shouldRemember = req.rememberPassword || req.autoLogin;
  mockSnapshot.authenticated = true;
  mockSnapshot.loginPrefs.savedServer = server;
  mockSnapshot.loginPrefs.rememberPassword = shouldRemember;
  mockSnapshot.loginPrefs.autoLogin = req.autoLogin;
  if (shouldRemember) {
    mockSnapshot.loginPrefs.savedAccount = account;
    mockSnapshot.loginPrefs.savedPassword = req.password;
  } else {
    mockSnapshot.loginPrefs.savedAccount = '';
    mockSnapshot.loginPrefs.savedPassword = '';
  }
  mockSnapshot.loginPrefs.agreedTerms = true;
  mockSnapshot.loginPrefs.serverHistory = [
    server,
    ...mockSnapshot.loginPrefs.serverHistory.filter(
      (h) => h.toLowerCase() !== server.toLowerCase(),
    ),
  ].slice(0, 8);
  saveBrowserHistory(mockSnapshot.loginPrefs.serverHistory);
  mockSnapshot.profile.username = account;
  mockAdminSnapshot.operator = account;
  mockAdminSnapshot.operatorRole = userEntry?.role ?? '普通用户';
  syncMockSession(account, true);
  mockSnapshot.connection = {
    ...mockSnapshot.connection,
    status: 'offline',
    serverAddress: server,
    virtualIp: '',
    username: account,
    uptimeSec: 0,
    rttMs: null,
    packetLossPct: null,
    dnsServer: '',
    routeCount: 0,
    upBytes: 0,
    downBytes: 0,
    remainingBytes: mockSnapshot.connection.remainingBytes,
    unlimitedTraffic: mockSnapshot.connection.unlimitedTraffic,
    upKbps: 0,
    downKbps: 0,
    history: Array.from({ length: 20 }, () => ({ upKbps: 0, downKbps: 0 })),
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
    throw '激活码不存在';
  }
  if (!req.agreedTerms) throw '请先阅读并同意用户协议和隐私政策';
  mockUsers.set(account, '123456');
  mockSnapshot.loginPrefs.savedServer = server;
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
    mockSnapshot.loginPrefs.savedAccount = '';
    mockSnapshot.loginPrefs.savedPassword = '';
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
  mockSnapshot.connection.packetLossPct = 0;
  mockSnapshot.connection.dnsServer = '10.10.0.1';
  mockSnapshot.connection.routeCount =
    mockSnapshot.settings.tunnelMode === 'rule'
      ? mockSnapshot.settings.splitRules.filter((r) => r.enabled).length
      : 2;
  mockSnapshot.connection.upKbps = 128.4;
  mockSnapshot.connection.downKbps = 540.2;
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
  mockSnapshot.settings = clone(settings);
  mockSnapshot.connection.mtu = settings.networkOptimizeMtu ? 1380 : 1420;
  if (mockSnapshot.connection.status === 'online') {
    mockSnapshot.connection.routeCount =
      settings.tunnelMode === 'rule'
        ? settings.splitRules.filter((r) => r.enabled).length
        : 2;
  }
  saveBrowserSettings(mockSnapshot.settings);
  return clone(mockSnapshot);
}

export async function resetSettings(): Promise<AppSnapshot> {
  if (isTauri()) return invoke<AppSnapshot>('reset_settings');
  mockSnapshot.settings = {
    autoStart: false,
    autoReconnect: false,
    closeAction: 'tray',
    rememberCloseAction: false,
    tunnelMode: 'rule',
    splitDefaultAction: 'direct',
    splitRules: DEFAULT_SPLIT_RULES.map((r) => ({ ...r })),
    networkOptimizeMtu: false,
    tlsVerify: true,
    debugMode: false,
  };
  saveBrowserSettings(mockSnapshot.settings);
  return clone(mockSnapshot);
}

export async function changePassword(req: ChangePasswordRequest): Promise<void> {
  if (isTauri()) return invoke<void>('change_password', { req });
  if (req.newPassword.length < 8) throw '新密码长度至少为 8 位';
  const hasAlpha = /[a-zA-Z]/.test(req.newPassword);
  const hasDigit = /\d/.test(req.newPassword);
  if (!(hasAlpha && hasDigit)) throw '新密码需同时包含英文字母与数字';
  if (req.newPassword !== req.confirmPassword) throw '两次输入的新密码不一致';
}

export async function unbindDevice(): Promise<AppSnapshot> {
  if (isTauri()) return invoke<AppSnapshot>('unbind_device');
  if (mockSnapshot.device.unbindRemaining === 0) {
    throw `本月解绑次数已用完（限每月 ${mockSnapshot.device.unbindQuota} 次）`;
  }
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
  if (!isTauri()) {
    const handler = (ev: StorageEvent) => {
      if (ev.key === MOCK_SETTINGS_STORAGE_KEY && ev.newValue) {
        try {
          const nextSettings = JSON.parse(ev.newValue) as AppSettings;
          mockSnapshot.settings = nextSettings;
          cb(clone(mockSnapshot));
        } catch {
          // ignore malformed preview state
        }
      }
    };
    window.addEventListener('storage', handler);
    return () => window.removeEventListener('storage', handler);
  }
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

export async function getAvatar(): Promise<string | null> {
  if (isTauri()) return invoke<string | null>('get_avatar');
  return null;
}

export async function pickAvatar(): Promise<string | null> {
  if (isTauri()) return invoke<string | null>('pick_avatar');
  return null;
}

export async function pickExecutable(): Promise<string | null> {
  if (isTauri()) return invoke<string | null>('pick_executable');
  return null;
}

export async function openSplitRulesWindow(): Promise<void> {
  if (isTauri()) return invoke<void>('open_split_rules_window');
  window.open(
    '/?window=split-rules',
    'stannum-split-rules',
    'width=560,height=480,menubar=no,toolbar=no,location=no,status=no',
  );
}

export async function openAdminWindow(): Promise<void> {
  if (isTauri()) return invoke<void>('open_admin_window');
  window.open(
    '/?window=admin',
    'stannum-admin',
    'width=860,height=580,menubar=no,toolbar=no,location=no,status=no',
  );
}

export async function getAdminSnapshot(): Promise<AdminSnapshot> {
  if (isTauri()) return invoke<AdminSnapshot>('get_admin_snapshot');
  return clone(mockAdminSnapshot);
}

export async function subscribeAdminState(
  cb: (snapshot: AdminSnapshot) => void,
): Promise<() => void> {
  if (!isTauri()) return () => {};
  return listen<AdminSnapshot>('admin://updated', (event) => {
    cb(event.payload);
  });
}

function makeMockCode(): string {
  const chars = 'ABCDEFGHJKLMNPQRSTUVWXYZ23456789';
  const part = () =>
    Array.from({ length: 4 }, () => chars[Math.floor(Math.random() * chars.length)]).join('');
  return `KEY-${part()}-${part()}-${part()}`;
}

function pushMockAudit(action: string, target: string, detail: string): void {
  mockAdminSnapshot.auditLogs.unshift({
    id: `audit-${Date.now()}`,
    time: '刚刚',
    operator: mockAdminSnapshot.operator,
    action,
    target,
    detail,
  });
}

export async function adminGenerateLicenses(
  req: GenerateLicensesRequest,
): Promise<AdminSnapshot> {
  if (isTauri()) return invoke<AdminSnapshot>('admin_generate_licenses', { req });
  const speedLimitEnabled = Boolean(req.speedLimitEnabled);
  const speedLimitMbps = speedLimitEnabled ? Math.max(1, req.speedLimitMbps ?? 50) : null;
  for (let i = 0; i < req.count; i++) {
    mockAdminSnapshot.licenses.unshift({
      code: makeMockCode(),
      durationDays: req.durationDays,
      quotaGb: req.quotaGb,
      speedLimitEnabled,
      speedLimitMbps,
      status: 'unused',
      usedBy: null,
      createdAt: '刚刚',
    });
  }
  pushMockAudit(
    '生成激活码',
    `${req.count} 个激活码`,
    `${req.durationDays} 天 / ${req.quotaGb} GB / ${
      speedLimitEnabled ? `限速 ${speedLimitMbps} Mbps` : '不限速'
    }`,
  );
  return clone(mockAdminSnapshot);
}

export async function adminRevokeLicense(code: string): Promise<AdminSnapshot> {
  if (isTauri()) return invoke<AdminSnapshot>('admin_revoke_license', { code });
  const item = mockAdminSnapshot.licenses.find((l) => l.code === code);
  if (item && item.status === 'unused') {
    item.status = 'revoked';
    pushMockAudit('作废激活码', code, '状态已置为已作废');
  }
  return clone(mockAdminSnapshot);
}

export async function adminDeleteLicense(code: string): Promise<AdminSnapshot> {
  if (isTauri()) return invoke<AdminSnapshot>('admin_delete_license', { code });
  mockAdminSnapshot.licenses = mockAdminSnapshot.licenses.filter((l) => l.code !== code);
  pushMockAudit('删除激活码', code, '已从列表移除');
  return clone(mockAdminSnapshot);
}

export async function adminEditUser(req: EditUserRequest): Promise<AdminSnapshot> {
  if (isTauri()) return invoke<AdminSnapshot>('admin_edit_user', { req });
  const u = mockAdminSnapshot.users.find((item) => item.username === req.username);
  if (!u) throw '未找到该用户';
  const prevRole = u.role;
  const opIsSuper = mockAdminSnapshot.operatorRole === '超级管理员';
  if (!opIsSuper) {
    if (isMockUnlimitedRole(prevRole)) throw '普通管理员无权操作管理员或超级管理员';
    if (isMockUnlimitedRole(req.role)) throw '仅超级管理员可分配管理员角色';
  }
  if (prevRole === '超级管理员' && req.role !== '超级管理员') {
    throw '系统必须保留唯一的超级管理员，无法变更其角色';
  }
  if (prevRole !== '超级管理员' && req.role === '超级管理员') {
    throw '系统仅允许存在一个超级管理员';
  }
  if (prevRole !== '管理员' && req.role === '管理员') {
    const adminCount = mockAdminSnapshot.users.filter((item) => item.role === '管理员').length;
    if (adminCount >= 3) throw '系统最多仅允许存在 3 个管理员';
  }
  if (req.username === mockAdminSnapshot.operator && req.role === '封禁') {
    throw '不能封禁当前登录账号';
  }
  const changes: string[] = [];
  if (req.newPassword && req.newPassword.length > 0) {
    if (req.newPassword.length < 6) throw '新密码长度至少为 6 位';
    mockUsers.set(req.username, req.newPassword);
    changes.push('已重置密码');
  }
  const nextUnlimited = isMockUnlimitedRole(req.role);
  if (prevRole !== req.role) changes.push(`角色→${req.role}`);
  u.role = req.role;
  u.unlimited = nextUnlimited;
  u.unbindQuota = mockRoleUnbindQuota(req.role);
  if (req.role === '封禁') {
    u.status = 'disabled';
    u.online = false;
    u.virtualIp = '';
  } else {
    u.status = 'active';
  }
  if (nextUnlimited) {
    u.expiresAt = '永久有效';
    u.daysRemaining = 0;
    u.remainingBytes = 0;
  } else {
    if (typeof req.daysRemaining === 'number') {
      const clamped = Math.max(0, Math.floor(req.daysRemaining));
      if (isMockUnlimitedRole(prevRole) || clamped !== u.daysRemaining) {
        changes.push(`剩余时间→${clamped}天`);
      }
      u.daysRemaining = clamped;
      u.expiresAt = mockFormatExpiryAfterDays(clamped);
    } else if (isMockUnlimitedRole(prevRole)) {
      u.daysRemaining = 30;
      u.expiresAt = mockFormatExpiryAfterDays(30);
      changes.push('剩余时间→30天');
    }
    if (isMockUnlimitedRole(prevRole) && u.remainingBytes === 0 && req.role !== '封禁') {
      u.remainingBytes = 50 * 1024 * 1024 * 1024;
    }
  }
  if (req.username === mockSnapshot.profile.username) {
    syncMockSession(req.username, false);
  }
  pushMockAudit('编辑用户', req.username, changes.length > 0 ? changes.join('，') : '保存用户信息');
  return clone(mockAdminSnapshot);
}

export async function adminToggleUserStatus(username: string): Promise<AdminSnapshot> {
  if (isTauri()) return invoke<AdminSnapshot>('admin_toggle_user_status', { username });
  const u = mockAdminSnapshot.users.find((item) => item.username === username);
  if (!u) throw '未找到该用户';
  if (username === mockAdminSnapshot.operator) throw '不能封禁当前登录账号';
  if (u.role === '超级管理员') throw '不能封禁超级管理员账号';
  const opIsSuper = mockAdminSnapshot.operatorRole === '超级管理员';
  if (!opIsSuper && isMockUnlimitedRole(u.role)) throw '普通管理员无权操作管理员账号';
  const unban = u.role === '封禁' || u.status === 'disabled';
  if (unban) {
    u.role = '普通用户';
    u.status = 'active';
    u.unlimited = false;
    u.unbindQuota = 1;
    pushMockAudit('解除封禁', username, '已恢复为普通用户');
  } else {
    u.role = '封禁';
    u.status = 'disabled';
    u.unlimited = false;
    u.unbindQuota = 1;
    u.online = false;
    u.virtualIp = '';
    pushMockAudit('封禁账号', username, '已封禁并禁止登录');
  }
  return clone(mockAdminSnapshot);
}

export async function adminKickUser(username: string): Promise<AdminSnapshot> {
  if (isTauri()) return invoke<AdminSnapshot>('admin_kick_user', { username });
  const u = mockAdminSnapshot.users.find((item) => item.username === username);
  if (!u) throw '未找到该用户';
  const opIsSuper = mockAdminSnapshot.operatorRole === '超级管理员';
  if (!opIsSuper && isMockUnlimitedRole(u.role) && username !== mockAdminSnapshot.operator) {
    throw '普通管理员无权下线管理员或超级管理员';
  }
  u.online = false;
  u.virtualIp = '';
  pushMockAudit('强制下线', username, '已断开目标会话');
  return clone(mockAdminSnapshot);
}

export async function performCloseAction(
  action: CloseAction,
  remember: boolean,
): Promise<void> {
  if (isTauri()) {
    return invoke<void>('perform_close_action', { action, remember });
  }
  if (remember) {
    mockSnapshot.settings.closeAction = action;
    mockSnapshot.settings.rememberCloseAction = true;
  }
}

export interface ServerUpdateNotice {
  currentVersion: string;
  latestVersion: string;
  serverVersion: string;
  message: string;
}

export async function subscribeLoginStage(cb: (stage: string) => void): Promise<() => void> {
  if (!isTauri()) return () => {};
  return listen<string>('login://stage', (event) => {
    cb(event.payload);
  });
}

export async function subscribeServerUpdateNotice(
  cb: (notice: ServerUpdateNotice) => void,
): Promise<() => void> {
  if (!isTauri()) return () => {};
  return listen<ServerUpdateNotice>('server://update-available', (event) => {
    cb(event.payload);
  });
}

export async function subscribeCloseRequested(cb: () => void): Promise<() => void> {
  if (isTauri()) {
    return listen<void>('window://close-requested', () => cb());
  }
  const handler = () => cb();
  window.addEventListener('stannum:close-requested', handler);
  return () => window.removeEventListener('stannum:close-requested', handler);
}

export function closeWindow(): void {
  if (isTauri()) {
    getCurrentWindow().close().catch(() => {});
  } else if (
    ['split-rules', 'admin'].includes(
      new URLSearchParams(window.location.search).get('window') ?? '',
    )
  ) {
    window.close();
  } else if (mockSnapshot.settings.rememberCloseAction) {
    // No-op in browser preview once remembered
  } else {
    window.dispatchEvent(new CustomEvent('stannum:close-requested'));
  }
}
