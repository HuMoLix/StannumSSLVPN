<script setup lang="ts">
import { NButton, NSwitch, NTooltip } from 'naive-ui';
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
</script>

<template>
  <div class="about-panel">
    <div class="kv-row" style="height: 32px;">
      <span class="kv-key">版本号</span>
      <span class="kv-val">{{ about.version }}</span>
      <NButton
        class="sn-btn-inline"
        size="tiny"
        :loading="checkingUpdate"
        :disabled="checkingUpdate"
        style="margin-left: auto;"
        @click="emit('checkUpdate')"
      >
        检查更新
      </NButton>
    </div>
    <div class="kv-row">
      <span class="kv-key">构建编号</span>
      <NTooltip trigger="hover" :delay="300">
        <template #trigger>
          <span
            class="kv-val"
            style="flex: 1; min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; cursor: pointer;"
            @click="emit('copy', about.buildHash, '构建编号')"
          >
            {{ about.buildHash }}
          </span>
        </template>
        点击复制完整构建编号
      </NTooltip>
    </div>

    <div class="figma-divider" style="margin-top: 15px;" />

    <div class="about-section">
      <div class="about-section-top">
        <div style="width: 348px;">
          <div class="about-title">诊断日志</div>
          <div class="about-desc">
            调试模式（开启后收集更详细的日志，可能会影响上网体验）
          </div>
        </div>
        <NSwitch
          size="small"
          :value="settings.debugMode"
          aria-label="调试模式"
          @update:value="emit('toggleDebug')"
        />
      </div>

      <NButton
        class="sn-btn-action"
        size="small"
        type="primary"
        style="margin-top: 12px;"
        @click="emit('exportLogs')"
      >
        立即导出
      </NButton>
    </div>

    <div class="about-section">
      <div class="about-section-top">
        <div style="width: 284px;">
          <div class="about-title">机器绑定</div>
          <div class="about-desc">
            机器码绑定（一机一码，机器码每月仅限解除 1 次，解除后需要重启软件）
          </div>
        </div>
        <NButton
          class="sn-btn-action"
          size="small"
          :disabled="!device.bound || device.unbindRemaining === 0"
          @click="emit('unbindDevice')"
        >
          解除绑定
        </NButton>
      </div>
    </div>
  </div>
</template>
