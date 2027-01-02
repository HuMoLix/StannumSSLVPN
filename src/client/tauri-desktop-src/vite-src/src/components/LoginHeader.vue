<script setup lang="ts">
import { useI18n } from '../i18n';
import LanguageSwitcher from './LanguageSwitcher.vue';
import WindowControls from './WindowControls.vue';

defineProps<{
  title?: string;
  subtitle?: string;
}>();

const { t } = useI18n();
</script>

<template>
  <header class="login-topbar" data-tauri-drag-region>
    <LanguageSwitcher />
    <WindowControls />
  </header>
  <div class="login-heading" data-tauri-drag-region>
    <h1 class="login-title" data-tauri-drag-region>{{ title ?? t('login.defaultTitle') }}</h1>
    <p class="login-subtitle" data-tauri-drag-region>
      {{ subtitle ?? t('login.defaultSubtitle') }}
    </p>
  </div>
</template>
