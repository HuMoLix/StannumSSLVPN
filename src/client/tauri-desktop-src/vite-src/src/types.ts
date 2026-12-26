export type ConnectionStatus = 'offline' | 'connecting' | 'online';
export type SplitMode = 'split' | 'global';
export type CloseAction = 'tray' | 'exit';
export type NavTab = 'connection' | 'profile' | 'settings' | 'about';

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

export interface ProfileInfo {
  username: string;
  role: string;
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
  splitMode: SplitMode;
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
