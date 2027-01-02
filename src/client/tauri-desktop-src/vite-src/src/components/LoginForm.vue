<script setup lang="ts">
import { ref, watch } from 'vue';
import { NButton, NCheckbox, NInput } from 'naive-ui';
import { useI18n } from '../i18n';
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

const { t } = useI18n();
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
const serverDirty = ref(false);
const accountDirty = ref(false);
const passwordDirty = ref(false);

function clearSavedPasswordField() {
  password.value = '';
  passwordDirty.value = true;
  isSavedPassword.value = false;
  savedAccountSnapshot.value = '';
  savedPasswordSnapshot.value = '';
  emit('clearFeedback');
}

// React only when the specific preference value actually changes on the backend,
// never on unrelated `state://updated` snapshots such as switching UI language.
watch(
  () => props.loginPrefs.savedServer,
  (nextServer, prevServer) => {
    if (nextServer !== prevServer && !serverDirty.value) {
      server.value = nextServer;
    }
  },
);

watch(
  () => props.loginPrefs.rememberPassword,
  (nextRemember, prevRemember) => {
    if (nextRemember === prevRemember) return;
    rememberPassword.value = nextRemember;
    if (!nextRemember) {
      account.value = '';
      password.value = '';
      isSavedPassword.value = false;
      savedAccountSnapshot.value = '';
      savedPasswordSnapshot.value = '';
      accountDirty.value = false;
      passwordDirty.value = false;
    }
  },
);

watch(
  () => props.loginPrefs.autoLogin,
  (nextAutoLogin, prevAutoLogin) => {
    if (nextAutoLogin !== prevAutoLogin) {
      autoLogin.value = nextAutoLogin;
    }
  },
);

watch(
  () => props.loginPrefs.savedAccount,
  (nextAccount, prevAccount) => {
    if (
      nextAccount !== prevAccount &&
      props.loginPrefs.rememberPassword &&
      !accountDirty.value
    ) {
      account.value = nextAccount;
      if (isSavedPassword.value) savedAccountSnapshot.value = nextAccount;
    }
  },
);

watch(
  () => props.loginPrefs.savedPassword,
  (nextPassword, prevPassword) => {
    if (
      nextPassword !== prevPassword &&
      props.loginPrefs.rememberPassword &&
      !passwordDirty.value
    ) {
      password.value = nextPassword;
      if (nextPassword) {
        isSavedPassword.value = true;
        savedAccountSnapshot.value = props.loginPrefs.savedAccount;
        savedPasswordSnapshot.value = nextPassword;
      } else {
        isSavedPassword.value = false;
        savedAccountSnapshot.value = '';
        savedPasswordSnapshot.value = '';
      }
    }
  },
);

watch(
  () => props.loginPrefs.agreedTerms,
  (nextAgreed, prevAgreed) => {
    if (nextAgreed !== prevAgreed && nextAgreed) {
      agreedTerms.value = true;
    }
  },
);

function handleServerUpdate(_val: string) {
  serverDirty.value = true;
  emit('clearFeedback');
}

function handleAccountUpdate(val: string) {
  account.value = val;
  accountDirty.value = true;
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
  passwordDirty.value = true;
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
        :disabled="submitting"
        name="server"
        :placeholder="t('login.serverPlaceholder')"
        @update:value="handleServerUpdate"
        @remove="handleRemoveServer"
      />

      <NInput
        :value="account"
        type="text"
        :disabled="submitting"
        :input-props="{
          autocomplete: 'off',
          spellcheck: 'false',
          name: 'account',
          'aria-autocomplete': 'none',
        }"
        :status="invalidField === 'account' ? 'error' : undefined"
        :placeholder="t('login.accountPlaceholder')"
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
        :disabled="submitting"
        :show-password-on="isSavedPassword ? undefined : 'click'"
        :input-props="{
          autocomplete: 'current-password',
          name: 'password',
        }"
        :status="invalidField === 'password' ? 'error' : undefined"
        :placeholder="t('login.passwordPlaceholder')"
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
          :disabled="submitting"
          @update:checked="handleRememberChange"
        >
          {{ t('login.rememberPassword') }}
        </NCheckbox>
        <NCheckbox
          size="small"
          :checked="autoLogin"
          :disabled="submitting"
          @update:checked="handleAutoLoginChange"
        >
          {{ t('login.autoLogin') }}
        </NCheckbox>
      </div>
      <button type="button" class="sn-link-btn" :disabled="submitting" @click="emit('register')">
        {{ t('login.registerLink') }}
      </button>
    </div>

    <NButton
      class="login-submit-btn"
      type="primary"
      attr-type="submit"
      :loading="submitting"
      :disabled="submitting"
    >
      {{ submitting ? t('login.submitting') : t('login.submit') }}
    </NButton>

    <AgreementBar
      :checked="agreedTerms"
      :invalid="invalidField === 'agreement'"
      @update:checked="(val) => { agreedTerms = val; if (val) emit('clearFeedback'); }"
      @open-doc="(doc) => emit('openDoc', doc)"
    />
  </form>
</template>
