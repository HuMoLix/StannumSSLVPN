<script setup lang="ts">
import { NButton, NModal } from 'naive-ui';
import type { LicenseKeyRecord } from '../types';

defineProps<{
  show: boolean;
  records: LicenseKeyRecord[];
}>();

const emit = defineEmits<{
  'update:show': [value: boolean];
  copy: [text: string, label: string];
}>();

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
        <span>历史激活密钥</span>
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

      <div class="license-history-body">
        <table v-if="records.length > 0" class="license-history-table">
          <thead>
            <tr>
              <th>序号</th>
              <th>激活密钥</th>
              <th>激活时间</th>
              <th>激活时长</th>
            </tr>
          </thead>
          <tbody>
            <tr v-for="item in records" :key="`${item.index}-${item.licenseKey}`">
              <td class="sn-mono">{{ item.index }}</td>
              <td>
                <button
                  type="button"
                  class="license-key-copy"
                  title="点击复制激活密钥"
                  @click="emit('copy', item.licenseKey, '激活密钥')"
                >
                  {{ item.licenseKey }}
                </button>
              </td>
              <td class="sn-mono">{{ formatDateTime(item.activatedAt) }}</td>
              <td class="sn-mono">{{ item.duration }}</td>
            </tr>
          </tbody>
        </table>
        <div v-else class="license-history-empty">暂无历史激活密钥记录</div>
      </div>

      <div class="sn-modal-footer">
        <NButton
          class="sn-btn-action"
          size="small"
          type="primary"
          @click="emit('update:show', false)"
        >
          关闭
        </NButton>
      </div>
    </div>
  </NModal>
</template>
