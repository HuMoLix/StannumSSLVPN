<script setup lang="ts">
import WindowControls from './WindowControls.vue';

defineProps<{
  title?: string;
  subtitle?: string;
}>();
</script>

<template>
  <header class="login-topbar" data-tauri-drag-region>
    <WindowControls />
  </header>
  <div class="login-heading" data-tauri-drag-region>
    <h1 class="login-title" data-tauri-drag-region>{{ title ?? 'Stannum SSLVPN' }}</h1>
    <p class="login-subtitle" data-tauri-drag-region>
      {{ subtitle ?? '安全、简洁的企业内网加密接入' }}
    </p>
  </div>
</template>
