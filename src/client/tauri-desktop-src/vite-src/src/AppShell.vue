<script setup lang="ts">
import { computed, nextTick, onMounted, onUnmounted, ref } from 'vue';
import { useMessage, NSpin } from 'naive-ui';
import {
  changePassword,
  checkUpdate,
  connectVpn,
  disconnectVpn,
  exportLogs,
  getAvatar,
  getSnapshot,
  installUpdate,
  login,
  logout,
  openAdminWindow,
  openSplitRulesWindow,
  performCloseAction,
  pickAvatar,
  register,
  rejectServerCertificate,
  removeServerHistory,
  restoreSession,
  subscribeCloseRequested,
  subscribeLoginStage,
  subscribeServerCertTrust,
  subscribeServerForceUpdate,
  subscribeServerUpdateNotice,
  subscribeState,
  subscribeTunnelStage,
  subscribeUpdaterProgress,
  trustServerCertificate,
  unbindDevice,
  updateSettings,
  type TunnelStageEvent,
} from './api';
import CertTrustModal from './components/CertTrustModal.vue';
import ChangePasswordModal from './components/ChangePasswordModal.vue';
import CloseConfirmModal from './components/CloseConfirmModal.vue';
import DocModal from './components/DocModal.vue';
import LicenseHistoryModal from './components/LicenseHistoryModal.vue';
import LoginBackdrop from './components/LoginBackdrop.vue';
import LogoutModal from './components/LogoutModal.vue';
import SidebarPanel from './components/SidebarPanel.vue';
import UnbindDeviceModal from './components/UnbindDeviceModal.vue';
import UpdateDownloadDock from './components/UpdateDownloadDock.vue';
import UpdateModal from './components/UpdateModal.vue';
import WindowControls from './components/WindowControls.vue';
import { useI18n } from './i18n';
import type {
  AppSettings,
  AppSnapshot,
  ChangePasswordRequest,
  CloseAction,
  LoginRequest,
  NavTab,
  RegisterRequest,
  ServerCertChallenge,
  UpdateCheckResult,
  UpdateProgressEvent,
} from './types';
import AboutView from './views/AboutView.vue';
import ConnectionView from './views/ConnectionView.vue';
import LoginView from './views/LoginView.vue';
import ProfileView from './views/ProfileView.vue';
import RegisterView from './views/RegisterView.vue';
import SettingsView from './views/SettingsView.vue';

const message = useMessage();
const { t, syncLocaleSetting } = useI18n();
const snap = ref<AppSnapshot | null>(null);
const authView = ref<'login' | 'register'>('login');
const activeTab = ref<NavTab>('connection');
const logoutOpen = ref(false);
const closeModalOpen = ref(false);
const unbindModalOpen = ref(false);
const licenseHistoryOpen = ref(false);
const changePwdOpen = ref(false);
const vpnBusy = ref(false);
const connectStage = ref<TunnelStageEvent | null>(null);
const docModal = ref<'tos' | 'privacy' | null>(null);
const checkingUpdate = ref(false);
const updateModalOpen = ref(false);
const updateInfo = ref<UpdateCheckResult | null>(null);
const installingUpdate = ref(false);
const updateProgress = ref<UpdateProgressEvent | null>(null);
const updateError = ref('');
const avatarUrl = ref<string | null>(null);
const certChallenge = ref<ServerCertChallenge | null>(null);
const certModalOpen = ref(false);
const certModalBusy = ref(false);
const pendingLoginReq = ref<LoginRequest | null>(null);
const pendingRegisterReq = ref<RegisterRequest | null>(null);
const loginViewRef = ref<InstanceType<typeof LoginView> | null>(null);
const registerViewRef = ref<InstanceType<typeof RegisterView> | null>(null);
const restoringSession = ref(false);

let unlisten: (() => void) | undefined;
let unlistenUpdater: (() => void) | undefined;
let unlistenClose: (() => void) | undefined;
let unlistenLoginStage: (() => void) | undefined;
let unlistenTunnelStage: (() => void) | undefined;
let unlistenServerUpdate: (() => void) | undefined;
let unlistenForceUpdate: (() => void) | undefined;
let unlistenCertTrust: (() => void) | undefined;
let forceUpdateTimer: number | undefined;

onMounted(async () => {
  snap.value = await getSnapshot();
  syncLocaleSetting(snap.value.settings.language);
  avatarUrl.value = await getAvatar();
  unlisten = await subscribeState((next) => {
    snap.value = next;
    syncLocaleSetting(next.settings.language);
  });
  unlistenUpdater = await subscribeUpdaterProgress((ev) => {
    updateProgress.value = ev;
    if (ev.stage === 'error') {
      installingUpdate.value = false;
      updateError.value = ev.message;
    }
  });
  unlistenClose = await subscribeCloseRequested(() => {
    closeModalOpen.value = true;
  });
  unlistenLoginStage = await subscribeLoginStage((stage) => {
    loginViewRef.value?.setLoadingStage(stage);
  });
  unlistenTunnelStage = await subscribeTunnelStage((ev) => {
    connectStage.value = ev.stage ? ev : null;
  });
  unlistenServerUpdate = await subscribeServerUpdateNotice((notice) => {
    if (notice.message) {
      message.warning(notice.message, { duration: 6000 });
    }
  });
  unlistenForceUpdate = await subscribeServerForceUpdate((notice) => {
    const tip = notice.message || t('login.errClientOutdated');
    loginViewRef.value?.setLoginError(tip);
    if (forceUpdateTimer !== undefined) {
      window.clearTimeout(forceUpdateTimer);
    }
    forceUpdateTimer = window.setTimeout(() => {
      forceUpdateTimer = undefined;
      updateInfo.value = null;
      updateError.value = '';
      updateProgress.value = null;
      void handleCheckUpdate(true, notice.server);
    }, 1500);
  });
  unlistenCertTrust = await subscribeServerCertTrust((challenge) => {
    certChallenge.value = challenge;
    certModalOpen.value = true;
    certModalBusy.value = false;
  });
  if (!snap.value.authenticated && snap.value.loginPrefs.autoLogin) {
    restoringSession.value = true;
    try {
      const next = await restoreSession();
      snap.value = next;
      syncLocaleSetting(next.settings.language);
      if (next.authenticated) {
        activeTab.value = 'connection';
      }
    } catch (err) {
      const msg = typeof err === 'string' ? err : '';
      restoringSession.value = false;
      await nextTick();
      if (msg) {
        loginViewRef.value?.setLoginError(msg);
      }
    } finally {
      restoringSession.value = false;
    }
  }
});

onUnmounted(() => {
  if (forceUpdateTimer !== undefined) {
    window.clearTimeout(forceUpdateTimer);
  }
  unlisten?.();
  unlistenUpdater?.();
  unlistenClose?.();
  unlistenLoginStage?.();
  unlistenTunnelStage?.();
  unlistenServerUpdate?.();
  unlistenForceUpdate?.();
  unlistenCertTrust?.();
});

const footerText = computed(() =>
  snap.value ? `${snap.value.about.version}-${snap.value.about.buildHashShort}` : '',
);

const enabledSplitRuleCount = computed(() =>
  snap.value ? snap.value.settings.splitRules.filter((r) => r.enabled).length : 0,
);

async function handleOpenSplitRules() {
  try {
    await openSplitRulesWindow();
  } catch (err) {
    message.error(typeof err === 'string' ? err : t('conn.toastSplitRulesFailed'));
  }
}

async function handleOpenAdmin() {
  try {
    await openAdminWindow();
  } catch (err) {
    message.error(typeof err === 'string' ? err : t('conn.toastAdminFailed'));
  }
}

async function handleLogin(req: LoginRequest) {
  pendingLoginReq.value = req;
  pendingRegisterReq.value = null;
  try {
    const next = await login(req);
    pendingLoginReq.value = null;
    snap.value = next;
    activeTab.value = 'connection';
    authView.value = 'login';
  } catch (err) {
    const msg = typeof err === 'string' ? err : t('login.errFailed');
    if (msg === '__CERT_TRUST_REQUIRED__') {
      loginViewRef.value?.resetSubmitting();
      return;
    }
    pendingLoginReq.value = null;
    loginViewRef.value?.setLoginError(msg);
  }
}

async function handleRegister(req: RegisterRequest) {
  pendingRegisterReq.value = req;
  pendingLoginReq.value = null;
  try {
    const next = await register(req);
    pendingRegisterReq.value = null;
    snap.value = next;
    registerViewRef.value?.setSuccess(t('register.successRedirect'));
    window.setTimeout(async () => {
      authView.value = 'login';
      await nextTick();
      loginViewRef.value?.setNotice(t('register.successNotice'), 'success');
    }, 550);
  } catch (err) {
    const msg = typeof err === 'string' ? err : t('register.errFailed');
    if (msg === '__CERT_TRUST_REQUIRED__') {
      registerViewRef.value?.resetSubmitting();
      return;
    }
    pendingRegisterReq.value = null;
    registerViewRef.value?.setError(msg);
  }
}

async function handleTrustCert(challenge: ServerCertChallenge) {
  if (certModalBusy.value) return;
  certModalBusy.value = true;
  try {
    snap.value = await trustServerCertificate(challenge.server, challenge.spkiSha256);
    certModalOpen.value = false;
    certChallenge.value = null;
    if (challenge.mode === 'register' && pendingRegisterReq.value) {
      const req = { ...pendingRegisterReq.value, server: challenge.server };
      await handleRegister(req);
    } else if (pendingLoginReq.value) {
      const req = { ...pendingLoginReq.value, server: challenge.server };
      await handleLogin(req);
    }
  } catch (err) {
    message.error(typeof err === 'string' ? err : t('certTrust.saveFailed'));
  } finally {
    certModalBusy.value = false;
  }
}

async function handleRejectCert(challenge: ServerCertChallenge | null) {
  certModalOpen.value = false;
  certChallenge.value = null;
  certModalBusy.value = false;
  pendingLoginReq.value = null;
  pendingRegisterReq.value = null;
  if (challenge) {
    await rejectServerCertificate(challenge.server).catch(() => {});
  }
  const msg = t('certTrust.rejectedToast');
  if (authView.value === 'register') {
    registerViewRef.value?.setError(msg);
  } else {
    loginViewRef.value?.setLoginError(msg);
  }
}

async function handleRemoveServer(host: string) {
  snap.value = await removeServerHistory(host);
  message.info(t('login.historyDeleted', { host }));
}

async function handleConnectVpn() {
  if (vpnBusy.value) return;
  vpnBusy.value = true;
  connectStage.value = {
    stage: 'checking_adapter',
    message: t('conn.stageCheckingAdapter'),
  };
  try {
    snap.value = await connectVpn();
    message.success(t('conn.toastConnected'));
  } catch (err) {
    message.error(typeof err === 'string' ? err : t('conn.toastConnectFailed'));
  } finally {
    connectStage.value = null;
    vpnBusy.value = false;
  }
}

async function handleDisconnectVpn() {
  if (vpnBusy.value) return;
  vpnBusy.value = true;
  try {
    snap.value = await disconnectVpn();
    message.info(t('conn.toastDisconnected'));
  } catch (err) {
    message.error(typeof err === 'string' ? err : t('conn.toastDisconnectFailed'));
  } finally {
    vpnBusy.value = false;
  }
}

async function handleConfirmLogout() {
  snap.value = await logout(false);
  logoutOpen.value = false;
  authView.value = 'login';
}

async function handleUpdateSettings(nextSettings: AppSettings) {
  try {
    snap.value = await updateSettings(nextSettings);
  } catch (err) {
    message.error(typeof err === 'string' ? err : t('settings.saveFailed'));
  }
}

async function handleToggleDebug() {
  if (!snap.value) return;
  snap.value = await updateSettings({
    ...snap.value.settings,
    debugMode: !snap.value.settings.debugMode,
  });
}

async function handleExportLogs() {
  try {
    const res = await exportLogs();
    message.success(t('about.logsExported', { path: res.path }));
  } catch (err) {
    message.error(String(err));
  }
}

async function handleConfirmClose(action: CloseAction, remember: boolean) {
  closeModalOpen.value = false;
  try {
    await performCloseAction(action, remember);
    if (remember && snap.value) {
      snap.value = {
        ...snap.value,
        settings: {
          ...snap.value.settings,
          closeAction: action,
          rememberCloseAction: true,
        },
      };
    }
    if (action === 'tray') {
      message.info(t('closeConfirm.hiddenToast'));
    }
  } catch (err) {
    message.error(typeof err === 'string' ? err : t('closeConfirm.failed'));
  }
}

async function handlePickAvatar() {
  try {
    const nextUrl = await pickAvatar();
    if (nextUrl) {
      avatarUrl.value = nextUrl;
      message.success(t('profile.toastAvatarUpdated'));
    }
  } catch (err) {
    message.error(typeof err === 'string' ? err : t('profile.toastAvatarFailed'));
  }
}

async function handleUnbindDevice() {
  try {
    snap.value = await unbindDevice();
    unbindModalOpen.value = false;
    message.warning(t('unbind.success'));
  } catch (err) {
    unbindModalOpen.value = false;
    message.error(String(err));
  }
}

async function handleChangePassword(req: ChangePasswordRequest) {
  try {
    await changePassword(req);
    changePwdOpen.value = false;
    message.success(t('changePwd.success'));
  } catch (err) {
    message.error(typeof err === 'string' ? err : t('changePwd.failed'));
  }
}

async function handleCheckUpdate(fromForceUpdate = false, serverOverride?: string) {
  if (checkingUpdate.value) return;
  checkingUpdate.value = true;
  updateError.value = '';
  updateProgress.value = null;
  try {
    const res = await checkUpdate(serverOverride);
    if (res.shouldCloseModal) {
      updateModalOpen.value = false;
      updateInfo.value = null;
      if (!fromForceUpdate) {
        message.success(res.message);
      } else if (res.message) {
        loginViewRef.value?.setNotice(res.message, 'success');
      }
      return;
    }
    updateInfo.value = res;
    updateModalOpen.value = true;
  } catch (err) {
    const msg = typeof err === 'string' ? err : t('update.checkFailed');
    updateModalOpen.value = false;
    message.error(msg);
  } finally {
    checkingUpdate.value = false;
  }
}

async function handleInstallUpdate() {
  if (installingUpdate.value) return;
  installingUpdate.value = true;
  updateError.value = '';
  updateProgress.value = {
    stage: 'connecting',
    source: 'github',
    downloaded: 0,
    total: null,
    percent: null,
    targetVersion: updateInfo.value?.latestVersion ?? '',
    message: t('update.stageConnecting'),
  };
  try {
    await installUpdate();
  } catch (err) {
    installingUpdate.value = false;
    updateError.value = typeof err === 'string' ? err : t('update.installFailed');
  }
}

function handleCopy(text: string, label: string) {
  navigator.clipboard
    ?.writeText(text)
    .then(() => message.success(t('common.copied', { label })))
    .catch(() => message.error(t('common.copyFailed')));
}
</script>

<template>
  <div class="sn-window">
    <template v-if="snap">
      <LoginBackdrop v-if="!snap.authenticated" />

      <div
        v-if="!snap.authenticated && restoringSession"
        style="position: relative; z-index: 2; width: 100%; height: 100%; display: flex; align-items: center; justify-content: center;"
      >
        <NSpin size="large" />
      </div>

      <LoginView
        v-else-if="!snap.authenticated && authView === 'login'"
        ref="loginViewRef"
        :login-prefs="snap.loginPrefs"
        :version-text="footerText"
        @login-success="handleLogin"
        @open-register="authView = 'register'"
        @open-doc="(doc) => { docModal = doc; }"
        @remove-server="handleRemoveServer"
      />

      <RegisterView
        v-else-if="!snap.authenticated && authView === 'register'"
        ref="registerViewRef"
        :login-prefs="snap.loginPrefs"
        :version-text="footerText"
        @register-submit="handleRegister"
        @back-to-login="authView = 'login'"
        @open-doc="(doc) => { docModal = doc; }"
        @remove-server="handleRemoveServer"
      />

      <div v-else class="main-body">
        <SidebarPanel
          :username="snap.profile.username"
          :role="snap.profile.role"
          :avatar-url="avatarUrl"
          :status="snap.connection.status"
          :active-tab="activeTab"
          :version-text="footerText"
          @select-tab="(tab) => { logoutOpen = false; activeTab = tab; }"
          @open-admin="handleOpenAdmin"
          @request-logout="logoutOpen = true"
        />

        <main class="main-content">
          <div class="content-drag-bar" data-tauri-drag-region>
            <WindowControls />
          </div>

          <div class="main-view-stage">
            <ConnectionView
              v-if="activeTab === 'connection'"
              :connection="snap.connection"
              :tunnel-mode="snap.settings.tunnelMode"
              :tunnel-engine="snap.settings.tunnelEngine"
              :split-rules-count="enabledSplitRuleCount"
              :split-default-action="snap.settings.splitDefaultAction"
              :busy="vpnBusy"
              :connect-stage="connectStage"
              @connect="handleConnectVpn"
              @disconnect="handleDisconnectVpn"
              @copy="handleCopy"
              @open-split-rules="handleOpenSplitRules"
            />

            <ProfileView
              v-else-if="activeTab === 'profile'"
              :profile="snap.profile"
              :machine-id="snap.device.machineId"
              :avatar-url="avatarUrl"
              @avatar-change="(url) => { avatarUrl = url; message.success(t('profile.toastAvatarUpdated')); }"
              @pick-avatar="handlePickAvatar"
              @open-change-password="changePwdOpen = true"
              @open-license-history="licenseHistoryOpen = true"
              @copy="handleCopy"
            />

            <AboutView
              v-else-if="activeTab === 'about'"
              :about="snap.about"
              :settings="snap.settings"
              :device="snap.device"
              :checking-update="checkingUpdate"
              @toggle-debug="handleToggleDebug"
              @export-logs="handleExportLogs"
              @unbind-device="unbindModalOpen = true"
              @check-update="handleCheckUpdate(false)"
              @copy="handleCopy"
            />

            <SettingsView
              v-else-if="activeTab === 'settings'"
              :settings="snap.settings"
              :connection-status="snap.connection.status"
              @update="handleUpdateSettings"
              @open-split-rules="handleOpenSplitRules"
            />
          </div>
        </main>
      </div>

      <LogoutModal v-model:show="logoutOpen" @confirm="handleConfirmLogout" />
      <CloseConfirmModal v-model:show="closeModalOpen" @choose="handleConfirmClose" />
      <UnbindDeviceModal
        v-model:show="unbindModalOpen"
        :unbind-quota="snap.device.unbindQuota"
        @confirm="handleUnbindDevice"
      />
      <ChangePasswordModal v-model:show="changePwdOpen" @submit="handleChangePassword" />
      <LicenseHistoryModal
        v-model:show="licenseHistoryOpen"
        :records="snap.profile.licenseHistory"
        @copy="handleCopy"
      />
      <UpdateModal
        v-model:show="updateModalOpen"
        :checking="checkingUpdate"
        :update-info="updateInfo"
        :installing="installingUpdate"
        :progress="updateProgress"
        :error-msg="updateError"
        @confirm="handleInstallUpdate"
      />
      <UpdateDownloadDock
        :progress="updateProgress"
        @dismiss="() => { updateProgress = null; }"
      />
      <DocModal :doc="docModal" @close="docModal = null" />
      <CertTrustModal
        :show="certModalOpen"
        :challenge="certChallenge"
        :busy="certModalBusy"
        @trust="handleTrustCert"
        @reject="handleRejectCert"
        @copy="handleCopy"
      />
    </template>
  </div>
</template>
