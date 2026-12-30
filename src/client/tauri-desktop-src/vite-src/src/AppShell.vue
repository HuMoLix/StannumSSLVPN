<script setup lang="ts">
import { computed, nextTick, onMounted, onUnmounted, ref } from 'vue';
import { useMessage } from 'naive-ui';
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
  removeServerHistory,
  subscribeCloseRequested,
  subscribeLoginStage,
  subscribeServerUpdateNotice,
  subscribeState,
  subscribeUpdaterProgress,
  unbindDevice,
  updateSettings,
} from './api';
import ChangePasswordModal from './components/ChangePasswordModal.vue';
import CloseConfirmModal from './components/CloseConfirmModal.vue';
import DocModal from './components/DocModal.vue';
import LicenseHistoryModal from './components/LicenseHistoryModal.vue';
import LoginBackdrop from './components/LoginBackdrop.vue';
import LogoutModal from './components/LogoutModal.vue';
import SidebarPanel from './components/SidebarPanel.vue';
import UnbindDeviceModal from './components/UnbindDeviceModal.vue';
import UpdateModal from './components/UpdateModal.vue';
import WindowControls from './components/WindowControls.vue';
import type {
  AppSettings,
  AppSnapshot,
  ChangePasswordRequest,
  CloseAction,
  LoginRequest,
  NavTab,
  RegisterRequest,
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
const snap = ref<AppSnapshot | null>(null);
const authView = ref<'login' | 'register'>('login');
const activeTab = ref<NavTab>('connection');
const logoutOpen = ref(false);
const closeModalOpen = ref(false);
const unbindModalOpen = ref(false);
const licenseHistoryOpen = ref(false);
const changePwdOpen = ref(false);
const vpnBusy = ref(false);
const docModal = ref<'tos' | 'privacy' | null>(null);
const checkingUpdate = ref(false);
const updateModalOpen = ref(false);
const updateInfo = ref<UpdateCheckResult | null>(null);
const installingUpdate = ref(false);
const updateProgress = ref<UpdateProgressEvent | null>(null);
const updateError = ref('');
const avatarUrl = ref<string | null>(null);
const loginViewRef = ref<InstanceType<typeof LoginView> | null>(null);
const registerViewRef = ref<InstanceType<typeof RegisterView> | null>(null);

let unlisten: (() => void) | undefined;
let unlistenUpdater: (() => void) | undefined;
let unlistenClose: (() => void) | undefined;
let unlistenLoginStage: (() => void) | undefined;
let unlistenServerUpdate: (() => void) | undefined;

onMounted(async () => {
  snap.value = await getSnapshot();
  avatarUrl.value = await getAvatar();
  unlisten = await subscribeState((next) => {
    snap.value = next;
  });
  unlistenUpdater = await subscribeUpdaterProgress((ev) => {
    updateProgress.value = ev;
  });
  unlistenClose = await subscribeCloseRequested(() => {
    closeModalOpen.value = true;
  });
  unlistenLoginStage = await subscribeLoginStage((stage) => {
    loginViewRef.value?.setLoadingStage(stage);
  });
  unlistenServerUpdate = await subscribeServerUpdateNotice((notice) => {
    if (notice.message) {
      message.warning(notice.message, { duration: 6000 });
    }
  });
  void handleCheckUpdate(true);
});

onUnmounted(() => {
  unlisten?.();
  unlistenUpdater?.();
  unlistenClose?.();
  unlistenLoginStage?.();
  unlistenServerUpdate?.();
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
    message.error(typeof err === 'string' ? err : '打开规则代理窗口失败');
  }
}

async function handleOpenAdmin() {
  try {
    await openAdminWindow();
  } catch (err) {
    message.error(typeof err === 'string' ? err : '打开管理面板失败');
  }
}

async function handleLogin(req: LoginRequest) {
  try {
    const next = await login(req);
    snap.value = next;
    activeTab.value = 'connection';
    authView.value = 'login';
  } catch (err) {
    const msg = typeof err === 'string' ? err : '登录失败，请稍后重试';
    loginViewRef.value?.setLoginError(msg);
  }
}

async function handleRegister(req: RegisterRequest) {
  try {
    const next = await register(req);
    snap.value = next;
    registerViewRef.value?.setSuccess('激活注册成功，正在返回登录...');
    window.setTimeout(async () => {
      authView.value = 'login';
      await nextTick();
      loginViewRef.value?.setNotice('注册成功，请使用账号登录', 'success');
    }, 550);
  } catch (err) {
    const msg = typeof err === 'string' ? err : '注册失败，请稍后重试';
    registerViewRef.value?.setError(msg);
  }
}

async function handleRemoveServer(host: string) {
  snap.value = await removeServerHistory(host);
  message.info(`已删除历史服务器：${host}`);
}

async function handleConnectVpn() {
  if (vpnBusy.value) return;
  vpnBusy.value = true;
  try {
    snap.value = await connectVpn();
    message.success('已建立 VPN 连接');
  } catch (err) {
    message.error(typeof err === 'string' ? err : '连接失败');
  } finally {
    vpnBusy.value = false;
  }
}

async function handleDisconnectVpn() {
  if (vpnBusy.value) return;
  vpnBusy.value = true;
  try {
    snap.value = await disconnectVpn();
    message.info('已断开 VPN 连接');
  } catch (err) {
    message.error(typeof err === 'string' ? err : '断开失败');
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
    message.error(typeof err === 'string' ? err : '保存设置失败');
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
    message.success(`日志已导出：${res.path}`);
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
      message.info('已隐藏至系统托盘');
    }
  } catch (err) {
    message.error(typeof err === 'string' ? err : '执行关闭操作失败');
  }
}

async function handlePickAvatar() {
  try {
    const nextUrl = await pickAvatar();
    if (nextUrl) {
      avatarUrl.value = nextUrl;
      message.success('头像已更新');
    }
  } catch (err) {
    message.error(typeof err === 'string' ? err : '修改头像失败');
  }
}

async function handleUnbindDevice() {
  try {
    snap.value = await unbindDevice();
    unbindModalOpen.value = false;
    message.warning('已解除绑定，请重启软件');
  } catch (err) {
    unbindModalOpen.value = false;
    message.error(String(err));
  }
}

async function handleChangePassword(req: ChangePasswordRequest) {
  try {
    await changePassword(req);
    changePwdOpen.value = false;
    message.success('密码已更改');
  } catch (err) {
    message.error(typeof err === 'string' ? err : '密码更改失败');
  }
}

async function handleCheckUpdate(silent = false) {
  if (checkingUpdate.value) return;
  checkingUpdate.value = true;
  try {
    const res = await checkUpdate();
    if (res.hasUpdate) {
      updateInfo.value = res;
      updateError.value = '';
      updateProgress.value = null;
      updateModalOpen.value = true;
    } else if (!silent) {
      if (!res.configured) {
        message.warning(res.message);
      } else {
        message.success(res.message);
      }
    }
  } catch (err) {
    if (!silent) {
      message.error(typeof err === 'string' ? err : '检查更新失败，请稍后重试');
    }
  } finally {
    checkingUpdate.value = false;
  }
}

async function handleInstallUpdate() {
  if (installingUpdate.value) return;
  installingUpdate.value = true;
  updateError.value = '';
  updateProgress.value = { stage: 'downloading', downloaded: 0, total: null, percent: 0 };
  try {
    await installUpdate();
  } catch (err) {
    installingUpdate.value = false;
    updateError.value = typeof err === 'string' ? err : '下载或安装更新失败';
  }
}

function handleCopy(text: string, label: string) {
  navigator.clipboard
    ?.writeText(text)
    .then(() => message.success(`已复制${label}`))
    .catch(() => message.error('复制失败'));
}
</script>

<template>
  <div class="sn-window">
    <template v-if="snap">
      <LoginBackdrop v-if="!snap.authenticated" />

      <LoginView
        v-if="!snap.authenticated && authView === 'login'"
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
              :split-rules-count="enabledSplitRuleCount"
              :split-default-action="snap.settings.splitDefaultAction"
              :busy="vpnBusy"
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
              @avatar-change="(url) => { avatarUrl = url; message.success('头像已更新'); }"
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
        :update-info="updateInfo"
        :installing="installingUpdate"
        :progress="updateProgress"
        :error-msg="updateError"
        @confirm="handleInstallUpdate"
      />
      <DocModal :doc="docModal" @close="docModal = null" />
    </template>
  </div>
</template>
