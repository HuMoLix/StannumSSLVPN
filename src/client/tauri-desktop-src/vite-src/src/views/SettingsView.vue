<script setup lang="ts">
import { computed } from 'vue';
import { NIcon, NSelect, NSwitch, NTooltip, type SelectOption } from 'naive-ui';
import {
  LanguageOutline,
  LayersOutline,
  ShieldCheckmarkOutline,
} from '@vicons/ionicons5';
import SegmentedControl, { type SegmentedOption } from '../components/SegmentedControl.vue';
import { useThemeMode, type ThemeMode } from '../composables/useThemeMode';
import { useI18n } from '../i18n';
import type {
  AppSettings,
  ConnectionStatus,
  LocaleSetting,
  TunnelEngine,
  TunnelMode,
} from '../types';

const props = defineProps<{
  settings: AppSettings;
  connectionStatus: ConnectionStatus;
}>();

const emit = defineEmits<{
  update: [next: AppSettings];
  openSplitRules: [];
}>();

const { themeMode, setThemeMode } = useThemeMode();
const { localeSetting, setLocale, t } = useI18n();

type CloseBehavior = 'tray' | 'exit' | 'ask';

const closeBehavior = computed<CloseBehavior>(() => {
  if (!props.settings.rememberCloseAction) return 'ask';
  return props.settings.closeAction;
});

function setCloseBehavior(val: string) {
  if (val === 'ask') {
    emit('update', {
      ...props.settings,
      rememberCloseAction: false,
    });
  } else {
    emit('update', {
      ...props.settings,
      closeAction: val === 'exit' ? 'exit' : 'tray',
      rememberCloseAction: true,
    });
  }
}

function setTheme(val: string) {
  const mode: ThemeMode = val === 'light' || val === 'dark' ? val : 'system';
  setThemeMode(mode);
}

function setTunnelMode(val: string) {
  const mode: TunnelMode = val === 'global' ? 'global' : 'rule';
  emit('update', {
    ...props.settings,
    tunnelMode: mode,
  });
}

const engineLocked = computed(() => props.connectionStatus !== 'offline');

function setTunnelEngine(val: string) {
  if (engineLocked.value) return;
  const engine: TunnelEngine = val === 'wireGuardObfs' ? 'wireGuardObfs' : 'stp1';
  if (engine === props.settings.tunnelEngine) return;
  emit('update', {
    ...props.settings,
    tunnelEngine: engine,
  });
}

function handleLocaleChange(val: string) {
  void setLocale(val as LocaleSetting);
}

const closeOptions = computed<SegmentedOption[]>(() => [
  { value: 'tray', label: t('settings.closeTray') },
  { value: 'exit', label: t('settings.closeExit') },
  { value: 'ask', label: t('settings.closeAsk') },
]);

const themeOptions = computed<SegmentedOption[]>(() => [
  { value: 'system', label: t('settings.themeSystem') },
  { value: 'light', label: t('settings.themeLight') },
  { value: 'dark', label: t('settings.themeDark') },
]);

const tunnelOptions = computed<SegmentedOption[]>(() => [
  { value: 'rule', label: t('conn.routeRule') },
  { value: 'global', label: t('conn.routeGlobal') },
]);

const engineOptions = computed<SegmentedOption[]>(() => [
  { value: 'stp1', label: t('settings.engineStp1') },
  { value: 'wireGuardObfs', label: t('settings.engineWgObfs') },
]);

const languageOptions = computed<SelectOption[]>(() => [
  { label: t('lang.system'), value: 'system' },
  { label: '简体中文', value: 'zh-CN' },
  { label: '繁體中文', value: 'zh-TW' },
  { label: 'English', value: 'en-US' },
  { label: '日本語', value: 'ja-JP' },
]);
</script>

<template>
  <div class="sn-pane-body is-settings">
    <div class="sn-pane-header">
      <h1 class="sn-pane-title">{{ t('settings.title') }}</h1>
    </div>

    <div class="settings-group">
      <div class="sn-group-label">{{ t('settings.groupGeneral') }}</div>
      <div class="sn-card">
        <div class="sn-list-row setting-row has-icon-tile">
          <div class="setting-left">
            <span class="sn-icon-tile is-blue" aria-hidden="true">
              <svg width="15" height="15" viewBox="0 0 20 20" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round">
                <path d="M10 3v6.5" />
                <path d="M6 5a6.5 6.5 0 1 0 8 0" />
              </svg>
            </span>
            <div class="setting-text">
              <span class="setting-title">{{ t('settings.autoStart') }}</span>
              <span class="setting-desc">{{ t('settings.autoStartDesc') }}</span>
            </div>
          </div>
          <NSwitch
            size="small"
            :value="props.settings.autoStart"
            :aria-label="t('settings.autoStart')"
            @update:value="(val) => emit('update', { ...props.settings, autoStart: val })"
          />
        </div>

        <div class="sn-list-row setting-row has-icon-tile">
          <div class="setting-left">
            <span class="sn-icon-tile is-green" aria-hidden="true">
              <svg width="15" height="15" viewBox="0 0 20 20" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round">
                <path d="M16 8.2A6.2 6.2 0 0 0 5.4 5.8L3.8 7.4" />
                <path d="M4 11.8a6.2 6.2 0 0 0 10.6 2.4l1.6-1.6" />
                <path d="M3.8 4.2v3.2H7M16.2 15.8v-3.2H13" />
              </svg>
            </span>
            <div class="setting-text">
              <span class="setting-title">{{ t('settings.autoReconnect') }}</span>
              <span class="setting-desc">{{ t('settings.autoReconnectDesc') }}</span>
            </div>
          </div>
          <NSwitch
            size="small"
            :value="props.settings.autoReconnect"
            :aria-label="t('settings.autoReconnect')"
            @update:value="(val) => emit('update', { ...props.settings, autoReconnect: val })"
          />
        </div>

        <div class="sn-list-row setting-row has-icon-tile">
          <div class="setting-left">
            <span class="sn-icon-tile is-slate" aria-hidden="true">
              <svg width="15" height="15" viewBox="0 0 20 20" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round">
                <rect x="3" y="4" width="14" height="12" rx="2.2" />
                <line x1="3" y1="8" x2="17" y2="8" />
              </svg>
            </span>
            <div class="setting-text">
              <span class="setting-title">{{ t('settings.closeBehavior') }}</span>
              <span class="setting-desc">{{ t('settings.closeBehaviorDesc') }}</span>
            </div>
          </div>
          <SegmentedControl
            :model-value="closeBehavior"
            :options="closeOptions"
            :aria-label="t('settings.closeBehavior')"
            @update:model-value="setCloseBehavior"
          />
        </div>

        <div class="sn-list-row setting-row has-icon-tile">
          <div class="setting-left">
            <span class="sn-icon-tile is-indigo" aria-hidden="true">
              <svg width="15" height="15" viewBox="0 0 20 20" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round">
                <path d="M16.2 12.1A6.5 6.5 0 0 1 7.9 3.8a6.5 6.5 0 1 0 8.3 8.3Z" />
              </svg>
            </span>
            <div class="setting-text">
              <span class="setting-title">{{ t('settings.theme') }}</span>
              <span class="setting-desc">{{ t('settings.themeDesc') }}</span>
            </div>
          </div>
          <SegmentedControl
            :model-value="themeMode"
            :options="themeOptions"
            :aria-label="t('settings.theme')"
            @update:model-value="setTheme"
          />
        </div>

        <div class="sn-list-row setting-row has-icon-tile">
          <div class="setting-left">
            <span class="sn-icon-tile is-blue" aria-hidden="true">
              <NIcon :size="15">
                <LanguageOutline />
              </NIcon>
            </span>
            <div class="setting-text">
              <span class="setting-title">{{ t('settings.language') }}</span>
              <span class="setting-desc">{{ t('settings.languageDesc') }}</span>
            </div>
          </div>
          <NSelect
            size="small"
            style="width: 156px; flex-shrink: 0;"
            :value="localeSetting"
            :options="languageOptions"
            :aria-label="t('lang.ariaLabel')"
            @update:value="handleLocaleChange"
          />
        </div>
      </div>
    </div>

    <div class="settings-group">
      <div class="sn-group-label">{{ t('settings.groupNetwork') }}</div>
      <div class="sn-card">
        <div class="sn-list-row setting-row has-icon-tile">
          <div class="setting-left">
            <span class="sn-icon-tile is-slate" aria-hidden="true">
              <NIcon :size="15">
                <LayersOutline />
              </NIcon>
            </span>
            <div class="setting-text">
              <span class="setting-title">{{ t('settings.tunnelEngine') }}</span>
              <span class="setting-desc">
                {{ engineLocked ? t('settings.engineLockedTip') : t('settings.tunnelEngineDesc') }}
              </span>
            </div>
          </div>
          <NTooltip :disabled="!engineLocked" trigger="hover" :delay="1000">
            <template #trigger>
              <span>
                <SegmentedControl
                  :model-value="props.settings.tunnelEngine"
                  :options="engineOptions"
                  :disabled="engineLocked"
                  :aria-label="t('settings.tunnelEngine')"
                  @update:model-value="setTunnelEngine"
                />
              </span>
            </template>
            {{ t('settings.engineLockedTip') }}
          </NTooltip>
        </div>

        <div class="sn-list-row setting-row has-icon-tile">
          <div class="setting-left">
            <span class="sn-icon-tile is-indigo" aria-hidden="true">
              <svg width="15" height="15" viewBox="0 0 20 20" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round">
                <circle cx="5" cy="10" r="2" />
                <circle cx="15" cy="5.5" r="2" />
                <circle cx="15" cy="14.5" r="2" />
                <path d="M7 9.4l6-3M7 10.6l6 3" />
              </svg>
            </span>
            <div class="setting-text">
              <span class="setting-title">{{ t('settings.tunnelMode') }}</span>
              <span class="setting-desc">{{ t('settings.tunnelModeDesc') }}</span>
            </div>
          </div>
          <div class="setting-inline-controls">
            <Transition name="sn-fade-slide">
              <button
                v-if="props.settings.tunnelMode === 'rule'"
                type="button"
                class="sn-link-btn"
                style="font-size: 12px;"
                @click="emit('openSplitRules')"
              >
                {{ t('settings.rulesBtn') }}
              </button>
            </Transition>
            <SegmentedControl
              :model-value="props.settings.tunnelMode"
              :options="tunnelOptions"
              :aria-label="t('settings.tunnelMode')"
              @update:model-value="setTunnelMode"
            />
          </div>
        </div>

        <div class="sn-list-row setting-row has-icon-tile">
          <div class="setting-left">
            <span class="sn-icon-tile is-amber" aria-hidden="true">
              <svg width="15" height="15" viewBox="0 0 20 20" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round">
                <path d="M11 2.5L4.5 11H10l-1 6.5 6.5-8.5H10l1-6.5Z" />
              </svg>
            </span>
            <div class="setting-text">
              <span class="setting-title">{{ t('settings.mtu') }}</span>
              <span class="setting-desc">{{ t('settings.mtuDesc') }}</span>
            </div>
          </div>
          <NSwitch
            size="small"
            :value="props.settings.networkOptimizeMtu"
            :aria-label="t('settings.mtu')"
            @update:value="(val) => emit('update', { ...props.settings, networkOptimizeMtu: val })"
          />
        </div>

        <div class="sn-list-row setting-row has-icon-tile">
          <div class="setting-left">
            <span class="sn-icon-tile is-blue" aria-hidden="true">
              <NIcon :size="15">
                <ShieldCheckmarkOutline />
              </NIcon>
            </span>
            <div class="setting-text">
              <span class="setting-title">{{ t('settings.tlsVerify') }}</span>
              <span class="setting-desc">{{ t('settings.tlsVerifyDesc') }}</span>
            </div>
          </div>
          <NSwitch
            size="small"
            :value="props.settings.tlsVerify"
            :aria-label="t('settings.tlsVerify')"
            @update:value="(val) => emit('update', { ...props.settings, tlsVerify: val })"
          />
        </div>
      </div>
    </div>

    <div class="sn-footnote">
      <span>{{ t('settings.footnote') }}</span>
    </div>
  </div>
</template>
