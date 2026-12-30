<script setup lang="ts">
import { ref, watch } from 'vue';
import { NButton, NModal } from 'naive-ui';

const props = defineProps<{
  doc: 'tos' | 'privacy' | null;
}>();

const emit = defineEmits<{
  close: [];
}>();

const renderedDoc = ref<'tos' | 'privacy'>('tos');
watch(
  () => props.doc,
  (val) => {
    if (val) renderedDoc.value = val;
  },
  { immediate: true },
);
</script>

<template>
  <NModal
    :show="doc !== null"
    :mask-closable="true"
    @update:show="(val) => { if (!val) emit('close'); }"
  >
    <div class="sn-modal-card">
      <div class="sn-modal-header">
        <span>{{ renderedDoc === 'tos' ? '用户协议' : '隐私政策' }}</span>
        <button
          type="button"
          class="sn-modal-close"
          aria-label="关闭"
          @click="emit('close')"
        >
          <svg width="14" height="14" viewBox="0 0 12 12" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round">
            <line x1="2.5" y1="2.5" x2="9.5" y2="9.5" />
            <line x1="9.5" y1="2.5" x2="2.5" y2="9.5" />
          </svg>
        </button>
      </div>
      <div class="sn-modal-body">
        {{
          renderedDoc === 'tos'
            ? '用户协议内容尚未接入。正式发布前请替换为完整协议文本。'
            : '隐私政策内容尚未接入。诊断日志仅记录连接与运行状态，不记录密码与密钥。'
        }}
      </div>
      <div class="sn-modal-footer">
        <NButton class="sn-btn-action" size="small" type="primary" @click="emit('close')">
          关闭
        </NButton>
      </div>
    </div>
  </NModal>
</template>
