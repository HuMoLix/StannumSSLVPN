<script setup lang="ts">
import { ref, watch } from 'vue';
import { CloseOutline } from '@vicons/ionicons5';
import { NButton, NIcon, NInput, NModal } from 'naive-ui';
import { useI18n } from '../i18n';
import type { ChangePasswordRequest } from '../types';

const props = defineProps<{
  show: boolean;
}>();

const emit = defineEmits<{
  'update:show': [value: boolean];
  submit: [req: ChangePasswordRequest];
}>();

const { t } = useI18n();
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
    errorMsg.value = t('changePwd.errMin');
    return;
  }
  const hasAlpha = /[a-zA-Z]/.test(newPassword.value);
  const hasDigit = /\d/.test(newPassword.value);
  if (!(hasAlpha && hasDigit)) {
    errorMsg.value = t('changePwd.errComplexity');
    return;
  }
  if (newPassword.value !== confirmPassword.value) {
    errorMsg.value = t('changePwd.errMismatch');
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
        <span>{{ t('changePwd.title') }}</span>
        <button
          type="button"
          class="sn-modal-close"
          :aria-label="t('common.close')"
          @click="emit('update:show', false)"
        >
          <NIcon :size="15"><CloseOutline /></NIcon>
        </button>
      </div>

      <form @submit.prevent="handleSubmit">
        <div class="sn-modal-body">
          <div>
            <label class="sn-field-label" for="sn-new-pwd">{{ t('changePwd.newPwd') }}</label>
            <NInput
              v-model:value="newPassword"
              size="small"
              type="password"
              show-password-on="click"
              :placeholder="t('changePwd.newPwdPlaceholder')"
              :input-props="{ id: 'sn-new-pwd', autocomplete: 'new-password' }"
              @update:value="errorMsg = ''"
            />
          </div>

          <div>
            <label class="sn-field-label" for="sn-confirm-pwd">{{ t('changePwd.confirmPwd') }}</label>
            <NInput
              v-model:value="confirmPassword"
              size="small"
              type="password"
              show-password-on="click"
              :placeholder="t('changePwd.confirmPwdPlaceholder')"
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
            {{ t('common.cancel') }}
          </NButton>
          <NButton class="sn-btn-action" size="small" type="primary" attr-type="submit">
            {{ t('changePwd.submit') }}
          </NButton>
        </div>
      </form>
    </div>
  </NModal>
</template>
