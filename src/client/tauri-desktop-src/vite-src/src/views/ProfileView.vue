<script setup lang="ts">
import { ref } from 'vue';
import { InfiniteOutline } from '@vicons/ionicons5';
import { NButton, NIcon, NTooltip } from 'naive-ui';
import avatarSmall from '../assets/figma/4c759b08fc217bf9.png';
import { isTauri } from '../api';
import type { ProfileInfo } from '../types';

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
      <h1 class="sn-pane-title">个人信息</h1>
    </div>

    <div class="sn-card profile-header-card">
      <div class="profile-identity">
        <div class="profile-avatar-lg">
          <img :src="avatarUrl ?? avatarSmall" alt="用户头像" />
        </div>
        <div>
          <div class="profile-name-row">
            <span class="profile-name">{{ profile.username }}</span>
            <span class="sn-tag-role" :class="roleToneClass(profile.role)">{{ profile.role }}</span>
          </div>
          <div class="profile-sub sn-mono">
            已绑定 {{ profile.boundDeviceCount }} / {{ profile.maxDeviceCount }} 台设备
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
        修改头像
      </NButton>
    </div>

    <div class="profile-group">
      <div class="sn-group-label">授权信息</div>
      <div class="sn-card">
        <div class="sn-list-row profile-row">
          <span class="kv-label">激活时间</span>
          <span class="kv-val sn-mono is-muted">
            {{
              profile.unlimitedAccess ||
              profile.activatedAt === '免激活' ||
              !profile.activatedAt
                ? '-'
                : formatDateTime(profile.activatedAt)
            }}
          </span>
        </div>

        <div class="sn-list-row profile-row">
          <span class="kv-label">到期时间</span>
          <div class="kv-right">
            <span
              v-if="profile.unlimitedAccess"
              class="kv-val sn-infinite-val"
              aria-label="无限"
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
                {{ profile.daysRemaining <= 0 ? '已到期' : `剩余 ${profile.daysRemaining} 天` }}
              </span>
            </template>
          </div>
        </div>

        <div class="sn-list-row profile-row">
          <span class="kv-label">激活密钥</span>
          <div v-if="profile.unlimitedAccess || !profile.licenseKeyFull" class="kv-right">
            <span class="kv-val sn-mono is-muted">-</span>
          </div>
          <div v-else class="kv-right">
            <span class="kv-val sn-mono sn-selectable">
              {{ showKey ? profile.licenseKeyFull : profile.licenseKeyMasked }}
            </span>
            <div class="profile-key-actions">
              <NTooltip trigger="hover" :delay="300">
                <template #trigger>
                  <button
                    type="button"
                    class="sn-icon-btn"
                    :aria-label="showKey ? '隐藏密钥' : '显示密钥'"
                    @click="showKey = !showKey"
                  >
                    <svg v-if="!showKey" width="14" height="14" viewBox="0 0 20 20" fill="none" stroke="currentColor" stroke-width="1.65" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
                      <path d="M2.5 10s2.8-5 7.5-5 7.5 5 7.5 5-2.8 5-7.5 5-7.5-5-7.5-5Z" />
                      <circle cx="10" cy="10" r="2.1" />
                    </svg>
                    <svg v-else width="14" height="14" viewBox="0 0 20 20" fill="none" stroke="currentColor" stroke-width="1.65" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
                      <path d="M3 3l14 14" />
                      <path d="M8.8 5.2A7.6 7.6 0 0 1 10 5c4.7 0 7.5 5 7.5 5a13 13 0 0 1-2.5 3.1" />
                      <path d="M11.6 14.8A7.4 7.4 0 0 1 10 15c-4.7 0-7.5-5-7.5-5a13 13 0 0 1 3-3.5" />
                    </svg>
                  </button>
                </template>
                {{ showKey ? '隐藏密钥' : '显示密钥' }}
              </NTooltip>

              <NTooltip trigger="hover" :delay="300">
                <template #trigger>
                  <button
                    type="button"
                    class="sn-icon-btn"
                    aria-label="复制激活密钥"
                    @click="emit('copy', profile.licenseKeyFull, '激活密钥')"
                  >
                    <svg width="14" height="14" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.65" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
                      <rect x="5.5" y="5.5" width="7.5" height="7.5" rx="1.6" />
                      <path d="M10.5 5.5V4.3A1.3 1.3 0 0 0 9.2 3H4.3A1.3 1.3 0 0 0 3 4.3v4.9a1.3 1.3 0 0 0 1.3 1.3h1.2" />
                    </svg>
                  </button>
                </template>
                复制激活密钥
              </NTooltip>
            </div>
            <span class="link-inline-divider">
              <button type="button" class="sn-link-btn" @click="emit('openLicenseHistory')">
                历史记录
              </button>
            </span>
          </div>
        </div>
      </div>
    </div>

    <div class="profile-group">
      <div class="sn-group-label">账户安全</div>
      <div class="sn-card">
        <div class="sn-list-row profile-security-row">
          <div class="setting-text">
            <span class="setting-title">登录密码</span>
            <span class="setting-desc">建议定期更换 8 位以上包含字母与数字的强密码</span>
          </div>
          <NButton size="tiny" @click="emit('openChangePassword')">
            修改密码
          </NButton>
        </div>
      </div>
    </div>

    <div class="sn-footnote sn-mono">
      <span class="sn-selectable">设备识别码 {{ machineId }}</span>
      <span>如需更换授权请联系管理员</span>
    </div>
  </div>
</template>
