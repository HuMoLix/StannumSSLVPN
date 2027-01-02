<script setup lang="ts">
import { computed, ref } from 'vue';
import { useI18n } from '../i18n';
import type { TrafficAnalytics, TrafficRange } from '../types';
import { formatSignedBytes } from '../utils/limits';
import SegmentedControl, { type SegmentedOption } from './SegmentedControl.vue';

const props = defineProps<{
  analytics: TrafficAnalytics | null;
  range: TrafficRange;
  loading?: boolean;
}>();

const emit = defineEmits<{
  'update:range': [value: TrafficRange];
}>();

const { t } = useI18n();
const hoverIdx = ref<number | null>(null);

const rangeOptions: SegmentedOption[] = [
  { value: '1m', label: '1m' },
  { value: '15m', label: '15m' },
  { value: '1h', label: '1h' },
  { value: '24h', label: '24h' },
  { value: '7d', label: '7d' },
  { value: '30d', label: '30d' },
  { value: '1y', label: '1y' },
];

const W = 560;
const H = 132;
const PAD_L = 8;
const PAD_R = 8;
const PAD_T = 10;
const PAD_B = 20;

const points = computed(() => props.analytics?.points ?? []);

const maxVal = computed(() => {
  let m = 1024;
  for (const p of points.value) {
    if (p.rxBytes > m) m = p.rxBytes;
    if (p.txBytes > m) m = p.txBytes;
  }
  return m;
});

function xAt(i: number): number {
  const n = points.value.length;
  if (n <= 1) return PAD_L;
  return PAD_L + (i / (n - 1)) * (W - PAD_L - PAD_R);
}

function yAt(v: number): number {
  const plotH = H - PAD_T - PAD_B;
  return PAD_T + plotH - (Math.max(0, v) / maxVal.value) * plotH;
}

const rxPath = computed(() =>
  points.value.map((p, i) => `${i === 0 ? 'M' : 'L'}${xAt(i).toFixed(1)},${yAt(p.rxBytes).toFixed(1)}`).join(' '),
);

const txPath = computed(() =>
  points.value.map((p, i) => `${i === 0 ? 'M' : 'L'}${xAt(i).toFixed(1)},${yAt(p.txBytes).toFixed(1)}`).join(' '),
);

const rxArea = computed(() => {
  if (points.value.length === 0) return '';
  const baseY = H - PAD_B;
  return `${rxPath.value} L${xAt(points.value.length - 1).toFixed(1)},${baseY} L${xAt(0).toFixed(1)},${baseY} Z`;
});

function formatTickTime(tsUnix: number): string {
  const d = new Date(tsUnix * 1000);
  const pad = (n: number) => String(n).padStart(2, '0');
  if (props.range === '1m' || props.range === '15m' || props.range === '1h' || props.range === '24h') {
    return `${pad(d.getHours())}:${pad(d.getMinutes())}${props.range === '1m' ? `:${pad(d.getSeconds())}` : ''}`;
  }
  return `${d.getMonth() + 1}/${d.getDate()}`;
}

const xTicks = computed(() => {
  const list = points.value;
  if (list.length < 2) return [];
  const mid = Math.floor((list.length - 1) / 2);
  return [
    { x: PAD_L, label: formatTickTime(list[0].tsUnix), anchor: 'start' },
    { x: xAt(mid), label: formatTickTime(list[mid].tsUnix), anchor: 'middle' },
    { x: W - PAD_R, label: formatTickTime(list[list.length - 1].tsUnix), anchor: 'end' },
  ];
});

const hovered = computed(() => {
  if (hoverIdx.value === null) return null;
  return points.value[hoverIdx.value] ?? null;
});

function handleMove(ev: MouseEvent) {
  if (points.value.length <= 1) return;
  const rect = (ev.currentTarget as SVGSVGElement).getBoundingClientRect();
  const relX = ((ev.clientX - rect.left) / rect.width) * W;
  const ratio = Math.max(0, Math.min(1, (relX - PAD_L) / (W - PAD_L - PAD_R)));
  hoverIdx.value = Math.round(ratio * (points.value.length - 1));
}
</script>

<template>
  <div class="sn-card" style="padding: 12px 14px; display: flex; flex-direction: column; gap: 10px; flex-shrink: 0;">
    <div style="display: flex; align-items: center; justify-content: space-between; gap: 8px;">
      <div style="display: flex; align-items: center; gap: 12px;">
        <span class="setting-title">{{ t('adminTraffic.title') }}</span>
        <span v-if="analytics" class="admin-item-sub sn-mono">
          <span style="color: #3b82f6;">●</span> {{ t('common.up') }} {{ formatSignedBytes(analytics.totalRxBytes) }}
          ·
          <span style="color: #10b981;">●</span> {{ t('common.down') }} {{ formatSignedBytes(analytics.totalTxBytes) }}
        </span>
      </div>
      <SegmentedControl
        :model-value="range"
        :options="rangeOptions"
        size="compact"
        :aria-label="t('adminTraffic.rangeAria')"
        @update:model-value="(v) => emit('update:range', v as TrafficRange)"
      />
    </div>

    <div style="position: relative; width: 100%;">
      <svg
        :viewBox="`0 0 ${W} ${H}`"
        style="width: 100%; height: 132px; display: block;"
        preserveAspectRatio="none"
        @mousemove="handleMove"
        @mouseleave="hoverIdx = null"
      >
        <line
          :x1="PAD_L"
          :y1="PAD_T"
          :x2="W - PAD_R"
          :y2="PAD_T"
          stroke="var(--sn-border-subtle)"
          stroke-dasharray="3 3"
        />
        <line
          :x1="PAD_L"
          :y1="(PAD_T + H - PAD_B) / 2"
          :x2="W - PAD_R"
          :y2="(PAD_T + H - PAD_B) / 2"
          stroke="var(--sn-border-subtle)"
          stroke-dasharray="3 3"
        />
        <line
          :x1="PAD_L"
          :y1="H - PAD_B"
          :x2="W - PAD_R"
          :y2="H - PAD_B"
          stroke="var(--sn-border-default)"
        />
        <path v-if="rxArea" :d="rxArea" fill="rgba(59, 130, 246, 0.12)" />
        <path v-if="rxPath" :d="rxPath" fill="none" stroke="#3b82f6" stroke-width="1.8" stroke-linejoin="round" />
        <path v-if="txPath" :d="txPath" fill="none" stroke="#10b981" stroke-width="1.8" stroke-linejoin="round" />
        <line
          v-if="hoverIdx !== null"
          :x1="xAt(hoverIdx)"
          :y1="PAD_T"
          :x2="xAt(hoverIdx)"
          :y2="H - PAD_B"
          stroke="var(--sn-text-disabled)"
          stroke-width="1"
          stroke-dasharray="2 2"
        />
        <text
          v-for="(tick, idx) in xTicks"
          :key="idx"
          :x="tick.x"
          :y="H - 4"
          :text-anchor="tick.anchor"
          fill="var(--sn-text-tertiary)"
          font-size="10"
        >
          {{ tick.label }}
        </text>
      </svg>
      <div
        v-if="hovered"
        class="sn-mono"
        style="position: absolute; top: 4px; right: 8px; padding: 2px 8px; border-radius: 6px; font-size: 11px; background: var(--sn-bg-elevated); border: 1px solid var(--sn-border-subtle); pointer-events: none;"
      >
        {{ formatTickTime(hovered.tsUnix) }} · ↑{{ formatSignedBytes(hovered.rxBytes) }} · ↓{{ formatSignedBytes(hovered.txBytes) }}
      </div>
    </div>

    <div style="border-top: 1px solid var(--sn-border-subtle); padding-top: 8px; display: flex; flex-direction: column; gap: 6px;">
      <span class="sn-group-label" style="margin: 0;">{{ t('adminTraffic.topClients') }}</span>
      <div v-if="analytics && analytics.topClients.length > 0" style="display: flex; flex-direction: column; gap: 6px;">
        <div
          v-for="c in analytics.topClients"
          :key="`${c.username}-${c.machineId}`"
          style="display: flex; flex-direction: column; gap: 3px;"
        >
          <div style="display: flex; align-items: center; justify-content: space-between; font-size: 12px;">
            <span class="sn-mono">
              <strong>{{ c.username }}</strong>
              <span v-if="c.deviceName" style="color: var(--sn-text-tertiary);"> · {{ c.deviceName }}</span>
            </span>
            <span class="sn-mono" style="color: var(--sn-text-secondary);">
              {{ formatSignedBytes(c.totalBytes) }} ({{ c.sharePct.toFixed(1) }}%)
            </span>
          </div>
          <div style="height: 4px; border-radius: 999px; background: var(--sn-bg-subtle); overflow: hidden;">
            <div
              :style="{ width: `${Math.min(100, Math.max(2, c.sharePct))}%`, height: '100%', background: '#3b82f6', borderRadius: '999px' }"
            />
          </div>
        </div>
      </div>
      <div v-else class="admin-item-sub" style="padding: 4px 0;">
        {{ loading ? t('admin.loading') : t('adminTraffic.empty') }}
      </div>
    </div>
  </div>
</template>
