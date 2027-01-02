<script setup lang="ts">
import { NCheckbox } from 'naive-ui';
import { useI18n } from '../i18n';

defineProps<{
  checked: boolean;
  invalid?: boolean;
}>();

const emit = defineEmits<{
  'update:checked': [value: boolean];
  openDoc: [doc: 'tos' | 'privacy'];
}>();

const { t } = useI18n();
</script>

<template>
  <div class="login-agreement-bar">
    <NCheckbox
      size="small"
      :class="{ 'is-invalid': invalid }"
      :checked="checked"
      @update:checked="(val) => emit('update:checked', val)"
    >
      {{ t('agreement.prefix') }}
    </NCheckbox>
    <button type="button" class="sn-link-btn" @click="emit('openDoc', 'tos')">{{ t('agreement.tos') }}</button>
    <span class="agreement-conj">{{ t('agreement.conj') }}</span>
    <button type="button" class="sn-link-btn" @click="emit('openDoc', 'privacy')">{{ t('agreement.privacy') }}</button>
  </div>
</template>
