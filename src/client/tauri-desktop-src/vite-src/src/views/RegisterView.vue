<script setup lang="ts">
import { ref } from 'vue';
import LoginHeader from '../components/LoginHeader.vue';
import LoginStatusBar, { type StatusTone } from '../components/LoginStatusBar.vue';
import RegisterForm from '../components/RegisterForm.vue';
import type { LoginPrefs, RegisterRequest } from '../types';

defineProps<{
  loginPrefs: LoginPrefs;
}>();

const emit = defineEmits<{
  registerSubmit: [req: RegisterRequest];
  backToLogin: [];
  openDoc: [doc: 'tos' | 'privacy'];
  removeServer: [host: string];
}>();

const statusVisible = ref(false);
const statusMessage = ref('');
const statusTone = ref<StatusTone>('info');
const submitting = ref(false);
const invalidField = ref<'' | 'server' | 'account' | 'activationCode' | 'agreement'>('');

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

async function handleSubmit(req: RegisterRequest) {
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
  if (req.account.trim().length < 3) {
    invalidField.value = 'account';
    showStatus('账号长度至少为 3 位', 'error');
    return;
  }
  if (!req.activationCode.trim()) {
    invalidField.value = 'activationCode';
    showStatus('请输入激活码', 'error');
    return;
  }
  if (!req.agreedTerms) {
    invalidField.value = 'agreement';
    showStatus('请先阅读并同意用户协议和隐私政策', 'error');
    return;
  }

  invalidField.value = '';
  submitting.value = true;
  showStatus('正在校验激活码...', 'loading');
  await new Promise((resolve) => window.setTimeout(resolve, 260));
  emit('registerSubmit', req);
}

defineExpose({
  setError(msg: string) {
    submitting.value = false;
    showStatus(msg, 'error');
  },
  setSuccess(msg: string) {
    submitting.value = false;
    showStatus(msg, 'success');
  },
});
</script>

<template>
  <div class="login-shell">
    <LoginHeader welcome="注册 Stannum SSLVPN" />

    <LoginStatusBar
      :visible="statusVisible"
      :message="statusMessage"
      :tone="statusTone"
    />

    <div class="login-main-area">
      <RegisterForm
        :login-prefs="loginPrefs"
        :submitting="submitting"
        :invalid-field="invalidField"
        @submit="handleSubmit"
        @clear-feedback="clearFeedback"
        @back-to-login="emit('backToLogin')"
        @open-doc="(doc) => emit('openDoc', doc)"
        @remove-server="(host) => emit('removeServer', host)"
      />
    </div>
  </div>
</template>
