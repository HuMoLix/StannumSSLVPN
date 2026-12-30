<script setup lang="ts">
import { ref } from 'vue';
import LoginForm from '../components/LoginForm.vue';
import LoginHeader from '../components/LoginHeader.vue';
import LoginStatusBar, { type StatusTone } from '../components/LoginStatusBar.vue';
import type { LoginPrefs, LoginRequest } from '../types';

defineProps<{
  loginPrefs: LoginPrefs;
  versionText: string;
}>();

const emit = defineEmits<{
  loginSuccess: [req: LoginRequest];
  openRegister: [];
  openDoc: [doc: 'tos' | 'privacy'];
  removeServer: [host: string];
}>();

const statusVisible = ref(false);
const statusMessage = ref('');
const statusTone = ref<StatusTone>('info');
const submitting = ref(false);
const invalidField = ref<'' | 'server' | 'account' | 'password' | 'agreement'>('');

function showStatus(message: string, tone: StatusTone) {
  statusMessage.value = message;
  statusTone.value = tone;
  statusVisible.value = true;
}

function clearFeedback() {
  invalidField.value = '';
  if (statusTone.value === 'error' || statusTone.value === 'info') {
    statusVisible.value = false;
  }
}

function handleSubmit(req: LoginRequest) {
  if (submitting.value) return;

  if (!req.server.trim()) {
    invalidField.value = 'server';
    showStatus('请输入服务器地址', 'error');
    return;
  }
  if (!req.account.trim()) {
    invalidField.value = 'account';
    showStatus('请输入账号', 'error');
    return;
  }
  if (!req.password) {
    invalidField.value = 'password';
    showStatus('请输入密码', 'error');
    return;
  }
  if (!req.agreedTerms) {
    invalidField.value = 'agreement';
    showStatus('请先阅读并同意用户协议和隐私政策', 'error');
    return;
  }

  invalidField.value = '';
  submitting.value = true;
  showStatus('正在连接服务器...', 'loading');
  emit('loginSuccess', req);
}

defineExpose({
  setLoadingStage(msg: string) {
    if (submitting.value) {
      showStatus(msg, 'loading');
    }
  },
  setLoginError(msg: string) {
    submitting.value = false;
    showStatus(msg, 'error');
  },
  setNotice(msg: string, tone: StatusTone = 'success') {
    submitting.value = false;
    showStatus(msg, tone);
  },
});
</script>

<template>
  <div class="login-shell">
    <LoginHeader />

    <div class="login-center">
      <LoginStatusBar
        :visible="statusVisible"
        :message="statusMessage"
        :tone="statusTone"
      />

      <LoginForm
        :login-prefs="loginPrefs"
        :submitting="submitting"
        :invalid-field="invalidField"
        @submit="handleSubmit"
        @clear-feedback="clearFeedback"
        @register="emit('openRegister')"
        @open-doc="(doc) => emit('openDoc', doc)"
        @remove-server="(host) => emit('removeServer', host)"
      />
    </div>

    <div class="login-version">{{ versionText }}</div>
  </div>
</template>
