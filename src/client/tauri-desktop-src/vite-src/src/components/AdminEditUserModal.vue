<script setup lang="ts">
import { computed, ref, watch } from 'vue';
import {
  BanOutline,
  CheckmarkCircleOutline,
  CloseOutline,
  InfiniteOutline,
  RefreshOutline,
  TrashOutline,
} from '@vicons/ionicons5';
import {
  NButton,
  NIcon,
  NInput,
  NInputNumber,
  NModal,
  NSelect,
  NTooltip,
  type SelectOption,
} from 'naive-ui';
import {
  adminGetUserDetail,
  adminRemoveUserDevice,
  adminResetUser,
  adminRevokeUserLicense,
  adminToggleUserDeviceBan,
} from '../api';
import { useI18n } from '../i18n';
import type {
  AdminSnapshot,
  AdminUserDetail,
  AdminUserItem,
  EditUserRequest,
  ResetUserRequest,
  UserRole,
} from '../types';
import { formatMaxDevices, formatSignedBytes, isInfiniteDurationDays, isInfiniteTrafficBytes } from '../utils/limits';
import SegmentedControl, { type SegmentedOption } from './SegmentedControl.vue';

const props = defineProps<{
  show: boolean;
  user: AdminUserItem | null;
  operatorRole: string;
  adminCount: number;
  busy?: boolean;
}>();

const emit = defineEmits<{
  'update:show': [value: boolean];
  submit: [req: EditUserRequest];
  snapshotUpdated: [snap: AdminSnapshot, msg: string];
  actionError: [msg: string];
}>();

const { t, tRole } = useI18n();
const subTab = ref<'basic' | 'licenses' | 'devices' | 'reset'>('basic');
const role = ref<UserRole>('普通用户');
const daysRemaining = ref(0);
const newPassword = ref('');
const speedMode = ref<'default' | 'unlimited' | 'custom'>('default');
const customSpeedMbs = ref(50);
const errorMsg = ref('');
const detailLoading = ref(false);
const actionBusy = ref(false);
const detail = ref<AdminUserDetail | null>(null);

const subTabOptions = computed<SegmentedOption[]>(() => [
  { value: 'basic', label: t('adminEdit.tabBasic') },
  { value: 'licenses', label: t('adminEdit.tabLicenses') },
  { value: 'devices', label: t('adminEdit.tabDevices') },
  { value: 'reset', label: t('adminEdit.tabReset') },
]);

const speedModeOptions = computed<SegmentedOption[]>(() => [
  { value: 'default', label: t('adminEdit.speedDefault') },
  { value: 'unlimited', label: t('common.unlimited') },
  { value: 'custom', label: t('adminEdit.speedCustom') },
]);

const isTargetSuperAdmin = computed(() => props.user?.role === '超级管理员');
const isOpSuperAdmin = computed(() => props.operatorRole === '超级管理员');

const roleDefaultSpeedText = computed(() => {
  switch (role.value) {
    case '超级管理员':
      return t('common.unlimited');
    case '管理员':
      return '100 MB/s';
    case 'VIP':
      return '30 MB/s';
    case '普通用户':
      return '10 MB/s';
    default:
      return '0 MB/s';
  }
});

const roleOptions = computed<SelectOption[]>(() => {
  const adminLimitReached = props.adminCount >= 3 && props.user?.role !== '管理员';
  return [
    {
      label: tRole('超级管理员'),
      value: '超级管理员',
      disabled: !isTargetSuperAdmin.value,
    },
    {
      label: `${tRole('管理员')} (${props.adminCount}/3)`,
      value: '管理员',
      disabled: !isOpSuperAdmin.value || isTargetSuperAdmin.value || adminLimitReached,
    },
    {
      label: tRole('VIP'),
      value: 'VIP',
      disabled: isTargetSuperAdmin.value,
    },
    {
      label: tRole('普通用户'),
      value: '普通用户',
      disabled: isTargetSuperAdmin.value,
    },
    {
      label: tRole('封禁'),
      value: '封禁',
      disabled: isTargetSuperAdmin.value,
    },
  ];
});

function syncFromUser(u: AdminUserItem) {
  role.value = u.role as UserRole;
  daysRemaining.value = u.daysRemaining;
  newPassword.value = '';
  if (u.speedLimitOverrideMbs === null || u.speedLimitOverrideMbs === undefined) {
    speedMode.value = 'default';
    customSpeedMbs.value = u.roleDefaultSpeedMbs ?? 10;
  } else if (u.speedLimitOverrideMbs === 0) {
    speedMode.value = 'unlimited';
    customSpeedMbs.value = u.roleDefaultSpeedMbs ?? 10;
  } else {
    speedMode.value = 'custom';
    customSpeedMbs.value = u.speedLimitOverrideMbs;
  }
}

async function loadDetail(username: string) {
  detailLoading.value = true;
  try {
    detail.value = await adminGetUserDetail(username);
    syncFromUser(detail.value.user);
  } catch (err) {
    emit('actionError', typeof err === 'string' ? err : t('admin.loadFailed'));
  } finally {
    detailLoading.value = false;
  }
}

watch(
  () => [props.show, props.user] as const,
  ([show, user]) => {
    if (show && user) {
      subTab.value = 'basic';
      errorMsg.value = '';
      detail.value = null;
      syncFromUser(user);
      void loadDetail(user.username);
    }
  },
);

function adjustDays(delta: number) {
  daysRemaining.value = Math.max(-3650000, Math.min(3650000, Math.floor((daysRemaining.value ?? 0) + delta)));
}

function handleSubmit() {
  if (!props.user) return;
  const pwd = newPassword.value;
  if (pwd.length > 0 && pwd.length < 6) {
    errorMsg.value = t('adminEdit.errPwdMin');
    return;
  }
  errorMsg.value = '';
  let speedOverride: number | null = -1;
  if (speedMode.value === 'unlimited') speedOverride = 0;
  else if (speedMode.value === 'custom') {
    speedOverride = Math.max(1, Math.floor(customSpeedMbs.value || 10));
  }
  emit('submit', {
    username: props.user.username,
    role: role.value,
    daysRemaining: isTargetSuperAdmin.value ? null : Math.floor(daysRemaining.value ?? 0),
    newPassword: pwd.length > 0 ? pwd : null,
    speedLimitOverrideMbs: speedOverride,
  });
}

async function runSubAction(fn: () => Promise<AdminSnapshot>, okMsg: string) {
  if (!props.user || actionBusy.value) return;
  actionBusy.value = true;
  try {
    const snap = await fn();
    emit('snapshotUpdated', snap, okMsg);
    await loadDetail(props.user.username);
  } catch (err) {
    emit('actionError', typeof err === 'string' ? err : t('admin.opFailed'));
  } finally {
    actionBusy.value = false;
  }
}

function doRevokeLicense(code: string) {
  if (!props.user) return;
  void runSubAction(
    () => adminRevokeUserLicense(props.user!.username, code),
    t('adminEdit.licRevokedToast', { code }),
  );
}

function doToggleDeviceBan(deviceHash: string) {
  if (!props.user) return;
  void runSubAction(
    () => adminToggleUserDeviceBan(props.user!.username, deviceHash),
    t('adminEdit.deviceUpdatedToast'),
  );
}

function doRemoveDevice(deviceHash: string) {
  if (!props.user) return;
  void runSubAction(
    () => adminRemoveUserDevice(props.user!.username, deviceHash),
    t('adminEdit.deviceRemovedToast'),
  );
}

function doReset(req: ResetUserRequest, okMsg: string) {
  if (!props.user) return;
  void runSubAction(() => adminResetUser(props.user!.username, req), okMsg);
}
</script>

<template>
  <NModal
    :show="show"
    :mask-closable="!busy && !actionBusy"
    @update:show="(val) => emit('update:show', val)"
  >
    <div class="sn-modal-card admin-modal-card" style="width: 520px; max-width: 94vw;">
      <div class="sn-modal-header">
        <span>{{ t('adminEdit.title', { user: user?.username ?? '' }) }}</span>
        <button
          type="button"
          class="sn-modal-close"
          :aria-label="t('common.close')"
          :disabled="busy || actionBusy"
          @click="emit('update:show', false)"
        >
          <NIcon :size="16"><CloseOutline /></NIcon>
        </button>
      </div>

      <div style="padding: 10px 18px 0;">
        <SegmentedControl
          :model-value="subTab"
          :options="subTabOptions"
          size="compact"
          :aria-label="t('adminEdit.title', { user: user?.username ?? '' })"
          @update:model-value="(v) => { subTab = v as 'basic' | 'licenses' | 'devices' | 'reset'; }"
        />
      </div>

      <!-- Tab 1: Basic + Speed -->
      <form v-if="subTab === 'basic'" class="admin-modal-form" @submit.prevent="handleSubmit">
        <div class="sn-modal-body admin-modal-body">
          <div>
            <label class="sn-field-label" for="edit-user-role">{{ t('adminEdit.roleLabel') }}</label>
            <NSelect
              id="edit-user-role"
              v-model:value="role"
              size="small"
              :options="roleOptions"
              :disabled="isTargetSuperAdmin"
            />
          </div>

          <div>
            <div class="sn-modal-field-row">
              <label class="sn-field-label" style="margin-bottom: 0;" for="edit-user-days">{{ t('adminEdit.daysLabel') }}</label>
              <div v-if="!isTargetSuperAdmin" class="sn-preset-row">
                <button type="button" class="sn-preset-chip" @click="adjustDays(30)">+30d</button>
                <button type="button" class="sn-preset-chip" @click="adjustDays(90)">+90d</button>
                <button type="button" class="sn-preset-chip" @click="adjustDays(365)">+365d</button>
                <button type="button" class="sn-preset-chip" @click="daysRemaining = 3649635">9999y</button>
                <button type="button" class="sn-preset-chip" @click="daysRemaining = 0">{{ t('adminEdit.clearDays') }}</button>
              </div>
            </div>
            <div v-if="isTargetSuperAdmin" class="sn-modal-readonly-pill sn-mono" style="display: inline-flex; align-items: center; gap: 6px; width: 100%;">
              <NIcon :size="15"><InfiniteOutline /></NIcon>
              <span>{{ daysRemaining }}d</span>
            </div>
            <NInputNumber
              v-else
              v-model:value="daysRemaining"
              size="small"
              :min="-3650000"
              :max="3650000"
              :precision="0"
              style="width: 100%;"
              :input-props="{ id: 'edit-user-days' }"
            >
              <template #suffix>
                <NIcon v-if="isInfiniteDurationDays(daysRemaining)" :size="14"><InfiniteOutline /></NIcon>
                <template v-else>{{ t('adminEdit.daysSuffix') }}</template>
              </template>
            </NInputNumber>
          </div>

          <div>
            <div class="sn-modal-field-row">
              <label class="sn-field-label" style="margin-bottom: 0;">{{ t('adminEdit.speedLabel') }}</label>
              <SegmentedControl
                :model-value="speedMode"
                :options="speedModeOptions"
                size="compact"
                :aria-label="t('adminEdit.speedLabel')"
                @update:model-value="(v) => { speedMode = v as 'default' | 'unlimited' | 'custom'; }"
              />
            </div>
            <div v-if="speedMode === 'default'" class="sn-modal-readonly-pill sn-mono">
              {{ t('adminEdit.speedDefault') }}: {{ roleDefaultSpeedText }}
            </div>
            <div v-else-if="speedMode === 'unlimited'" class="sn-modal-readonly-pill sn-mono">
              {{ t('common.unlimited') }}
            </div>
            <NInputNumber
              v-else
              v-model:value="customSpeedMbs"
              size="small"
              :min="1"
              :max="10000"
              :precision="0"
              style="width: 100%;"
            >
              <template #suffix>MB/s</template>
            </NInputNumber>
          </div>

          <div>
            <label class="sn-field-label" for="edit-user-pwd">{{ t('adminEdit.resetPwdLabel') }}</label>
            <NInput
              v-model:value="newPassword"
              size="small"
              type="password"
              show-password-on="click"
              :placeholder="t('adminEdit.resetPwdPlaceholder')"
              :input-props="{ id: 'edit-user-pwd', autocomplete: 'new-password' }"
              @update:value="errorMsg = ''"
            />
          </div>

          <div v-if="errorMsg" class="sn-form-error" role="alert">{{ errorMsg }}</div>
        </div>

        <div class="sn-modal-footer">
          <NButton class="sn-btn-action" size="small" :disabled="busy" @click="emit('update:show', false)">
            {{ t('common.cancel') }}
          </NButton>
          <NButton class="sn-btn-action" size="small" type="primary" attr-type="submit" :loading="busy">
            {{ t('common.save') }}
          </NButton>
        </div>
      </form>

      <!-- Tab 2: Activation Records (with Revoke) -->
      <div v-else-if="subTab === 'licenses'" class="sn-modal-body admin-modal-body">
        <div v-if="detailLoading" class="rules-empty">{{ t('admin.loading') }}</div>
        <div v-else-if="detail && detail.licenses.length > 0" class="sn-card" style="max-height: 280px; overflow-y: auto;">
          <div
            v-for="lic in detail.licenses"
            :key="lic.code"
            class="sn-list-row"
            style="padding: 8px 12px; gap: 8px; display: flex; align-items: center; justify-content: space-between;"
          >
            <div style="display: flex; flex-direction: column; gap: 2px; min-width: 0;">
              <span class="sn-mono" style="font-size: 12.5px; font-weight: 500;">{{ lic.code }}</span>
              <span class="admin-item-sub sn-mono">
                {{ lic.unlimitedDuration ? '9999y' : `${lic.durationDays}d` }} ·
                {{ lic.unlimitedTraffic ? '9999 TB' : `${lic.quotaGb} GB` }} ·
                {{ lic.usedAt || lic.createdAt }}
                <template v-if="lic.status === 'revoked'"> · {{ t('admin.licRevoked') }}</template>
              </span>
            </div>
            <NTooltip v-if="lic.status === 'used' && !isTargetSuperAdmin" trigger="hover" :delay="1000">
              <template #trigger>
                <NButton
                  size="tiny"
                  type="error"
                  secondary
                  :disabled="actionBusy"
                  @click="doRevokeLicense(lic.code)"
                >
                  {{ t('adminEdit.revokeBtn') }}
                </NButton>
              </template>
              {{ t('adminEdit.revokeTooltip') }}
            </NTooltip>
          </div>
        </div>
        <div v-else class="rules-empty">{{ t('adminEdit.noLicenses') }}</div>
        <div class="sn-modal-footer" style="padding: 8px 0 0;">
          <NButton size="small" @click="emit('update:show', false)">{{ t('common.close') }}</NButton>
        </div>
      </div>

      <!-- Tab 3: Bound Devices -->
      <div v-else-if="subTab === 'devices'" class="sn-modal-body admin-modal-body">
        <div v-if="detail" class="admin-item-sub sn-mono">
          {{ t('profile.boundDevices', { bound: detail.devices.length, max: formatMaxDevices(detail.user.maxDeviceCount) }) }}
        </div>
        <div v-if="detailLoading" class="rules-empty">{{ t('admin.loading') }}</div>
        <div v-else-if="detail && detail.devices.length > 0" class="sn-card" style="max-height: 260px; overflow-y: auto;">
          <div
            v-for="dev in detail.devices"
            :key="dev.deviceHash"
            class="sn-list-row"
            style="padding: 8px 12px; gap: 8px; display: flex; align-items: center; justify-content: space-between;"
          >
            <div style="display: flex; flex-direction: column; gap: 2px; min-width: 0; flex: 1;">
              <div style="display: flex; align-items: center; gap: 6px;">
                <span
                  class="admin-user-dot"
                  :class="dev.isBanned ? 'is-disabled' : dev.isActived ? 'is-online' : ''"
                />
                <span style="font-size: 13px; font-weight: 500;">{{ dev.deviceName }}</span>
                <span v-if="dev.isBanned" class="sn-tag-muted">{{ t('admin.userBanned') }}</span>
              </div>
              <span class="admin-item-sub sn-mono" style="overflow: hidden; text-overflow: ellipsis; white-space: nowrap;">
                {{ dev.loginIp || '-' }} · {{ dev.deviceHash }}
              </span>
            </div>
            <div class="admin-item-right">
              <NTooltip trigger="hover" :delay="1000">
                <template #trigger>
                  <button
                    type="button"
                    class="sn-icon-btn"
                    :class="dev.isBanned ? 'is-success' : 'is-warning'"
                    :aria-label="dev.isBanned ? t('admin.userUnbanAria') : t('admin.userBanAria')"
                    :disabled="actionBusy"
                    @click="doToggleDeviceBan(dev.deviceHash)"
                  >
                    <NIcon :size="15">
                      <CheckmarkCircleOutline v-if="dev.isBanned" />
                      <BanOutline v-else />
                    </NIcon>
                  </button>
                </template>
                {{ dev.isBanned ? t('admin.userUnbanAria') : t('admin.userBanAria') }}
              </NTooltip>
              <NTooltip trigger="hover" :delay="1000">
                <template #trigger>
                  <button
                    type="button"
                    class="sn-icon-btn is-danger"
                    :aria-label="t('common.delete')"
                    :disabled="actionBusy"
                    @click="doRemoveDevice(dev.deviceHash)"
                  >
                    <NIcon :size="15"><TrashOutline /></NIcon>
                  </button>
                </template>
                {{ t('common.delete') }}
              </NTooltip>
            </div>
          </div>
        </div>
        <div v-else class="rules-empty">{{ t('adminEdit.noDevices') }}</div>
        <div class="sn-modal-footer" style="padding: 8px 0 0;">
          <NButton size="small" @click="emit('update:show', false)">{{ t('common.close') }}</NButton>
        </div>
      </div>

      <!-- Tab 4: Independent Resets -->
      <div v-else class="sn-modal-body admin-modal-body">
        <div class="sn-card">
          <div class="sn-list-row" style="padding: 10px 14px; display: flex; align-items: center; justify-content: space-between;">
            <div class="setting-text">
              <span class="setting-title">{{ t('adminEdit.resetTraffic') }}</span>
              <span class="setting-desc sn-mono" style="display: inline-flex; align-items: center; gap: 4px;">
                <NIcon v-if="detail && isInfiniteTrafficBytes(detail.user.remainingBytes)" :size="14"><InfiniteOutline /></NIcon>
                <template v-else>{{ formatSignedBytes(detail?.user.remainingBytes ?? user?.remainingBytes ?? 0) }}</template>
              </span>
            </div>
            <NButton
              size="tiny"
              type="warning"
              secondary
              :disabled="actionBusy"
              @click="doReset({ resetTraffic: true, resetDuration: false, resetDevices: false }, t('adminEdit.resetTrafficToast'))"
            >
              <template #icon><NIcon :size="13"><RefreshOutline /></NIcon></template>
              {{ t('adminEdit.resetBtn') }}
            </NButton>
          </div>
          <div class="sn-list-row" style="padding: 10px 14px; display: flex; align-items: center; justify-content: space-between;">
            <div class="setting-text">
              <span class="setting-title">{{ t('adminEdit.resetDuration') }}</span>
              <span class="setting-desc sn-mono" style="display: inline-flex; align-items: center; gap: 4px;">
                <NIcon v-if="detail && isInfiniteDurationDays(detail.user.daysRemaining)" :size="14"><InfiniteOutline /></NIcon>
                <template v-else>{{ t('admin.userDaysLeft', { days: detail?.user.daysRemaining ?? user?.daysRemaining ?? 0 }) }}</template>
              </span>
            </div>
            <NButton
              size="tiny"
              type="warning"
              secondary
              :disabled="actionBusy"
              @click="doReset({ resetTraffic: false, resetDuration: true, resetDevices: false }, t('adminEdit.resetDurationToast'))"
            >
              <template #icon><NIcon :size="13"><RefreshOutline /></NIcon></template>
              {{ t('adminEdit.resetBtn') }}
            </NButton>
          </div>
          <div class="sn-list-row" style="padding: 10px 14px; display: flex; align-items: center; justify-content: space-between;">
            <div class="setting-text">
              <span class="setting-title">{{ t('adminEdit.resetDevices') }}</span>
              <span class="setting-desc sn-mono">
                {{ detail?.devices.length ?? user?.boundDeviceCount ?? 0 }} / {{ formatMaxDevices(detail?.user.maxDeviceCount ?? user?.maxDeviceCount ?? 0) }}
              </span>
            </div>
            <NButton
              size="tiny"
              type="error"
              secondary
              :disabled="actionBusy"
              @click="doReset({ resetTraffic: false, resetDuration: false, resetDevices: true }, t('adminEdit.resetDevicesToast'))"
            >
              <template #icon><NIcon :size="13"><RefreshOutline /></NIcon></template>
              {{ t('adminEdit.resetBtn') }}
            </NButton>
          </div>
        </div>
        <div class="sn-modal-footer" style="padding: 8px 0 0;">
          <NButton size="small" @click="emit('update:show', false)">{{ t('common.close') }}</NButton>
        </div>
      </div>
    </div>
  </NModal>
</template>
