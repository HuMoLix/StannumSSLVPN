<script setup lang="ts">
import { NButton, NModal } from 'naive-ui';
import iconModalClose from '../assets/figma/c3492e807ce2343f.svg';
import type { LicenseKeyRecord } from '../types';

defineProps<{
  show: boolean;
  records: LicenseKeyRecord[];
}>();

const emit = defineEmits<{
  'update:show': [value: boolean];
  copy: [text: string, label: string];
}>();
</script>

<template>
  <NModal
    :show="show"
    :mask-closable="true"
    @update:show="(val) => emit('update:show', val)"
  >
    <div class="figma-modal-card is-license-history">
      <div class="figma-modal-header">
        <span>历史激活密钥</span>
        <button
          type="button"
          class="figma-modal-close"
          aria-label="关闭"
          @click="emit('update:show', false)"
        >
          <img :src="iconModalClose" alt="关闭" />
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
              <td class="license-cell-mono">{{ item.index }}</td>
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
              <td class="license-cell-mono">{{ item.activatedAt }}</td>
              <td class="license-cell-mono">{{ item.duration }}</td>
            </tr>
          </tbody>
        </table>
        <div v-else class="license-history-empty">暂无历史激活密钥记录</div>
      </div>

      <div class="doc-modal-foot">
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
