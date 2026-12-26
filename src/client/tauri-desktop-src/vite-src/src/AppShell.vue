<script setup lang="ts">
import { computed, nextTick, onMounted, onUnmounted, ref } from 'vue';
import { useMessage } from 'naive-ui';
import {
  changePassword,
  checkUpdate,
  connectVpn,
  disconnectVpn,
  exportLogs,
  getSnapshot,
  installUpdate,
  login,
  logout,
  register,
  removeServerHistory,
  subscribeState,
  subscribeUpdaterProgress,
  unbindDevice,
  updateSettings,
} from './api';
import AppFooter from './components/AppFooter.vue';
import DocModal from './components/DocModal.vue';
import LicenseHistoryModal from './components/LicenseHistoryModal.vue';
import LoginBackdrop from './components/LoginBackdrop.vue';
import LogoutModal from './components/LogoutModal.vue';
import SidebarPanel from './components/SidebarPanel.vue';
import UpdateModal from './components/UpdateModal.vue';
import WindowControls from './components/WindowControls.vue';
import type {
  AppSettings,
  AppSnapshot,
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
const licenseHistoryOpen = ref(false);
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

onMounted(async () => {
  snap.value = await getSnapshot();
  unlisten = await subscribeState((next) => {
    snap.value = next;
  });
  unlistenUpdater = await subscribeUpdaterProgress((ev) => {
    updateProgress.value = ev;
  });
  void handleCheckUpdate(true);
});

onUnmounted(() => {
  unlisten?.();
  unlistenUpdater?.();
});

const footerText = computed(() =>
  snap.value ? `${snap.value.about.version}-${snap.value.about.buildHash}` : '',
);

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
      loginViewRef.value?.setNotice('注册成功，请使用账号登录（Mock 初始密码 123456）', 'success');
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

async function handleUnbindDevice() {
  try {
    snap.value = await unbindDevice();
    message.warning('已解除绑定，请重启软件');
  } catch (err) {
    message.error(String(err));
  }
}

async function handleChangePassword(newPwd: string) {
  try {
    await changePassword({
      currentPassword: '',
      newPassword: newPwd,
      confirmPassword: newPwd,
    });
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
    <WindowControls />

    <template v-if="snap">
      <LoginBackdrop v-if="!snap.authenticated" />

      <LoginView
        v-if="!snap.authenticated && authView === 'login'"
        ref="loginViewRef"
        :login-prefs="snap.loginPrefs"
        @login-success="handleLogin"
        @open-register="authView = 'register'"
        @open-doc="(doc) => { docModal = doc; }"
        @remove-server="handleRemoveServer"
      />

      <RegisterView
        v-else-if="!snap.authenticated && authView === 'register'"
        ref="registerViewRef"
        :login-prefs="snap.loginPrefs"
        @register-submit="handleRegister"
        @back-to-login="authView = 'login'"
        @open-doc="(doc) => { docModal = doc; }"
        @remove-server="handleRemoveServer"
      />

      <div v-else class="main-body">
        <div class="content-drag-bar" data-tauri-drag-region />

        <SidebarPanel
          :username="snap.profile.username"
          :avatar-url="avatarUrl"
          :status="snap.connection.status"
          :uptime-sec="snap.connection.uptimeSec"
          :active-tab="activeTab"
          :logout-modal-open="logoutOpen"
          @select-tab="(tab) => { logoutOpen = false; activeTab = tab; }"
          @request-logout="logoutOpen = true"
        />

        <ConnectionView
          v-if="activeTab === 'connection'"
          :connection="snap.connection"
          :busy="vpnBusy"
          @connect="handleConnectVpn"
          @disconnect="handleDisconnectVpn"
        />

        <ProfileView
          v-else-if="activeTab === 'profile'"
          :profile="snap.profile"
          :avatar-url="avatarUrl"
          @avatar-change="(url) => { avatarUrl = url; message.success('头像已更新'); }"
          @change-password="handleChangePassword"
          @open-license-history="licenseHistoryOpen = true"
          @notify="(msg) => message.info(msg)"
        />

        <AboutView
          v-else-if="activeTab === 'about'"
          :about="snap.about"
          :settings="snap.settings"
          :device="snap.device"
          :checking-update="checkingUpdate"
          @toggle-debug="handleToggleDebug"
          @export-logs="handleExportLogs"
          @unbind-device="handleUnbindDevice"
          @check-update="handleCheckUpdate(false)"
          @copy="handleCopy"
        />

        <SettingsView
          v-else-if="activeTab === 'settings'"
          :settings="snap.settings"
          @update="handleUpdateSettings"
        />
      </div>

      <AppFooter :version-text="footerText" :seamless="!snap.authenticated" />

      <LogoutModal v-model:show="logoutOpen" @confirm="handleConfirmLogout" />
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
