<script setup lang="ts">
import { computed, onMounted, onUnmounted, ref } from 'vue';
import {
  AddOutline,
  BanOutline,
  CheckmarkCircleOutline,
  CopyOutline,
  CreateOutline,
  DocumentTextOutline,
  KeyOutline,
  PeopleOutline,
  PowerOutline,
  ServerOutline,
  TrashOutline,
} from '@vicons/ionicons5';
import { NButton, NIcon, NInput, NTooltip, useMessage } from 'naive-ui';
import {
  adminDeleteLicense,
  adminEditUser,
  adminGenerateLicenses,
  adminKickUser,
  adminRevokeLicense,
  adminToggleUserStatus,
  getAdminSnapshot,
  subscribeAdminState,
} from '../api';
import type {
  AdminLicenseItem,
  AdminLicenseStatus,
  AdminSnapshot,
  AdminTab,
  AdminUserItem,
  EditUserRequest,
  GenerateLicensesRequest,
} from '../types';
import AdminEditUserModal from './AdminEditUserModal.vue';
import AdminGenerateLicenseModal from './AdminGenerateLicenseModal.vue';
import SegmentedControl, { type SegmentedOption } from './SegmentedControl.vue';
import WindowControls from './WindowControls.vue';

const message = useMessage();
const adminSnap = ref<AdminSnapshot | null>(null);
const loading = ref(true);
const busy = ref(false);
const errorMsg = ref('');
const activeTab = ref<AdminTab>('licenses');

// License controls
const genModalOpen = ref(false);
const licenseFilter = ref<'all' | AdminLicenseStatus>('all');
const licenseSearch = ref('');

// User controls
const editModalOpen = ref(false);
const editingUser = ref<AdminUserItem | null>(null);
const userFilter = ref<'all' | 'online' | 'banned'>('all');
const userSearch = ref('');

let unlisten: (() => void) | undefined;

const licenseFilterOptions: SegmentedOption[] = [
  { value: 'all', label: '全部' },
  { value: 'unused', label: '未使用' },
  { value: 'used', label: '已使用' },
  { value: 'revoked', label: '已作废' },
];

const userFilterOptions: SegmentedOption[] = [
  { value: 'all', label: '全部' },
  { value: 'online', label: '在线' },
  { value: 'banned', label: '封禁' },
];

const navItems: Array<{ id: AdminTab; label: string }> = [
  { id: 'licenses', label: '激活码管理' },
  { id: 'users', label: '用户管理' },
  { id: 'system', label: '系统信息' },
  { id: 'audit', label: '审计日志' },
];

onMounted(async () => {
  await refresh();
  unlisten = await subscribeAdminState((next) => {
    adminSnap.value = next;
  });
});

onUnmounted(() => {
  unlisten?.();
});

async function refresh() {
  loading.value = true;
  errorMsg.value = '';
  try {
    adminSnap.value = await getAdminSnapshot();
  } catch (err) {
    errorMsg.value = typeof err === 'string' ? err : '加载管理数据失败';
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
    message.error(typeof err === 'string' ? err : '操作失败');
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
  if (status === 'unused') return '未使用';
  if (status === 'used') return '已使用';
  return '已作废';
}

function roleToneClass(role: string): string {
  if (role === '超级管理员') return 'is-super';
  if (role === '管理员') return 'is-admin';
  if (role === 'VIP') return 'is-vip';
  if (role === '封禁') return 'is-banned';
  return 'is-user';
}

function formatBytes(bytes: number): string {
  if (bytes >= 1024 ** 3) return `${(bytes / 1024 ** 3).toFixed(1)} GB`;
  if (bytes >= 1024 ** 2) return `${(bytes / 1024 ** 2).toFixed(1)} MB`;
  return `${(bytes / 1024).toFixed(0)} KB`;
}

function formatRate(kbps: number): string {
  if (kbps >= 1024) return `${(kbps / 1024).toFixed(2)} MB/s`;
  return `${kbps.toFixed(1)} KB/s`;
}

function copyText(text: string, label: string) {
  navigator.clipboard
    ?.writeText(text)
    .then(() => message.success(`已复制${label}`))
    .catch(() => message.error('复制失败'));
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

async function handleGenerateSubmit(req: GenerateLicensesRequest) {
  const ok = await runAction(
    () => adminGenerateLicenses(req),
    `已生成 ${req.count} 个激活码`,
  );
  if (ok) genModalOpen.value = false;
}

async function handleEditUserSubmit(req: EditUserRequest) {
  const ok = await runAction(
    () => adminEditUser(req),
    `已更新用户 ${req.username}`,
  );
  if (ok) editModalOpen.value = false;
}
</script>

<template>
  <div class="admin-win">
    <aside class="admin-sidebar">
      <div class="admin-sidebar-top" data-tauri-drag-region>
        <span class="admin-sidebar-title" data-tauri-drag-region>管理面板</span>
        <span
          v-if="adminSnap"
          class="sn-tag-role"
          :class="roleToneClass(adminSnap.operatorRole)"
        >
          {{ adminSnap.operatorRole }}
        </span>
      </div>

      <nav class="sidebar-nav" aria-label="管理面板导航">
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
            <DocumentTextOutline v-else />
          </NIcon>
          <span>{{ item.label }}</span>
        </button>
      </nav>

      <div v-if="adminSnap" class="admin-sidebar-foot sn-mono">
        操作员 {{ adminSnap.operator }}
      </div>
    </aside>

    <main class="admin-main">
      <div class="content-drag-bar" data-tauri-drag-region>
        <WindowControls />
      </div>

      <div v-if="loading" class="admin-empty-pane">正在加载管理数据...</div>
      <div v-else-if="errorMsg" class="admin-empty-pane is-error">{{ errorMsg }}</div>

      <!-- ===== TAB 1: 激活码管理 ===== -->
      <div v-else-if="adminSnap && activeTab === 'licenses'" class="admin-pane">
        <div class="admin-pane-header">
          <h1 class="sn-pane-title">激活码管理</h1>
          <div class="admin-header-actions">
            <span class="sn-meta-pill">
              可用 {{ unusedLicenseCount }} / 共 {{ adminSnap.licenses.length }}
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
              生成
            </NButton>
          </div>
        </div>

        <div class="admin-filter-row">
          <SegmentedControl
            :model-value="licenseFilter"
            :options="licenseFilterOptions"
            size="compact"
            aria-label="筛选激活码状态"
            @update:model-value="(v) => { licenseFilter = v as 'all' | AdminLicenseStatus; }"
          />
          <NInput
            v-model:value="licenseSearch"
            size="small"
            clearable
            placeholder="搜索激活码或使用者"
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
                    @click="copyText(item.code, '激活码')"
                  >
                    {{ item.code }}
                  </button>
                </div>
                <span class="admin-item-sub sn-mono">
                  {{ item.durationDays }} 天 · {{ item.quotaGb }} GB ·
                  {{ item.speedLimitEnabled ? `限速 ${item.speedLimitMbps ?? 50} Mbps` : '不限速' }}
                  <template v-if="item.usedBy"> · 使用者 {{ item.usedBy }}</template>
                  <template v-else> · {{ item.createdAt }}</template>
                </span>
              </div>

              <div class="admin-item-right">
                <NTooltip trigger="hover" :delay="1000">
                  <template #trigger>
                    <button
                      type="button"
                      class="sn-icon-btn"
                      aria-label="复制激活码"
                      @click="copyText(item.code, '激活码')"
                    >
                      <NIcon :size="15"><CopyOutline /></NIcon>
                    </button>
                  </template>
                  复制激活码
                </NTooltip>

                <NTooltip v-if="item.status === 'unused'" trigger="hover" :delay="1000">
                  <template #trigger>
                    <button
                      type="button"
                      class="sn-icon-btn is-warning"
                      aria-label="作废激活码"
                      :disabled="busy"
                      @click="runAction(() => adminRevokeLicense(item.code), '已作废激活码')"
                    >
                      <NIcon :size="15"><BanOutline /></NIcon>
                    </button>
                  </template>
                  作废激活码
                </NTooltip>

                <NTooltip v-if="item.status !== 'used'" trigger="hover" :delay="1000">
                  <template #trigger>
                    <button
                      type="button"
                      class="sn-icon-btn is-danger"
                      aria-label="删除激活码"
                      :disabled="busy"
                      @click="runAction(() => adminDeleteLicense(item.code), '已删除激活码')"
                    >
                      <NIcon :size="15"><TrashOutline /></NIcon>
                    </button>
                  </template>
                  删除激活码
                </NTooltip>
              </div>
            </div>
          </template>
          <div v-else class="rules-empty">没有符合条件的激活码</div>
        </div>
      </div>

      <!-- ===== TAB 2: 用户管理 ===== -->
      <div v-else-if="adminSnap && activeTab === 'users'" class="admin-pane">
        <div class="admin-pane-header">
          <h1 class="sn-pane-title">用户管理</h1>
          <span class="sn-meta-pill is-online">
            <span class="sn-dot" aria-hidden="true" />
            在线 {{ onlineUserCount }} / 共 {{ adminSnap.users.length }}
          </span>
        </div>

        <div class="admin-filter-row">
          <SegmentedControl
            :model-value="userFilter"
            :options="userFilterOptions"
            size="compact"
            aria-label="筛选用户状态"
            @update:model-value="(v) => { userFilter = v as 'all' | 'online' | 'banned'; }"
          />
          <NInput
            v-model:value="userSearch"
            size="small"
            clearable
            placeholder="搜索用户名或角色"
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
                  <span class="sn-tag-role" :class="roleToneClass(u.role)">{{ u.role }}</span>
                </div>
                <span class="admin-item-sub sn-mono">
                  <template v-if="u.unlimited">
                    <template v-if="u.online && u.virtualIp">{{ u.virtualIp }} · </template>
                    无限时间 · 无限流量 · 免激活 · 设备 {{ u.boundDeviceCount }}/{{ u.maxDeviceCount }}
                  </template>
                  <template v-else-if="u.role === '封禁'">
                    已封禁 · 禁止登录 · 剩余 {{ u.daysRemaining }} 天 · {{ formatBytes(u.remainingBytes) }}
                  </template>
                  <template v-else-if="u.role === 'VIP'">
                    <template v-if="u.online && u.virtualIp">{{ u.virtualIp }} · </template>
                    剩余 {{ u.daysRemaining }} 天 · {{ formatBytes(u.remainingBytes) }} · 月解绑 {{ u.unbindQuota }} 次 · 设备 {{ u.boundDeviceCount }}/{{ u.maxDeviceCount }}
                  </template>
                  <template v-else>
                    <template v-if="u.online && u.virtualIp">{{ u.virtualIp }} · </template>
                    剩余 {{ u.daysRemaining }} 天 · {{ formatBytes(u.remainingBytes) }} · 设备 {{ u.boundDeviceCount }}/{{ u.maxDeviceCount }}
                  </template>
                </span>
              </div>

              <div class="admin-item-right">
                <NTooltip v-if="canEditUser(u)" trigger="hover" :delay="1000">
                  <template #trigger>
                    <button
                      type="button"
                      class="sn-icon-btn"
                      aria-label="编辑用户"
                      :disabled="busy"
                      @click="openEditModal(u)"
                    >
                      <NIcon :size="15"><CreateOutline /></NIcon>
                    </button>
                  </template>
                  编辑用户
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
                      aria-label="强制下线"
                      :disabled="busy"
                      @click="runAction(() => adminKickUser(u.username), `已将 ${u.username} 下线`)"
                    >
                      <NIcon :size="15"><PowerOutline /></NIcon>
                    </button>
                  </template>
                  强制下线
                </NTooltip>

                <NTooltip v-if="canBanUser(u)" trigger="hover" :delay="1000">
                  <template #trigger>
                    <button
                      type="button"
                      class="sn-icon-btn"
                      :class="u.role === '封禁' ? 'is-success' : 'is-danger'"
                      :aria-label="u.role === '封禁' ? '解除封禁' : '封禁用户'"
                      :disabled="busy"
                      @click="
                        runAction(
                          () => adminToggleUserStatus(u.username),
                          u.role === '封禁' ? `已解除封禁 ${u.username}` : `已封禁 ${u.username}`,
                        )
                      "
                    >
                      <NIcon :size="15">
                        <CheckmarkCircleOutline v-if="u.role === '封禁'" />
                        <BanOutline v-else />
                      </NIcon>
                    </button>
                  </template>
                  {{ u.role === '封禁' ? '解除封禁' : '封禁用户' }}
                </NTooltip>
              </div>
            </div>
          </template>
          <div v-else class="rules-empty">没有符合条件的用户</div>
        </div>
      </div>

      <!-- ===== TAB 3: 系统信息 ===== -->
      <div v-else-if="adminSnap && activeTab === 'system'" class="admin-pane">
        <div class="admin-pane-header">
          <h1 class="sn-pane-title">系统信息</h1>
          <div class="admin-header-actions">
            <span class="sn-meta-pill is-online">
              <span class="sn-dot" aria-hidden="true" />
              运行正常
            </span>
            <NButton size="tiny" :loading="loading" @click="refresh">刷新</NButton>
          </div>
        </div>

        <div class="admin-kpi-grid">
          <div class="sn-card admin-kpi-card">
            <span class="admin-kpi-label">在线隧道</span>
            <span class="admin-kpi-value sn-mono">{{ adminSnap.system.onlineTunnels }}</span>
            <span class="admin-kpi-sub sn-mono">今日峰值 {{ adminSnap.system.peakTunnels }}</span>
          </div>
          <div class="sn-card admin-kpi-card">
            <span class="admin-kpi-label">注册用户</span>
            <span class="admin-kpi-value sn-mono">{{ adminSnap.users.length }}</span>
            <span class="admin-kpi-sub sn-mono">封禁 {{ bannedUserCount }}</span>
          </div>
          <div class="sn-card admin-kpi-card">
            <span class="admin-kpi-label">可用激活码</span>
            <span class="admin-kpi-value sn-mono">{{ unusedLicenseCount }}</span>
            <span class="admin-kpi-sub sn-mono">累计发放 {{ adminSnap.licenses.length }}</span>
          </div>
        </div>

        <div class="sn-card conn-info-card">
          <div class="sn-list-row conn-info-row">
            <span class="kv-label">网关地址</span>
            <div class="kv-right">
              <span class="kv-val sn-mono sn-selectable">{{ adminSnap.system.gatewayHost }}</span>
              <NTooltip trigger="hover" :delay="1000">
                <template #trigger>
                  <button
                    type="button"
                    class="sn-icon-btn"
                    aria-label="复制网关地址"
                    @click="copyText(adminSnap.system.gatewayHost, '网关地址')"
                  >
                    <NIcon :size="15"><CopyOutline /></NIcon>
                  </button>
                </template>
                复制网关地址
              </NTooltip>
            </div>
          </div>
          <div class="sn-list-row conn-info-row">
            <span class="kv-label">运行时长</span>
            <span class="kv-val sn-mono">{{ adminSnap.system.uptimeText }}</span>
          </div>
          <div class="sn-list-row conn-info-row">
            <span class="kv-label">资源占用</span>
            <span class="kv-val sn-mono">
              CPU {{ adminSnap.system.cpuUsagePct.toFixed(1) }}% · 内存 {{ adminSnap.system.memoryUsedMb }} / {{ adminSnap.system.memoryTotalMb }} MB
            </span>
          </div>
        </div>

        <div class="sn-card admin-traffic-card">
          <div class="telemetry-col">
            <div class="telemetry-head">实时吞吐</div>
            <div class="telemetry-metrics">
              <div class="metric-row">
                <span class="metric-dir">上行</span>
                <span class="metric-num">{{ formatRate(adminSnap.system.totalUpKbps) }}</span>
              </div>
              <div class="metric-row">
                <span class="metric-dir">下行</span>
                <span class="metric-num">{{ formatRate(adminSnap.system.totalDownKbps) }}</span>
              </div>
            </div>
          </div>
          <div class="telemetry-divider" aria-hidden="true" />
          <div class="telemetry-col">
            <div class="telemetry-head">今日累计</div>
            <div class="telemetry-metrics">
              <div class="metric-row">
                <span class="metric-dir">上行</span>
                <span class="metric-num">{{ formatBytes(adminSnap.system.todayUpBytes) }}</span>
              </div>
              <div class="metric-row">
                <span class="metric-dir">下行</span>
                <span class="metric-num">{{ formatBytes(adminSnap.system.todayDownBytes) }}</span>
              </div>
            </div>
          </div>
        </div>
      </div>

      <!-- ===== TAB 4: 审计日志 ===== -->
      <div v-else-if="adminSnap && activeTab === 'audit'" class="admin-pane">
        <div class="admin-pane-header">
          <h1 class="sn-pane-title">审计日志</h1>
          <span class="sn-meta-pill">共 {{ adminSnap.auditLogs.length }} 条</span>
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
          <div v-else class="rules-empty">暂无审计记录</div>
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
    />
  </div>
</template>
