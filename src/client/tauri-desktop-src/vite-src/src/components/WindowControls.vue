<script setup lang="ts">
import { NTooltip } from 'naive-ui';
import { closeWindow, minimizeWindow } from '../api';
import { useI18n } from '../i18n';

const { t } = useI18n();
</script>

<template>
  <div class="sn-win-controls" role="group" :aria-label="t('window.controlsAria')">
    <NTooltip trigger="hover" placement="bottom" :delay="400">
      <template #trigger>
        <button
          type="button"
          class="sn-win-btn"
          :aria-label="t('window.minimize')"
          @click="minimizeWindow"
        >
          <svg width="13" height="13" viewBox="0 0 10 10" fill="none">
            <line x1="1" y1="5" x2="9" y2="5" stroke="currentColor" stroke-width="1.1" />
          </svg>
        </button>
      </template>
      {{ t('window.minimize') }}
    </NTooltip>

    <NTooltip trigger="hover" placement="bottom" :delay="400">
      <template #trigger>
        <button
          type="button"
          class="sn-win-btn is-close"
          :aria-label="t('window.close')"
          @click="closeWindow"
        >
          <svg width="13" height="13" viewBox="0 0 10 10" fill="none">
            <line x1="1.5" y1="1.5" x2="8.5" y2="8.5" stroke="currentColor" stroke-width="1.1" />
            <line x1="8.5" y1="1.5" x2="1.5" y2="8.5" stroke="currentColor" stroke-width="1.1" />
          </svg>
        </button>
      </template>
      {{ t('window.close') }}
    </NTooltip>
  </div>
</template>
