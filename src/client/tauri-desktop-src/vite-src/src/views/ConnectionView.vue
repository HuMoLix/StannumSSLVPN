<script setup lang="ts">
import { computed } from 'vue';
import { NButton } from 'naive-ui';
import arrowDown from '../assets/figma/711ed3db46668fde.svg';
import arrowUp from '../assets/figma/abcbdc585c68db3a.svg';
import type { ConnectionInfo } from '../types';

const props = defineProps<{
  connection: ConnectionInfo;
  busy?: boolean;
}>();

const emit = defineEmits<{
  connect: [];
  disconnect: [];
}>();

const online = computed(() => props.connection.status === 'online');
const connecting = computed(() => props.connection.status === 'connecting');

const statusText = computed(() => {
  if (online.value) return '在线';
  if (connecting.value) return '重连中';
  return '离线';
});

const statusClass = computed(() => {
  if (online.value) return 'is-online';
  if (connecting.value) return 'is-connecting';
  return 'is-offline';
});

function formatTotal(bytes: number): string {
  if (bytes >= 1024 * 1024 * 1024) return `${(bytes / (1024 * 1024 * 1024)).toFixed(2)} GB`;
  if (bytes >= 1024 * 1024) return `${(bytes / (1024 * 1024)).toFixed(2)} MB`;
  return `${(bytes / 1024).toFixed(2).padStart(5, '0')} KB`;
}

function formatRate(kbps: number): string {
  if (kbps >= 1024) return `${(kbps / 1024).toFixed(2)} MB/s`;
  return `${kbps.toFixed(2).padStart(5, '0')} KB/s`;
}
</script>

<template>
  <div class="conn-panel">
    <div class="kv-row">
      <span class="kv-key">服务地址</span>
      <span class="kv-val">{{ connection.serverAddress || '10.145.151.12:55323' }}</span>
    </div>
    <div class="kv-row">
      <span class="kv-key">当前用户</span>
      <span class="kv-val">{{ connection.username || 'HuMoLix' }}</span>
    </div>
    <div class="kv-row">
      <span class="kv-key">在线状态</span>
      <span class="kv-val" :class="statusClass">
        {{ statusText }}
      </span>
    </div>
    <div class="kv-row">
      <span class="kv-key">虚拟地址</span>
      <span class="kv-val" :class="{ 'is-offline': !online }">
        {{ connection.virtualIp || '—' }}
      </span>
    </div>

    <div class="figma-divider" style="margin-top: 18px;" />

    <div class="conn-network-title">网络状态：</div>

    <div class="conn-network-cols">
      <div>
        <div class="conn-stat-col-title">累计流量</div>
        <div class="conn-stat-item">
          <img class="conn-arrow" :src="arrowUp" alt="" />
          <span>{{ online ? formatTotal(connection.upBytes) : '00.00 KB' }}</span>
        </div>
        <div class="conn-stat-item">
          <img class="conn-arrow is-down" :src="arrowDown" alt="" />
          <span>{{ online ? formatTotal(connection.downBytes) : '00.00 KB' }}</span>
        </div>
      </div>

      <div>
        <div class="conn-stat-col-title">速率</div>
        <div class="conn-stat-item">
          <img class="conn-arrow" :src="arrowUp" alt="" />
          <span>{{ online ? formatRate(connection.upKbps) : '00.00 KB/s' }}</span>
        </div>
        <div class="conn-stat-item">
          <img class="conn-arrow is-down" :src="arrowDown" alt="" />
          <span>{{ online ? formatRate(connection.downKbps) : '00.00 KB/s' }}</span>
        </div>
      </div>
    </div>

    <div class="conn-actions">
      <NButton
        class="sn-btn-cta"
        type="primary"
        :disabled="online || busy"
        :loading="busy && !online"
        @click="emit('connect')"
      >
        点击连接
      </NButton>
      <NButton
        class="sn-btn-cta sn-btn-danger-outline"
        :disabled="(!online && !connecting) || busy"
        @click="emit('disconnect')"
      >
        断开连接
      </NButton>
    </div>
  </div>
</template>
