<script setup lang="ts">
import { computed, ref, watch } from 'vue';
import { CloseOutline } from '@vicons/ionicons5';
import {
  NButton,
  NIcon,
  NInput,
  NInputNumber,
  NModal,
  NSelect,
  type SelectOption,
} from 'naive-ui';
import type { AdminUserItem, EditUserRequest, UserRole } from '../types';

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
}>();

const role = ref<UserRole>('普通用户');
const daysRemaining = ref(30);
const newPassword = ref('');
const errorMsg = ref('');

const isTargetSuperAdmin = computed(() => props.user?.role === '超级管理员');
const isOpSuperAdmin = computed(() => props.operatorRole === '超级管理员');
const isSelectedUnlimited = computed(
  () => role.value === '超级管理员' || role.value === '管理员',
);

const roleOptions = computed<SelectOption[]>(() => {
  const adminLimitReached =
    props.adminCount >= 3 && props.user?.role !== '管理员';
  return [
    {
      label: '超级管理员（唯一 · 无限流量/时间）',
      value: '超级管理员',
      disabled: !isTargetSuperAdmin.value,
    },
    {
      label: `管理员（当前 ${props.adminCount}/3 · 无限流量/时间）`,
      value: '管理员',
      disabled: !isOpSuperAdmin.value || isTargetSuperAdmin.value || adminLimitReached,
    },
    {
      label: 'VIP（每月 10 次解绑机会）',
      value: 'VIP',
      disabled: isTargetSuperAdmin.value,
    },
    {
      label: '普通用户（每月 1 次解绑机会）',
      value: '普通用户',
      disabled: isTargetSuperAdmin.value,
    },
    {
      label: '封禁（禁止登录）',
      value: '封禁',
      disabled: isTargetSuperAdmin.value,
    },
  ];
});

watch(
  () => [props.show, props.user] as const,
  ([show, user]) => {
    if (show && user) {
      role.value = user.role as UserRole;
      daysRemaining.value = user.unlimited ? 30 : Math.max(0, user.daysRemaining);
      newPassword.value = '';
      errorMsg.value = '';
    }
  },
);

function adjustDays(delta: number) {
  daysRemaining.value = Math.min(3650, Math.max(0, Math.floor((daysRemaining.value ?? 0) + delta)));
}

function handleSubmit() {
  if (!props.user) return;
  const pwd = newPassword.value;
  if (pwd.length > 0 && pwd.length < 6) {
    errorMsg.value = '新密码长度至少为 6 位（留空表示不修改）';
    return;
  }
  errorMsg.value = '';
  emit('submit', {
    username: props.user.username,
    role: role.value,
    daysRemaining: isSelectedUnlimited.value
      ? null
      : Math.max(0, Math.floor(daysRemaining.value ?? 0)),
    newPassword: pwd.length > 0 ? pwd : null,
  });
}
</script>

<template>
  <NModal
    :show="show"
    :mask-closable="!busy"
    @update:show="(val) => emit('update:show', val)"
  >
    <div class="sn-modal-card admin-modal-card">
      <div class="sn-modal-header">
        <span>编辑用户 · {{ user?.username ?? '' }}</span>
        <button
          type="button"
          class="sn-modal-close"
          aria-label="关闭"
          :disabled="busy"
          @click="emit('update:show', false)"
        >
          <NIcon :size="16"><CloseOutline /></NIcon>
        </button>
      </div>

      <form class="admin-modal-form" @submit.prevent="handleSubmit">
        <div class="sn-modal-body admin-modal-body">
          <div>
            <label class="sn-field-label" for="edit-user-role">用户角色</label>
            <NSelect
              id="edit-user-role"
              v-model:value="role"
              size="small"
              :options="roleOptions"
              :disabled="isTargetSuperAdmin"
            />
            <div v-if="isTargetSuperAdmin" class="sn-modal-hint">
              系统唯一超级管理员，角色不可变更
            </div>
            <div
              v-else-if="adminCount >= 3 && user?.role !== '管理员' && isOpSuperAdmin"
              class="sn-modal-hint"
            >
              管理员数量已达上限（3/3）
            </div>
          </div>

          <div>
            <div class="sn-modal-field-row">
              <label class="sn-field-label" style="margin-bottom: 0;" for="edit-user-days">剩余时间</label>
              <div v-if="!isSelectedUnlimited" class="sn-preset-row">
                <button
                  type="button"
                  class="sn-preset-chip"
                  @click="adjustDays(30)"
                >
                  +30 天
                </button>
                <button
                  type="button"
                  class="sn-preset-chip"
                  @click="adjustDays(90)"
                >
                  +90 天
                </button>
                <button
                  type="button"
                  class="sn-preset-chip"
                  @click="adjustDays(365)"
                >
                  +365 天
                </button>
                <button
                  type="button"
                  class="sn-preset-chip"
                  @click="daysRemaining = 0"
                >
                  清零
                </button>
              </div>
            </div>

            <div v-if="isSelectedUnlimited" class="sn-modal-readonly-pill">
              无限时间 · 无限流量 · 免激活码
            </div>
            <NInputNumber
              v-else
              v-model:value="daysRemaining"
              size="small"
              :min="0"
              :max="3650"
              :precision="0"
              style="width: 100%;"
              :input-props="{ id: 'edit-user-days' }"
            >
              <template #suffix>天</template>
            </NInputNumber>
          </div>

          <div>
            <label class="sn-field-label" for="edit-user-pwd">重置密码</label>
            <NInput
              v-model:value="newPassword"
              size="small"
              type="password"
              show-password-on="click"
              placeholder="留空则不修改密码（至少 6 位）"
              :input-props="{ id: 'edit-user-pwd', autocomplete: 'new-password' }"
              @update:value="errorMsg = ''"
            />
          </div>

          <div v-if="errorMsg" class="sn-form-error" role="alert">
            {{ errorMsg }}
          </div>
        </div>

        <div class="sn-modal-footer">
          <NButton
            class="sn-btn-action"
            size="small"
            :disabled="busy"
            @click="emit('update:show', false)"
          >
            取消
          </NButton>
          <NButton
            class="sn-btn-action"
            size="small"
            type="primary"
            attr-type="submit"
            :loading="busy"
          >
            保存
          </NButton>
        </div>
      </form>
    </div>
  </NModal>
</template>
