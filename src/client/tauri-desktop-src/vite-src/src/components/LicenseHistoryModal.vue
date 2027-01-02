<script setup lang="ts">
import { CloseOutline } from '@vicons/ionicons5';
import { NButton, NIcon, NModal } from 'naive-ui';
import { useI18n } from '../i18n';
import type { LicenseKeyRecord } from '../types';

defineProps<{
  show: boolean;
  records: LicenseKeyRecord[];
}>();

const emit = defineEmits<{
  'update:show': [value: boolean];
  copy: [text: string, label: string];
}>();

const { t, formatLicenseDuration } = useI18n();

function formatDateTime(raw: string): string {
  const m = raw.match(/^(\d{4}-\d{2}-\d{2})_(\d{2})-(\d{2})/);
  if (m) return `${m[1]} ${m[2]}:${m[3]}`;
  return raw.replace('_', ' ');
}
</script>

<template>
  <NModal
    :show="show"
    :mask-closable="true"
    @update:show="(val) => emit('update:show', val)"
  >
    <div class="sn-modal-card is-wide">
      <div class="sn-modal-header">
        <span>{{ t('licenseHistory.title') }}</span>
        <button
          type="button"
          class="sn-modal-close"
          :aria-label="t('common.close')"
          @click="emit('update:show', false)"
        >
          <NIcon :size="15"><CloseOutline /></NIcon>
        </button>
      </div>

      <div class="license-history-body">
        <table v-if="records.length > 0" class="license-history-table">
          <thead>
            <tr>
              <th>{{ t('licenseHistory.colIndex') }}</th>
              <th>{{ t('licenseHistory.colKey') }}</th>
              <th>{{ t('licenseHistory.colTime') }}</th>
              <th>{{ t('licenseHistory.colDuration') }}</th>
            </tr>
          </thead>
          <tbody>
            <tr v-for="item in records" :key="`${item.index}-${item.licenseKey}`">
              <td class="sn-mono">{{ item.index }}</td>
              <td>
                <button
                  type="button"
                  class="license-key-copy"
                  :title="t('licenseHistory.copyTitle')"
                  @click="emit('copy', item.licenseKey, t('profile.copyKeyLabel'))"
                >
                  {{ item.licenseKey }}
                </button>
              </td>
              <td class="sn-mono">{{ formatDateTime(item.activatedAt) }}</td>
              <td class="sn-mono">{{ formatLicenseDuration(item.duration) }}</td>
            </tr>
          </tbody>
        </table>
        <div v-else class="license-history-empty">{{ t('licenseHistory.empty') }}</div>
      </div>

      <div class="sn-modal-footer">
        <NButton
          class="sn-btn-action"
          size="small"
          type="primary"
          @click="emit('update:show', false)"
        >
          {{ t('common.close') }}
        </NButton>
      </div>
    </div>
  </NModal>
</template>
