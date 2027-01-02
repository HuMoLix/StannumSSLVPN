<script setup lang="ts">
import { NButton, NSwitch } from 'naive-ui';
import { useI18n } from '../i18n';
import type { AboutInfo, AppSettings, DeviceInfo } from '../types';

defineProps<{
  about: AboutInfo;
  settings: AppSettings;
  device: DeviceInfo;
  checkingUpdate?: boolean;
}>();

const emit = defineEmits<{
  toggleDebug: [];
  exportLogs: [];
  unbindDevice: [];
  checkUpdate: [];
  copy: [text: string, label: string];
}>();

const { t } = useI18n();
</script>

<template>
  <div class="sn-pane-body">
    <div class="sn-pane-header">
      <h1 class="sn-pane-title">{{ t('about.title') }}</h1>
    </div>

    <div class="about-group">
      <div class="sn-group-label">{{ t('about.groupVersion') }}</div>
      <div class="sn-card">
        <div class="sn-list-row about-row">
          <span class="kv-label">{{ t('about.currentVersion') }}</span>
          <div class="kv-right">
            <span class="kv-val sn-mono sn-selectable">{{ about.version }}</span>
            <NButton
              size="tiny"
              style="margin-left: 6px;"
              :loading="checkingUpdate"
              :disabled="checkingUpdate"
              @click="emit('checkUpdate')"
            >
              {{ t('about.checkUpdate') }}
            </NButton>
          </div>
        </div>

        <div class="sn-list-row about-row">
          <span class="kv-label">{{ t('about.buildHash') }}</span>
          <div class="kv-right">
            <span class="kv-val sn-mono sn-selectable about-hash-full">{{ about.buildHash }}</span>
            <button
              type="button"
              class="sn-icon-btn"
              :aria-label="t('about.copyHashAria')"
              :title="t('about.copyHashAria')"
              @click="emit('copy', about.buildHash, t('about.buildHash'))"
            >
              <svg width="14" height="14" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.65" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
                <rect x="5.5" y="5.5" width="7.5" height="7.5" rx="1.6" />
                <path d="M10.5 5.5V4.3A1.3 1.3 0 0 0 9.2 3H4.3A1.3 1.3 0 0 0 3 4.3v4.9a1.3 1.3 0 0 0 1.3 1.3h1.2" />
              </svg>
            </button>
          </div>
        </div>
      </div>
    </div>

    <div class="about-group">
      <div class="sn-group-label">{{ t('about.groupDiag') }}</div>
      <div class="sn-card">
        <div class="sn-list-row about-action-row has-icon-tile">
          <div class="setting-left">
            <span class="sn-icon-tile is-slate" aria-hidden="true">
              <svg width="15" height="15" viewBox="0 0 20 20" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round">
                <path d="M7 7.5h6M7 10.5h6M7 13.5h4" />
                <rect x="4" y="3.5" width="12" height="13" rx="2" />
              </svg>
            </span>
            <div class="setting-text">
              <span class="setting-title">{{ t('about.debugMode') }}</span>
              <span class="setting-desc">{{ t('about.debugModeDesc') }}</span>
            </div>
          </div>
          <NSwitch
            size="small"
            :value="settings.debugMode"
            :aria-label="t('about.debugMode')"
            @update:value="emit('toggleDebug')"
          />
        </div>

        <div class="sn-list-row about-action-row has-icon-tile">
          <div class="setting-left">
            <span class="sn-icon-tile is-blue" aria-hidden="true">
              <svg width="15" height="15" viewBox="0 0 20 20" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round">
                <path d="M10 3.5v9M6.5 9l3.5 3.5L13.5 9" />
                <path d="M4 15.5h12" />
              </svg>
            </span>
            <div class="setting-text">
              <span class="setting-title">{{ t('about.diagLogs') }}</span>
              <span class="setting-desc">{{ t('about.diagLogsDesc') }}</span>
            </div>
          </div>
          <NButton size="tiny" type="primary" @click="emit('exportLogs')">
            {{ t('about.exportLogs') }}
          </NButton>
        </div>

        <div class="sn-list-row about-action-row has-icon-tile">
          <div class="setting-left">
            <span class="sn-icon-tile is-red" aria-hidden="true">
              <svg width="15" height="15" viewBox="0 0 20 20" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round">
                <rect x="3.5" y="4.5" width="13" height="9" rx="1.6" />
                <path d="M7.5 16.5h5M10 13.5v3" />
              </svg>
            </span>
            <div class="setting-text">
              <span class="setting-title">{{ t('about.deviceBinding') }}</span>
              <span class="setting-desc">
                {{ t('about.deviceBindingDesc', { quota: device.unbindQuota, remaining: device.unbindRemaining }) }}
              </span>
            </div>
          </div>
          <button
            type="button"
            class="sn-btn-danger-soft is-compact"
            :disabled="!device.bound || device.unbindRemaining === 0"
            @click="emit('unbindDevice')"
          >
            {{ t('about.unbind') }}
          </button>
        </div>
      </div>
    </div>
  </div>
</template>
