<script setup lang="ts">
import { computed } from 'vue';
import { InfiniteOutline } from '@vicons/ionicons5';
import { NIcon, NSpin } from 'naive-ui';
import type { TunnelStageEvent } from '../api';
import { useI18n } from '../i18n';
import type { ConnectionInfo, ProxyMode, TunnelEngine, TunnelMode } from '../types';
import { isInfiniteTrafficBytes } from '../utils/limits';

const props = defineProps<{
  connection: ConnectionInfo;
  tunnelMode: TunnelMode;
  tunnelEngine: TunnelEngine;
  splitRulesCount: number;
  splitDefaultAction: ProxyMode;
  busy?: boolean;
  connectStage?: TunnelStageEvent | null;
}>();

const emit = defineEmits<{
  connect: [];
  disconnect: [];
  copy: [text: string, label: string];
  openSplitRules: [];
}>();

const { t } = useI18n();
const stagedConnecting = computed(() => Boolean(props.connectStage?.stage));
const stageConnected = computed(() => props.connectStage?.stage === 'connected');
const stageStepNumber = computed(() => {
  switch (props.connectStage?.stage) {
    case 'checking_adapter':
      return 1;
    case 'fetching_config':
      return 2;
    case 'building_tunnel':
      return 3;
    case 'configuring_adapter':
      return 4;
    case 'connected':
      return 5;
    default:
      return 0;
  }
});
const online = computed(() => props.connection.status === 'online');
const connecting = computed(() => props.connection.status === 'connecting');
const disconnecting = computed(() => props.connection.status === 'disconnecting');

const pillClass = computed(() => {
  if (stagedConnecting.value) return stageConnected.value ? 'is-online' : 'is-connecting';
  if (online.value) return 'is-online';
  if (connecting.value) return 'is-connecting';
  if (disconnecting.value) return 'is-disconnecting';
  return '';
});

const pillText = computed(() => {
  if (stagedConnecting.value && props.connectStage) {
    return props.connectStage.message;
  }
  if (online.value) {
    const rtt = props.connection.rttMs ?? 0;
    const loss = (props.connection.packetLossPct ?? 0).toFixed(1);
    return t('conn.pillOnline', { rtt, loss });
  }
  if (connecting.value) return t('conn.pillConnecting');
  if (disconnecting.value) return t('conn.pillDisconnecting');
  return t('status.offline');
});

const formattedDuration = computed(() => {
  const sec = Math.max(0, Math.floor(props.connection.uptimeSec));
  const h = String(Math.floor(sec / 3600)).padStart(2, '0');
  const m = String(Math.floor((sec % 3600) / 60)).padStart(2, '0');
  const s = String(sec % 60).padStart(2, '0');
  return `${h}:${m}:${s}`;
});

const heroTitle = computed(() => {
  if (stagedConnecting.value && props.connectStage) {
    return props.connectStage.message;
  }
  if (online.value) return t('conn.heroOnline');
  if (connecting.value) return t('conn.heroConnecting');
  if (disconnecting.value) return t('conn.heroDisconnecting');
  return t('conn.heroOffline');
});

const serverDisplay = computed(() => props.connection.serverAddress || '—');
const engineDisplay = computed(() =>
  props.tunnelEngine === 'wireGuardObfs'
    ? t('settings.engineWgObfs')
    : t('settings.engineStp1'),
);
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
const remainingTotal = computed(() => {
  const raw = props.connection.remainingBytes ?? 0;
  const neg = raw < 0;
  const parts = formatTotalParts(Math.abs(raw));
  return { num: neg ? `-${parts.num}` : parts.num, unit: parts.unit };
});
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
      <h1 class="sn-pane-title">{{ t('conn.title') }}</h1>
      <span class="sn-meta-pill" :class="pillClass">
        <span class="sn-dot" aria-hidden="true" />
        {{ pillText }}
      </span>
    </div>

    <div class="sn-card conn-hero">
      <div class="conn-hero-left">
        <div
          class="hero-indicator"
          :class="{
            'is-online': (stagedConnecting && stageConnected) || (!stagedConnecting && online),
            'is-connecting': (stagedConnecting && !stageConnected) || (!stagedConnecting && connecting),
            'is-disconnecting': !stagedConnecting && disconnecting,
          }"
          aria-hidden="true"
        >
          <span class="hero-indicator-dot" />
        </div>
        <div>
          <div class="conn-hero-title">{{ heroTitle }}</div>
          <div class="conn-hero-sub">
            <template v-if="stagedConnecting">
              <span>{{ t('conn.stageStep', { step: stageStepNumber, total: 5 }) }}</span>
            </template>
            <template v-else-if="online">
              <span>{{ t('conn.subOnline') }}</span>
              <span class="sn-mono">{{ formattedDuration }}</span>
            </template>
            <template v-else-if="connecting">
              <span>{{ t('conn.subConnecting') }}</span>
            </template>
            <template v-else-if="disconnecting">
              <span>{{ t('conn.subDisconnecting') }}</span>
            </template>
            <template v-else>
              <span>{{ t('conn.subOffline') }}</span>
            </template>
          </div>
        </div>
      </div>

      <button
        v-if="stagedConnecting"
        type="button"
        class="sn-btn-primary-hero"
        style="display: inline-flex; align-items: center; gap: 6px;"
        disabled
      >
        <NSpin v-if="!stageConnected" :size="13" stroke="#ffffff" />
        <span>{{ stageConnected ? t('conn.stageConnected') : t('conn.btnConnecting') }}</span>
      </button>
      <button
        v-else-if="online || connecting || disconnecting"
        type="button"
        class="sn-btn-danger-soft"
        :disabled="busy || disconnecting"
        @click="handleAction"
      >
        {{ disconnecting ? t('conn.btnDisconnecting') : connecting ? t('conn.btnCancelReconnect') : t('conn.btnDisconnect') }}
      </button>
      <button
        v-else
        type="button"
        class="sn-btn-primary-hero"
        :disabled="busy"
        @click="handleAction"
      >
        {{ busy ? t('conn.btnConnecting') : t('conn.btnConnect') }}
      </button>
    </div>

    <div class="sn-card conn-info-card">
      <div class="sn-list-row conn-info-row">
        <span class="kv-label">{{ t('conn.labelServer') }}</span>
        <div class="kv-right">
          <span class="kv-val sn-mono sn-selectable">{{ serverDisplay }}</span>
          <button
            v-if="connection.serverAddress"
            type="button"
            class="sn-icon-btn"
            :aria-label="t('conn.copyServerAria')"
            :title="t('conn.copyServerAria')"
            @click="emit('copy', connection.serverAddress, t('conn.labelServer'))"
          >
            <svg width="14" height="14" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
              <rect x="5.5" y="5.5" width="7.5" height="7.5" rx="1.6" />
              <path d="M10.5 5.5V4.3A1.3 1.3 0 0 0 9.2 3H4.3A1.3 1.3 0 0 0 3 4.3v4.9a1.3 1.3 0 0 0 1.3 1.3h1.2" />
            </svg>
          </button>
        </div>
      </div>

      <div class="sn-list-row conn-info-row">
        <span class="kv-label">{{ t('conn.labelVirtualIp') }}</span>
        <div class="kv-right">
          <span
            class="kv-val sn-mono"
            :class="online && connection.virtualIp ? 'sn-selectable' : 'is-muted'"
          >
            {{ online && connection.virtualIp ? connection.virtualIp : t('common.unassigned') }}
          </span>
          <button
            v-if="online && connection.virtualIp"
            type="button"
            class="sn-icon-btn"
            :aria-label="t('conn.copyVirtualIpAria')"
            :title="t('conn.copyVirtualIpAria')"
            @click="emit('copy', connection.virtualIp, t('conn.labelVirtualIp'))"
          >
            <svg width="14" height="14" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
              <rect x="5.5" y="5.5" width="7.5" height="7.5" rx="1.6" />
              <path d="M10.5 5.5V4.3A1.3 1.3 0 0 0 9.2 3H4.3A1.3 1.3 0 0 0 3 4.3v4.9a1.3 1.3 0 0 0 1.3 1.3h1.2" />
            </svg>
          </button>
        </div>
      </div>

      <div class="sn-list-row conn-info-row">
        <span class="kv-label">{{ t('conn.labelDns') }}</span>
        <div class="kv-right">
          <span
            class="kv-val sn-mono"
            :class="online && connection.dnsServer ? 'sn-selectable' : 'is-muted'"
          >
            {{ online && connection.dnsServer ? connection.dnsServer : t('common.unassigned') }}
          </span>
          <button
            v-if="online && connection.dnsServer"
            type="button"
            class="sn-icon-btn"
            :aria-label="t('conn.copyDnsAria')"
            :title="t('conn.copyDnsAria')"
            @click="emit('copy', connection.dnsServer, t('conn.labelDns'))"
          >
            <svg width="14" height="14" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
              <rect x="5.5" y="5.5" width="7.5" height="7.5" rx="1.6" />
              <path d="M10.5 5.5V4.3A1.3 1.3 0 0 0 9.2 3H4.3A1.3 1.3 0 0 0 3 4.3v4.9a1.3 1.3 0 0 0 1.3 1.3h1.2" />
            </svg>
          </button>
        </div>
      </div>

      <div class="sn-list-row conn-info-row">
        <span class="kv-label">{{ t('conn.labelEngine') }}</span>
        <span class="kv-val sn-mono">{{ engineDisplay }}</span>
      </div>

      <div class="sn-list-row conn-info-row">
        <span class="kv-label">{{ t('conn.labelRouteMode') }}</span>
        <div class="kv-right">
          <button
            v-if="tunnelMode === 'rule'"
            type="button"
            class="sn-route-trigger"
            :title="t('conn.routeTriggerTitle')"
            @click="emit('openSplitRules')"
          >
            <span class="kv-val">{{ t('conn.routeRule') }}</span>
            <span class="sn-tag-muted sn-mono">
              {{ t('conn.routeSummary', { count: splitRulesCount, action: defaultActionLabel }) }}
            </span>
            <svg width="13" height="13" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
              <path d="M6 3.5l4.5 4.5L6 12.5" />
            </svg>
          </button>
          <span v-else class="kv-val">{{ t('conn.routeGlobal') }}</span>
        </div>
      </div>
    </div>

    <div class="sn-card conn-telemetry">
      <div class="telemetry-col">
        <div class="telemetry-head">{{ t('conn.telemetryRate') }}</div>
        <div class="telemetry-metrics">
          <div class="metric-row">
            <span class="metric-dir">
              <span class="metric-arrow is-up" aria-hidden="true">
                <svg width="11" height="11" viewBox="0 0 12 12" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
                  <path d="M6 9.5V2.5M3 5.5l3-3 3 3" />
                </svg>
              </span>
              {{ t('common.up') }}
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
              {{ t('common.down') }}
            </span>
            <span class="metric-num">{{ downRate.num }}<span class="metric-unit">{{ downRate.unit }}</span></span>
          </div>
        </div>
      </div>

      <div class="telemetry-divider" aria-hidden="true" />

      <div class="telemetry-col">
        <div class="telemetry-head">{{ t('conn.telemetryTotal') }}</div>
        <div class="telemetry-metrics">
          <div class="metric-row">
            <span class="metric-dir">
              <span class="metric-arrow is-up" aria-hidden="true">
                <svg width="11" height="11" viewBox="0 0 12 12" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
                  <path d="M6 9.5V2.5M3 5.5l3-3 3 3" />
                </svg>
              </span>
              {{ t('common.up') }}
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
              {{ t('common.down') }}
            </span>
            <span class="metric-num">{{ downTotal.num }}<span class="metric-unit">{{ downTotal.unit }}</span></span>
          </div>
        </div>
      </div>

      <div class="telemetry-divider" aria-hidden="true" />

      <div class="telemetry-col is-remaining">
        <div class="telemetry-head">{{ t('conn.telemetryRemaining') }}</div>
        <div class="telemetry-remaining-wrap">
          <div
            v-if="isInfiniteTrafficBytes(connection.remainingBytes ?? 0)"
            class="telemetry-remaining-num is-infinite"
            :aria-label="t('common.unlimitedTraffic')"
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
  </div>
</template>
