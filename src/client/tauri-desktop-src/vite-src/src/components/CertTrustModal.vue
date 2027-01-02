<script setup lang="ts">
import {
  CloseOutline,
  CopyOutline,
} from '@vicons/ionicons5';
import { NButton, NIcon, NModal, NTooltip } from 'naive-ui';
import { useI18n } from '../i18n';
import type { ServerCertChallenge } from '../types';

const props = defineProps<{
  show: boolean;
  challenge: ServerCertChallenge | null;
  busy: boolean;
}>();

const emit = defineEmits<{
  trust: [challenge: ServerCertChallenge];
  reject: [challenge: ServerCertChallenge | null];
  copy: [text: string, label: string];
}>();

const { t } = useI18n();
</script>

<template>
  <NModal
    :show="props.show && Boolean(props.challenge)"
    :mask-closable="false"
    :close-on-esc="false"
  >
    <div v-if="props.challenge" class="sn-modal-card" style="width: 470px; max-width: 94vw;">
      <div class="sn-modal-header">
        <span style="display: flex; align-items: center; gap: 6px;">
          {{ t('certTrust.title') }}
        </span>
        <button
          type="button"
          class="sn-modal-close"
          :disabled="props.busy"
          :aria-label="t('common.close')"
          @click="emit('reject', props.challenge)"
        >
          <NIcon :size="15"><CloseOutline /></NIcon>
        </button>
      </div>

      <div class="sn-modal-body" style="gap: 10px;">
        <div class="sn-card" style="padding: 8px 12px; display: flex; flex-direction: column; gap: 6px; font-size: 12px;">
          <div style="display: flex; justify-content: space-between; gap: 10px;">
            <span style="opacity: 0.65; flex-shrink: 0;">{{ t('certTrust.labelServer') }}</span>
            <span class="sn-mono sn-selectable" style="text-align: right; word-break: break-all;">
              {{ props.challenge.server }}
              <template v-if="props.challenge.serverName"> ({{ props.challenge.serverName }})</template>
            </span>
          </div>
          <div style="display: flex; justify-content: space-between; gap: 10px;">
            <span style="opacity: 0.65; flex-shrink: 0;">{{ t('certTrust.labelSubject') }}</span>
            <span class="sn-mono sn-selectable" style="text-align: right; word-break: break-all;">
              {{ props.challenge.subject }}
            </span>
          </div>
          <div style="display: flex; justify-content: space-between; gap: 10px;">
            <span style="opacity: 0.65; flex-shrink: 0;">{{ t('certTrust.labelIssuer') }}</span>
            <span class="sn-mono sn-selectable" style="text-align: right; word-break: break-all;">
              {{ props.challenge.issuer }}
            </span>
          </div>
          <div style="display: flex; justify-content: space-between; gap: 10px;">
            <span style="opacity: 0.65; flex-shrink: 0;">{{ t('certTrust.labelValidity') }}</span>
            <span class="sn-mono" style="text-align: right; font-size: 11px;">
              {{ props.challenge.notBefore }} → {{ props.challenge.notAfter }}
            </span>
          </div>
          <div
            v-if="props.challenge.sans.length > 0"
            style="display: flex; justify-content: space-between; gap: 10px;"
          >
            <span style="opacity: 0.65; flex-shrink: 0;">SAN</span>
            <span class="sn-mono sn-selectable" style="text-align: right; word-break: break-all; font-size: 11px;">
              {{ props.challenge.sans.join(', ') }}
            </span>
          </div>
          <div style="display: flex; justify-content: space-between; align-items: center; gap: 8px;">
            <span style="opacity: 0.65; flex-shrink: 0;">SPKI SHA-256</span>
            <div style="display: flex; align-items: center; gap: 4px; min-width: 0;">
              <span
                class="sn-mono sn-selectable"
                style="font-size: 11px; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; max-width: 260px;"
              >
                {{ props.challenge.spkiSha256 }}
              </span>
              <NTooltip trigger="hover" :delay="1000">
                <template #trigger>
                  <button
                    type="button"
                    class="sn-icon-btn"
                    :aria-label="t('common.copy')"
                    @click="emit('copy', props.challenge.spkiSha256, 'SPKI SHA-256')"
                  >
                    <NIcon :size="14"><CopyOutline /></NIcon>
                  </button>
                </template>
                {{ t('common.copy') }}
              </NTooltip>
            </div>
          </div>
        </div>
      </div>

      <div class="sn-modal-footer">
        <NButton
          class="sn-btn-action"
          size="small"
          :disabled="props.busy"
          @click="emit('reject', props.challenge)"
        >
          {{ t('certTrust.btnReject') }}
        </NButton>
        <NButton
          class="sn-btn-action"
          size="small"
          type="primary"
          :loading="props.busy"
          :disabled="props.busy"
          @click="emit('trust', props.challenge)"
        >
          {{ t('certTrust.btnTrust') }}
        </NButton>
      </div>
    </div>
  </NModal>
</template>
