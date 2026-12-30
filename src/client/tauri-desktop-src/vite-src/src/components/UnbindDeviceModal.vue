<script setup lang="ts">
import { computed, ref, watch } from 'vue';
import { NButton, NInput, NModal } from 'naive-ui';

const CONFIRM_PHRASE = '确认解绑';

const props = defineProps<{
  show: boolean;
  unbindQuota?: number;
}>();

const emit = defineEmits<{
  'update:show': [value: boolean];
  confirm: [];
}>();

const inputText = ref('');
const canConfirm = computed(() => inputText.value.trim() === CONFIRM_PHRASE);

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
        <span>解除机器绑定</span>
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
          <span class="sn-modal-icon-badge is-danger" aria-hidden="true">
            <svg width="18" height="18" viewBox="0 0 20 20" fill="none" stroke="currentColor" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round">
              <circle cx="10" cy="10" r="7.5" />
              <line x1="10" y1="6.8" x2="10" y2="10.8" />
              <circle cx="10" cy="13.5" r="0.6" fill="currentColor" stroke="none" />
            </svg>
          </span>
          <span>此操作每月仅限执行 {{ props.unbindQuota ?? 1 }} 次</span>
        </div>

        <div style="font-size: 13px;">
          解除绑定后需要重启软件。请输入「<strong>确认解绑</strong>」以继续：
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
          placeholder="请输入：确认解绑"
          @keyup.enter="handleConfirm"
        />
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
          :disabled="!canConfirm"
          @click="handleConfirm"
        >
          确认解绑
        </NButton>
      </div>
    </div>
  </NModal>
</template>
