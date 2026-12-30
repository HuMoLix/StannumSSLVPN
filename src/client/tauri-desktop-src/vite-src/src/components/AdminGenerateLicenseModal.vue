<script setup lang="ts">
import { ref, watch } from 'vue';
import { CloseOutline } from '@vicons/ionicons5';
import { NButton, NIcon, NInputNumber, NModal, NSwitch } from 'naive-ui';
import type { GenerateLicensesRequest } from '../types';

const props = defineProps<{
  show: boolean;
  busy?: boolean;
}>();

const emit = defineEmits<{
  'update:show': [value: boolean];
  submit: [req: GenerateLicensesRequest];
}>();

const count = ref(1);
const durationDays = ref(30);
const quotaGb = ref(50);
const speedLimitEnabled = ref(false);
const speedLimitMbps = ref(50);
const errorMsg = ref('');

const countPresets = [1, 5, 10];
const durationPresets = [7, 30, 90, 365];
const quotaPresets = [50, 200, 500, 1024];
const speedPresets = [10, 50, 100];

watch(
  () => props.show,
  (val) => {
    if (val) {
      count.value = 1;
      durationDays.value = 30;
      quotaGb.value = 50;
      speedLimitEnabled.value = false;
      speedLimitMbps.value = 50;
      errorMsg.value = '';
    }
  },
);

function handleSubmit() {
  const c = Math.floor(count.value ?? 0);
  const d = Math.floor(durationDays.value ?? 0);
  const q = Math.floor(quotaGb.value ?? 0);
  const s = Math.floor(speedLimitMbps.value ?? 0);

  if (c < 1 || c > 20) {
    errorMsg.value = '生成数量须在 1 到 20 之间';
    return;
  }
  if (d < 1 || d > 3650) {
    errorMsg.value = '有效时间须在 1 到 3650 天之间';
    return;
  }
  if (q < 1 || q > 102400) {
    errorMsg.value = '流量配额须在 1 到 102400 GB 之间';
    return;
  }
  if (speedLimitEnabled.value && (s < 1 || s > 10000)) {
    errorMsg.value = '限速上限须在 1 到 10000 Mbps 之间';
    return;
  }

  errorMsg.value = '';
  emit('submit', {
    count: c,
    durationDays: d,
    quotaGb: q,
    speedLimitEnabled: speedLimitEnabled.value,
    speedLimitMbps: speedLimitEnabled.value ? s : null,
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
        <span>生成激活码</span>
        <button
          type="button"
          class="sn-modal-close"
          aria-label="关闭"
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
              <label class="sn-field-label" style="margin-bottom: 0;" for="gen-count-input">生成数量</label>
              <div class="sn-preset-row">
                <button
                  v-for="preset in countPresets"
                  :key="preset"
                  type="button"
                  class="sn-preset-chip"
                  :class="{ 'is-active': count === preset }"
                  @click="count = preset"
                >
                  {{ preset }} 个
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
              <template #suffix>个</template>
            </NInputNumber>
          </div>

          <div>
            <div class="sn-modal-field-row">
              <label class="sn-field-label" style="margin-bottom: 0;" for="gen-duration-input">有效时间</label>
              <div class="sn-preset-row">
                <button
                  v-for="preset in durationPresets"
                  :key="preset"
                  type="button"
                  class="sn-preset-chip"
                  :class="{ 'is-active': durationDays === preset }"
                  @click="durationDays = preset"
                >
                  {{ preset }} 天
                </button>
              </div>
            </div>
            <NInputNumber
              v-model:value="durationDays"
              size="small"
              :min="1"
              :max="3650"
              :precision="0"
              style="width: 100%;"
              :input-props="{ id: 'gen-duration-input' }"
            >
              <template #suffix>天</template>
            </NInputNumber>
          </div>

          <div>
            <div class="sn-modal-field-row">
              <label class="sn-field-label" style="margin-bottom: 0;" for="gen-quota-input">流量配额</label>
              <div class="sn-preset-row">
                <button
                  v-for="preset in quotaPresets"
                  :key="preset"
                  type="button"
                  class="sn-preset-chip"
                  :class="{ 'is-active': quotaGb === preset }"
                  @click="quotaGb = preset"
                >
                  {{ preset >= 1024 ? '1 TB' : `${preset} GB` }}
                </button>
              </div>
            </div>
            <NInputNumber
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

          <div class="sn-modal-switch-row">
            <div class="setting-text">
              <span class="setting-title">启用限速</span>
              <span class="setting-desc">开启后可为激活码指定带宽上限</span>
            </div>
            <NSwitch
              size="small"
              :value="speedLimitEnabled"
              aria-label="启用限速"
              @update:value="(val) => { speedLimitEnabled = val; }"
            />
          </div>

          <Transition name="sn-fade-slide">
            <div v-if="speedLimitEnabled">
              <div class="sn-modal-field-row">
                <label class="sn-field-label" style="margin-bottom: 0;" for="gen-speed-input">限速上限</label>
                <div class="sn-preset-row">
                  <button
                    v-for="preset in speedPresets"
                    :key="preset"
                    type="button"
                    class="sn-preset-chip"
                    :class="{ 'is-active': speedLimitMbps === preset }"
                    @click="speedLimitMbps = preset"
                  >
                    {{ preset }} Mbps
                  </button>
                </div>
              </div>
              <NInputNumber
                v-model:value="speedLimitMbps"
                size="small"
                :min="1"
                :max="10000"
                :precision="0"
                style="width: 100%;"
                :input-props="{ id: 'gen-speed-input' }"
              >
                <template #suffix>Mbps</template>
              </NInputNumber>
            </div>
          </Transition>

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
            取消
          </NButton>
          <NButton
            class="sn-btn-action"
            size="small"
            type="primary"
            attr-type="submit"
            :loading="busy"
          >
            生成
          </NButton>
        </div>
      </form>
    </div>
  </NModal>
</template>
