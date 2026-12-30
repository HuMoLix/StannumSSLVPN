<script setup lang="ts">
import { computed } from 'vue';
import { InfiniteOutline } from '@vicons/ionicons5';
import { NIcon } from 'naive-ui';
import type { ConnectionInfo, ProxyMode, TunnelMode } from '../types';

const props = defineProps<{
  connection: ConnectionInfo;
  tunnelMode: TunnelMode;
  splitRulesCount: number;
  splitDefaultAction: ProxyMode;
  busy?: boolean;
}>();

const emit = defineEmits<{
  connect: [];
  disconnect: [];
  copy: [text: string, label: string];
  openSplitRules: [];
}>();

const online = computed(() => props.connection.status === 'online');
const connecting = computed(() => props.connection.status === 'connecting');
const disconnecting = computed(() => props.connection.status === 'disconnecting');

const pillClass = computed(() => {
  if (online.value) return 'is-online';
  if (connecting.value) return 'is-connecting';
  if (disconnecting.value) return 'is-disconnecting';
  return '';
});

const pillText = computed(() => {
  if (online.value) {
    const rtt = props.connection.rttMs ?? 0;
    const loss = (props.connection.packetLossPct ?? 0).toFixed(1);
    return `延迟 ${rtt} ms · 丢包 ${loss}%`;
  }
  if (connecting.value) return '正在重连...';
  if (disconnecting.value) return '正在断开...';
  return '未连接';
});

const formattedDuration = computed(() => {
  const sec = Math.max(0, Math.floor(props.connection.uptimeSec));
  const h = String(Math.floor(sec / 3600)).padStart(2, '0');
  const m = String(Math.floor((sec % 3600) / 60)).padStart(2, '0');
  const s = String(sec % 60).padStart(2, '0');
  return `${h}:${m}:${s}`;
});

const heroTitle = computed(() => {
  if (online.value) return '已建立安全隧道';
  if (connecting.value) return '正在重连隧道';
  if (disconnecting.value) return '正在断开隧道';
  return '隧道未连接';
});

const serverDisplay = computed(() => props.connection.serverAddress || '—');
const defaultActionLabel = computed(() => {
  if (props.splitDefaultAction === 'proxy') return 'Proxy';
  if (props.splitDefaultAction === 'block') return 'Block';
  return 'Direct';
});

function formatRateParts(kbps: number): { num: string; unit: string } {
  if (kbps >= 1024) {
    return { num: (kbps / 1024).toFixed(2), unit: 'MB/s' };
  }
  return { num: kbps.toFixed(1), unit: 'KB/s' };
}

function formatTotalParts(bytes: number): { num: string; unit: string } {
  if (bytes >= 1024 * 1024 * 1024) {
    return { num: (bytes / (1024 * 1024 * 1024)).toFixed(2), unit: 'GB' };
  }
  if (bytes >= 1024 * 1024) {
    return { num: (bytes / (1024 * 1024)).toFixed(2), unit: 'MB' };
  }
  return { num: (bytes / 1024).toFixed(1), unit: 'KB' };
}

const upRate = computed(() =>
  online.value ? formatRateParts(props.connection.upKbps) : { num: '0.0', unit: 'KB/s' },
);
const downRate = computed(() =>
  online.value ? formatRateParts(props.connection.downKbps) : { num: '0.0', unit: 'KB/s' },
);
const upTotal = computed(() =>
  online.value ? formatTotalParts(props.connection.upBytes) : { num: '0.0', unit: 'KB' },
);
const downTotal = computed(() =>
  online.value ? formatTotalParts(props.connection.downBytes) : { num: '0.0', unit: 'KB' },
);
const remainingTotal = computed(() => formatTotalParts(Math.max(0, props.connection.remainingBytes ?? 0)));
const remainingStateClass = computed(() => {
  const bytes = props.connection.remainingBytes ?? 0;
  if (bytes <= 0) return 'is-danger';
  if (bytes < 1024 * 1024 * 1024) return 'is-warning';
  return '';
});

function handleAction() {
  if (props.busy || disconnecting.value) return;
  if (online.value || connecting.value) {
    emit('disconnect');
  } else {
    emit('connect');
  }
}
</script>

<template>
  <div class="sn-pane-body">
    <div class="sn-pane-header">
      <h1 class="sn-pane-title">连接信息</h1>
      <span class="sn-meta-pill" :class="pillClass">
        <span class="sn-dot" aria-hidden="true" />
        {{ pillText }}
      </span>
    </div>

    <div class="sn-card conn-hero">
      <div class="conn-hero-left">
        <div
          class="hero-indicator"
          :class="{ 'is-online': online, 'is-connecting': connecting, 'is-disconnecting': disconnecting }"
          aria-hidden="true"
        >
          <span class="hero-indicator-dot" />
        </div>
        <div>
          <div class="conn-hero-title">{{ heroTitle }}</div>
          <div class="conn-hero-sub">
            <template v-if="online">
              <span>已连接</span>
              <span class="sn-mono">{{ formattedDuration }}</span>
            </template>
            <template v-else-if="connecting">
              <span>正在自动恢复加密隧道...</span>
            </template>
            <template v-else-if="disconnecting">
              <span>正在安全关闭加密隧道...</span>
            </template>
            <template v-else>
              <span>点击右侧按钮建立加密隧道</span>
            </template>
          </div>
        </div>
      </div>

      <button
        v-if="online || connecting || disconnecting"
        type="button"
        class="sn-btn-danger-soft"
        :disabled="busy || disconnecting"
        @click="handleAction"
      >
        {{ disconnecting ? '断开中...' : connecting ? '取消重连' : '断开连接' }}
      </button>
      <button
        v-else
        type="button"
        class="sn-btn-primary-hero"
        :disabled="busy"
        @click="handleAction"
      >
        {{ busy ? '连接中...' : '立即连接' }}
      </button>
    </div>

    <div class="sn-card conn-info-card">
      <div class="sn-list-row conn-info-row">
        <span class="kv-label">服务地址</span>
        <div class="kv-right">
          <span class="kv-val sn-mono sn-selectable">{{ serverDisplay }}</span>
          <button
            v-if="connection.serverAddress"
            type="button"
            class="sn-icon-btn"
            aria-label="复制服务地址"
            title="复制服务地址"
            @click="emit('copy', connection.serverAddress, '服务地址')"
          >
            <svg width="14" height="14" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
              <rect x="5.5" y="5.5" width="7.5" height="7.5" rx="1.6" />
              <path d="M10.5 5.5V4.3A1.3 1.3 0 0 0 9.2 3H4.3A1.3 1.3 0 0 0 3 4.3v4.9a1.3 1.3 0 0 0 1.3 1.3h1.2" />
            </svg>
          </button>
        </div>
      </div>

      <div class="sn-list-row conn-info-row">
        <span class="kv-label">虚拟地址</span>
        <div class="kv-right">
          <span
            class="kv-val sn-mono"
            :class="online && connection.virtualIp ? 'sn-selectable' : 'is-muted'"
          >
            {{ online && connection.virtualIp ? connection.virtualIp : '未分配' }}
          </span>
          <button
            v-if="online && connection.virtualIp"
            type="button"
            class="sn-icon-btn"
            aria-label="复制虚拟地址"
            title="复制虚拟地址"
            @click="emit('copy', connection.virtualIp, '虚拟地址')"
          >
            <svg width="14" height="14" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
              <rect x="5.5" y="5.5" width="7.5" height="7.5" rx="1.6" />
              <path d="M10.5 5.5V4.3A1.3 1.3 0 0 0 9.2 3H4.3A1.3 1.3 0 0 0 3 4.3v4.9a1.3 1.3 0 0 0 1.3 1.3h1.2" />
            </svg>
          </button>
        </div>
      </div>

      <div class="sn-list-row conn-info-row">
        <span class="kv-label">DNS</span>
        <div class="kv-right">
          <span
            class="kv-val sn-mono"
            :class="online && connection.dnsServer ? 'sn-selectable' : 'is-muted'"
          >
            {{ online && connection.dnsServer ? connection.dnsServer : '未分配' }}
          </span>
          <button
            v-if="online && connection.dnsServer"
            type="button"
            class="sn-icon-btn"
            aria-label="复制 DNS 地址"
            title="复制 DNS 地址"
            @click="emit('copy', connection.dnsServer, 'DNS 地址')"
          >
            <svg width="14" height="14" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
              <rect x="5.5" y="5.5" width="7.5" height="7.5" rx="1.6" />
              <path d="M10.5 5.5V4.3A1.3 1.3 0 0 0 9.2 3H4.3A1.3 1.3 0 0 0 3 4.3v4.9a1.3 1.3 0 0 0 1.3 1.3h1.2" />
            </svg>
          </button>
        </div>
      </div>

      <div class="sn-list-row conn-info-row">
        <span class="kv-label">路由模式</span>
        <div class="kv-right">
          <button
            v-if="tunnelMode === 'rule'"
            type="button"
            class="sn-route-trigger"
            title="点击配置程序分流规则（Direct / Proxy）"
            @click="emit('openSplitRules')"
          >
            <span class="kv-val">规则代理</span>
            <span class="sn-tag-muted sn-mono">
              {{ splitRulesCount }} 条规则 · 默认 {{ defaultActionLabel }}
            </span>
            <svg width="13" height="13" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
              <path d="M6 3.5l4.5 4.5L6 12.5" />
            </svg>
          </button>
          <span v-else class="kv-val">全局代理</span>
        </div>
      </div>
    </div>

    <div class="sn-card conn-telemetry">
      <div class="telemetry-col">
        <div class="telemetry-head">实时速率</div>
        <div class="telemetry-metrics">
          <div class="metric-row">
            <span class="metric-dir">
              <span class="metric-arrow is-up" aria-hidden="true">
                <svg width="11" height="11" viewBox="0 0 12 12" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
                  <path d="M6 9.5V2.5M3 5.5l3-3 3 3" />
                </svg>
              </span>
              上行
            </span>
            <span class="metric-num">{{ upRate.num }}<span class="metric-unit">{{ upRate.unit }}</span></span>
          </div>
          <div class="metric-row">
            <span class="metric-dir">
              <span class="metric-arrow is-down" aria-hidden="true">
                <svg width="11" height="11" viewBox="0 0 12 12" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
                  <path d="M6 2.5v7M3 6.5l3 3 3-3" />
                </svg>
              </span>
              下行
            </span>
            <span class="metric-num">{{ downRate.num }}<span class="metric-unit">{{ downRate.unit }}</span></span>
          </div>
        </div>
      </div>

      <div class="telemetry-divider" aria-hidden="true" />

      <div class="telemetry-col">
        <div class="telemetry-head">累计流量</div>
        <div class="telemetry-metrics">
          <div class="metric-row">
            <span class="metric-dir">
              <span class="metric-arrow is-up" aria-hidden="true">
                <svg width="11" height="11" viewBox="0 0 12 12" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
                  <path d="M6 9.5V2.5M3 5.5l3-3 3 3" />
                </svg>
              </span>
              上行
            </span>
            <span class="metric-num">{{ upTotal.num }}<span class="metric-unit">{{ upTotal.unit }}</span></span>
          </div>
          <div class="metric-row">
            <span class="metric-dir">
              <span class="metric-arrow is-down" aria-hidden="true">
                <svg width="11" height="11" viewBox="0 0 12 12" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
                  <path d="M6 2.5v7M3 6.5l3 3 3-3" />
                </svg>
              </span>
              下行
            </span>
            <span class="metric-num">{{ downTotal.num }}<span class="metric-unit">{{ downTotal.unit }}</span></span>
          </div>
        </div>
      </div>

      <div class="telemetry-divider" aria-hidden="true" />

      <div class="telemetry-col is-remaining">
        <div class="telemetry-head">剩余流量</div>
        <div class="telemetry-remaining-wrap">
          <div
            v-if="connection.unlimitedTraffic"
            class="telemetry-remaining-num is-infinite"
            aria-label="无限流量"
          >
            <NIcon :size="26"><InfiniteOutline /></NIcon>
          </div>
          <div
            v-else
            class="telemetry-remaining-num"
            :class="remainingStateClass"
          >
            {{ remainingTotal.num }}<span class="telemetry-remaining-unit">{{ remainingTotal.unit }}</span>
          </div>
        </div>
      </div>
    </div>

    <div class="sn-footnote sn-mono">
      <span>MTU {{ connection.mtu }}</span>
    </div>
  </div>
</template>
