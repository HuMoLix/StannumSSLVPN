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

const server = ref(props.loginPrefs.savedServer);
const account = ref('');
const password = ref('');
const rememberPassword = ref(props.loginPrefs.rememberPassword);
const autoLogin = ref(props.loginPrefs.autoLogin);
const agreedTerms = ref(props.loginPrefs.agreedTerms);

watch(
  () => [props.loginPrefs.savedServer, props.loginPrefs.agreedTerms] as const,
  ([nextServer, nextAgreed]) => {
    if (nextServer && !server.value) server.value = nextServer;
    if (nextAgreed) agreedTerms.value = true;
  },
);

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
    <div class="login-field-stack">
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
        v-model:value="account"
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
        @update:value="emit('clearFeedback')"
      />

      <NInput
        v-model:value="password"
        type="password"
        show-password-on="click"
        :input-props="{
          autocomplete: 'current-password',
          name: 'password',
        }"
        :status="invalidField === 'password' ? 'error' : undefined"
        placeholder="请输入密码"
        @update:value="emit('clearFeedback')"
      />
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
        没有账号？
      </button>
    </div>

    <NButton
      class="login-submit-btn sn-btn-cta"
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
