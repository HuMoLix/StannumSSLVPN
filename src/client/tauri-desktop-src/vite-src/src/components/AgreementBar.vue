<script setup lang="ts">
import { NCheckbox } from 'naive-ui';

defineProps<{
  checked: boolean;
  invalid?: boolean;
}>();

const emit = defineEmits<{
  'update:checked': [value: boolean];
  openDoc: [doc: 'tos' | 'privacy'];
}>();
</script>

<template>
  <div class="login-agreement-bar">
    <NCheckbox
      size="small"
      :class="{ 'is-invalid': invalid }"
      :checked="checked"
      @update:checked="(val) => emit('update:checked', val)"
    >
      我已阅读并同意
    </NCheckbox>
    <button type="button" class="sn-link-btn" @click="emit('openDoc', 'tos')">用户协议</button>
    <span class="agreement-conj">和</span>
    <button type="button" class="sn-link-btn" @click="emit('openDoc', 'privacy')">隐私政策</button>
  </div>
</template>
