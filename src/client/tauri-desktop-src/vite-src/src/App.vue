<script setup lang="ts">
import { getCurrentWindow } from '@tauri-apps/api/window';
import { darkTheme, dateZhCN, NConfigProvider, NMessageProvider, zhCN } from 'naive-ui';
import { isTauri } from './api';
import AppShell from './AppShell.vue';
import AdminWindow from './components/AdminWindow.vue';
import SplitRulesWindow from './components/SplitRulesWindow.vue';
import { useThemeMode } from './composables/useThemeMode';
import { stannumDarkThemeOverrides, stannumLightThemeOverrides } from './theme';

const { isDark } = useThemeMode();

function detectWindowMode(): 'main' | 'split-rules' | 'admin' {
  if (typeof window === 'undefined') return 'main';
  if (isTauri()) {
    try {
      const label = getCurrentWindow().label;
      if (label === 'split-rules') return 'split-rules';
      if (label === 'admin') return 'admin';
      return 'main';
    } catch {
      // fall through to query fallback
    }
  }
  const q = new URLSearchParams(window.location.search).get('window');
  if (q === 'split-rules') return 'split-rules';
  if (q === 'admin') return 'admin';
  return 'main';
}

const windowMode = detectWindowMode();
</script>

<template>
  <NConfigProvider
    :theme="isDark ? darkTheme : null"
    :locale="zhCN"
    :date-locale="dateZhCN"
    :theme-overrides="isDark ? stannumDarkThemeOverrides : stannumLightThemeOverrides"
    style="width: 100%; height: 100%;"
  >
    <NMessageProvider placement="bottom">
      <SplitRulesWindow v-if="windowMode === 'split-rules'" />
      <AdminWindow v-else-if="windowMode === 'admin'" />
      <AppShell v-else />
    </NMessageProvider>
  </NConfigProvider>
</template>
