export type ConnectionStatus = 'offline' | 'connecting' | 'online' | 'disconnecting';
export type TunnelMode = 'rule' | 'global';
export type ProxyMode = 'direct' | 'proxy' | 'block';
export type CloseAction = 'tray' | 'exit';
export type NavTab = 'connection' | 'profile' | 'settings' | 'about';

export interface AppSplitRule {
  id: string;
  name: string;
  applications: string;
  action: ProxyMode;
  enabled: boolean;
}

export interface GatewayOption {
  host: string;
  label: string;
  rttMs: number;
}

export interface TrafficSample {
  upKbps: number;
  downKbps: number;
}

export interface ConnectionInfo {
  status: ConnectionStatus;
  serverAddress: string;
  virtualIp: string;
  username: string;
  uptimeSec: number;
  rttMs: number | null;
  protocol: string;
  mtu: number;
  packetLossPct: number | null;
  dnsServer: string;
  routeCount: number;
  upBytes: number;
  downBytes: number;
  remainingBytes: number;
  unlimitedTraffic: boolean;
  upKbps: number;
  downKbps: number;
  history: TrafficSample[];
}

export interface LicenseKeyRecord {
  index: number;
  licenseKey: string;
  activatedAt: string;
  duration: string;
}

export type UserRole = '超级管理员' | '管理员' | 'VIP' | '普通用户' | '封禁';

export interface ProfileInfo {
  username: string;
  role: string;
  unlimitedAccess: boolean;
  activatedAt: string;
  licenseKeyMasked: string;
  licenseKeyFull: string;
  expiresAt: string;
  daysRemaining: number;
  boundDeviceCount: number;
  maxDeviceCount: number;
  licenseHistory: LicenseKeyRecord[];
}

export interface AppSettings {
  autoStart: boolean;
  autoReconnect: boolean;
  closeAction: CloseAction;
  rememberCloseAction: boolean;
  tunnelMode: TunnelMode;
  splitDefaultAction: ProxyMode;
  splitRules: AppSplitRule[];
  networkOptimizeMtu: boolean;
  tlsVerify: boolean;
  debugMode: boolean;
}

export interface DeviceInfo {
  machineId: string;
  bound: boolean;
  unbindRemaining: number;
  unbindQuota: number;
}

export interface AboutInfo {
  appName: string;
  version: string;
  buildDate: string;
  buildHash: string;
  buildHashShort: string;
  os: string;
  arch: string;
  buildMode: string;
  runtime: string;
}

export interface LoginPrefs {
  savedServer: string;
  savedAccount: string;
  savedPassword: string;
  rememberPassword: boolean;
  autoLogin: boolean;
  agreedTerms: boolean;
  serverHistory: string[];
}

export interface LoginRequest {
  server: string;
  account: string;
  password: string;
  rememberPassword: boolean;
  autoLogin: boolean;
  agreedTerms: boolean;
}

export interface RegisterRequest {
  server: string;
  account: string;
  activationCode: string;
  agreedTerms: boolean;
}

export interface ChangePasswordRequest {
  currentPassword: string;
  newPassword: string;
  confirmPassword: string;
}

export interface UpdateCheckResult {
  hasUpdate: boolean;
  currentVersion: string;
  latestVersion: string;
  notes: string;
  pubDate: string | null;
  message: string;
  configured: boolean;
}

export interface UpdateProgressEvent {
  stage: 'downloading' | 'installing' | 'restarting';
  downloaded: number;
  total: number | null;
  percent: number | null;
}

export interface ExportLogResult {
  path: string;
  lines: number;
}

export interface AppSnapshot {
  authenticated: boolean;
  connection: ConnectionInfo;
  profile: ProfileInfo;
  settings: AppSettings;
  device: DeviceInfo;
  about: AboutInfo;
  loginPrefs: LoginPrefs;
  gateways: GatewayOption[];
}

export type AdminTab = 'licenses' | 'users' | 'system' | 'audit';
export type AdminLicenseStatus = 'unused' | 'used' | 'revoked';
export type AdminUserStatus = 'active' | 'disabled';

export interface AdminLicenseItem {
  code: string;
  durationDays: number;
  quotaGb: number;
  speedLimitEnabled: boolean;
  speedLimitMbps: number | null;
  status: AdminLicenseStatus;
  usedBy: string | null;
  createdAt: string;
}

export interface AdminUserItem {
  username: string;
  role: string;
  status: AdminUserStatus;
  online: boolean;
  virtualIp: string;
  expiresAt: string;
  daysRemaining: number;
  remainingBytes: number;
  unlimited: boolean;
  unbindQuota: number;
  boundDeviceCount: number;
  maxDeviceCount: number;
}

export interface AdminSystemInfo {
  gatewayHost: string;
  protocol: string;
  uptimeText: string;
  cpuUsagePct: number;
  memoryUsedMb: number;
  memoryTotalMb: number;
  onlineTunnels: number;
  peakTunnels: number;
  totalUpKbps: number;
  totalDownKbps: number;
  todayUpBytes: number;
  todayDownBytes: number;
}

export interface AdminAuditEntry {
  id: string;
  time: string;
  operator: string;
  action: string;
  target: string;
  detail: string;
}

export interface AdminSnapshot {
  operator: string;
  operatorRole: string;
  licenses: AdminLicenseItem[];
  users: AdminUserItem[];
  system: AdminSystemInfo;
  auditLogs: AdminAuditEntry[];
}

export interface GenerateLicensesRequest {
  count: number;
  durationDays: number;
  quotaGb: number;
  speedLimitEnabled: boolean;
  speedLimitMbps: number | null;
}

export interface EditUserRequest {
  username: string;
  newPassword?: string | null;
  daysRemaining?: number | null;
  role: UserRole;
}
