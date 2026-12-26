<script setup lang="ts">
import { NSwitch } from 'naive-ui';
import iconCertBar from '../assets/figma/074db62a4cccfe7c.svg';
import iconCertDoc from '../assets/figma/9888b0df6333e7b1.svg';
import iconCertHalf from '../assets/figma/b77e6737153b6803.svg';
import iconNetOpt from '../assets/figma/08585c7cf693e4f8.svg';
import type { AppSettings } from '../types';

const props = defineProps<{
  settings: AppSettings;
}>();

const emit = defineEmits<{
  update: [next: AppSettings];
}>();
</script>

<template>
  <div class="settings-panel">
    <div class="settings-item">
      <div class="settings-item-head">
        <svg class="settings-icon-svg" width="24" height="24" viewBox="0 0 20 20" fill="none" aria-hidden="true">
          <path
            d="M15.8 7.5A6.2 6.2 0 0 0 5.4 5.8L3.8 7.4M4.2 12.5a6.2 6.2 0 0 0 10.4 1.7l1.6-1.6"
            stroke="#000000"
            stroke-width="1.3"
            stroke-linecap="round"
            stroke-linejoin="round"
          />
          <path
            d="M3.8 4.2v3.2H7M16.2 15.8v-3.2H13"
            stroke="#000000"
            stroke-width="1.3"
            stroke-linecap="round"
            stroke-linejoin="round"
          />
        </svg>
        <span>自动重连</span>
      </div>
      <div class="settings-item-body">
        <div class="settings-desc">
          断线时自动重连（开启后软件会定时检测是否连接成功，若失败则自动发起重新连接请求）
        </div>
        <NSwitch
          size="small"
          :value="props.settings.autoReconnect"
          aria-label="自动重连"
          @update:value="(val) => emit('update', { ...props.settings, autoReconnect: val })"
        />
      </div>
    </div>

    <div class="settings-item">
      <div class="settings-item-head">
        <svg class="settings-icon-svg" width="24" height="24" viewBox="0 0 20 20" fill="none" aria-hidden="true">
          <path
            d="M10 2.8v6.4"
            stroke="#000000"
            stroke-width="1.35"
            stroke-linecap="round"
          />
          <path
            d="M6.2 4.8a6.4 6.4 0 1 0 7.6 0"
            stroke="#000000"
            stroke-width="1.3"
            stroke-linecap="round"
          />
        </svg>
        <span>开机自启</span>
      </div>
      <div class="settings-item-body">
        <div class="settings-desc">
          开机自动启动（开启后会在系统启动阶段自动打开软件并建立连接）
        </div>
        <NSwitch
          size="small"
          :value="props.settings.autoStart"
          aria-label="开机自启"
          @update:value="(val) => emit('update', { ...props.settings, autoStart: val })"
        />
      </div>
    </div>

    <div class="settings-item">
      <div class="settings-item-head">
        <img :src="iconNetOpt" width="24" height="24" alt="" />
        <span>网络优化</span>
      </div>
      <div class="settings-item-body">
        <div class="settings-desc">
          通过调整系统设置与MTU进行网络封包优化（开启后自动检测并优化网络性能）
        </div>
        <NSwitch
          size="small"
          :value="props.settings.networkOptimizeMtu"
          aria-label="网络优化"
          @update:value="(val) => emit('update', { ...props.settings, networkOptimizeMtu: val })"
        />
      </div>
    </div>

    <div class="figma-divider" style="margin: 18px 0;" />

    <div class="settings-item">
      <div class="settings-item-head">
        <div class="settings-icon-wrap" aria-hidden="true">
          <img
            :src="iconCertBar"
            alt=""
            style="position: absolute; left: 31.25%; top: 18.75%; width: 37.5%; height: 6.25%;"
          />
          <img
            :src="iconCertBar"
            alt=""
            style="position: absolute; left: 31.25%; top: 31.25%; width: 37.5%; height: 6.25%;"
          />
          <img
            :src="iconCertHalf"
            alt=""
            style="position: absolute; left: 31.25%; top: 43.75%; width: 18.75%; height: 6.25%;"
          />
          <img
            :src="iconCertHalf"
            alt=""
            style="position: absolute; left: 31.25%; top: 75%; width: 18.75%; height: 6.25%;"
          />
          <img
            :src="iconCertDoc"
            alt=""
            style="position: absolute; left: 18.75%; top: 6.25%; width: 62.5%; height: 87.5%;"
          />
        </div>
        <span>证书验证</span>
      </div>
      <div class="settings-item-body">
        <div class="settings-desc">
          打开证书验证，在某些机型下需要关闭证书验证以进行连接（在一般情况下需要打开才能进行连接）
        </div>
        <NSwitch
          size="small"
          :value="props.settings.tlsVerify"
          aria-label="证书验证"
          @update:value="(val) => emit('update', { ...props.settings, tlsVerify: val })"
        />
      </div>
    </div>
  </div>
</template>
