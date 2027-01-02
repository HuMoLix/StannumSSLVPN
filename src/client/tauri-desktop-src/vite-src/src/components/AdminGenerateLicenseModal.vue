<script setup lang="ts">
import { ref, watch } from 'vue';
import { CloseOutline, InfiniteOutline } from '@vicons/ionicons5';
import { NButton, NIcon, NInputNumber, NModal } from 'naive-ui';
import { useI18n } from '../i18n';
import type { GenerateLicensesRequest } from '../types';

const props = defineProps<{
  show: boolean;
  busy?: boolean;
}>();

const emit = defineEmits<{
  'update:show': [value: boolean];
  submit: [req: GenerateLicensesRequest];
}>();

const { t } = useI18n();
const count = ref(1);
const durationDays = ref(30);
const quotaGb = ref(50);
const unlimitedDuration = ref(false);
const unlimitedTraffic = ref(false);
const errorMsg = ref('');

const countPresets = [1, 5, 10];
const durationPresets = [7, 30, 90, 365];
const quotaPresets = [50, 200, 500, 1024];

watch(
  () => props.show,
  (val) => {
    if (val) {
      count.value = 1;
      durationDays.value = 30;
      quotaGb.value = 50;
      unlimitedDuration.value = false;
      unlimitedTraffic.value = false;
      errorMsg.value = '';
    }
  },
);

function handleSubmit() {
  const c = Math.floor(count.value ?? 0);
  const d = Math.floor(durationDays.value ?? 0);
  const q = Math.floor(quotaGb.value ?? 0);

  if (c < 1 || c > 20) {
    errorMsg.value = t('adminGen.errCount');
    return;
  }
  if (!unlimitedDuration.value && (d < 1 || d > 3650)) {
    errorMsg.value = t('adminGen.errDuration');
    return;
  }
  if (!unlimitedTraffic.value && (q < 1 || q > 102400)) {
    errorMsg.value = t('adminGen.errQuota');
    return;
  }

  errorMsg.value = '';
  emit('submit', {
    count: c,
    durationDays: unlimitedDuration.value ? 0 : d,
    quotaGb: unlimitedTraffic.value ? 0 : q,
    unlimitedDuration: unlimitedDuration.value,
    unlimitedTraffic: unlimitedTraffic.value,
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
        <span>{{ t('adminGen.title') }}</span>
        <button
          type="button"
          class="sn-modal-close"
          :aria-label="t('common.close')"
          :disabled="busy"
          @click="emit('update:show', false)"
        >
          <NIcon :size="16"><CloseOutline /></NIcon>
        </button>
      </div>

      <form class="admin-modal-form" @submit.prevent="handleSubmit">
        <div class="sn-modal-body admin-modal-body">
          <div>
            <div class="sn-modal-field-row">
              <label class="sn-field-label" style="margin-bottom: 0;" for="gen-count-input">{{ t('adminGen.countLabel') }}</label>
              <div class="sn-preset-row">
                <button
                  v-for="preset in countPresets"
                  :key="preset"
                  type="button"
                  class="sn-preset-chip"
                  :class="{ 'is-active': count === preset }"
                  @click="count = preset"
                >
                  {{ t('common.countUnit', { count: preset }) }}
                </button>
              </div>
            </div>
            <NInputNumber
              v-model:value="count"
              size="small"
              :min="1"
              :max="20"
              :precision="0"
              style="width: 100%;"
              :input-props="{ id: 'gen-count-input' }"
            >
              <template #suffix>{{ t('adminGen.countSuffix') }}</template>
            </NInputNumber>
          </div>

          <div>
            <div class="sn-modal-field-row">
              <label class="sn-field-label" style="margin-bottom: 0;" for="gen-duration-input">{{ t('adminGen.durationLabel') }}</label>
              <div class="sn-preset-row">
                <button
                  v-for="preset in durationPresets"
                  :key="preset"
                  type="button"
                  class="sn-preset-chip"
                  :class="{ 'is-active': !unlimitedDuration && durationDays === preset }"
                  @click="unlimitedDuration = false; durationDays = preset"
                >
                  {{ t('common.daysUnit', { count: preset }) }}
                </button>
                <button
                  type="button"
                  class="sn-preset-chip"
                  :class="{ 'is-active': unlimitedDuration }"
                  @click="unlimitedDuration = !unlimitedDuration"
                >
                  {{ t('adminGen.unlimitedDuration') }}
                </button>
              </div>
            </div>
            <div v-if="unlimitedDuration" class="sn-modal-readonly-pill" style="display: flex; align-items: center; gap: 6px;">
              <NIcon :size="15"><InfiniteOutline /></NIcon>
              <span>{{ t('adminGen.unlimitedDurationPill') }}</span>
            </div>
            <NInputNumber
              v-else
              v-model:value="durationDays"
              size="small"
              :min="1"
              :max="3650"
              :precision="0"
              style="width: 100%;"
              :input-props="{ id: 'gen-duration-input' }"
            >
              <template #suffix>{{ t('adminGen.durationSuffix') }}</template>
            </NInputNumber>
          </div>

          <div>
            <div class="sn-modal-field-row">
              <label class="sn-field-label" style="margin-bottom: 0;" for="gen-quota-input">{{ t('adminGen.quotaLabel') }}</label>
              <div class="sn-preset-row">
                <button
                  v-for="preset in quotaPresets"
                  :key="preset"
                  type="button"
                  class="sn-preset-chip"
                  :class="{ 'is-active': !unlimitedTraffic && quotaGb === preset }"
                  @click="unlimitedTraffic = false; quotaGb = preset"
                >
                  {{ preset >= 1024 ? '1 TB' : `${preset} GB` }}
                </button>
                <button
                  type="button"
                  class="sn-preset-chip"
                  :class="{ 'is-active': unlimitedTraffic }"
                  @click="unlimitedTraffic = !unlimitedTraffic"
                >
                  {{ t('adminGen.unlimitedTraffic') }}
                </button>
              </div>
            </div>
            <div v-if="unlimitedTraffic" class="sn-modal-readonly-pill" style="display: flex; align-items: center; gap: 6px;">
              <NIcon :size="15"><InfiniteOutline /></NIcon>
              <span>{{ t('adminGen.unlimitedTrafficPill') }}</span>
            </div>
            <NInputNumber
              v-else
              v-model:value="quotaGb"
              size="small"
              :min="1"
              :max="102400"
              :precision="0"
              style="width: 100%;"
              :input-props="{ id: 'gen-quota-input' }"
            >
              <template #suffix>GB</template>
            </NInputNumber>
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
            {{ t('common.cancel') }}
          </NButton>
          <NButton
            class="sn-btn-action"
            size="small"
            type="primary"
            attr-type="submit"
            :loading="busy"
          >
            {{ t('common.generate') }}
          </NButton>
        </div>
      </form>
    </div>
  </NModal>
</template>
