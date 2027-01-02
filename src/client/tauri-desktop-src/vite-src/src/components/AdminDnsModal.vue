<script setup lang="ts">
import { ref, watch } from 'vue';
import { AddOutline, CloseOutline, TrashOutline } from '@vicons/ionicons5';
import { NButton, NIcon, NInput, NModal, NTooltip } from 'naive-ui';
import { useI18n } from '../i18n';

const props = defineProps<{
  show: boolean;
  servers: string[];
  busy?: boolean;
}>();

const emit = defineEmits<{
  'update:show': [value: boolean];
  save: [servers: string[]];
}>();

const { t } = useI18n();
const items = ref<string[]>([]);
const draft = ref('');
const errorMsg = ref('');

watch(
  () => props.show,
  (open) => {
    if (open) {
      items.value = [...props.servers];
      draft.value = '';
      errorMsg.value = '';
    }
  },
);

function addEntry() {
  const val = draft.value.trim();
  if (!val) return;
  if (items.value.length >= 4) {
    errorMsg.value = t('adminDns.errLimit');
    return;
  }
  const ipv4 = /^(\d{1,3}\.){3}\d{1,3}$/;
  const validV4 = ipv4.test(val) && val.split('.').every((n) => Number(n) >= 0 && Number(n) <= 255);
  const validV6 = val.includes(':') && /^[0-9a-fA-F:]+$/.test(val);
  if ((!validV4 && !validV6) || val === '0.0.0.0' || val === '::') {
    errorMsg.value = t('adminDns.errInvalidIp');
    return;
  }
  if (items.value.includes(val)) {
    errorMsg.value = t('adminDns.errDuplicate');
    return;
  }
  items.value.push(val);
  draft.value = '';
  errorMsg.value = '';
}

function removeEntry(idx: number) {
  items.value.splice(idx, 1);
  errorMsg.value = '';
}

function handleSave() {
  if (items.value.length === 0) {
    errorMsg.value = t('admin.sysDnsEmpty');
    return;
  }
  emit('save', [...items.value]);
}
</script>

<template>
  <NModal
    :show="show"
    :mask-closable="!busy"
    @update:show="(val) => emit('update:show', val)"
  >
    <div class="sn-modal-card admin-modal-card" style="width: 400px;">
      <div class="sn-modal-header">
        <span>{{ t('admin.sysDns') }}</span>
        <button
          type="button"
          class="sn-modal-close"
          :aria-label="t('common.close')"
          :disabled="busy"
          @click="emit('update:show', false)"
        >
          <NIcon :size="16"><CloseOutline /></NIcon>
        </button>
      </div>

      <div class="sn-modal-body admin-modal-body">
        <div style="display: flex; gap: 8px;">
          <NInput
            v-model:value="draft"
            size="small"
            placeholder="223.5.5.5"
            :disabled="busy || items.length >= 4"
            @keyup.enter.prevent="addEntry"
          />
          <NButton
            size="small"
            type="primary"
            :disabled="busy || items.length >= 4"
            @click="addEntry"
          >
            <template #icon>
              <NIcon :size="14"><AddOutline /></NIcon>
            </template>
            {{ t('common.add') }}
          </NButton>
        </div>

        <div class="sn-card" style="max-height: 200px; overflow-y: auto;">
          <div
            v-for="(ip, idx) in items"
            :key="ip"
            class="sn-list-row"
            style="min-height: 38px; padding: 6px 12px; display: flex; align-items: center; justify-content: space-between;"
          >
            <span class="sn-mono" style="font-size: 13px;">{{ ip }}</span>
            <NTooltip trigger="hover" :delay="1000">
              <template #trigger>
                <button
                  type="button"
                  class="sn-icon-btn is-danger"
                  :aria-label="t('common.delete')"
                  :disabled="busy"
                  @click="removeEntry(idx)"
                >
                  <NIcon :size="14"><TrashOutline /></NIcon>
                </button>
              </template>
              {{ t('common.delete') }}
            </NTooltip>
          </div>
          <div v-if="items.length === 0" class="rules-empty" style="padding: 18px 12px;">
            {{ t('adminDns.empty') }}
          </div>
        </div>

        <div v-if="errorMsg" class="sn-form-error" role="alert">
          {{ errorMsg }}
        </div>
      </div>

      <div class="sn-modal-footer">
        <NButton size="small" :disabled="busy" @click="emit('update:show', false)">
          {{ t('common.cancel') }}
        </NButton>
        <NButton size="small" type="primary" :loading="busy" @click="handleSave">
          {{ t('common.save') }}
        </NButton>
      </div>
    </div>
  </NModal>
</template>
