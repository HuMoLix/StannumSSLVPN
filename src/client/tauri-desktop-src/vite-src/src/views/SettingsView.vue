<script setup lang="ts">
import { computed } from 'vue';
import { NSwitch } from 'naive-ui';
import SegmentedControl, { type SegmentedOption } from '../components/SegmentedControl.vue';
import { useThemeMode, type ThemeMode } from '../composables/useThemeMode';
import type { AppSettings, TunnelMode } from '../types';

const props = defineProps<{
  settings: AppSettings;
}>();

const emit = defineEmits<{
  update: [next: AppSettings];
  openSplitRules: [];
}>();

const { themeMode, setThemeMode } = useThemeMode();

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

const closeOptions: SegmentedOption[] = [
  { value: 'tray', label: '托盘' },
  { value: 'exit', label: '退出' },
  { value: 'ask', label: '询问' },
];

const themeOptions: SegmentedOption[] = [
  { value: 'system', label: '自动' },
  { value: 'light', label: '浅色' },
  { value: 'dark', label: '深色' },
];

const tunnelOptions: SegmentedOption[] = [
  { value: 'rule', label: '规则代理' },
  { value: 'global', label: '全局代理' },
];
</script>

<template>
  <div class="sn-pane-body">
    <div class="sn-pane-header">
      <h1 class="sn-pane-title">设置</h1>
    </div>

    <div class="settings-group">
      <div class="sn-group-label">常规</div>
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
              <span class="setting-title">开机自启</span>
              <span class="setting-desc">系统登录后自动启动客户端</span>
            </div>
          </div>
          <NSwitch
            size="small"
            :value="props.settings.autoStart"
            aria-label="开机自启"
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
              <span class="setting-title">自动重连</span>
              <span class="setting-desc">网络波动断线后自动恢复隧道</span>
            </div>
          </div>
          <NSwitch
            size="small"
            :value="props.settings.autoReconnect"
            aria-label="自动重连"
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
              <span class="setting-title">关闭窗口时</span>
              <span class="setting-desc">点击右上角关闭按钮的默认行为</span>
            </div>
          </div>
          <SegmentedControl
            :model-value="closeBehavior"
            :options="closeOptions"
            aria-label="关闭窗口时"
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
              <span class="setting-title">界面外观</span>
              <span class="setting-desc">跟随系统或手动指定浅色与深色</span>
            </div>
          </div>
          <SegmentedControl
            :model-value="themeMode"
            :options="themeOptions"
            aria-label="界面外观"
            @update:model-value="setTheme"
          />
        </div>
      </div>
    </div>

    <div class="settings-group">
      <div class="sn-group-label">网络与安全</div>
      <div class="sn-card">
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
              <span class="setting-title">分流模式</span>
              <span class="setting-desc">选择内网流量转发策略</span>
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
                规则
              </button>
            </Transition>
            <SegmentedControl
              :model-value="props.settings.tunnelMode"
              :options="tunnelOptions"
              aria-label="分流模式"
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
              <span class="setting-title">MTU 封包优化</span>
              <span class="setting-desc">自动调整隧道 MTU 减少分片</span>
            </div>
          </div>
          <NSwitch
            size="small"
            :value="props.settings.networkOptimizeMtu"
            aria-label="MTU 封包优化"
            @update:value="(val) => emit('update', { ...props.settings, networkOptimizeMtu: val })"
          />
        </div>

        <div class="sn-list-row setting-row has-icon-tile">
          <div class="setting-left">
            <span class="sn-icon-tile is-blue" aria-hidden="true">
              <svg width="15" height="15" viewBox="0 0 20 20" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round">
                <path d="M10 2.6L4.2 5v4.6c0 3.6 2.4 6.2 5.8 7.5 3.4-1.3 5.8-3.9 5.8-7.5V5L10 2.6Z" />
                <path d="M7.6 10.1l1.7 1.7 3.2-3.4" />
              </svg>
            </span>
            <div class="setting-text">
              <span class="setting-title">TLS 证书验证</span>
              <span class="setting-desc">校验网关证书有效性，建议保持开启</span>
            </div>
          </div>
          <NSwitch
            size="small"
            :value="props.settings.tlsVerify"
            aria-label="TLS 证书验证"
            @update:value="(val) => emit('update', { ...props.settings, tlsVerify: val })"
          />
        </div>
      </div>
    </div>

    <div class="sn-footnote">
      <span>设置会自动保存，网络策略变更将在下次重连时生效</span>
    </div>
  </div>
</template>
