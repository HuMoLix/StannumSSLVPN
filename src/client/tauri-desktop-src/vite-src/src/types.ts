export type ConnectionStatus = 'offline' | 'connecting' | 'online' | 'disconnecting';
export type TunnelMode = 'rule' | 'global';
export type TunnelEngine = 'stp1' | 'wireGuardObfs';
export type ProxyMode = 'direct' | 'proxy' | 'block';
export type CloseAction = 'tray' | 'exit';
export type LocaleSetting = 'system' | 'zh-CN' | 'zh-TW' | 'en-US' | 'ja-JP';
export type ResolvedLocale = 'zh-CN' | 'zh-TW' | 'en-US' | 'ja-JP';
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
  speedLimitMbs?: number | null;
  activatedAt: string;
  licenseKeyMasked: string;
  licenseKeyFull: string;
  expiresAt: string;
  daysRemaining: number;
  boundDeviceCount: number;
  maxDeviceCount: number;
  licenseHistory: LicenseKeyRecord[];
}

export interface TrustedServerCert {
  server: string;
  serverName: string;
  subject: string;
  issuer: string;
  notBefore: string;
  notAfter: string;
  certSha256: string;
  spkiSha256: string;
  fingerprintDisplay: string;
  trustedAtUnix: number;
}

export interface ServerCertChallenge {
  mode: 'login' | 'register';
  server: string;
  serverName: string;
  subject: string;
  issuer: string;
  notBefore: string;
  notAfter: string;
  sans: string[];
  certSha256: string;
  spkiSha256: string;
  fingerprintDisplay: string;
}

export interface AppSettings {
  autoStart: boolean;
  autoReconnect: boolean;
  closeAction: CloseAction;
  rememberCloseAction: boolean;
  tunnelMode: TunnelMode;
  tunnelEngine: TunnelEngine;
  splitDefaultAction: ProxyMode;
  splitRules: AppSplitRule[];
  networkOptimizeMtu: boolean;
  tlsVerify: boolean;
  tlsCertSha256?: string | null;
  tlsSpkiSha256?: string | null;
  debugMode: boolean;
  language: LocaleSetting;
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
  password: string;
  activationCode: string;
  agreedTerms: boolean;
}

export interface ChangePasswordRequest {
  currentPassword: string;
  newPassword: string;
  confirmPassword: string;
}

export interface UpdateCheckResult {
  action: 'none' | 'compatible' | 'upgrade' | 'downgrade';
  shouldCloseModal: boolean;
  hasUpdate: boolean;
  forceUpdate: boolean;
  forceUpdateReason: string | null;
  currentVersion: string;
  latestVersion: string;
  requiredVersion: string;
  serverVersion: string;
  serverDownloadAvailable: boolean;
  notes: string;
  pubDate: string | null;
  message: string;
  configured: boolean;
}

export interface UpdateProgressEvent {
  stage: 'checking' | 'connecting' | 'downloading' | 'fallback' | 'installing' | 'error' | 'restarting';
  source: string;
  downloaded: number;
  total: number | null;
  percent: number | null;
  targetVersion: string;
  message: string;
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
  trustedServers: TrustedServerCert[];
}

export type AdminTab = 'licenses' | 'users' | 'system' | 'behavior' | 'audit';
export type AdminLicenseStatus = 'unused' | 'used' | 'revoked';
export type AdminUserStatus = 'active' | 'disabled';

export interface AdminLicenseItem {
  code: string;
  durationDays: number;
  quotaGb: number;
  unlimitedDuration: boolean;
  unlimitedTraffic: boolean;
  status: AdminLicenseStatus;
  usedBy: string | null;
  usedAt?: string | null;
  revokedAt?: string | null;
  createdAt: string;
}

export interface AdminUserDevice {
  deviceName: string;
  loginIp: string;
  isActived: boolean;
  isBanned: boolean;
  deviceHash: string;
  boundAt: string;
  lastSeenAt: string;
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
  speedLimitMbs?: number | null;
  speedLimitOverrideMbs?: number | null;
  roleDefaultSpeedMbs?: number | null;
  unbindQuota: number;
  boundDeviceCount: number;
  maxDeviceCount: number;
}

export interface AdminUserDetail {
  user: AdminUserItem;
  devices: AdminUserDevice[];
  licenses: AdminLicenseItem[];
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
  dnsServers: string[];
}

export type TrafficRange = '1m' | '15m' | '1h' | '24h' | '7d' | '30d' | '1y';

export interface TrafficPoint {
  tsUnix: number;
  rxBytes: number;
  txBytes: number;
}

export interface ClientTrafficShare {
  username: string;
  machineId: string;
  deviceName: string;
  rxBytes: number;
  txBytes: number;
  totalBytes: number;
  sharePct: number;
}

export interface TrafficAnalytics {
  range: TrafficRange;
  bucketSecs: number;
  totalRxBytes: number;
  totalTxBytes: number;
  points: TrafficPoint[];
  topClients: ClientTrafficShare[];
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
  unlimitedDuration: boolean;
  unlimitedTraffic: boolean;
}

export interface EditUserRequest {
  username: string;
  newPassword?: string | null;
  daysRemaining?: number | null;
  role: UserRole;
  speedLimitOverrideMbs?: number | null;
}

export interface ResetUserRequest {
  resetTraffic: boolean;
  resetDuration: boolean;
  resetDevices: boolean;
}

export type BehaviorRange = '5m' | '1h' | '24h' | '7d' | '30d';

export interface BehaviorAuditItem {
  id: number;
  tsUnix: number;
  timeText: string;
  username: string;
  machineId: string;
  deviceName: string;
  appName: string;
  pid: number;
  protocol: string;
  srcIp: string;
  dstIp: string;
  rxBytes: number;
  txBytes: number;
  cpuPct: number;
  memMb: number;
  clientCpuPct: number;
  clientMemUsedMb: number;
  clientMemTotalMb: number;
}

export interface BehaviorAuditClientSummary {
  username: string;
  machineId: string;
  deviceName: string;
  online: boolean;
  totalRxBytes: number;
  totalTxBytes: number;
  clientCpuPct: number;
  clientMemUsedMb: number;
  clientMemTotalMb: number;
  lastSeenUnix: number;
}

export interface BehaviorAuditResponse {
  range: BehaviorRange;
  totalRecords: number;
  totalRxBytes: number;
  totalTxBytes: number;
  avgCpuPct: number;
  avgMemMb: number;
  clients: BehaviorAuditClientSummary[];
  records: BehaviorAuditItem[];
}
