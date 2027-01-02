<script setup lang="ts">
import { ref } from 'vue';
import LoginHeader from '../components/LoginHeader.vue';
import LoginStatusBar, { type StatusTone } from '../components/LoginStatusBar.vue';
import RegisterForm from '../components/RegisterForm.vue';
import { useI18n } from '../i18n';
import type { LoginPrefs, RegisterRequest } from '../types';

defineProps<{
  loginPrefs: LoginPrefs;
  versionText: string;
}>();

const emit = defineEmits<{
  registerSubmit: [req: RegisterRequest];
  backToLogin: [];
  openDoc: [doc: 'tos' | 'privacy'];
  removeServer: [host: string];
}>();

const { t } = useI18n();
const statusVisible = ref(false);
const statusMessage = ref('');
const statusTone = ref<StatusTone>('info');
const submitting = ref(false);
const invalidField = ref<'' | 'server' | 'account' | 'password' | 'activationCode' | 'agreement'>('');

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

function handleSubmit(req: RegisterRequest) {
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
  if (req.account.trim().length < 3) {
    invalidField.value = 'account';
    showStatus(t('register.errAccountMin'), 'error');
    return;
  }
  if (!req.password) {
    invalidField.value = 'password';
    showStatus(t('login.errPasswordRequired'), 'error');
    return;
  }
  if (req.password.length < 8) {
    invalidField.value = 'password';
    showStatus(t('register.errPasswordMin'), 'error');
    return;
  }
  if (!req.activationCode.trim()) {
    invalidField.value = 'activationCode';
    showStatus(t('register.errActivationRequired'), 'error');
    return;
  }
  if (!req.agreedTerms) {
    invalidField.value = 'agreement';
    showStatus(t('login.errAgreementRequired'), 'error');
    return;
  }

  invalidField.value = '';
  submitting.value = true;
  showStatus(t('register.stageVerifying'), 'loading');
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
  resetSubmitting() {
    submitting.value = false;
    statusVisible.value = false;
  },
});
</script>

<template>
  <div class="login-shell">
    <LoginHeader
      :title="t('register.title')"
      :subtitle="t('register.subtitle')"
    />

    <div class="login-center">
      <LoginStatusBar
        :visible="statusVisible"
        :message="statusMessage"
        :tone="statusTone"
      />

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

    <div class="login-version">{{ versionText }}</div>
  </div>
</template>
