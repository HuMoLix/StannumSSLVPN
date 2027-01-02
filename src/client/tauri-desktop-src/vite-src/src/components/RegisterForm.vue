<script setup lang="ts">
import { ref, watch } from 'vue';
import { LockClosedOutline } from '@vicons/ionicons5';
import { NButton, NIcon, NInput } from 'naive-ui';
import { useI18n } from '../i18n';
import type { LoginPrefs, RegisterRequest } from '../types';
import AgreementBar from './AgreementBar.vue';
import ServerHistoryInput from './ServerHistoryInput.vue';

const props = defineProps<{
  loginPrefs: LoginPrefs;
  submitting: boolean;
  invalidField: '' | 'server' | 'account' | 'password' | 'activationCode' | 'agreement';
}>();

const emit = defineEmits<{
  submit: [payload: RegisterRequest];
  clearFeedback: [];
  backToLogin: [];
  openDoc: [doc: 'tos' | 'privacy'];
  removeServer: [host: string];
}>();

const { t } = useI18n();
const server = ref(props.loginPrefs.savedServer);
watch(
  () => props.loginPrefs.savedServer,
  (nextServer) => {
    if (nextServer && nextServer !== server.value) {
      server.value = nextServer;
    }
  },
);

function handleServerUpdate(_val: string) {
  emit('clearFeedback');
}
const account = ref('');
const password = ref('');
const activationCode = ref('');
const agreedTerms = ref(false);

function handleRemoveServer(host: string) {
  if (server.value.trim().toLowerCase() === host.toLowerCase()) {
    server.value = '';
  }
  emit('removeServer', host);
}

function handleSubmit() {
  emit('submit', {
    server: server.value,
    account: account.value,
    password: password.value,
    activationCode: activationCode.value,
    agreedTerms: agreedTerms.value,
  });
}
</script>

<template>
  <form class="login-form-wrap" novalidate @submit.prevent="handleSubmit">
    <div class="login-form-card">
      <ServerHistoryInput
        v-model:value="server"
        :history="loginPrefs.serverHistory"
        :status="invalidField === 'server' ? 'error' : undefined"
        :disabled="submitting"
        name="reg-server"
        :placeholder="t('login.serverPlaceholder')"
        @update:value="handleServerUpdate"
        @remove="handleRemoveServer"
      />

      <NInput
        v-model:value="account"
        type="text"
        :disabled="submitting"
        :input-props="{
          autocomplete: 'off',
          spellcheck: 'false',
          name: 'reg-account',
          'aria-autocomplete': 'none',
        }"
        :status="invalidField === 'account' ? 'error' : undefined"
        :placeholder="t('login.accountPlaceholder')"
        clearable
        @update:value="emit('clearFeedback')"
      >
        <template #prefix>
          <span class="login-input-icon" aria-hidden="true">
            <svg width="15" height="15" viewBox="0 0 20 20" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
              <circle cx="10" cy="6.8" r="3.2" />
              <path d="M4 16.5c.8-3.1 3.1-4.8 6-4.8s5.2 1.7 6 4.8" />
            </svg>
          </span>
        </template>
      </NInput>

      <NInput
        v-model:value="password"
        type="password"
        show-password-on="click"
        :disabled="submitting"
        :input-props="{
          autocomplete: 'new-password',
          name: 'reg-password',
        }"
        :status="invalidField === 'password' ? 'error' : undefined"
        :placeholder="t('register.passwordPlaceholder')"
        @update:value="emit('clearFeedback')"
      >
        <template #prefix>
          <span class="login-input-icon" aria-hidden="true">
            <NIcon :size="15"><LockClosedOutline /></NIcon>
          </span>
        </template>
      </NInput>

      <NInput
        v-model:value="activationCode"
        type="text"
        :disabled="submitting"
        :input-props="{
          autocomplete: 'off',
          spellcheck: 'false',
          name: 'reg-activation-code',
        }"
        :status="invalidField === 'activationCode' ? 'error' : undefined"
        :placeholder="t('register.activationPlaceholder')"
        clearable
        @update:value="emit('clearFeedback')"
      >
        <template #prefix>
          <span class="login-input-icon" aria-hidden="true">
            <svg width="15" height="15" viewBox="0 0 20 20" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
              <circle cx="7" cy="10" r="3.2" />
              <path d="M10.2 10H17M14.5 10v2.5M17 10v2" />
            </svg>
          </span>
        </template>
      </NInput>
    </div>

    <div class="register-meta-row">
      <button type="button" class="sn-link-btn" @click="emit('backToLogin')">
        {{ t('register.backToLogin') }}
      </button>
    </div>

    <NButton
      class="login-submit-btn"
      type="primary"
      attr-type="submit"
      :loading="submitting"
      :disabled="submitting"
    >
      {{ submitting ? t('register.submitting') : t('register.submit') }}
    </NButton>

    <AgreementBar
      :checked="agreedTerms"
      :invalid="invalidField === 'agreement'"
      @update:checked="(val) => { agreedTerms = val; if (val) emit('clearFeedback'); }"
      @open-doc="(doc) => emit('openDoc', doc)"
    />
  </form>
</template>
