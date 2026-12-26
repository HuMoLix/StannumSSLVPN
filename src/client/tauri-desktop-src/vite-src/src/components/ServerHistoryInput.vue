<script setup lang="ts">
import { computed, ref } from 'vue';
import { NInput, NPopover } from 'naive-ui';

const props = defineProps<{
  value: string;
  history: string[];
  placeholder?: string;
  name?: string;
  status?: 'error' | 'warning' | 'success';
}>();

const emit = defineEmits<{
  'update:value': [val: string];
  remove: [host: string];
}>();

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
          :placeholder="placeholder ?? '请输入服务器地址'"
          clearable
          @focus="() => { if (history.length > 0) open = true; }"
          @update:value="(val) => emit('update:value', val)"
        >
          <template v-if="history.length > 0" #suffix>
            <button
              type="button"
              class="server-history-toggle"
              aria-label="展开历史服务器"
              @mousedown.prevent
              @click="open = !open"
            >
              <svg width="15" height="15" viewBox="0 0 12 12" fill="none">
                <path
                  d="M2.5 4.5L6 8L9.5 4.5"
                  stroke="currentColor"
                  stroke-width="1.3"
                  stroke-linecap="round"
                  stroke-linejoin="round"
                />
              </svg>
            </button>
          </template>
        </NInput>
      </div>
    </template>

    <div class="server-history-menu" role="listbox" aria-label="已登录过的服务器">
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
          :title="`删除 ${host}`"
          :aria-label="`删除 ${host}`"
          @mousedown.prevent.stop
          @click.stop="handleRemove(host)"
        >
          <svg width="13" height="13" viewBox="0 0 10 10" fill="none">
            <line x1="2" y1="2" x2="8" y2="8" stroke="currentColor" stroke-width="1.3" stroke-linecap="round" />
            <line x1="8" y1="2" x2="2" y2="8" stroke="currentColor" stroke-width="1.3" stroke-linecap="round" />
          </svg>
        </button>
      </div>
    </div>
  </NPopover>
</template>
