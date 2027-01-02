<script setup lang="ts">
import { computed, onMounted, ref, watch } from 'vue';
import {
  ChevronDownOutline,
  ChevronUpOutline,
  RefreshOutline,
  SearchOutline,
} from '@vicons/ionicons5';
import { NIcon, NInput, NSelect, NTooltip, type SelectOption } from 'naive-ui';
import { adminGetBehaviorAudit } from '../api';
import { useI18n } from '../i18n';
import type {
  AdminUserItem,
  BehaviorAuditItem,
  BehaviorAuditResponse,
  BehaviorRange,
} from '../types';
import { formatSignedBytes } from '../utils/limits';
import SegmentedControl, { type SegmentedOption } from './SegmentedControl.vue';

const props = defineProps<{
  users: AdminUserItem[];
  selectedUser: string;
  refreshTick: number;
}>();

const emit = defineEmits<{
  'update:selectedUser': [value: string];
}>();

const { t } = useI18n();

type SortKey = 'time' | 'user' | 'app' | 'proto' | 'src' | 'dst' | 'traffic' | 'cpu' | 'mem';

const range = ref<BehaviorRange>('1h');
const search = ref('');
const loading = ref(false);
const data = ref<BehaviorAuditResponse | null>(null);
const errorMsg = ref('');
const sortKey = ref<SortKey>('time');
const sortAsc = ref(false);

const rangeOptions = computed<SegmentedOption[]>(() => [
  { value: '5m', label: '5m' },
  { value: '1h', label: '1h' },
  { value: '24h', label: '24h' },
  { value: '7d', label: '7d' },
  { value: '30d', label: '30d' },
]);

const userOptions = computed<SelectOption[]>(() => [
  { label: t('common.all'), value: 'all' },
  ...props.users.map((u) => ({
    label: u.online ? `${u.username} ●` : u.username,
    value: u.username,
  })),
]);

async function loadData(silent = false) {
  if (!silent) loading.value = true;
  try {
    data.value = await adminGetBehaviorAudit({
      username: props.selectedUser,
      range: range.value,
      query: search.value,
      limit: 200,
    });
    errorMsg.value = '';
  } catch (err) {
    if (!silent) {
      errorMsg.value = typeof err === 'string' ? err : t('admin.loadFailed');
    }
  } finally {
    if (!silent) loading.value = false;
  }
}

onMounted(() => {
  void loadData(false);
});

watch([range, () => props.selectedUser], () => {
  void loadData(false);
});

let searchTimer: number | undefined;
watch(search, () => {
  if (searchTimer !== undefined) window.clearTimeout(searchTimer);
  searchTimer = window.setTimeout(() => {
    void loadData(false);
  }, 250);
});

watch(
  () => props.refreshTick,
  () => {
    void loadData(true);
  },
);

function toggleSort(key: SortKey) {
  if (sortKey.value === key) {
    sortAsc.value = !sortAsc.value;
  } else {
    sortKey.value = key;
    sortAsc.value = key === 'app' || key === 'user' || key === 'proto';
  }
}

const sortedRecords = computed<BehaviorAuditItem[]>(() => {
  const list = [...(data.value?.records ?? [])];
  const dir = sortAsc.value ? 1 : -1;
  list.sort((a, b) => {
    switch (sortKey.value) {
      case 'time':
        return (a.tsUnix - b.tsUnix || a.id - b.id) * dir;
      case 'user':
        return a.username.localeCompare(b.username) * dir;
      case 'app':
        return a.appName.localeCompare(b.appName) * dir;
      case 'proto':
        return a.protocol.localeCompare(b.protocol) * dir;
      case 'src':
        return a.srcIp.localeCompare(b.srcIp) * dir;
      case 'dst':
        return a.dstIp.localeCompare(b.dstIp) * dir;
      case 'traffic':
        return ((a.rxBytes + a.txBytes) - (b.rxBytes + b.txBytes)) * dir;
      case 'cpu':
        return (a.cpuPct - b.cpuPct) * dir;
      case 'mem':
        return (a.memMb - b.memMb) * dir;
      default:
        return 0;
    }
  });
  return list;
});

const maxRowTraffic = computed(() => {
  let max = 1;
  for (const r of data.value?.records ?? []) {
    const t = r.rxBytes + r.txBytes;
    if (t > max) max = t;
  }
  return max;
});

const maxRowMem = computed(() => {
  let max = 1;
  for (const r of data.value?.records ?? []) {
    if (r.memMb > max) max = r.memMb;
  }
  return max;
});

function heatBg(ratio: number, tint: 'cpu' | 'mem' | 'net'): string {
  const clamped = Math.max(0, Math.min(1, ratio));
  if (clamped <= 0.01) return 'transparent';
  const alpha = (0.06 + clamped * 0.28).toFixed(3);
  if (tint === 'cpu') return `rgba(245, 158, 11, ${alpha})`;
  if (tint === 'mem') return `rgba(59, 130, 246, ${alpha})`;
  return `rgba(16, 185, 129, ${alpha})`;
}

function formatShortTime(text: string): string {
  const parts = text.split(' ');
  return parts.length === 2 ? parts[1] : text;
}
</script>

<template>
  <div class="admin-pane">
    <div class="admin-pane-header">
      <h1 class="sn-pane-title">{{ t('admin.tabBehavior') }}</h1>
      <div class="admin-header-actions">
        <span class="sn-meta-pill">
          {{ t('admin.auditCount', { count: data?.totalRecords ?? 0 }) }}
        </span>
        <NTooltip trigger="hover" :delay="1000">
          <template #trigger>
            <button
              type="button"
              class="sn-icon-btn"
              :aria-label="t('admin.refreshNow')"
              @click="loadData(false)"
            >
              <NIcon :size="15"><RefreshOutline /></NIcon>
            </button>
          </template>
          {{ t('admin.refreshNow') }}
        </NTooltip>
      </div>
    </div>

    <!-- Task Manager KPI Summary Strip -->
    <div class="admin-kpi-grid" style="grid-template-columns: repeat(4, minmax(0, 1fr)); flex-shrink: 0;">
      <div class="sn-card admin-kpi-card">
        <span class="admin-kpi-label">{{ t('adminBehavior.kpiClients') }}</span>
        <span class="admin-kpi-value sn-mono">{{ data?.clients.length ?? 0 }}</span>
        <span class="admin-kpi-sub sn-mono">
          {{ t('adminBehavior.kpiOnline', { count: (data?.clients ?? []).filter((c) => c.online).length }) }}
        </span>
      </div>
      <div class="sn-card admin-kpi-card">
        <span class="admin-kpi-label">{{ t('adminBehavior.kpiTraffic') }}</span>
        <span class="admin-kpi-value sn-mono" style="font-size: 15px;">
          {{ formatSignedBytes((data?.totalTxBytes ?? 0) + (data?.totalRxBytes ?? 0)) }}
        </span>
        <span class="admin-kpi-sub sn-mono">
          ↑{{ formatSignedBytes(data?.totalTxBytes ?? 0) }} · ↓{{ formatSignedBytes(data?.totalRxBytes ?? 0) }}
        </span>
      </div>
      <div class="sn-card admin-kpi-card" :style="{ background: heatBg((data?.avgCpuPct ?? 0) / 100, 'cpu') }">
        <span class="admin-kpi-label">{{ t('adminBehavior.kpiCpu') }}</span>
        <span class="admin-kpi-value sn-mono">{{ (data?.avgCpuPct ?? 0).toFixed(1) }}%</span>
        <span class="admin-kpi-sub">{{ t('adminBehavior.kpiHostAvg') }}</span>
      </div>
      <div class="sn-card admin-kpi-card" :style="{ background: heatBg((data?.avgMemMb ?? 0) / 16384, 'mem') }">
        <span class="admin-kpi-label">{{ t('adminBehavior.kpiMem') }}</span>
        <span class="admin-kpi-value sn-mono" style="font-size: 15px;">{{ data?.avgMemMb ?? 0 }} MB</span>
        <span class="admin-kpi-sub">{{ t('adminBehavior.kpiHostAvg') }}</span>
      </div>
    </div>

    <!-- Filter Bar -->
    <div class="admin-filter-row" style="flex-wrap: wrap; gap: 8px; flex-shrink: 0;">
      <div style="display: flex; align-items: center; gap: 8px; flex-wrap: wrap;">
        <NSelect
          :value="props.selectedUser"
          size="small"
          style="width: 130px;"
          :options="userOptions"
          :aria-label="t('adminBehavior.colUser')"
          @update:value="(v) => emit('update:selectedUser', String(v ?? 'all'))"
        />
        <SegmentedControl
          :model-value="range"
          :options="rangeOptions"
          size="compact"
          :aria-label="t('adminTraffic.rangeAria')"
          @update:model-value="(v) => { range = v as BehaviorRange; }"
        />
      </div>
      <NInput
        v-model:value="search"
        size="small"
        clearable
        :placeholder="t('adminBehavior.searchPlaceholder')"
        style="width: 190px; height: 28px;"
      >
        <template #prefix>
          <NIcon :size="13" style="opacity: 0.55;"><SearchOutline /></NIcon>
        </template>
      </NInput>
    </div>

    <!-- Live Client Resource Pills -->
    <div
      v-if="data && data.clients.length > 0"
      class="tm-client-strip"
    >
      <div
        v-for="c in data.clients"
        :key="`${c.username}-${c.machineId}`"
        class="tm-client-pill sn-mono"
      >
        <span class="admin-user-dot" :class="c.online ? 'is-online' : ''" aria-hidden="true" />
        <strong>{{ c.username }}</strong>
        <span style="opacity: 0.65;">{{ c.deviceName }}</span>
        <span class="tm-pill-sep">·</span>
        <span>CPU {{ c.clientCpuPct.toFixed(1) }}%</span>
        <span class="tm-pill-sep">·</span>
        <span>RAM {{ c.clientMemUsedMb }}/{{ c.clientMemTotalMb || '-' }} MB</span>
      </div>
    </div>

    <!-- Task Manager Data Grid -->
    <div class="sn-card tm-grid-card">
      <div v-if="errorMsg" class="rules-empty">{{ errorMsg }}</div>
      <div v-else-if="loading && !data" class="rules-empty">{{ t('admin.loading') }}</div>
      <div v-else-if="sortedRecords.length === 0" class="rules-empty">{{ t('adminBehavior.empty') }}</div>
      <div v-else class="tm-table-scroll">
        <table class="tm-table">
          <thead>
            <tr>
              <th @click="toggleSort('time')">
                {{ t('adminBehavior.colTime') }}
                <NIcon v-if="sortKey === 'time'" :size="11"><ChevronUpOutline v-if="sortAsc" /><ChevronDownOutline v-else /></NIcon>
              </th>
              <th @click="toggleSort('user')">
                {{ t('adminBehavior.colUser') }}
                <NIcon v-if="sortKey === 'user'" :size="11"><ChevronUpOutline v-if="sortAsc" /><ChevronDownOutline v-else /></NIcon>
              </th>
              <th @click="toggleSort('app')">
                {{ t('adminBehavior.colApp') }}
                <NIcon v-if="sortKey === 'app'" :size="11"><ChevronUpOutline v-if="sortAsc" /><ChevronDownOutline v-else /></NIcon>
              </th>
              <th @click="toggleSort('proto')">
                {{ t('adminBehavior.colProto') }}
                <NIcon v-if="sortKey === 'proto'" :size="11"><ChevronUpOutline v-if="sortAsc" /><ChevronDownOutline v-else /></NIcon>
              </th>
              <th @click="toggleSort('src')">
                {{ t('adminBehavior.colSrc') }}
                <NIcon v-if="sortKey === 'src'" :size="11"><ChevronUpOutline v-if="sortAsc" /><ChevronDownOutline v-else /></NIcon>
              </th>
              <th @click="toggleSort('dst')">
                {{ t('adminBehavior.colDst') }}
                <NIcon v-if="sortKey === 'dst'" :size="11"><ChevronUpOutline v-if="sortAsc" /><ChevronDownOutline v-else /></NIcon>
              </th>
              <th class="is-num" @click="toggleSort('traffic')">
                {{ t('adminBehavior.colTraffic') }}
                <NIcon v-if="sortKey === 'traffic'" :size="11"><ChevronUpOutline v-if="sortAsc" /><ChevronDownOutline v-else /></NIcon>
              </th>
              <th class="is-num" @click="toggleSort('cpu')">
                {{ t('adminBehavior.colCpu') }}
                <NIcon v-if="sortKey === 'cpu'" :size="11"><ChevronUpOutline v-if="sortAsc" /><ChevronDownOutline v-else /></NIcon>
              </th>
              <th class="is-num" @click="toggleSort('mem')">
                {{ t('adminBehavior.colMem') }}
                <NIcon v-if="sortKey === 'mem'" :size="11"><ChevronUpOutline v-if="sortAsc" /><ChevronDownOutline v-else /></NIcon>
              </th>
            </tr>
          </thead>
          <tbody>
            <tr v-for="row in sortedRecords" :key="row.id">
              <td class="sn-mono tm-dim">
                <NTooltip trigger="hover" :delay="1000">
                  <template #trigger>
                    <span>{{ formatShortTime(row.timeText) }}</span>
                  </template>
                  {{ row.timeText }}
                </NTooltip>
              </td>
              <td class="sn-mono">{{ row.username }}</td>
              <td class="tm-app-cell">
                <span class="tm-app-name">{{ row.appName }}</span>
                <span v-if="row.pid > 0" class="sn-mono tm-pid">{{ row.pid }}</span>
              </td>
              <td>
                <span class="sn-tag-muted">{{ row.protocol }}</span>
              </td>
              <td class="sn-mono sn-selectable tm-ep">{{ row.srcIp }}</td>
              <td class="sn-mono sn-selectable tm-ep">{{ row.dstIp }}</td>
              <td
                class="sn-mono is-num tm-heat"
                :style="{ background: heatBg((row.rxBytes + row.txBytes) / maxRowTraffic, 'net') }"
              >
                <div class="tm-traffic-stack">
                  <span>↑{{ formatSignedBytes(row.txBytes) }}</span>
                  <span class="tm-dim">↓{{ formatSignedBytes(row.rxBytes) }}</span>
                </div>
              </td>
              <td
                class="sn-mono is-num tm-heat"
                :style="{ background: heatBg(row.cpuPct / 100, 'cpu') }"
              >
                {{ row.cpuPct.toFixed(1) }}%
              </td>
              <td
                class="sn-mono is-num tm-heat"
                :style="{ background: heatBg(row.memMb / maxRowMem, 'mem') }"
              >
                {{ row.memMb > 0 ? `${row.memMb} MB` : '-' }}
              </td>
            </tr>
          </tbody>
        </table>
      </div>
    </div>
  </div>
</template>

<style scoped>
.tm-client-strip {
  display: flex;
  flex-wrap: wrap;
  gap: 6px;
  flex-shrink: 0;
}

.tm-client-pill {
  display: inline-flex;
  align-items: center;
  gap: 5px;
  font-size: 11px;
  padding: 3px 9px;
  border-radius: 999px;
  background: var(--sn-bg-elevated);
  border: 1px solid var(--sn-border-subtle);
  color: var(--sn-text-secondary);
}

.tm-pill-sep {
  opacity: 0.45;
}

.tm-grid-card {
  flex: 1;
  min-height: 220px;
  padding: 0;
  overflow: hidden;
  display: flex;
  flex-direction: column;
}

.tm-table-scroll {
  flex: 1;
  overflow: auto;
}

.tm-table {
  width: 100%;
  border-collapse: collapse;
  font-size: 11.5px;
}

.tm-table thead th {
  position: sticky;
  top: 0;
  z-index: 1;
  text-align: left;
  font-weight: 600;
  font-size: 11px;
  padding: 7px 8px;
  background: var(--sn-bg-elevated);
  color: var(--sn-text-secondary);
  border-bottom: 1px solid var(--sn-border-subtle);
  cursor: pointer;
  white-space: nowrap;
  user-select: none;
}

.tm-table thead th:hover {
  color: var(--sn-text-primary);
}

.tm-table thead th.is-num,
.tm-table tbody td.is-num {
  text-align: right;
}

.tm-table tbody td {
  padding: 5px 8px;
  border-bottom: 1px solid var(--sn-border-subtle);
  vertical-align: middle;
  white-space: nowrap;
}

.tm-table tbody tr:hover td {
  background-color: var(--sn-bg-subtle);
}

.tm-app-cell {
  display: flex;
  align-items: center;
  gap: 5px;
  max-width: 145px;
}

.tm-app-name {
  overflow: hidden;
  text-overflow: ellipsis;
  font-weight: 600;
}

.tm-pid {
  font-size: 10px;
  opacity: 0.55;
}

.tm-ep {
  max-width: 128px;
  overflow: hidden;
  text-overflow: ellipsis;
}

.tm-dim {
  opacity: 0.68;
}

.tm-traffic-stack {
  display: flex;
  flex-direction: column;
  align-items: flex-end;
  line-height: 1.25;
  font-size: 10.5px;
}

.tm-heat {
  transition: background-color 160ms ease;
}
</style>
