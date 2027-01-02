<script setup lang="ts">
import { CloseOutline, WarningOutline } from '@vicons/ionicons5';
import { NButton, NIcon, NModal } from 'naive-ui';
import { useI18n } from '../i18n';

defineProps<{
  show: boolean;
}>();

const emit = defineEmits<{
  'update:show': [value: boolean];
  confirm: [];
}>();

const { t } = useI18n();
</script>

<template>
  <NModal
    :show="show"
    :mask-closable="true"
    @update:show="(val) => emit('update:show', val)"
  >
    <div class="sn-modal-card">
      <div class="sn-modal-header">
        <span>{{ t('logout.title') }}</span>
        <button
          type="button"
          class="sn-modal-close"
          :aria-label="t('common.close')"
          @click="emit('update:show', false)"
        >
          <NIcon :size="15"><CloseOutline /></NIcon>
        </button>
      </div>

      <div class="sn-modal-body">
        <div class="sn-modal-prompt">
          <span class="sn-modal-icon-badge is-warning" aria-hidden="true">
            <NIcon :size="18"><WarningOutline /></NIcon>
          </span>
          <span>{{ t('logout.prompt') }}</span>
        </div>
        <div style="font-size: 12.5px; padding-left: 48px; margin-top: -8px;">
          {{ t('logout.desc') }}
        </div>
      </div>

      <div class="sn-modal-footer">
        <NButton
          class="sn-btn-action"
          size="small"
          @click="emit('update:show', false)"
        >
          {{ t('common.cancel') }}
        </NButton>
        <NButton
          class="sn-btn-action"
          size="small"
          type="error"
          @click="emit('confirm')"
        >
          {{ t('logout.confirm') }}
        </NButton>
      </div>
    </div>
  </NModal>
</template>
