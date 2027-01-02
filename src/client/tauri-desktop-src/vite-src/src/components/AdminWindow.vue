<script setup lang="ts">
import { computed, onMounted, onUnmounted, ref, watch } from 'vue';
import {
  AddOutline,
  BanOutline,
  CheckmarkCircleOutline,
  CopyOutline,
  CreateOutline,
  DocumentTextOutline,
  InfiniteOutline,
  KeyOutline,
  PeopleOutline,
  PowerOutline,
  PulseOutline,
  RefreshOutline,
  ServerOutline,
  TrashOutline,
} from '@vicons/ionicons5';
import { NButton, NIcon, NInput, NSelect, NTooltip, useMessage, type SelectOption } from 'naive-ui';
import {
  adminDeleteLicense,
  adminEditUser,
  adminGenerateLicenses,
  adminGetTrafficAnalytics,
  adminKickUser,
  adminRevokeLicense,
  adminToggleUserStatus,
  adminUpdateDns,
  getAdminSnapshot,
  subscribeAdminState,
  subscribeLocaleChanged,
} from '../api';
import { useI18n } from '../i18n';
import type {
  AdminLicenseItem,
  AdminLicenseStatus,
  AdminSnapshot,
  AdminTab,
  AdminUserItem,
  EditUserRequest,
  GenerateLicensesRequest,
  TrafficAnalytics,
  TrafficRange,
} from '../types';
import {
  formatMaxDevices,
  formatSignedBytes,
  isInfiniteDurationDays,
  isInfiniteTrafficBytes,
} from '../utils/limits';
import AdminBehaviorAudit from './AdminBehaviorAudit.vue';
import AdminDnsModal from './AdminDnsModal.vue';
import AdminEditUserModal from './AdminEditUserModal.vue';
import AdminGenerateLicenseModal from './AdminGenerateLicenseModal.vue';
import AdminTrafficChart from './AdminTrafficChart.vue';
import SegmentedControl, { type SegmentedOption } from './SegmentedControl.vue';
import WindowControls from './WindowControls.vue';

const message = useMessage();
const { t, tRole } = useI18n();
const adminSnap = ref<AdminSnapshot | null>(null);
const loading = ref(true);
const busy = ref(false);
const errorMsg = ref('');
const activeTab = ref<AdminTab>('licenses');

const genModalOpen = ref(false);
const licenseFilter = ref<'all' | AdminLicenseStatus>('all');
const licenseSearch = ref('');

const editModalOpen = ref(false);
const editingUser = ref<AdminUserItem | null>(null);
const userFilter = ref<'all' | 'online' | 'banned'>('all');
const userSearch = ref('');

const dnsModalOpen = ref(false);

const trafficRange = ref<TrafficRange>('1h');
const trafficAnalytics = ref<TrafficAnalytics | null>(null);
const trafficLoading = ref(false);
const behaviorSelectedUser = ref<string>('all');
const behaviorRefreshTick = ref(0);

const REFRESH_INTERVAL_KEY = 'stannum.admin.refreshSec.v2';
function loadRefreshInterval(): number {
  try {
    const raw = window.localStorage.getItem(REFRESH_INTERVAL_KEY);
    if (raw !== null) {
      const n = Number(raw);
      if ([0, 3, 5, 10].includes(n)) return n;
    }
  } catch {
    // ignore storage errors
  }
  return 5;
}

const autoRefreshSec = ref<number>(loadRefreshInterval());
const autoRefreshOptions = computed<SelectOption[]>(() => [
  { label: '3s', value: 3 },
  { label: '5s', value: 5 },
  { label: '10s', value: 10 },
  { label: t('admin.autoRefreshOff'), value: 0 },
]);

const licenseFilterOptions = computed<SegmentedOption[]>(() => [
  { value: 'all', label: t('common.all') },
  { value: 'unused', label: t('admin.licUnused') },
  { value: 'used', label: t('admin.licUsed') },
  { value: 'revoked', label: t('admin.licRevoked') },
]);

const userFilterOptions = computed<SegmentedOption[]>(() => [
  { value: 'all', label: t('common.all') },
  { value: 'online', label: t('admin.userOnline') },
  { value: 'banned', label: t('admin.userBanned') },
]);

const navItems = computed<Array<{ id: AdminTab; label: string }>>(() => [
  { id: 'licenses', label: t('admin.tabLicenses') },
  { id: 'users', label: t('admin.tabUsers') },
  { id: 'system', label: t('admin.tabSystem') },
  { id: 'behavior', label: t('admin.tabBehavior') },
  { id: 'audit', label: t('admin.tabAudit') },
]);

let unlisten: (() => void) | undefined;
let unlistenLocale: (() => void) | undefined;
let refreshTimer: number | undefined;
let refreshingInFlight = false;

function stopAutoRefresh() {
  if (refreshTimer !== undefined) {
    window.clearInterval(refreshTimer);
    refreshTimer = undefined;
  }
}

function startAutoRefresh() {
  stopAutoRefresh();
  const sec = autoRefreshSec.value;
  if (sec <= 0) return;
  refreshTimer = window.setInterval(() => {
    void refreshSilent();
  }, sec * 1000);
}

watch(autoRefreshSec, (val) => {
  try {
    window.localStorage.setItem(REFRESH_INTERVAL_KEY, String(val));
  } catch {
    // ignore storage errors
  }
  startAutoRefresh();
});

watch(trafficRange, () => {
  void loadTrafficAnalytics();
});

watch(activeTab, (tab) => {
  if (tab === 'system') {
    void loadTrafficAnalytics();
  }
});

async function loadTrafficAnalytics() {
  trafficLoading.value = true;
  try {
    trafficAnalytics.value = await adminGetTrafficAnalytics(trafficRange.value);
  } catch {
    // preserve last chart snapshot on transient poll errors
  } finally {
    trafficLoading.value = false;
  }
}

onMounted(async () => {
  await refresh();
  void loadTrafficAnalytics();
  startAutoRefresh();
  unlisten = await subscribeAdminState((next) => {
    adminSnap.value = next;
  });
  unlistenLocale = await subscribeLocaleChanged(() => {
    void refreshSilent();
  });
});

onUnmounted(() => {
  stopAutoRefresh();
  unlisten?.();
  unlistenLocale?.();
});

async function refreshSilent() {
  if (
    refreshingInFlight ||
    busy.value ||
    genModalOpen.value ||
    editModalOpen.value ||
    dnsModalOpen.value
  ) {
    return;
  }
  refreshingInFlight = true;
  try {
    adminSnap.value = await getAdminSnapshot();
    if (activeTab.value === 'system') {
      trafficAnalytics.value = await adminGetTrafficAnalytics(trafficRange.value);
    } else if (activeTab.value === 'behavior') {
      behaviorRefreshTick.value += 1;
    }
    errorMsg.value = '';
  } catch {
    // Keep last valid snapshot during transient poll failures.
  } finally {
    refreshingInFlight = false;
  }
}

async function refresh() {
  loading.value = true;
  errorMsg.value = '';
  try {
    adminSnap.value = await getAdminSnapshot();
  } catch (err) {
    errorMsg.value = typeof err === 'string' ? err : t('admin.loadFailed');
  } finally {
    loading.value = false;
  }
}

async function runAction(
  fn: () => Promise<AdminSnapshot>,
  successMsg?: string,
): Promise<boolean> {
  if (busy.value) return false;
  busy.value = true;
  try {
    adminSnap.value = await fn();
    if (successMsg) message.success(successMsg);
    return true;
  } catch (err) {
    message.error(typeof err === 'string' ? err : t('admin.opFailed'));
    return false;
  } finally {
    busy.value = false;
  }
}

const isSuperAdmin = computed(() => adminSnap.value?.operatorRole === '超级管理员');

const adminCount = computed(
  () => (adminSnap.value?.users ?? []).filter((u) => u.role === '管理员').length,
);

const unusedLicenseCount = computed(
  () => (adminSnap.value?.licenses ?? []).filter((l) => l.status === 'unused').length,
);

const onlineUserCount = computed(
  () => (adminSnap.value?.users ?? []).filter((u) => u.online).length,
);

const bannedUserCount = computed(
  () => (adminSnap.value?.users ?? []).filter((u) => u.role === '封禁').length,
);

const filteredLicenses = computed<AdminLicenseItem[]>(() => {
  const list = adminSnap.value?.licenses ?? [];
  const q = licenseSearch.value.trim().toLowerCase();
  return list.filter((item) => {
    if (licenseFilter.value !== 'all' && item.status !== licenseFilter.value) return false;
    if (!q) return true;
    return (
      item.code.toLowerCase().includes(q) ||
      (item.usedBy?.toLowerCase().includes(q) ?? false)
    );
  });
});

const filteredUsers = computed<AdminUserItem[]>(() => {
  const list = adminSnap.value?.users ?? [];
  const q = userSearch.value.trim().toLowerCase();
  return list.filter((u) => {
    if (userFilter.value === 'online' && !u.online) return false;
    if (userFilter.value === 'banned' && u.role !== '封禁') return false;
    if (!q) return true;
    return u.username.toLowerCase().includes(q) || u.role.toLowerCase().includes(q);
  });
});

function statusLabel(status: AdminLicenseStatus): string {
  if (status === 'unused') return t('admin.licUnused');
  if (status === 'used') return t('admin.licUsed');
  return t('admin.licRevoked');
}

function roleToneClass(role: string): string {
  if (role === '超级管理员') return 'is-super';
  if (role === '管理员') return 'is-admin';
  if (role === 'VIP') return 'is-vip';
  if (role === '封禁') return 'is-banned';
  return 'is-user';
}

function formatRate(kbps: number): string {
  if (kbps >= 1024) return `${(kbps / 1024).toFixed(2)} MB/s`;
  return `${kbps.toFixed(1)} KB/s`;
}

function formatUserDuration(u: AdminUserItem): string {
  if (isInfiniteDurationDays(u.daysRemaining)) return t('common.unlimited');
  return t('admin.userDaysLeft', { days: u.daysRemaining });
}

function formatUserTraffic(u: AdminUserItem): string {
  if (isInfiniteTrafficBytes(u.remainingBytes)) return t('admin.licUnlimitedTraffic');
  return formatSignedBytes(u.remainingBytes);
}

function formatUserSpeed(u: AdminUserItem): string {
  if (u.speedLimitMbs === null || u.speedLimitMbs === undefined) return t('common.unlimited');
  return `${u.speedLimitMbs} MB/s`;
}

function copyText(text: string, label: string) {
  navigator.clipboard
    ?.writeText(text)
    .then(() => message.success(t('common.copied', { label })))
    .catch(() => message.error(t('common.copyFailed')));
}

function canEditUser(u: AdminUserItem): boolean {
  if (!adminSnap.value) return false;
  return isSuperAdmin.value || (u.role !== '超级管理员' && u.role !== '管理员');
}

function canOperateTarget(u: AdminUserItem): boolean {
  if (!adminSnap.value) return false;
  return (
    isSuperAdmin.value ||
    (u.role !== '超级管理员' && u.role !== '管理员') ||
    u.username === adminSnap.value.operator
  );
}

function canBanUser(u: AdminUserItem): boolean {
  if (!adminSnap.value) return false;
  return (
    u.username !== adminSnap.value.operator &&
    u.role !== '超级管理员' &&
    (isSuperAdmin.value || u.role !== '管理员')
  );
}

function openEditModal(u: AdminUserItem) {
  editingUser.value = u;
  editModalOpen.value = true;
}

function openUserBehaviorAudit(username: string) {
  behaviorSelectedUser.value = username;
  activeTab.value = 'behavior';
}

async function handleGenerateSubmit(req: GenerateLicensesRequest) {
  const ok = await runAction(
    () => adminGenerateLicenses(req),
    t('admin.licGenerated', { count: req.count }),
  );
  if (ok) genModalOpen.value = false;
}

async function handleEditUserSubmit(req: EditUserRequest) {
  const ok = await runAction(
    () => adminEditUser(req),
    t('admin.userUpdated', { user: req.username }),
  );
  if (ok) editModalOpen.value = false;
}

async function handleDnsSave(servers: string[]) {
  const ok = await runAction(() => adminUpdateDns(servers), t('admin.sysDnsSaved'));
  if (ok) dnsModalOpen.value = false;
}

function handleModalSnapUpdate(snap: AdminSnapshot, msg: string) {
  adminSnap.value = snap;
  message.success(msg);
}
</script>

<template>
  <div class="admin-win">
    <aside class="admin-sidebar">
      <div class="admin-sidebar-top" data-tauri-drag-region>
        <span class="admin-sidebar-title" data-tauri-drag-region>{{ t('admin.title') }}</span>
      </div>

      <nav class="sidebar-nav" :aria-label="t('admin.navAria')">
        <button
          v-for="item in navItems"
          :key="item.id"
          type="button"
          class="nav-btn"
          :class="{ 'is-active': activeTab === item.id }"
          @click="activeTab = item.id"
        >
          <NIcon :size="17" aria-hidden="true">
            <KeyOutline v-if="item.id === 'licenses'" />
            <PeopleOutline v-else-if="item.id === 'users'" />
            <ServerOutline v-else-if="item.id === 'system'" />
            <PulseOutline v-else-if="item.id === 'behavior'" />
            <DocumentTextOutline v-else />
          </NIcon>
          <span>{{ item.label }}</span>
        </button>
      </nav>
    </aside>

    <main class="admin-main">
      <div class="content-drag-bar" data-tauri-drag-region>
        <WindowControls />
      </div>

      <div v-if="loading" class="admin-empty-pane">{{ t('admin.loading') }}</div>
      <div v-else-if="errorMsg" class="admin-empty-pane is-error">{{ errorMsg }}</div>

      <!-- ===== TAB 1: 激活码管理 ===== -->
      <div v-else-if="adminSnap && activeTab === 'licenses'" class="admin-pane">
        <div class="admin-pane-header">
          <h1 class="sn-pane-title">{{ t('admin.tabLicenses') }}</h1>
          <div class="admin-header-actions">
            <span class="sn-meta-pill">
              {{ t('admin.licAvailable', { unused: unusedLicenseCount, total: adminSnap.licenses.length }) }}
            </span>
            <NButton
              size="tiny"
              type="primary"
              style="height: 26px; padding: 0 12px;"
              @click="genModalOpen = true"
            >
              <template #icon>
                <NIcon :size="14"><AddOutline /></NIcon>
              </template>
              {{ t('common.generate') }}
            </NButton>
          </div>
        </div>

        <div class="admin-filter-row">
          <SegmentedControl
            :model-value="licenseFilter"
            :options="licenseFilterOptions"
            size="compact"
            :aria-label="t('admin.licFilterAria')"
            @update:model-value="(v) => { licenseFilter = v as 'all' | AdminLicenseStatus; }"
          />
          <NInput
            v-model:value="licenseSearch"
            size="small"
            clearable
            :placeholder="t('admin.licSearchPlaceholder')"
            style="width: 200px; height: 28px;"
          />
        </div>

        <div class="sn-card admin-list-card">
          <template v-if="filteredLicenses.length > 0">
            <div
              v-for="item in filteredLicenses"
              :key="item.code"
              class="sn-list-row admin-item-row"
            >
              <div class="admin-item-left">
                <div class="admin-code-row">
                  <NTooltip trigger="hover" :delay="1000">
                    <template #trigger>
                      <span
                        class="admin-license-dot"
                        :class="`is-${item.status}`"
                        :aria-label="statusLabel(item.status)"
                      />
                    </template>
                    {{ statusLabel(item.status) }}
                  </NTooltip>
                  <button
                    type="button"
                    class="license-key-copy admin-code-text"
                    @click="copyText(item.code, t('admin.licCopyLabel'))"
                  >
                    {{ item.code }}
                  </button>
                </div>
                <span class="admin-item-sub sn-mono" style="display: inline-flex; align-items: center; gap: 4px;">
                  <NTooltip v-if="item.unlimitedDuration" trigger="hover" :delay="1000">
                    <template #trigger>
                      <span style="display: inline-flex; align-items: center; gap: 2px;">
                        <NIcon :size="13"><InfiniteOutline /></NIcon>
                        <span>9999y</span>
                      </span>
                    </template>
                    9999y
                  </NTooltip>
                  <template v-else>{{ t('common.daysUnit', { count: item.durationDays }) }}</template>
                  <span>·</span>
                  <NTooltip v-if="item.unlimitedTraffic" trigger="hover" :delay="1000">
                    <template #trigger>
                      <span style="display: inline-flex; align-items: center; gap: 2px;">
                        <NIcon :size="13"><InfiniteOutline /></NIcon>
                        <span>9999 TB</span>
                      </span>
                    </template>
                    9999 TB
                  </NTooltip>
                  <template v-else>{{ item.quotaGb }} GB</template>
                  <template v-if="item.usedBy"> · {{ t('admin.licUsedBy', { user: item.usedBy }) }}</template>
                  <template v-else> · {{ item.createdAt }}</template>
                </span>
              </div>

              <div class="admin-item-right">
                <NTooltip trigger="hover" :delay="1000">
                  <template #trigger>
                    <button
                      type="button"
                      class="sn-icon-btn"
                      :aria-label="t('admin.licCopyAria')"
                      @click="copyText(item.code, t('admin.licCopyLabel'))"
                    >
                      <NIcon :size="15"><CopyOutline /></NIcon>
                    </button>
                  </template>
                  {{ t('admin.licCopyAria') }}
                </NTooltip>

                <NTooltip v-if="item.status === 'unused'" trigger="hover" :delay="1000">
                  <template #trigger>
                    <button
                      type="button"
                      class="sn-icon-btn is-warning"
                      :aria-label="t('admin.licRevokeAria')"
                      :disabled="busy"
                      @click="runAction(() => adminRevokeLicense(item.code), t('admin.licRevokedToast'))"
                    >
                      <NIcon :size="15"><BanOutline /></NIcon>
                    </button>
                  </template>
                  {{ t('admin.licRevokeAria') }}
                </NTooltip>

                <NTooltip v-if="item.status !== 'used'" trigger="hover" :delay="1000">
                  <template #trigger>
                    <button
                      type="button"
                      class="sn-icon-btn is-danger"
                      :aria-label="t('admin.licDeleteAria')"
                      :disabled="busy"
                      @click="runAction(() => adminDeleteLicense(item.code), t('admin.licDeletedToast'))"
                    >
                      <NIcon :size="15"><TrashOutline /></NIcon>
                    </button>
                  </template>
                  {{ t('admin.licDeleteAria') }}
                </NTooltip>
              </div>
            </div>
          </template>
          <div v-else class="rules-empty">{{ t('admin.licEmpty') }}</div>
        </div>
      </div>

      <!-- ===== TAB 2: 用户管理 ===== -->
      <div v-else-if="adminSnap && activeTab === 'users'" class="admin-pane">
        <div class="admin-pane-header">
          <h1 class="sn-pane-title">{{ t('admin.tabUsers') }}</h1>
          <span class="sn-meta-pill is-online">
            <span class="sn-dot" aria-hidden="true" />
            {{ t('admin.userOnlinePill', { online: onlineUserCount, total: adminSnap.users.length }) }}
          </span>
        </div>

        <div class="admin-filter-row">
          <SegmentedControl
            :model-value="userFilter"
            :options="userFilterOptions"
            size="compact"
            :aria-label="t('admin.userFilterAria')"
            @update:model-value="(v) => { userFilter = v as 'all' | 'online' | 'banned'; }"
          />
          <NInput
            v-model:value="userSearch"
            size="small"
            clearable
            :placeholder="t('admin.userSearchPlaceholder')"
            style="width: 200px; height: 28px;"
          />
        </div>

        <div class="sn-card admin-list-card">
          <template v-if="filteredUsers.length > 0">
            <div
              v-for="u in filteredUsers"
              :key="u.username"
              class="sn-list-row admin-user-row"
              :class="{ 'is-disabled': u.role === '封禁' }"
            >
              <div class="admin-item-left">
                <div class="admin-user-title">
                  <span
                    class="admin-user-dot"
                    :class="u.role === '封禁' ? 'is-disabled' : u.online ? 'is-online' : ''"
                    aria-hidden="true"
                  />
                  <span class="admin-user-name">{{ u.username }}</span>
                  <span class="sn-tag-role" :class="roleToneClass(u.role)">{{ tRole(u.role) }}</span>
                </div>
                <span class="admin-item-sub sn-mono" style="display: inline-flex; align-items: center; gap: 4px;">
                  <template v-if="u.online && u.virtualIp">{{ u.virtualIp }} · </template>
                  <NTooltip v-if="isInfiniteDurationDays(u.daysRemaining)" trigger="hover" :delay="1000">
                    <template #trigger>
                      <NIcon :size="14" :aria-label="t('common.unlimited')"><InfiniteOutline /></NIcon>
                    </template>
                    {{ t('common.unlimited') }}
                  </NTooltip>
                  <template v-else>{{ formatUserDuration(u) }}</template>
                  <span>·</span>
                  <NTooltip v-if="isInfiniteTrafficBytes(u.remainingBytes)" trigger="hover" :delay="1000">
                    <template #trigger>
                      <NIcon :size="14" :aria-label="t('common.unlimited')"><InfiniteOutline /></NIcon>
                    </template>
                    {{ t('common.unlimited') }}
                  </NTooltip>
                  <template v-else>{{ formatUserTraffic(u) }}</template>
                  <span>·</span>
                  <NTooltip v-if="u.speedLimitMbs === null || u.speedLimitMbs === undefined" trigger="hover" :delay="1000">
                    <template #trigger>
                      <NIcon :size="14" :aria-label="t('common.unlimited')"><InfiniteOutline /></NIcon>
                    </template>
                    {{ t('common.unlimited') }}
                  </NTooltip>
                  <template v-else>{{ formatUserSpeed(u) }}</template>
                  <span>· {{ u.boundDeviceCount }}/</span>
                  <NTooltip v-if="u.maxDeviceCount === 0" trigger="hover" :delay="1000">
                    <template #trigger>
                      <NIcon :size="14" :aria-label="t('common.unlimited')"><InfiniteOutline /></NIcon>
                    </template>
                    {{ t('common.unlimited') }}
                  </NTooltip>
                  <template v-else>{{ formatMaxDevices(u.maxDeviceCount) }}</template>
                </span>
              </div>

              <div class="admin-item-right">
                <NTooltip trigger="hover" :delay="1000">
                  <template #trigger>
                    <button
                      type="button"
                      class="sn-icon-btn"
                      :aria-label="t('adminBehavior.inspectUserAria')"
                      @click="openUserBehaviorAudit(u.username)"
                    >
                      <NIcon :size="15"><PulseOutline /></NIcon>
                    </button>
                  </template>
                  {{ t('adminBehavior.inspectUserAria') }}
                </NTooltip>

                <NTooltip v-if="canEditUser(u)" trigger="hover" :delay="1000">
                  <template #trigger>
                    <button
                      type="button"
                      class="sn-icon-btn"
                      :aria-label="t('admin.userEditAria')"
                      :disabled="busy"
                      @click="openEditModal(u)"
                    >
                      <NIcon :size="15"><CreateOutline /></NIcon>
                    </button>
                  </template>
                  {{ t('admin.userEditAria') }}
                </NTooltip>

                <NTooltip
                  v-if="u.online && canOperateTarget(u)"
                  trigger="hover"
                  :delay="1000"
                >
                  <template #trigger>
                    <button
                      type="button"
                      class="sn-icon-btn is-warning"
                      :aria-label="t('admin.userKickAria')"
                      :disabled="busy"
                      @click="runAction(() => adminKickUser(u.username), t('admin.userKicked', { user: u.username }))"
                    >
                      <NIcon :size="15"><PowerOutline /></NIcon>
                    </button>
                  </template>
                  {{ t('admin.userKickAria') }}
                </NTooltip>

                <NTooltip v-if="canBanUser(u)" trigger="hover" :delay="1000">
                  <template #trigger>
                    <button
                      type="button"
                      class="sn-icon-btn"
                      :class="u.role === '封禁' ? 'is-success' : 'is-danger'"
                      :aria-label="u.role === '封禁' ? t('admin.userUnbanAria') : t('admin.userBanAria')"
                      :disabled="busy"
                      @click="
                        runAction(
                          () => adminToggleUserStatus(u.username),
                          u.role === '封禁'
                            ? t('admin.userUnbannedToast', { user: u.username })
                            : t('admin.userBannedToast', { user: u.username }),
                        )
                      "
                    >
                      <NIcon :size="15">
                        <CheckmarkCircleOutline v-if="u.role === '封禁'" />
                        <BanOutline v-else />
                      </NIcon>
                    </button>
                  </template>
                  {{ u.role === '封禁' ? t('admin.userUnbanAria') : t('admin.userBanAria') }}
                </NTooltip>
              </div>
            </div>
          </template>
          <div v-else class="rules-empty">{{ t('admin.userEmpty') }}</div>
        </div>
      </div>

      <!-- ===== TAB 3: 系统信息 ===== -->
      <div v-else-if="adminSnap && activeTab === 'system'" class="admin-pane">
        <div class="admin-pane-header">
          <h1 class="sn-pane-title">{{ t('admin.tabSystem') }}</h1>
          <div class="admin-header-actions">
            <span class="sn-meta-pill is-online">
              <span class="sn-dot" aria-hidden="true" />
              {{ t('admin.sysHealthy') }}
            </span>
            <NSelect
              v-model:value="autoRefreshSec"
              size="tiny"
              style="width: 78px;"
              :options="autoRefreshOptions"
              :aria-label="t('admin.autoRefresh')"
            />
            <NTooltip trigger="hover" :delay="1000">
              <template #trigger>
                <button
                  type="button"
                  class="sn-icon-btn"
                  :aria-label="t('admin.refreshNow')"
                  @click="refreshSilent"
                >
                  <NIcon :size="15"><RefreshOutline /></NIcon>
                </button>
              </template>
              {{ t('admin.refreshNow') }}
            </NTooltip>
          </div>
        </div>

        <div class="admin-kpi-grid" style="flex-shrink: 0;">
          <div class="sn-card admin-kpi-card">
            <span class="admin-kpi-label">{{ t('admin.sysOnlineTunnels') }}</span>
            <span class="admin-kpi-value sn-mono">{{ adminSnap.system.onlineTunnels }}</span>
            <span class="admin-kpi-sub sn-mono">{{ t('admin.sysPeakToday', { peak: adminSnap.system.peakTunnels }) }}</span>
          </div>
          <div class="sn-card admin-kpi-card">
            <span class="admin-kpi-label">{{ t('admin.sysRegisteredUsers') }}</span>
            <span class="admin-kpi-value sn-mono">{{ adminSnap.users.length }}</span>
            <span class="admin-kpi-sub sn-mono">{{ t('admin.sysBannedCount', { count: bannedUserCount }) }}</span>
          </div>
          <div class="sn-card admin-kpi-card">
            <span class="admin-kpi-label">{{ t('admin.sysAvailableLicenses') }}</span>
            <span class="admin-kpi-value sn-mono">{{ unusedLicenseCount }}</span>
            <span class="admin-kpi-sub sn-mono">{{ t('admin.sysIssuedTotal', { count: adminSnap.licenses.length }) }}</span>
          </div>
        </div>

        <div class="sn-card conn-info-card" style="flex-shrink: 0;">
          <div class="sn-list-row conn-info-row">
            <span class="kv-label">{{ t('admin.sysGatewayHost') }}</span>
            <div class="kv-right">
              <span class="kv-val sn-mono sn-selectable">{{ adminSnap.system.gatewayHost }}</span>
              <NTooltip trigger="hover" :delay="1000">
                <template #trigger>
                  <button
                    type="button"
                    class="sn-icon-btn"
                    :aria-label="t('admin.sysCopyGatewayAria')"
                    @click="copyText(adminSnap.system.gatewayHost, t('admin.sysGatewayHost'))"
                  >
                    <NIcon :size="15"><CopyOutline /></NIcon>
                  </button>
                </template>
                {{ t('admin.sysCopyGatewayAria') }}
              </NTooltip>
            </div>
          </div>
          <div class="sn-list-row conn-info-row">
            <span class="kv-label">{{ t('admin.sysUptime') }}</span>
            <span class="kv-val sn-mono">{{ adminSnap.system.uptimeText }}</span>
          </div>
          <div class="sn-list-row conn-info-row">
            <span class="kv-label">{{ t('admin.sysResources') }}</span>
            <span class="kv-val sn-mono">
              {{ t('admin.sysResourcesVal', { cpu: adminSnap.system.cpuUsagePct.toFixed(1), used: adminSnap.system.memoryUsedMb, total: adminSnap.system.memoryTotalMb }) }}
            </span>
          </div>
          <div class="sn-list-row conn-info-row">
            <span class="kv-label">{{ t('admin.sysDns') }}</span>
            <div class="kv-right">
              <span class="kv-val sn-mono sn-selectable">
                {{ (adminSnap.system.dnsServers ?? []).join(', ') || '-' }}
              </span>
              <NTooltip trigger="hover" :delay="1000">
                <template #trigger>
                  <button
                    type="button"
                    class="sn-icon-btn"
                    :aria-label="t('admin.sysDnsEditAria')"
                    :disabled="busy"
                    @click="dnsModalOpen = true"
                  >
                    <NIcon :size="15"><CreateOutline /></NIcon>
                  </button>
                </template>
                {{ t('admin.sysDnsEditAria') }}
              </NTooltip>
            </div>
          </div>
        </div>

        <div class="sn-card admin-traffic-card" style="flex-shrink: 0;">
          <div class="telemetry-col">
            <div class="telemetry-head">{{ t('admin.sysThroughput') }}</div>
            <div class="telemetry-metrics">
              <div class="metric-row">
                <span class="metric-dir">{{ t('common.up') }}</span>
                <span class="metric-num">{{ formatRate(adminSnap.system.totalUpKbps) }}</span>
              </div>
              <div class="metric-row">
                <span class="metric-dir">{{ t('common.down') }}</span>
                <span class="metric-num">{{ formatRate(adminSnap.system.totalDownKbps) }}</span>
              </div>
            </div>
          </div>
          <div class="telemetry-divider" aria-hidden="true" />
          <div class="telemetry-col">
            <div class="telemetry-head">{{ t('admin.sysTodayTotal') }}</div>
            <div class="telemetry-metrics">
              <div class="metric-row">
                <span class="metric-dir">{{ t('common.up') }}</span>
                <span class="metric-num">{{ formatSignedBytes(adminSnap.system.todayUpBytes) }}</span>
              </div>
              <div class="metric-row">
                <span class="metric-dir">{{ t('common.down') }}</span>
                <span class="metric-num">{{ formatSignedBytes(adminSnap.system.todayDownBytes) }}</span>
              </div>
            </div>
          </div>
        </div>

        <AdminTrafficChart
          v-model:range="trafficRange"
          :analytics="trafficAnalytics"
          :loading="trafficLoading"
        />
      </div>

      <!-- ===== TAB 4: 行为审计 ===== -->
      <AdminBehaviorAudit
        v-else-if="adminSnap && activeTab === 'behavior'"
        v-model:selected-user="behaviorSelectedUser"
        :users="adminSnap.users"
        :refresh-tick="behaviorRefreshTick"
      />

      <!-- ===== TAB 5: 审计日志 ===== -->
      <div v-else-if="adminSnap && activeTab === 'audit'" class="admin-pane">
        <div class="admin-pane-header">
          <h1 class="sn-pane-title">{{ t('admin.tabAudit') }}</h1>
          <span class="sn-meta-pill">{{ t('admin.auditCount', { count: adminSnap.auditLogs.length }) }}</span>
        </div>

        <div class="sn-card admin-list-card">
          <template v-if="adminSnap.auditLogs.length > 0">
            <div
              v-for="entry in adminSnap.auditLogs"
              :key="entry.id"
              class="sn-list-row admin-item-row"
            >
              <div class="admin-item-left">
                <div class="admin-user-title">
                  <span class="sn-tag-muted">{{ entry.action }}</span>
                  <span class="admin-user-name sn-mono">{{ entry.target }}</span>
                </div>
                <span class="admin-item-sub">{{ entry.detail }}</span>
              </div>
              <div class="admin-audit-meta sn-mono">
                <span>{{ entry.operator }}</span>
                <span>{{ entry.time }}</span>
              </div>
            </div>
          </template>
          <div v-else class="rules-empty">{{ t('admin.auditEmpty') }}</div>
        </div>
      </div>
    </main>

    <AdminGenerateLicenseModal
      v-model:show="genModalOpen"
      :busy="busy"
      @submit="handleGenerateSubmit"
    />

    <AdminEditUserModal
      v-if="adminSnap"
      v-model:show="editModalOpen"
      :user="editingUser"
      :operator-role="adminSnap.operatorRole"
      :admin-count="adminCount"
      :busy="busy"
      @submit="handleEditUserSubmit"
      @snapshot-updated="handleModalSnapUpdate"
      @action-error="(m) => message.error(m)"
    />

    <AdminDnsModal
      v-if="adminSnap"
      v-model:show="dnsModalOpen"
      :servers="adminSnap.system.dnsServers ?? []"
      :busy="busy"
      @save="handleDnsSave"
    />
  </div>
</template>
