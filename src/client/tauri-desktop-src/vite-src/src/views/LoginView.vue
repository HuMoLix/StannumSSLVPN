<script setup lang="ts">
import { ref } from 'vue';
import LoginForm from '../components/LoginForm.vue';
import LoginHeader from '../components/LoginHeader.vue';
import LoginStatusBar, { type StatusTone } from '../components/LoginStatusBar.vue';
import { useI18n } from '../i18n';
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

const { t } = useI18n();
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
    showStatus(t('login.errServerRequired'), 'error');
    return;
  }
  if (!req.account.trim()) {
    invalidField.value = 'account';
    showStatus(t('login.errAccountRequired'), 'error');
    return;
  }
  if (!req.password) {
    invalidField.value = 'password';
    showStatus(t('login.errPasswordRequired'), 'error');
    return;
  }
  if (!req.agreedTerms) {
    invalidField.value = 'agreement';
    showStatus(t('login.errAgreementRequired'), 'error');
    return;
  }

  invalidField.value = '';
  submitting.value = true;
  showStatus(t('login.stageCheckingServer'), 'loading');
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
  resetSubmitting() {
    submitting.value = false;
    statusVisible.value = false;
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
