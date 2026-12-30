<script setup lang="ts">
import { NButton, NModal } from 'naive-ui';

defineProps<{
  show: boolean;
}>();

const emit = defineEmits<{
  'update:show': [value: boolean];
  confirm: [];
}>();
</script>

<template>
  <NModal
    :show="show"
    :mask-closable="true"
    @update:show="(val) => emit('update:show', val)"
  >
    <div class="sn-modal-card">
      <div class="sn-modal-header">
        <span>退出登录</span>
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

      <div class="sn-modal-body">
        <div class="sn-modal-prompt">
          <span class="sn-modal-icon-badge is-warning" aria-hidden="true">
            <svg width="18" height="18" viewBox="0 0 20 20" fill="none" stroke="currentColor" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round">
              <path d="M10 3.2L2.8 16h14.4L10 3.2Z" />
              <line x1="10" y1="8.2" x2="10" y2="11.6" />
              <circle cx="10" cy="14" r="0.6" fill="currentColor" stroke="none" />
            </svg>
          </span>
          <span>确认要退出当前账号吗？</span>
        </div>
        <div style="font-size: 12.5px; padding-left: 48px; margin-top: -8px;">
          退出登录将同时断开当前 VPN 加密隧道。
        </div>
      </div>

      <div class="sn-modal-footer">
        <NButton
          class="sn-btn-action"
          size="small"
          @click="emit('update:show', false)"
        >
          取消
        </NButton>
        <NButton
          class="sn-btn-action"
          size="small"
          type="error"
          @click="emit('confirm')"
        >
          退出登录
        </NButton>
      </div>
    </div>
  </NModal>
</template>
