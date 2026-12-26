<script setup lang="ts">
import { ref } from 'vue';
import { NButton, NInput, NTooltip } from 'naive-ui';
import avatarSmall from '../assets/figma/4c759b08fc217bf9.png';
import iconEyeOff from '../assets/figma/8276eceedd56f4f9.svg';
import iconKeyList from '../assets/figma/dcddef9a28951396.svg';
import type { ProfileInfo } from '../types';

defineProps<{
  profile: ProfileInfo;
  avatarUrl: string | null;
}>();

const emit = defineEmits<{
  avatarChange: [url: string];
  changePassword: [newPwd: string];
  openLicenseHistory: [];
  notify: [msg: string];
}>();

const showKey = ref(false);
const newPassword = ref('');
const fileInput = ref<HTMLInputElement | null>(null);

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

function submitPassword() {
  if (!newPassword.value) {
    emit('notify', '请输入新密码');
    return;
  }
  emit('changePassword', newPassword.value);
  newPassword.value = '';
}
</script>

<template>
  <div class="profile-panel">
    <div class="profile-avatar-row">
      <div class="profile-avatar-sm">
        <img :src="avatarUrl ?? avatarSmall" alt="头像" />
      </div>
      <input
        ref="fileInput"
        type="file"
        accept="image/*"
        hidden
        @change="onFileSelected"
      />
      <NButton
        class="sn-btn-inline"
        size="tiny"
        @click="fileInput?.click()"
      >
        修改头像
      </NButton>
    </div>

    <div class="profile-row">
      <span class="kv-key">用户名称</span>
      <span class="kv-val">{{ profile.username }}</span>
    </div>

    <div class="profile-row has-btn">
      <span class="kv-key">用户角色</span>
      <span class="kv-val">{{ profile.role }}</span>
      <NButton
        class="sn-btn-inline"
        size="tiny"
        style="margin-left: auto;"
        @click="emit('notify', '升级功能尚未接入')"
      >
        升级
      </NButton>
    </div>

    <div class="profile-row">
      <span class="kv-key">激活时间</span>
      <span class="kv-val is-muted">{{ profile.activatedAt }}</span>
    </div>

    <div class="profile-row" style="height: 28px;">
      <span class="kv-key">激活密钥</span>
      <span class="kv-val profile-license-key">
        {{ showKey ? profile.licenseKeyFull : profile.licenseKeyMasked }}
      </span>
      <div class="profile-key-icons">
        <NTooltip trigger="hover" :delay="300">
          <template #trigger>
            <button
              type="button"
              class="profile-icon-btn"
              aria-label="显隐密钥"
              @click="showKey = !showKey"
            >
              <img :src="iconEyeOff" alt="显隐" />
            </button>
          </template>
          {{ showKey ? '隐藏密钥' : '显示密钥' }}
        </NTooltip>

        <NTooltip trigger="hover" :delay="300">
          <template #trigger>
            <button
              type="button"
              class="profile-icon-btn"
              aria-label="历史激活密钥"
              @click="emit('openLicenseHistory')"
            >
              <img :src="iconKeyList" alt="历史激活密钥" />
            </button>
          </template>
          查看历史激活密钥
        </NTooltip>
      </div>
    </div>

    <div class="figma-divider" style="margin: 14px 0 15px;" />

    <div class="profile-row has-btn" style="margin-top: 0;">
      <span class="kv-key">到期时间</span>
      <span class="kv-val is-indigo">{{ profile.expiresAt }}</span>
      <NButton
        class="sn-btn-inline"
        size="tiny"
        style="margin-left: auto;"
        @click="emit('notify', '续期功能尚未接入')"
      >
        续期
      </NButton>
    </div>

    <div class="profile-row has-btn">
      <span class="kv-key">用户密码</span>
      <NInput
        v-model:value="newPassword"
        size="small"
        type="password"
        show-password-on="click"
        placeholder="请输入密码"
        style="width: 196px;"
        @keyup.enter="submitPassword"
      />
      <NButton
        class="sn-btn-inline"
        size="tiny"
        style="margin-left: auto;"
        @click="submitPassword"
      >
        更改
      </NButton>
    </div>
  </div>
</template>
