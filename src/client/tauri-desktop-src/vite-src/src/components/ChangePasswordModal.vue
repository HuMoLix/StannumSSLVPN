<script setup lang="ts">
import { ref, watch } from 'vue';
import { NButton, NInput, NModal } from 'naive-ui';
import type { ChangePasswordRequest } from '../types';

const props = defineProps<{
  show: boolean;
}>();

const emit = defineEmits<{
  'update:show': [value: boolean];
  submit: [req: ChangePasswordRequest];
}>();

const newPassword = ref('');
const confirmPassword = ref('');
const errorMsg = ref('');

watch(
  () => props.show,
  (val) => {
    if (val) {
      newPassword.value = '';
      confirmPassword.value = '';
      errorMsg.value = '';
    }
  },
);

function handleSubmit() {
  if (newPassword.value.length < 8) {
    errorMsg.value = '新密码长度至少为 8 位';
    return;
  }
  const hasAlpha = /[a-zA-Z]/.test(newPassword.value);
  const hasDigit = /\d/.test(newPassword.value);
  if (!(hasAlpha && hasDigit)) {
    errorMsg.value = '新密码需同时包含英文字母与数字';
    return;
  }
  if (newPassword.value !== confirmPassword.value) {
    errorMsg.value = '两次输入的新密码不一致';
    return;
  }
  errorMsg.value = '';
  emit('submit', {
    currentPassword: '',
    newPassword: newPassword.value,
    confirmPassword: confirmPassword.value,
  });
}
</script>

<template>
  <NModal
    :show="show"
    :mask-closable="true"
    @update:show="(val) => emit('update:show', val)"
  >
    <div class="sn-modal-card">
      <div class="sn-modal-header">
        <span>修改登录密码</span>
        <button
          type="button"
          class="sn-modal-close"
          aria-label="关闭"
          @click="emit('update:show', false)"
        >
          <svg width="14" height="14" viewBox="0 0 12 12" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round">
            <line x1="2.5" y1="2.5" x2="9.5" y2="9.5" />
            <line x1="9.5" y1="2.5" x2="2.5" y2="9.5" />
          </svg>
        </button>
      </div>

      <form @submit.prevent="handleSubmit">
        <div class="sn-modal-body">
          <div>
            <label class="sn-field-label" for="sn-new-pwd">新密码</label>
            <NInput
              v-model:value="newPassword"
              size="small"
              type="password"
              show-password-on="click"
              placeholder="至少 8 位，包含字母与数字"
              :input-props="{ id: 'sn-new-pwd', autocomplete: 'new-password' }"
              @update:value="errorMsg = ''"
            />
          </div>

          <div>
            <label class="sn-field-label" for="sn-confirm-pwd">确认新密码</label>
            <NInput
              v-model:value="confirmPassword"
              size="small"
              type="password"
              show-password-on="click"
              placeholder="请再次输入新密码"
              :input-props="{ id: 'sn-confirm-pwd', autocomplete: 'new-password' }"
              @update:value="errorMsg = ''"
              @keyup.enter="handleSubmit"
            />
          </div>

          <div v-if="errorMsg" class="sn-form-error" role="alert">
            {{ errorMsg }}
          </div>
        </div>

        <div class="sn-modal-footer">
          <NButton class="sn-btn-action" size="small" @click="emit('update:show', false)">
            取消
          </NButton>
          <NButton class="sn-btn-action" size="small" type="primary" attr-type="submit">
            确认修改
          </NButton>
        </div>
      </form>
    </div>
  </NModal>
</template>
