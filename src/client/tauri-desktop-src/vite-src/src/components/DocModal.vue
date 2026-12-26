<script setup lang="ts">
import { NButton, NModal } from 'naive-ui';
import iconModalClose from '../assets/figma/c3492e807ce2343f.svg';

defineProps<{
  doc: 'tos' | 'privacy' | null;
}>();

const emit = defineEmits<{
  close: [];
}>();
</script>

<template>
  <NModal
    :show="doc !== null"
    :mask-closable="true"
    @update:show="(val) => { if (!val) emit('close'); }"
  >
    <div class="figma-modal-card is-doc">
      <div class="figma-modal-header">
        <span>{{ doc === 'tos' ? '用户协议' : '隐私政策' }}</span>
        <button
          type="button"
          class="figma-modal-close"
          aria-label="关闭"
          @click="emit('close')"
        >
          <img :src="iconModalClose" alt="关闭" />
        </button>
      </div>
      <div class="doc-modal-body">
        {{
          doc === 'tos'
            ? '用户协议内容尚未接入。正式发布前请替换为完整协议文本。'
            : '隐私政策内容尚未接入。导出诊断日志时默认自动脱敏敏感字段。'
        }}
      </div>
      <div class="doc-modal-foot">
        <NButton class="sn-btn-action" size="small" type="primary" @click="emit('close')">
          关闭
        </NButton>
      </div>
    </div>
  </NModal>
</template>
