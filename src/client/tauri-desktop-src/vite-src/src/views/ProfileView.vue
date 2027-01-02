<script setup lang="ts">
import { ref } from 'vue';
import {
  Ban,
  CopyOutline,
  Diamond,
  EyeOffOutline,
  EyeOutline,
  InfiniteOutline,
  Person,
  ShieldCheckmark,
} from '@vicons/ionicons5';
import { NButton, NIcon, NTooltip } from 'naive-ui';
import { isTauri } from '../api';
import UserAvatar from '../components/UserAvatar.vue';
import { useI18n } from '../i18n';
import type { ProfileInfo } from '../types';
import { formatMaxDevices, isInfiniteDurationDays } from '../utils/limits';

defineProps<{
  profile: ProfileInfo;
  machineId: string;
  avatarUrl: string | null;
}>();

const emit = defineEmits<{
  avatarChange: [url: string];
  pickAvatar: [];
  openChangePassword: [];
  openLicenseHistory: [];
  copy: [text: string, label: string];
}>();

const { t, tRole } = useI18n();
const showKey = ref(false);
const fileInput = ref<HTMLInputElement | null>(null);

function triggerAvatarPicker() {
  if (isTauri()) {
    emit('pickAvatar');
  } else {
    fileInput.value?.click();
  }
}

function onFileSelected(event: Event) {
  const input = event.target as HTMLInputElement;
  const file = input.files?.[0];
  if (!file) return;
  const reader = new FileReader();
  reader.onload = () => {
    if (typeof reader.result === 'string') {
      emit('avatarChange', reader.result);
    }
  };
  reader.readAsDataURL(file);
}

function formatDateTime(raw: string): string {
  const m = raw.match(/^(\d{4}-\d{2}-\d{2})_(\d{2})-(\d{2})/);
  if (m) return `${m[1]} ${m[2]}:${m[3]}`;
  return raw.replace('_', ' ');
}

function roleToneClass(role: string): string {
  if (role === '超级管理员') return 'is-super';
  if (role === '管理员') return 'is-admin';
  if (role === 'VIP') return 'is-vip';
  if (role === '封禁') return 'is-banned';
  return 'is-user';
}
</script>

<template>
  <div class="sn-pane-body">
    <div class="sn-pane-header">
      <h1 class="sn-pane-title">{{ t('profile.title') }}</h1>
    </div>

    <div class="sn-card profile-header-card">
      <div class="profile-identity">
        <div class="profile-avatar-wrap">
          <div class="profile-avatar-lg">
            <UserAvatar :src="avatarUrl" :alt="t('common.userAvatar')" :icon-size="26" />
          </div>
          <NTooltip trigger="hover" :delay="1000">
            <template #trigger>
              <span
                class="profile-role-badge"
                :class="roleToneClass(profile.role)"
                :aria-label="tRole(profile.role)"
              >
                <NIcon :size="11">
                  <ShieldCheckmark v-if="profile.role === '超级管理员' || profile.role === '管理员'" />
                  <Diamond v-else-if="profile.role === 'VIP'" />
                  <Ban v-else-if="profile.role === '封禁'" />
                  <Person v-else />
                </NIcon>
              </span>
            </template>
            {{ tRole(profile.role) }}
          </NTooltip>
        </div>
        <div>
          <div class="profile-name-row">
            <span class="profile-name">{{ profile.username }}</span>
          </div>
          <div class="profile-sub sn-mono">
            {{ t('profile.boundDevices', { bound: profile.boundDeviceCount, max: formatMaxDevices(profile.maxDeviceCount) }) }}
          </div>
        </div>
      </div>

      <input
        ref="fileInput"
        type="file"
        accept="image/*"
        hidden
        @change="onFileSelected"
      />
      <NButton size="tiny" @click="triggerAvatarPicker">
        {{ t('profile.changeAvatar') }}
      </NButton>
    </div>

    <div class="profile-group">
      <div class="sn-group-label">{{ t('profile.groupLicense') }}</div>
      <div class="sn-card">
        <div class="sn-list-row profile-row">
          <span class="kv-label">{{ t('profile.activatedAt') }}</span>
          <span class="kv-val sn-mono is-muted">
            {{
              profile.activatedAt === '免激活' || !profile.activatedAt
                ? '-'
                : formatDateTime(profile.activatedAt)
            }}
          </span>
        </div>

        <div class="sn-list-row profile-row">
          <span class="kv-label">{{ t('profile.expiresAt') }}</span>
          <div class="kv-right">
            <span
              v-if="isInfiniteDurationDays(profile.daysRemaining)"
              class="kv-val sn-infinite-val"
              :aria-label="t('common.unlimited')"
            >
              <NIcon :size="19"><InfiniteOutline /></NIcon>
            </span>
            <template v-else>
              <span class="kv-val sn-mono">{{ formatDateTime(profile.expiresAt) }}</span>
              <span
                v-if="profile.daysRemaining < 7"
                class="sn-tag-warning"
                :class="{ 'is-expired': profile.daysRemaining <= 0 }"
              >
                {{ profile.daysRemaining <= 0 ? t('profile.expired') : t('profile.daysLeft', { days: profile.daysRemaining }) }}
              </span>
            </template>
          </div>
        </div>

        <div class="sn-list-row profile-row">
          <span class="kv-label">{{ t('profile.licenseKey') }}</span>
          <div v-if="!profile.licenseKeyFull" class="kv-right">
            <span class="kv-val sn-mono is-muted">-</span>
          </div>
          <div v-else class="kv-right">
            <span class="kv-val sn-mono sn-selectable">
              {{ showKey ? profile.licenseKeyFull : profile.licenseKeyMasked }}
            </span>
            <div class="profile-key-actions">
              <NTooltip trigger="hover" :delay="1000">
                <template #trigger>
                  <button
                    type="button"
                    class="sn-icon-btn"
                    :aria-label="showKey ? t('profile.hideKey') : t('profile.showKey')"
                    @click="showKey = !showKey"
                  >
                    <NIcon :size="15">
                      <EyeOutline v-if="!showKey" />
                      <EyeOffOutline v-else />
                    </NIcon>
                  </button>
                </template>
                {{ showKey ? t('profile.hideKey') : t('profile.showKey') }}
              </NTooltip>

              <NTooltip trigger="hover" :delay="1000">
                <template #trigger>
                  <button
                    type="button"
                    class="sn-icon-btn"
                    :aria-label="t('profile.copyKeyAria')"
                    @click="emit('copy', profile.licenseKeyFull, t('profile.copyKeyLabel'))"
                  >
                    <NIcon :size="15">
                      <CopyOutline />
                    </NIcon>
                  </button>
                </template>
                {{ t('profile.copyKeyAria') }}
              </NTooltip>
            </div>
            <span class="link-inline-divider">
              <button type="button" class="sn-link-btn" @click="emit('openLicenseHistory')">
                {{ t('profile.licenseHistory') }}
              </button>
            </span>
          </div>
        </div>
      </div>
    </div>

    <div class="profile-group">
      <div class="sn-group-label">{{ t('profile.groupSecurity') }}</div>
      <div class="sn-card">
        <div class="sn-list-row profile-security-row">
          <div class="setting-text">
            <span class="setting-title">{{ t('profile.loginPassword') }}</span>
            <span class="setting-desc">{{ t('profile.loginPasswordDesc') }}</span>
          </div>
          <NButton size="tiny" @click="emit('openChangePassword')">
            {{ t('profile.changePassword') }}
          </NButton>
        </div>
      </div>
    </div>

    <div class="sn-footnote sn-mono">
      <span class="sn-selectable">{{ t('profile.machineId', { id: machineId }) }}</span>
      <span>{{ t('profile.contactAdmin') }}</span>
    </div>
  </div>
</template>
