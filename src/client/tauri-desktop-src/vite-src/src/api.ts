import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import { getCurrentWindow } from '@tauri-apps/api/window';
import type {
  AdminSnapshot,
  AdminUserDetail,
  AppSettings,
  AppSnapshot,
  BehaviorAuditResponse,
  BehaviorRange,
  ChangePasswordRequest,
  CloseAction,
  EditUserRequest,
  ExportLogResult,
  GenerateLicensesRequest,
  LocaleSetting,
  LoginRequest,
  RegisterRequest,
  ResetUserRequest,
  ServerCertChallenge,
  TrafficAnalytics,
  TrafficRange,
  UpdateCheckResult,
  UpdateProgressEvent,
} from './types';

export const isTauri = (): boolean =>
  typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window;

const DESKTOP_ONLY_ERROR = '请在 Stannum SSLVPN 桌面客户端中运行此操作';

function requireTauri(): void {
  if (!isTauri()) {
    throw DESKTOP_ONLY_ERROR;
  }
}

export async function getSnapshot(): Promise<AppSnapshot> {
  requireTauri();
  return invoke<AppSnapshot>('get_snapshot');
}

export async function login(req: LoginRequest): Promise<AppSnapshot> {
  requireTauri();
  return invoke<AppSnapshot>('login', { req });
}

export async function restoreSession(): Promise<AppSnapshot> {
  requireTauri();
  return invoke<AppSnapshot>('restore_session');
}

export async function register(req: RegisterRequest): Promise<AppSnapshot> {
  requireTauri();
  return invoke<AppSnapshot>('register', { req });
}

export async function removeServerHistory(host: string): Promise<AppSnapshot> {
  requireTauri();
  return invoke<AppSnapshot>('remove_server_history', { host });
}

export async function trustServerCertificate(
  server: string,
  expectedSpkiSha256: string,
): Promise<AppSnapshot> {
  requireTauri();
  return invoke<AppSnapshot>('trust_server_certificate', {
    server,
    expectedSpkiSha256,
  });
}

export async function rejectServerCertificate(server: string): Promise<void> {
  requireTauri();
  return invoke<void>('reject_server_certificate', { server });
}

export async function subscribeServerCertTrust(
  cb: (challenge: ServerCertChallenge) => void,
): Promise<() => void> {
  if (!isTauri()) return () => {};
  return listen<ServerCertChallenge>('server://cert-trust-required', (event) => {
    cb(event.payload);
  });
}

export async function logout(clearSavedPassword: boolean): Promise<AppSnapshot> {
  requireTauri();
  return invoke<AppSnapshot>('logout', { clearSavedPassword });
}

export async function connectVpn(): Promise<AppSnapshot> {
  requireTauri();
  return invoke<AppSnapshot>('connect_vpn');
}

export async function disconnectVpn(): Promise<AppSnapshot> {
  requireTauri();
  return invoke<AppSnapshot>('disconnect_vpn');
}

export async function switchGateway(host: string): Promise<AppSnapshot> {
  requireTauri();
  return invoke<AppSnapshot>('switch_gateway', { host });
}

export async function updateSettings(settings: AppSettings): Promise<AppSnapshot> {
  requireTauri();
  return invoke<AppSnapshot>('update_settings', { settings });
}

export async function resetSettings(): Promise<AppSnapshot> {
  requireTauri();
  return invoke<AppSnapshot>('reset_settings');
}

export async function setLocale(locale: LocaleSetting): Promise<AppSnapshot> {
  requireTauri();
  return invoke<AppSnapshot>('set_locale', { locale });
}

export async function loadLocaleFiles(): Promise<Record<string, Record<string, string>>> {
  if (!isTauri()) return {};
  return invoke<Record<string, Record<string, string>>>('load_locale_files');
}

export async function subscribeLocaleChanged(
  cb: (locale: LocaleSetting) => void,
): Promise<() => void> {
  if (!isTauri()) return () => {};
  return listen<LocaleSetting>('locale://changed', (event) => {
    cb(event.payload);
  });
}

export async function changePassword(req: ChangePasswordRequest): Promise<void> {
  requireTauri();
  return invoke<void>('change_password', { req });
}

export async function unbindDevice(): Promise<AppSnapshot> {
  requireTauri();
  return invoke<AppSnapshot>('unbind_device');
}

export async function exportLogs(): Promise<ExportLogResult> {
  requireTauri();
  return invoke<ExportLogResult>('export_logs');
}

export async function checkUpdate(serverOverride?: string): Promise<UpdateCheckResult> {
  requireTauri();
  return invoke<UpdateCheckResult>('check_update', {
    serverOverride: serverOverride?.trim() || null,
  });
}

export async function installUpdate(): Promise<void> {
  requireTauri();
  return invoke<void>('install_update');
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
  return listen<AppSnapshot>('state://updated', (event) => {
    cb(event.payload);
  });
}

export function minimizeWindow(): void {
  if (isTauri()) {
    getCurrentWindow().minimize().catch(() => {});
  }
}

export async function getAvatar(): Promise<string | null> {
  requireTauri();
  return invoke<string | null>('get_avatar');
}

export async function pickAvatar(): Promise<string | null> {
  requireTauri();
  return invoke<string | null>('pick_avatar');
}

export async function pickExecutable(): Promise<string | null> {
  requireTauri();
  return invoke<string | null>('pick_executable');
}

export async function openSplitRulesWindow(): Promise<void> {
  requireTauri();
  return invoke<void>('open_split_rules_window');
}

export async function openAdminWindow(): Promise<void> {
  requireTauri();
  return invoke<void>('open_admin_window');
}

export async function getAdminSnapshot(): Promise<AdminSnapshot> {
  requireTauri();
  return invoke<AdminSnapshot>('get_admin_snapshot');
}

export async function subscribeAdminState(
  cb: (snapshot: AdminSnapshot) => void,
): Promise<() => void> {
  if (!isTauri()) return () => {};
  return listen<AdminSnapshot>('admin://updated', (event) => {
    cb(event.payload);
  });
}

export async function adminGenerateLicenses(
  req: GenerateLicensesRequest,
): Promise<AdminSnapshot> {
  requireTauri();
  return invoke<AdminSnapshot>('admin_generate_licenses', { req });
}

export async function adminRevokeLicense(code: string): Promise<AdminSnapshot> {
  requireTauri();
  return invoke<AdminSnapshot>('admin_revoke_license', { code });
}

export async function adminDeleteLicense(code: string): Promise<AdminSnapshot> {
  requireTauri();
  return invoke<AdminSnapshot>('admin_delete_license', { code });
}

export async function adminEditUser(req: EditUserRequest): Promise<AdminSnapshot> {
  requireTauri();
  return invoke<AdminSnapshot>('admin_edit_user', { req });
}

export async function adminGetTrafficAnalytics(range: TrafficRange): Promise<TrafficAnalytics> {
  requireTauri();
  return invoke<TrafficAnalytics>('admin_get_traffic_analytics', { range });
}

export async function adminGetBehaviorAudit(params: {
  username?: string | null;
  range: BehaviorRange;
  query?: string;
  limit?: number;
}): Promise<BehaviorAuditResponse> {
  requireTauri();
  return invoke<BehaviorAuditResponse>('admin_get_behavior_audit', {
    username: params.username && params.username !== 'all' ? params.username : null,
    range: params.range,
    query: params.query?.trim() || null,
    limit: params.limit ?? 200,
  });
}

export async function adminGetUserDetail(username: string): Promise<AdminUserDetail> {
  requireTauri();
  return invoke<AdminUserDetail>('admin_get_user_detail', { username });
}

export async function adminRevokeUserLicense(
  username: string,
  code: string,
): Promise<AdminSnapshot> {
  requireTauri();
  return invoke<AdminSnapshot>('admin_revoke_user_license', { username, code });
}

export async function adminResetUser(
  username: string,
  req: ResetUserRequest,
): Promise<AdminSnapshot> {
  requireTauri();
  return invoke<AdminSnapshot>('admin_reset_user', { username, req });
}

export async function adminToggleUserDeviceBan(
  username: string,
  deviceHash: string,
): Promise<AdminSnapshot> {
  requireTauri();
  return invoke<AdminSnapshot>('admin_toggle_user_device_ban', { username, deviceHash });
}

export async function adminRemoveUserDevice(
  username: string,
  deviceHash: string,
): Promise<AdminSnapshot> {
  requireTauri();
  return invoke<AdminSnapshot>('admin_remove_user_device', { username, deviceHash });
}

export async function adminToggleUserStatus(username: string): Promise<AdminSnapshot> {
  requireTauri();
  return invoke<AdminSnapshot>('admin_toggle_user_status', { username });
}

export async function adminKickUser(username: string): Promise<AdminSnapshot> {
  requireTauri();
  return invoke<AdminSnapshot>('admin_kick_user', { username });
}

export async function adminUpdateDns(dnsServers: string[]): Promise<AdminSnapshot> {
  requireTauri();
  return invoke<AdminSnapshot>('admin_update_dns', { dnsServers });
}

export async function performCloseAction(
  action: CloseAction,
  remember: boolean,
): Promise<void> {
  requireTauri();
  return invoke<void>('perform_close_action', { action, remember });
}

export interface ServerUpdateNotice {
  server?: string;
  currentVersion: string;
  requiredVersion?: string;
  latestVersion: string;
  minClientVersion?: string;
  serverVersion: string;
  forceUpdate: boolean;
  reason?: string | null;
  message: string;
}

export interface TunnelStageEvent {
  stage: string;
  message: string;
}

export async function subscribeLoginStage(cb: (stage: string) => void): Promise<() => void> {
  if (!isTauri()) return () => {};
  return listen<string>('login://stage', (event) => {
    cb(event.payload);
  });
}

export async function subscribeTunnelStage(
  cb: (ev: TunnelStageEvent) => void,
): Promise<() => void> {
  if (!isTauri()) return () => {};
  return listen<TunnelStageEvent>('tunnel://stage', (event) => {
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

export async function subscribeServerForceUpdate(
  cb: (notice: ServerUpdateNotice) => void,
): Promise<() => void> {
  if (!isTauri()) return () => {};
  return listen<ServerUpdateNotice>('server://force-update', (event) => {
    cb(event.payload);
  });
}

export async function subscribeCloseRequested(cb: () => void): Promise<() => void> {
  if (!isTauri()) return () => {};
  return listen<void>('window://close-requested', () => cb());
}

export function closeWindow(): void {
  if (isTauri()) {
    getCurrentWindow().close().catch(() => {});
  }
}
