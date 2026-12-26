<script setup lang="ts">
import { NButton, NModal } from 'naive-ui';
import iconModalClose from '../assets/figma/c3492e807ce2343f.svg';
import iconModalWarn from '../assets/figma/b3bb4e9f959a3d25.svg';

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
    <div class="figma-modal-card is-logout">
      <div class="figma-modal-header">
        <span>退出提示</span>
        <button
          type="button"
          class="figma-modal-close"
          aria-label="关闭"
          @click="emit('update:show', false)"
        >
          <img :src="iconModalClose" alt="关闭" />
        </button>
      </div>

      <div class="figma-modal-prompt">
        <img :src="iconModalWarn" alt="" />
        <span>确认要退出吗？</span>
      </div>

      <div class="figma-modal-actions">
        <NButton
          class="sn-btn-action"
          size="small"
          @click="emit('confirm')"
        >
          确认退出
        </NButton>
        <NButton
          class="sn-btn-action"
          size="small"
          type="primary"
          @click="emit('update:show', false)"
        >
          取消
        </NButton>
      </div>
    </div>
  </NModal>
</template>
