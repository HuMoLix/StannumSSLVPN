<script setup lang="ts">
import { computed, ref } from 'vue';
import { NInput, NPopover } from 'naive-ui';
import { useI18n } from '../i18n';

const props = defineProps<{
  value: string;
  history: string[];
  placeholder?: string;
  name?: string;
  status?: 'error' | 'warning' | 'success';
  disabled?: boolean;
}>();

const emit = defineEmits<{
  'update:value': [val: string];
  remove: [host: string];
}>();

const { t } = useI18n();
const open = ref(false);

const filtered = computed(() => {
  const q = props.value.trim().toLowerCase();
  if (!q) return props.history;
  const matched = props.history.filter((h) => h.toLowerCase().includes(q));
  return matched.length > 0 ? matched : props.history;
});

function selectHost(host: string) {
  emit('update:value', host);
  open.value = false;
}

function handleRemove(host: string) {
  emit('remove', host);
  if (props.history.length <= 1) {
    open.value = false;
  }
}
</script>

<template>
  <NPopover
    :show="open && filtered.length > 0"
    trigger="manual"
    placement="bottom-start"
    :width="'trigger'"
    :show-arrow="false"
    raw
    @clickoutside="open = false"
  >
    <template #trigger>
      <div class="server-history-wrap">
        <NInput
          :value="value"
          type="text"
          :input-props="{
            autocomplete: 'off',
            spellcheck: 'false',
            name: name ?? 'server',
            'aria-autocomplete': 'none',
          }"
          :status="status"
          :disabled="disabled"
          :placeholder="placeholder ?? t('login.serverPlaceholder')"
          clearable
          @focus="() => { if (!disabled && history.length > 0) open = true; }"
          @update:value="(val) => emit('update:value', val)"
        >
          <template #prefix>
            <span class="login-input-icon" aria-hidden="true">
              <svg width="15" height="15" viewBox="0 0 20 20" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
                <circle cx="10" cy="10" r="7.5" />
                <path d="M2.8 10h14.4" />
                <path d="M10 2.5c2.2 2.2 3.2 4.8 3.2 7.5S12.2 15.3 10 17.5C7.8 15.3 6.8 12.7 6.8 10S7.8 4.7 10 2.5Z" />
              </svg>
            </span>
          </template>
          <template v-if="history.length > 0" #suffix>
            <button
              type="button"
              class="server-history-toggle"
              :aria-label="t('login.serverHistoryAria')"
              :disabled="disabled"
              @mousedown.prevent
              @click="open = !open"
            >
              <svg width="14" height="14" viewBox="0 0 16 16" fill="none">
                <path
                  d="M4.5 6.2L8 9.8l3.5-3.6"
                  stroke="currentColor"
                  stroke-width="1.6"
                  stroke-linecap="round"
                  stroke-linejoin="round"
                />
              </svg>
            </button>
          </template>
        </NInput>
      </div>
    </template>

    <div class="server-history-menu" role="listbox" :aria-label="t('login.serverHistoryListAria')">
      <div
        v-for="host in filtered"
        :key="host"
        class="server-history-item"
        role="option"
        @mousedown.prevent
        @click="selectHost(host)"
      >
        <span class="server-history-host">{{ host }}</span>
        <button
          type="button"
          class="server-history-del"
          :title="t('login.deleteHistoryTitle', { host })"
          :aria-label="t('login.deleteHistoryTitle', { host })"
          @mousedown.prevent.stop
          @click.stop="handleRemove(host)"
        >
          <svg width="12" height="12" viewBox="0 0 12 12" fill="none">
            <line x1="2.5" y1="2.5" x2="9.5" y2="9.5" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" />
            <line x1="9.5" y1="2.5" x2="2.5" y2="9.5" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" />
          </svg>
        </button>
      </div>
    </div>
  </NPopover>
</template>
