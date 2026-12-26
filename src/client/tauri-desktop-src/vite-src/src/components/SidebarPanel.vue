<script setup lang="ts">
import { computed } from 'vue';
import avatarLarge from '../assets/figma/47f7d2d6c57bae73.png';
import iconAboutActive from '../assets/figma/191edab329669007.svg';
import iconAboutInactive from '../assets/figma/db98642d2a7e124f.svg';
import iconConnActive from '../assets/figma/4781c41d9caf74ce.svg';
import iconConnInactive from '../assets/figma/36ef0d9ef698e7b7.svg';
import iconLogoutActive from '../assets/figma/e86439a3e401fabe.svg';
import iconLogoutInactive from '../assets/figma/c044dd96f9fd51e1.svg';
import iconProfileActive from '../assets/figma/94c232f16794633e.svg';
import iconProfileInactive from '../assets/figma/04f9e122c38d6e78.svg';
import iconSettingsActive from '../assets/figma/61619b9c160cad25.svg';
import iconSettingsInactive from '../assets/figma/bd5a789fa1fa60f3.svg';
import type { ConnectionStatus, NavTab } from '../types';

const props = defineProps<{
  username: string;
  avatarUrl: string | null;
  status: ConnectionStatus;
  uptimeSec: number;
  activeTab: NavTab;
  logoutModalOpen: boolean;
}>();

const emit = defineEmits<{
  selectTab: [tab: NavTab];
  requestLogout: [];
}>();

const online = computed(() => props.status === 'online');

const formattedDuration = computed(() => {
  if (!online.value) return '00:00:00';
  const h = String(Math.floor(props.uptimeSec / 3600)).padStart(2, '0');
  const m = String(Math.floor((props.uptimeSec % 3600) / 60)).padStart(2, '0');
  const s = String(props.uptimeSec % 60).padStart(2, '0');
  return `${h}:${m}:${s}`;
});

const items: Array<{
  id: NavTab;
  label: string;
  activeIcon: string;
  inactiveIcon: string;
}> = [
  { id: 'connection', label: '连接信息', activeIcon: iconConnActive, inactiveIcon: iconConnInactive },
  { id: 'profile', label: '个人信息', activeIcon: iconProfileActive, inactiveIcon: iconProfileInactive },
  { id: 'about', label: '关于', activeIcon: iconAboutActive, inactiveIcon: iconAboutInactive },
  { id: 'settings', label: '设置', activeIcon: iconSettingsActive, inactiveIcon: iconSettingsInactive },
];
</script>

<template>
  <aside class="sidebar">
    <div class="sidebar-brand-area" data-tauri-drag-region>
      <span class="sidebar-brand" data-tauri-drag-region>SnSSLVPN</span>
    </div>

    <div class="sidebar-avatar">
      <img :src="avatarUrl ?? avatarLarge" alt="头像" />
    </div>

    <div class="sidebar-username">{{ username }}</div>

    <div class="sidebar-status">
      <div class="sidebar-status-row">
        <span class="sidebar-status-label">在线状态</span>
        <span :class="online ? 'sidebar-status-online' : 'sidebar-status-offline'">
          {{ online ? '在线' : '离线' }}
        </span>
      </div>
      <div class="sidebar-status-row">
        <span class="sidebar-status-label">在线时长</span>
        <span>{{ formattedDuration }}</span>
      </div>
    </div>

    <nav class="sidebar-nav" aria-label="侧边栏导航">
      <button
        v-for="item in items"
        :key="item.id"
        type="button"
        class="nav-btn"
        :class="{ 'is-active': !logoutModalOpen && activeTab === item.id }"
        @click="emit('selectTab', item.id)"
      >
        <img
          class="nav-icon"
          :src="!logoutModalOpen && activeTab === item.id ? item.activeIcon : item.inactiveIcon"
          alt=""
        />
        <span class="nav-label">{{ item.label }}</span>
      </button>

      <button
        type="button"
        class="nav-btn"
        :class="{ 'is-active': logoutModalOpen }"
        @click="emit('requestLogout')"
      >
        <img
          class="nav-icon is-rotated"
          :src="logoutModalOpen ? iconLogoutActive : iconLogoutInactive"
          alt=""
        />
        <span class="nav-label">退出登录</span>
      </button>
    </nav>
  </aside>
</template>
