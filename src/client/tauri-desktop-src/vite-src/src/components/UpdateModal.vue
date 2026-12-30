<script setup lang="ts">
import { computed } from 'vue';
import { NButton, NModal, NProgress } from 'naive-ui';
import type { UpdateCheckResult, UpdateProgressEvent } from '../types';

const props = defineProps<{
  show: boolean;
  updateInfo: UpdateCheckResult | null;
  installing: boolean;
  progress: UpdateProgressEvent | null;
  errorMsg: string;
}>();

const emit = defineEmits<{
  'update:show': [value: boolean];
  confirm: [];
}>();

const formattedDate = computed(() => {
  const raw = props.updateInfo?.pubDate;
  if (!raw) return '';
  const match = raw.match(/^\d{4}-\d{2}-\d{2}/);
  if (match) return match[0];
  const dt = new Date(raw);
  if (Number.isNaN(dt.getTime())) return raw;
  const y = dt.getFullYear();
  const m = String(dt.getMonth() + 1).padStart(2, '0');
  const d = String(dt.getDate()).padStart(2, '0');
  return `${y}-${m}-${d}`;
});

const isIndeterminate = computed(
  () => props.installing && props.progress?.stage === 'downloading' && props.progress.percent === null,
);

const stageText = computed(() => {
  const p = props.progress;
  if (!p) return '准备下载更新包...';
  if (p.stage === 'installing') return '正在校验签名并安装更新...';
  if (p.stage === 'restarting') return '更新完成，正在重启应用...';
  if (p.percent !== null) return `正在下载更新包... ${p.percent}%`;
  const mb = (p.downloaded / (1024 * 1024)).toFixed(2);
  return `正在下载更新包... ${mb} MB`;
});

const percentValue = computed(() => (isIndeterminate.value ? 100 : (props.progress?.percent ?? 0)));

const primaryLabel = computed(() => {
  if (props.installing) return '更新中';
  if (props.errorMsg) return '重试更新';
  return '立即更新';
});

function handleClose() {
  if (props.installing) return;
  emit('update:show', false);
}
</script>

<template>
  <NModal
    :show="show"
    :mask-closable="!installing"
    :close-on-esc="!installing"
    @update:show="(val) => { if (!installing) emit('update:show', val); }"
  >
    <div class="sn-modal-card">
      <div class="sn-modal-header">
        <span>发现新版本</span>
        <button
          v-if="!installing"
          type="button"
          class="sn-modal-close"
          aria-label="关闭"
          @click="handleClose"
        >
          <svg width="14" height="14" viewBox="0 0 12 12" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round">
            <line x1="2.5" y1="2.5" x2="9.5" y2="9.5" />
            <line x1="9.5" y1="2.5" x2="2.5" y2="9.5" />
          </svg>
        </button>
      </div>

      <div class="sn-modal-body">
        <div v-if="updateInfo" class="update-version-row">
          <span class="update-version-label">版本变更</span>
          <span class="update-version-val">
            {{ updateInfo.currentVersion }} → {{ updateInfo.latestVersion }}
          </span>
        </div>

        <div v-if="formattedDate" class="update-version-row">
          <span class="update-version-label">发布日期</span>
          <span class="update-date-val">{{ formattedDate }}</span>
        </div>

        <div v-if="updateInfo?.notes" class="update-notes-box">
          {{ updateInfo.notes }}
        </div>

        <div v-if="installing" class="update-progress-wrap">
          <NProgress
            type="line"
            :percentage="percentValue"
            :processing="isIndeterminate || progress?.stage === 'installing'"
            :show-indicator="false"
            :height="6"
            :border-radius="4"
            color="var(--sn-brand)"
            rail-color="var(--sn-bg-subtle)"
          />
          <div class="update-progress-text">{{ stageText }}</div>
        </div>

        <div v-if="errorMsg" class="sn-form-error" role="alert">
          {{ errorMsg }}
        </div>
      </div>

      <div class="sn-modal-footer">
        <NButton
          class="sn-btn-action"
          size="small"
          :disabled="installing"
          @click="handleClose"
        >
          稍后再说
        </NButton>
        <NButton
          class="sn-btn-action"
          size="small"
          type="primary"
          :loading="installing"
          :disabled="installing"
          @click="emit('confirm')"
        >
          {{ primaryLabel }}
        </NButton>
      </div>
    </div>
  </NModal>
</template>
