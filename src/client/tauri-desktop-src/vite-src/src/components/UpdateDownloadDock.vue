<script setup lang="ts">
import { computed } from 'vue';
import {
  AlertCircleOutline,
  CheckmarkCircleOutline,
  CloseOutline,
  CloudDownloadOutline,
} from '@vicons/ionicons5';
import { NIcon, NProgress } from 'naive-ui';
import { useI18n } from '../i18n';
import type { UpdateProgressEvent } from '../types';

const props = defineProps<{
  progress: UpdateProgressEvent | null;
}>();

const emit = defineEmits<{
  dismiss: [];
}>();

const { t } = useI18n();

const visible = computed(() => {
  const stage = props.progress?.stage;
  return (
    stage === 'downloading' ||
    stage === 'fallback' ||
    stage === 'installing' ||
    stage === 'restarting' ||
    stage === 'error'
  );
});

const sourceLabel = computed(() => {
  if (props.progress?.source === 'github') return t('update.sourceGithub');
  if (props.progress?.source === 'server') return t('update.sourceServer');
  return '';
});

const isError = computed(() => props.progress?.stage === 'error');
const isDone = computed(
  () => props.progress?.stage === 'installing' || props.progress?.stage === 'restarting',
);
const isIndeterminate = computed(
  () =>
    props.progress?.stage === 'fallback' ||
    (props.progress?.stage === 'downloading' && props.progress.percent === null),
);

const percentValue = computed(() => {
  if (isIndeterminate.value) return 100;
  return props.progress?.percent ?? 0;
});

function formatMb(bytes: number): string {
  return (bytes / (1024 * 1024)).toFixed(2);
}

const titleText = computed(() => {
  const p = props.progress;
  if (!p) return '';
  if (p.stage === 'error') return t('update.dockTitleError');
  if (p.stage === 'installing') return t('update.dockTitleInstalling');
  if (p.stage === 'restarting') return t('update.dockTitleRestarting');
  if (p.stage === 'fallback') return t('update.dockTitleFallback');
  return sourceLabel.value
    ? t('update.dockTitleDownloadingFrom', { source: sourceLabel.value })
    : t('update.dockTitleDownloading');
});

const detailText = computed(() => {
  const p = props.progress;
  if (!p) return '';
  if (p.stage === 'error' || p.stage === 'fallback' || p.stage === 'installing' || p.stage === 'restarting') {
    return p.message;
  }
  const doneMb = formatMb(p.downloaded);
  if (p.total && p.total > 0) {
    return `${doneMb} MB / ${formatMb(p.total)} MB · ${p.percent ?? 0}%`;
  }
  return `${doneMb} MB`;
});
</script>

<template>
  <Transition name="sn-fade-slide">
    <aside
      v-if="visible"
      class="update-dock sn-card"
      :class="{ 'is-error': isError, 'is-done': isDone }"
      role="status"
      aria-live="polite"
    >
      <div class="update-dock-head">
        <div class="update-dock-title-wrap">
          <NIcon :size="16" class="update-dock-icon">
            <AlertCircleOutline v-if="isError" />
            <CheckmarkCircleOutline v-else-if="isDone" />
            <CloudDownloadOutline v-else />
          </NIcon>
          <span class="update-dock-title">{{ titleText }}</span>
        </div>
        <button
          v-if="isError"
          type="button"
          class="sn-icon-btn"
          :aria-label="t('update.dockDismissAria')"
          @click="emit('dismiss')"
        >
          <NIcon :size="13"><CloseOutline /></NIcon>
        </button>
      </div>

      <NProgress
        v-if="!isError"
        type="line"
        :percentage="percentValue"
        :processing="isIndeterminate || isDone"
        :show-indicator="false"
        :height="5"
        :border-radius="4"
        :color="isDone ? 'var(--sn-success)' : 'var(--sn-brand)'"
        rail-color="var(--sn-bg-subtle)"
      />

      <div class="update-dock-meta">
        <span class="update-dock-detail sn-mono">{{ detailText }}</span>
        <span v-if="progress?.targetVersion" class="update-dock-ver sn-mono">
          {{ progress.targetVersion }}
        </span>
      </div>
    </aside>
  </Transition>
</template>
