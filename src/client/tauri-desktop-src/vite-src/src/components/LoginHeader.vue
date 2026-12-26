<script setup lang="ts">
defineProps<{
  brand?: string;
  welcome?: string;
}>();
</script>

<template>
  <header class="login-header" data-tauri-drag-region>
    <span class="login-brand" data-tauri-drag-region>{{ brand ?? 'SnSSLVPN' }}</span>
    <h1 class="login-welcome" data-tauri-drag-region>
      {{ welcome ?? '欢迎使用 Stannum SSLVPN' }}
    </h1>
  </header>
</template>
