<script setup lang="ts">
import { ref } from 'vue';
import { NButton, NInput } from 'naive-ui';
import type { LoginPrefs, RegisterRequest } from '../types';
import AgreementBar from './AgreementBar.vue';
import ServerHistoryInput from './ServerHistoryInput.vue';

const props = defineProps<{
  loginPrefs: LoginPrefs;
  submitting: boolean;
  invalidField: '' | 'server' | 'account' | 'activationCode' | 'agreement';
}>();

const emit = defineEmits<{
  submit: [payload: RegisterRequest];
  clearFeedback: [];
  backToLogin: [];
  openDoc: [doc: 'tos' | 'privacy'];
  removeServer: [host: string];
}>();

const server = ref(props.loginPrefs.savedServer);
const account = ref('');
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
    activationCode: activationCode.value,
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
        name="reg-server"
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
          name: 'reg-account',
          'aria-autocomplete': 'none',
        }"
        :status="invalidField === 'account' ? 'error' : undefined"
        placeholder="请输入账号"
        clearable
        @update:value="emit('clearFeedback')"
      />

      <NInput
        v-model:value="activationCode"
        type="text"
        :input-props="{
          autocomplete: 'off',
          spellcheck: 'false',
          name: 'reg-activation-code',
        }"
        :status="invalidField === 'activationCode' ? 'error' : undefined"
        placeholder="请输入激活码"
        clearable
        @update:value="emit('clearFeedback')"
      />
    </div>

    <div class="register-meta-row">
      <button type="button" class="sn-link-btn" @click="emit('backToLogin')">
        已有账号？返回登录
      </button>
    </div>

    <NButton
      class="login-submit-btn sn-btn-cta"
      type="primary"
      attr-type="submit"
      :loading="submitting"
      :disabled="submitting"
    >
      {{ submitting ? '注册中' : '注册' }}
    </NButton>

    <AgreementBar
      :checked="agreedTerms"
      :invalid="invalidField === 'agreement'"
      @update:checked="(val) => { agreedTerms = val; if (val) emit('clearFeedback'); }"
      @open-doc="(doc) => emit('openDoc', doc)"
    />
  </form>
</template>
