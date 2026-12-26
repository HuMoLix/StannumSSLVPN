<script setup lang="ts">
import { dateZhCN, NConfigProvider, NMessageProvider, zhCN } from 'naive-ui';
import AppShell from './AppShell.vue';
import { stannumThemeOverrides } from './theme';
</script>

<template>
  <NConfigProvider
    :locale="zhCN"
    :date-locale="dateZhCN"
    :theme-overrides="stannumThemeOverrides"
    style="width: 100%; height: 100%;"
  >
    <NMessageProvider placement="bottom">
      <AppShell />
    </NMessageProvider>
  </NConfigProvider>
</template>
