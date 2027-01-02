<script setup lang="ts">
import { computed, ref, watch } from 'vue';
import { AlertCircleOutline, CloseOutline } from '@vicons/ionicons5';
import { NButton, NIcon, NInput, NModal } from 'naive-ui';
import { useI18n } from '../i18n';

const props = defineProps<{
  show: boolean;
  unbindQuota?: number;
}>();

const emit = defineEmits<{
  'update:show': [value: boolean];
  confirm: [];
}>();

const { t } = useI18n();
const inputText = ref('');
const confirmPhrase = computed(() => t('unbind.confirmPhrase'));
const canConfirm = computed(() => inputText.value.trim() === confirmPhrase.value);

watch(
  () => props.show,
  (val) => {
    if (val) inputText.value = '';
  },
);

function handleConfirm() {
  if (!canConfirm.value) return;
  emit('confirm');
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
        <span>{{ t('unbind.title') }}</span>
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
          <span class="sn-modal-icon-badge is-danger" aria-hidden="true">
            <NIcon :size="18"><AlertCircleOutline /></NIcon>
          </span>
          <span>{{ t('unbind.limit', { quota: props.unbindQuota ?? 1 }) }}</span>
        </div>

        <div style="font-size: 13px;">
          {{ t('unbind.descPrefix') }}<strong>{{ confirmPhrase }}</strong>{{ t('unbind.descSuffix') }}
        </div>

        <NInput
          v-model:value="inputText"
          size="small"
          type="text"
          clearable
          :input-props="{
            autocomplete: 'off',
            spellcheck: 'false',
            name: 'unbind-confirm',
          }"
          :placeholder="t('unbind.placeholder', { phrase: confirmPhrase })"
          @keyup.enter="handleConfirm"
        />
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
          :disabled="!canConfirm"
          @click="handleConfirm"
        >
          {{ t('unbind.confirm') }}
        </NButton>
      </div>
    </div>
  </NModal>
</template>
