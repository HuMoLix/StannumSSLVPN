<script setup lang="ts">
export type StatusTone = 'info' | 'loading' | 'error' | 'success';

defineProps<{
  visible: boolean;
  message: string;
  tone: StatusTone;
}>();
</script>

<template>
  <div
    class="status-bar-slot"
    :class="{
      'is-visible': visible,
      'is-error': visible && tone === 'error',
      'is-success': visible && tone === 'success',
    }"
    role="status"
    aria-live="polite"
    :aria-hidden="!visible"
  >
    <span class="status-bar-text">{{ visible ? message : '' }}</span>
  </div>
</template>
