<script setup lang="ts">
import { computed } from 'vue';
import { CloseOutline } from '@vicons/ionicons5';
import { NButton, NIcon, NModal, NProgress, NSpin } from 'naive-ui';
import { useI18n } from '../i18n';
import type { UpdateCheckResult, UpdateProgressEvent } from '../types';

const props = defineProps<{
  show: boolean;
  checking: boolean;
  updateInfo: UpdateCheckResult | null;
  installing: boolean;
  progress: UpdateProgressEvent | null;
  errorMsg: string;
}>();

const emit = defineEmits<{
  'update:show': [value: boolean];
  confirm: [];
}>();

const { t } = useI18n();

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

const isDowngrade = computed(() => props.updateInfo?.action === 'downgrade');
const isForced = computed(() => Boolean(props.updateInfo?.forceUpdate));
const isDownloadingInDock = computed(
  () =>
    props.installing &&
    (props.progress?.stage === 'downloading' || props.progress?.stage === 'fallback'),
);
const canDismiss = computed(
  () => !props.checking && (isDownloadingInDock.value || (!props.installing && !isForced.value)),
);

const headerTitle = computed(() => {
  if (props.checking) return t('update.titleChecking');
  if (isDowngrade.value) return t('update.titleDowngrade');
  return isForced.value ? t('update.titleForced') : t('update.titleNew');
});

const isIndeterminate = computed(
  () =>
    props.installing &&
    (props.progress?.stage === 'connecting' ||
      props.progress?.stage === 'fallback' ||
      (props.progress?.stage === 'downloading' && props.progress.percent === null)),
);

const stageText = computed(() => {
  const p = props.progress;
  if (!p) return t('update.stagePreparing');
  if (p.stage === 'installing') return t('update.stageInstalling');
  if (p.stage === 'restarting') return t('update.stageRestarting');
  if (p.stage === 'fallback') return p.message || t('update.stageFallback');
  if (p.stage === 'connecting') return p.message || t('update.stageConnecting');
  if (p.stage === 'error') return p.message;
  const source = p.source === 'server' ? t('update.sourceServer') : t('update.sourceGithub');
  if (p.percent !== null) {
    return t('update.stageDownloadingPct', { source, percent: p.percent });
  }
  const mb = (p.downloaded / (1024 * 1024)).toFixed(2);
  return t('update.stageDownloadingMb', { source, mb });
});

const percentValue = computed(() => (isIndeterminate.value ? 100 : (props.progress?.percent ?? 0)));

const primaryLabel = computed(() => {
  if (props.checking) return t('update.btnChecking');
  if (props.installing) return isDowngrade.value ? t('update.btnDowngrading') : t('update.btnUpdating');
  if (props.errorMsg) return isDowngrade.value ? t('update.btnRetryDowngrade') : t('update.btnRetryUpdate');
  return isDowngrade.value ? t('update.btnDowngradeNow') : t('update.btnUpdateNow');
});

function handleClose() {
  if (!canDismiss.value) return;
  emit('update:show', false);
}
</script>

<template>
  <NModal
    :show="show"
    :mask-closable="canDismiss"
    :close-on-esc="canDismiss"
    @update:show="(val) => { if (canDismiss) emit('update:show', val); }"
  >
    <div class="sn-modal-card">
      <div class="sn-modal-header">
        <span>{{ headerTitle }}</span>
        <button
          v-if="canDismiss"
          type="button"
          class="sn-modal-close"
          :aria-label="isDownloadingInDock ? t('update.btnMinimizeDock') : t('common.close')"
          @click="handleClose"
        >
          <NIcon :size="14"><CloseOutline /></NIcon>
        </button>
      </div>

      <div class="sn-modal-body">
        <div v-if="checking" class="update-checking-box">
          <NSpin size="small" />
          <span>{{ t('update.checkingText') }}</span>
        </div>

        <template v-else>
          <div v-if="updateInfo" class="update-version-row">
            <span class="update-version-label">{{ isDowngrade ? t('update.labelDowngrade') : t('update.labelChange') }}</span>
            <span class="update-version-val">
              {{ updateInfo.currentVersion }} → {{ updateInfo.latestVersion }}
            </span>
          </div>

          <div v-if="updateInfo?.serverVersion" class="update-version-row">
            <span class="update-version-label">{{ t('update.labelServerVersion') }}</span>
            <span class="update-date-val">{{ updateInfo.serverVersion }}</span>
          </div>

          <div v-if="formattedDate" class="update-version-row">
            <span class="update-version-label">{{ t('update.labelPubDate') }}</span>
            <span class="update-date-val">{{ formattedDate }}</span>
          </div>

          <div v-if="isForced && updateInfo?.message" class="sn-form-error" role="alert">
            {{ updateInfo.message }}
          </div>

          <div v-if="updateInfo?.notes && (!isForced || updateInfo.notes !== updateInfo.message)" class="update-notes-box">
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
        </template>
      </div>

      <div class="sn-modal-footer">
        <NButton
          v-if="isDownloadingInDock"
          class="sn-btn-action"
          size="small"
          @click="handleClose"
        >
          {{ t('update.btnBackground') }}
        </NButton>
        <NButton
          v-else-if="!isForced && !checking"
          class="sn-btn-action"
          size="small"
          :disabled="installing"
          @click="handleClose"
        >
          {{ t('update.btnLater') }}
        </NButton>
        <NButton
          class="sn-btn-action"
          size="small"
          type="primary"
          :loading="checking || installing"
          :disabled="checking || installing || !updateInfo"
          @click="emit('confirm')"
        >
          {{ primaryLabel }}
        </NButton>
      </div>
    </div>
  </NModal>
</template>
