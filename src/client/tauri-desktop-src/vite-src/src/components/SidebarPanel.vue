<script setup lang="ts">
import { computed } from 'vue';
import { useI18n } from '../i18n';
import type { ConnectionStatus, NavTab } from '../types';
import UserAvatar from './UserAvatar.vue';

const props = defineProps<{
  username: string;
  role: string;
  avatarUrl: string | null;
  status: ConnectionStatus;
  activeTab: NavTab;
  versionText: string;
}>();

const emit = defineEmits<{
  selectTab: [tab: NavTab];
  openAdmin: [];
  requestLogout: [];
}>();

const { t } = useI18n();

const isAdmin = computed(
  () => props.role === '管理员' || props.role === '超级管理员',
);

const statusClass = computed(() => {
  if (props.status === 'online') return 'is-online';
  if (props.status === 'connecting') return 'is-connecting';
  if (props.status === 'disconnecting') return 'is-disconnecting';
  return '';
});

const statusLabel = computed(() => {
  if (props.status === 'online') return t('status.online');
  if (props.status === 'connecting') return t('status.connecting');
  if (props.status === 'disconnecting') return t('status.disconnecting');
  return t('status.offline');
});

const items = computed<Array<{ id: NavTab; label: string }>>(() => [
  { id: 'connection', label: t('nav.connection') },
  { id: 'profile', label: t('nav.profile') },
  { id: 'settings', label: t('nav.settings') },
  { id: 'about', label: t('nav.about') },
]);
</script>

<template>
  <aside class="sidebar">
    <div class="sidebar-drag-top" data-tauri-drag-region />

    <div class="sidebar-identity">
      <div class="sidebar-avatar">
        <UserAvatar :src="avatarUrl" :alt="t('common.userAvatar')" :icon-size="20" />
      </div>
      <div class="sidebar-user-meta">
        <span class="sidebar-username">{{ username }}</span>
        <span class="sidebar-status-line" :class="statusClass">
          <span class="status-dot-sm" aria-hidden="true" />
          {{ statusLabel }}
        </span>
      </div>
    </div>

    <nav class="sidebar-nav" :aria-label="t('nav.aria')">
      <button
        v-for="item in items"
        :key="item.id"
        type="button"
        class="nav-btn"
        :class="{ 'is-active': activeTab === item.id }"
        :aria-current="activeTab === item.id ? 'page' : undefined"
        @click="emit('selectTab', item.id)"
      >
        <svg
          v-if="item.id === 'connection'"
          viewBox="0 0 20 20"
          fill="none"
          stroke="currentColor"
          stroke-width="1.6"
          stroke-linecap="round"
          stroke-linejoin="round"
          aria-hidden="true"
        >
          <path d="M10 2.5L4 5v4.8c0 3.7 2.5 6.4 6 7.7 3.5-1.3 6-4 6-7.7V5l-6-2.5Z" />
          <path d="M7.5 10.2l1.8 1.8 3.4-3.6" />
        </svg>

        <svg
          v-else-if="item.id === 'profile'"
          viewBox="0 0 20 20"
          fill="none"
          stroke="currentColor"
          stroke-width="1.6"
          stroke-linecap="round"
          stroke-linejoin="round"
          aria-hidden="true"
        >
          <circle cx="10" cy="6.8" r="3.2" />
          <path d="M4.2 16.5c.9-3 3.1-4.6 5.8-4.6s4.9 1.6 5.8 4.6" />
        </svg>

        <svg
          v-else-if="item.id === 'settings'"
          viewBox="0 0 20 20"
          fill="none"
          stroke="currentColor"
          stroke-width="1.6"
          stroke-linecap="round"
          stroke-linejoin="round"
          aria-hidden="true"
        >
          <line x1="3.5" y1="6.5" x2="16.5" y2="6.5" />
          <line x1="3.5" y1="13.5" x2="16.5" y2="13.5" />
          <circle class="slider-knob" cx="7.5" cy="6.5" r="2" fill="var(--sn-bg-sidebar)" />
          <circle class="slider-knob" cx="12.5" cy="13.5" r="2" fill="var(--sn-bg-sidebar)" />
        </svg>

        <svg
          v-else
          viewBox="0 0 20 20"
          fill="none"
          stroke="currentColor"
          stroke-width="1.6"
          stroke-linecap="round"
          stroke-linejoin="round"
          aria-hidden="true"
        >
          <circle cx="10" cy="10" r="7.2" />
          <line x1="10" y1="9.2" x2="10" y2="13.5" />
          <circle cx="10" cy="6.7" r="0.6" fill="currentColor" stroke="none" />
        </svg>

        <span>{{ item.label }}</span>
      </button>
    </nav>

    <div class="sidebar-footer">
      <button
        v-if="isAdmin"
        type="button"
        class="sn-admin-btn"
        @click="emit('openAdmin')"
      >
        <svg
          width="16"
          height="16"
          viewBox="0 0 20 20"
          fill="none"
          stroke="currentColor"
          stroke-width="1.6"
          stroke-linecap="round"
          stroke-linejoin="round"
          aria-hidden="true"
        >
          <rect x="3" y="3" width="6" height="6" rx="1.5" />
          <rect x="11" y="3" width="6" height="6" rx="1.5" />
          <rect x="3" y="11" width="6" height="6" rx="1.5" />
          <rect x="11" y="11" width="6" height="6" rx="1.5" />
        </svg>
        <span>{{ t('nav.admin') }}</span>
      </button>
      <button
        type="button"
        class="sn-logout-btn"
        @click="emit('requestLogout')"
      >
        <svg
          width="16"
          height="16"
          viewBox="0 0 20 20"
          fill="none"
          stroke="currentColor"
          stroke-width="1.6"
          stroke-linecap="round"
          stroke-linejoin="round"
          aria-hidden="true"
        >
          <path d="M8 3.5H5a1.5 1.5 0 0 0-1.5 1.5v10A1.5 1.5 0 0 0 5 16.5h3" />
          <path d="M13 13.5l3.5-3.5L13 6.5" />
          <line x1="16.2" y1="10" x2="7.5" y2="10" />
        </svg>
        <span>{{ t('nav.logout') }}</span>
      </button>
      <div class="sidebar-version">{{ versionText }}</div>
    </div>
  </aside>
</template>
