<script setup lang="ts">
import { ref } from 'vue';
import LoginForm from '../components/LoginForm.vue';
import LoginHeader from '../components/LoginHeader.vue';
import LoginStatusBar, { type StatusTone } from '../components/LoginStatusBar.vue';
import type { LoginPrefs, LoginRequest } from '../types';

defineProps<{
  loginPrefs: LoginPrefs;
}>();

const emit = defineEmits<{
  loginSuccess: [req: LoginRequest];
  openRegister: [];
  openDoc: [doc: 'tos' | 'privacy'];
  removeServer: [host: string];
}>();

// Status bar slot is always reserved (35px) but visually hidden until user clicks login.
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

async function handleSubmit(req: LoginRequest) {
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

  try {
    await new Promise((resolve) => window.setTimeout(resolve, 260));
    emit('loginSuccess', req);
  } catch (err) {
    submitting.value = false;
    showStatus(typeof err === 'string' ? err : '登录失败，请稍后重试', 'error');
  }
}

defineExpose({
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

    <LoginStatusBar
      :visible="statusVisible"
      :message="statusMessage"
      :tone="statusTone"
    />

    <div class="login-main-area">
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
  </div>
</template>
