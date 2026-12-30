<script setup lang="ts">
import { ref, watch } from 'vue';
import { NButton, NCheckbox, NInput } from 'naive-ui';
import type { LoginPrefs, LoginRequest } from '../types';
import AgreementBar from './AgreementBar.vue';
import ServerHistoryInput from './ServerHistoryInput.vue';

const props = defineProps<{
  loginPrefs: LoginPrefs;
  submitting: boolean;
  invalidField: '' | 'server' | 'account' | 'password' | 'agreement';
}>();

const emit = defineEmits<{
  submit: [payload: LoginRequest];
  clearFeedback: [];
  register: [];
  openDoc: [doc: 'tos' | 'privacy'];
  removeServer: [host: string];
}>();

const initialSaved = Boolean(props.loginPrefs.rememberPassword && props.loginPrefs.savedPassword);
const server = ref(props.loginPrefs.savedServer);
const account = ref(props.loginPrefs.rememberPassword ? props.loginPrefs.savedAccount : '');
const password = ref(initialSaved ? props.loginPrefs.savedPassword : '');
const rememberPassword = ref(props.loginPrefs.rememberPassword);
const autoLogin = ref(props.loginPrefs.autoLogin);
const agreedTerms = ref(props.loginPrefs.agreedTerms);
const isSavedPassword = ref(initialSaved);
const savedAccountSnapshot = ref(initialSaved ? props.loginPrefs.savedAccount : '');
const savedPasswordSnapshot = ref(initialSaved ? props.loginPrefs.savedPassword : '');

function clearSavedPasswordField() {
  password.value = '';
  isSavedPassword.value = false;
  savedAccountSnapshot.value = '';
  savedPasswordSnapshot.value = '';
  emit('clearFeedback');
}

watch(
  () => [
    props.loginPrefs.savedServer,
    props.loginPrefs.savedAccount,
    props.loginPrefs.savedPassword,
    props.loginPrefs.rememberPassword,
    props.loginPrefs.autoLogin,
    props.loginPrefs.agreedTerms,
  ] as const,
  ([nextServer, nextAccount, nextPassword, nextRemember, nextAutoLogin, nextAgreed]) => {
    if (nextServer && !server.value) server.value = nextServer;
    rememberPassword.value = nextRemember;
    autoLogin.value = nextAutoLogin;
    if (nextRemember) {
      if (!account.value && nextAccount) account.value = nextAccount;
      if (!password.value && nextPassword) {
        password.value = nextPassword;
        isSavedPassword.value = true;
        savedAccountSnapshot.value = nextAccount;
        savedPasswordSnapshot.value = nextPassword;
      }
    } else {
      account.value = '';
      password.value = '';
      isSavedPassword.value = false;
      savedAccountSnapshot.value = '';
      savedPasswordSnapshot.value = '';
    }
    if (nextAgreed) agreedTerms.value = true;
  },
);

function handleAccountUpdate(val: string) {
  account.value = val;
  if (isSavedPassword.value && val !== savedAccountSnapshot.value) {
    clearSavedPasswordField();
    return;
  }
  emit('clearFeedback');
}

function handlePasswordKeydown(event: KeyboardEvent) {
  if (!isSavedPassword.value) return;
  if (event.key === 'Backspace' || event.key === 'Delete') {
    event.preventDefault();
    clearSavedPasswordField();
  }
}

function handlePasswordUpdate(val: string) {
  if (isSavedPassword.value) {
    if (val !== savedPasswordSnapshot.value) {
      clearSavedPasswordField();
    }
    return;
  }
  password.value = val;
  emit('clearFeedback');
}

function blockSavedClipboard(event: ClipboardEvent) {
  if (isSavedPassword.value) {
    event.preventDefault();
  }
}

function handleRememberChange(checked: boolean) {
  rememberPassword.value = checked;
  if (!checked) autoLogin.value = false;
}

function handleAutoLoginChange(checked: boolean) {
  autoLogin.value = checked;
  if (checked) rememberPassword.value = true;
}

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
    rememberPassword: rememberPassword.value,
    autoLogin: autoLogin.value,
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
        name="server"
        placeholder="请输入服务器地址"
        @update:value="emit('clearFeedback')"
        @remove="handleRemoveServer"
      />

      <NInput
        :value="account"
        type="text"
        :input-props="{
          autocomplete: 'off',
          spellcheck: 'false',
          name: 'account',
          'aria-autocomplete': 'none',
        }"
        :status="invalidField === 'account' ? 'error' : undefined"
        placeholder="请输入账号"
        clearable
        @update:value="handleAccountUpdate"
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
        :value="password"
        type="password"
        :show-password-on="isSavedPassword ? undefined : 'click'"
        :input-props="{
          autocomplete: 'current-password',
          name: 'password',
        }"
        :status="invalidField === 'password' ? 'error' : undefined"
        placeholder="请输入密码"
        @update:value="handlePasswordUpdate"
        @keydown="handlePasswordKeydown"
        @copy="blockSavedClipboard"
        @cut="blockSavedClipboard"
      >
        <template #prefix>
          <span class="login-input-icon" aria-hidden="true">
            <svg width="15" height="15" viewBox="0 0 20 20" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
              <rect x="4" y="9" width="12" height="8" rx="2" />
              <path d="M6.8 9V6.5a3.2 3.2 0 0 1 6.4 0V9" />
            </svg>
          </span>
        </template>
      </NInput>
    </div>

    <div class="login-options-row">
      <div class="login-options-left">
        <NCheckbox
          size="small"
          :checked="rememberPassword"
          @update:checked="handleRememberChange"
        >
          记住密码
        </NCheckbox>
        <NCheckbox
          size="small"
          :checked="autoLogin"
          @update:checked="handleAutoLoginChange"
        >
          自动登录
        </NCheckbox>
      </div>
      <button type="button" class="sn-link-btn" @click="emit('register')">
        注册账号
      </button>
    </div>

    <NButton
      class="login-submit-btn"
      type="primary"
      attr-type="submit"
      :loading="submitting"
      :disabled="submitting"
    >
      {{ submitting ? '登录中' : '登录' }}
    </NButton>

    <AgreementBar
      :checked="agreedTerms"
      :invalid="invalidField === 'agreement'"
      @update:checked="(val) => { agreedTerms = val; if (val) emit('clearFeedback'); }"
      @open-doc="(doc) => emit('openDoc', doc)"
    />
  </form>
</template>
