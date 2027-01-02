<script setup lang="ts">
import { ref, watch } from 'vue';
import { CloseOutline } from '@vicons/ionicons5';
import { NButton, NCheckbox, NIcon, NModal } from 'naive-ui';
import { useI18n } from '../i18n';
import type { CloseAction } from '../types';

const props = defineProps<{
  show: boolean;
}>();

const emit = defineEmits<{
  'update:show': [value: boolean];
  choose: [action: CloseAction, remember: boolean];
}>();

const { t } = useI18n();
const remember = ref(false);

watch(
  () => props.show,
  (val) => {
    if (val) remember.value = false;
  },
);
</script>

<template>
  <NModal
    :show="show"
    :mask-closable="true"
    @update:show="(val) => emit('update:show', val)"
  >
    <div class="sn-modal-card">
      <div class="sn-modal-header">
        <span>{{ t('closeConfirm.title') }}</span>
        <button
          type="button"
          class="sn-modal-close"
          :aria-label="t('closeConfirm.cancelAria')"
          @click="emit('update:show', false)"
        >
          <NIcon :size="15"><CloseOutline /></NIcon>
        </button>
      </div>

      <div class="sn-modal-body">
        <div class="sn-modal-prompt">{{ t('closeConfirm.prompt') }}</div>
        <div>
          <NCheckbox v-model:checked="remember" size="small">
            {{ t('closeConfirm.remember') }}
          </NCheckbox>
        </div>
      </div>

      <div class="sn-modal-footer">
        <NButton
          class="sn-btn-action"
          size="small"
          @click="emit('choose', 'exit', remember)"
        >
          {{ t('closeConfirm.exit') }}
        </NButton>
        <NButton
          class="sn-btn-action"
          size="small"
          type="primary"
          @click="emit('choose', 'tray', remember)"
        >
          {{ t('closeConfirm.tray') }}
        </NButton>
      </div>
    </div>
  </NModal>
</template>
