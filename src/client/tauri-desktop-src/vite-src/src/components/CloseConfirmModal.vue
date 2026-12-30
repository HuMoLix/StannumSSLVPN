<script setup lang="ts">
import { ref, watch } from 'vue';
import { NButton, NCheckbox, NModal } from 'naive-ui';
import type { CloseAction } from '../types';

const props = defineProps<{
  show: boolean;
}>();

const emit = defineEmits<{
  'update:show': [value: boolean];
  choose: [action: CloseAction, remember: boolean];
}>();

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
        <span>关闭提示</span>
        <button
          type="button"
          class="sn-modal-close"
          aria-label="取消关闭"
          @click="emit('update:show', false)"
        >
          <svg width="14" height="14" viewBox="0 0 12 12" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round">
            <line x1="2.5" y1="2.5" x2="9.5" y2="9.5" />
            <line x1="9.5" y1="2.5" x2="2.5" y2="9.5" />
          </svg>
        </button>
      </div>

      <div class="sn-modal-body">
        <div class="sn-modal-prompt">请选择关闭窗口后的操作</div>
        <div>
          <NCheckbox v-model:checked="remember" size="small">
            记住我的选择（可在「设置 → 关闭窗口时」修改）
          </NCheckbox>
        </div>
      </div>

      <div class="sn-modal-footer">
        <NButton
          class="sn-btn-action"
          size="small"
          @click="emit('choose', 'exit', remember)"
        >
          退出程序
        </NButton>
        <NButton
          class="sn-btn-action"
          size="small"
          type="primary"
          @click="emit('choose', 'tray', remember)"
        >
          隐藏至托盘
        </NButton>
      </div>
    </div>
  </NModal>
</template>
