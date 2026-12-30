<script setup lang="ts">
import { computed, onMounted, onUnmounted, ref } from 'vue';
import { NButton, NCheckbox, useMessage } from 'naive-ui';
import {
  DEFAULT_SPLIT_RULES,
  getSnapshot,
  isTauri,
  pickExecutable,
  subscribeState,
  updateSettings,
} from '../api';
import type { AppSettings, AppSplitRule, ProxyMode } from '../types';
import SegmentedControl, { type SegmentedOption } from './SegmentedControl.vue';
import WindowControls from './WindowControls.vue';

const message = useMessage();
const settings = ref<AppSettings | null>(null);
const newAppText = ref('');
const newAppAction = ref<ProxyMode>('proxy');
const saving = ref(false);
const exeInputRef = ref<HTMLInputElement | null>(null);

let unlisten: (() => void) | undefined;

const actionOptions: SegmentedOption[] = [
  { value: 'direct', label: 'Direct', tone: 'direct' },
  { value: 'proxy', label: 'Proxy', tone: 'proxy' },
  { value: 'block', label: 'Block', tone: 'block' },
];

function parseProxyMode(val: string): ProxyMode {
  if (val === 'proxy') return 'proxy';
  if (val === 'block') return 'block';
  return 'direct';
}

const rules = computed(() => settings.value?.splitRules ?? []);
const enabledCount = computed(() => rules.value.filter((r) => r.enabled).length);
const defaultAction = computed<ProxyMode>(() => settings.value?.splitDefaultAction ?? 'direct');

onMounted(async () => {
  const snap = await getSnapshot();
  settings.value = snap.settings;
  unlisten = await subscribeState((next) => {
    settings.value = next.settings;
  });
});

onUnmounted(() => {
  unlisten?.();
});

async function commitSettings(next: AppSettings) {
  if (saving.value) return;
  saving.value = true;
  try {
    const snap = await updateSettings(next);
    settings.value = snap.settings;
  } catch (err) {
    message.error(typeof err === 'string' ? err : '保存规则失败');
  } finally {
    saving.value = false;
  }
}

function shouldShowSubtitle(rule: AppSplitRule): boolean {
  const label = rule.name.trim();
  if (!label) return false;
  const base = rule.applications.split(';')[0]?.trim().replace(/\.exe$/i, '') ?? '';
  return label.toLowerCase() !== base.toLowerCase() && label.toLowerCase() !== rule.applications.trim().toLowerCase();
}

function normalizeApps(raw: string): string {
  return raw
    .split(/[;\n,]+/)
    .map((s) => s.trim())
    .filter(Boolean)
    .join('; ');
}

async function addRuleFromInput(rawOverride?: string) {
  if (!settings.value) return;
  const apps = normalizeApps(rawOverride ?? newAppText.value);
  if (!apps) {
    message.warning('请输入程序名称（如 chrome.exe）');
    return;
  }
  const exists = settings.value.splitRules.some(
    (r) => r.applications.trim().toLowerCase() === apps.toLowerCase(),
  );
  if (exists) {
    message.info('该程序规则已存在');
    return;
  }
  const firstBase = apps.split(';')[0]?.trim().replace(/\.exe$/i, '') || apps;
  const nextRule: AppSplitRule = {
    id: `rule-${Date.now()}-${Math.random().toString(36).slice(2, 6)}`,
    name: firstBase,
    applications: apps,
    action: newAppAction.value,
    enabled: true,
  };
  newAppText.value = '';
  await commitSettings({
    ...settings.value,
    splitRules: [nextRule, ...settings.value.splitRules],
  });
}

async function handleBrowseExe() {
  if (isTauri()) {
    try {
      const name = await pickExecutable();
      if (name) {
        await addRuleFromInput(name);
      }
    } catch (err) {
      message.error(typeof err === 'string' ? err : '选择程序失败');
    }
  } else {
    exeInputRef.value?.click();
  }
}

async function onBrowserExePicked(event: Event) {
  const input = event.target as HTMLInputElement;
  const file = input.files?.[0];
  input.value = '';
  if (file?.name) {
    await addRuleFromInput(file.name);
  }
}

async function toggleRuleEnabled(id: string, enabled: boolean) {
  if (!settings.value) return;
  await commitSettings({
    ...settings.value,
    splitRules: settings.value.splitRules.map((r) =>
      r.id === id ? { ...r, enabled } : r,
    ),
  });
}

async function changeRuleAction(id: string, action: string) {
  if (!settings.value) return;
  const nextAction = parseProxyMode(action);
  await commitSettings({
    ...settings.value,
    splitRules: settings.value.splitRules.map((r) =>
      r.id === id ? { ...r, action: nextAction } : r,
    ),
  });
}

async function removeRule(id: string) {
  if (!settings.value) return;
  await commitSettings({
    ...settings.value,
    splitRules: settings.value.splitRules.filter((r) => r.id !== id),
  });
}

async function changeDefaultAction(action: string) {
  if (!settings.value) return;
  const nextAction = parseProxyMode(action);
  await commitSettings({
    ...settings.value,
    splitDefaultAction: nextAction,
  });
}

async function restoreDefaults() {
  if (!settings.value) return;
  await commitSettings({
    ...settings.value,
    splitRules: DEFAULT_SPLIT_RULES.map((r) => ({ ...r })),
    splitDefaultAction: 'direct',
  });
  message.success('已恢复默认规则');
}
</script>

<template>
  <div class="rules-win">
    <header class="rules-win-topbar" data-tauri-drag-region>
      <span class="rules-win-title" data-tauri-drag-region>规则代理</span>
      <WindowControls />
    </header>

    <div class="rules-win-body">
      <!-- Quick Add Bar -->
      <form class="sn-card rules-add-bar" @submit.prevent="addRuleFromInput()">
        <input
          v-model="newAppText"
          class="rules-add-input sn-mono"
          type="text"
          autocomplete="off"
          spellcheck="false"
          placeholder="输入程序名，如 chrome.exe"
        />
        <input
          ref="exeInputRef"
          type="file"
          accept=".exe"
          hidden
          @change="onBrowserExePicked"
        />
        <button
          type="button"
          class="sn-icon-btn"
          title="浏览选择程序 (.exe)"
          aria-label="浏览选择程序"
          @click="handleBrowseExe"
        >
          <svg width="15" height="15" viewBox="0 0 20 20" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
            <path d="M3 6.2A1.7 1.7 0 0 1 4.7 4.5h3.5l1.6 2h5.5A1.7 1.7 0 0 1 17 8.2v5.8a1.7 1.7 0 0 1-1.7 1.7H4.7A1.7 1.7 0 0 1 3 14V6.2Z" />
          </svg>
        </button>
        <SegmentedControl
          :model-value="newAppAction"
          :options="actionOptions"
          size="compact"
          aria-label="新规则分流动作"
          @update:model-value="(val) => { newAppAction = parseProxyMode(val); }"
        />
        <NButton
          size="tiny"
          type="primary"
          attr-type="submit"
          style="height: 26px; padding: 0 12px;"
        >
          添加
        </NButton>
      </form>

      <!-- Minimalist Inset Grouped Rules List -->
      <div class="sn-card rules-list-card">
        <template v-if="rules.length > 0">
          <div
            v-for="rule in rules"
            :key="rule.id"
            class="sn-list-row rules-item-row"
            :class="{ 'is-disabled': !rule.enabled }"
          >
            <div class="rules-item-left">
              <NCheckbox
                size="small"
                :checked="rule.enabled"
                :aria-label="`启用 ${rule.applications}`"
                @update:checked="(val) => toggleRuleEnabled(rule.id, val)"
              />
              <div class="rules-item-text">
                <span class="rules-item-app sn-mono" :title="rule.applications">
                  {{ rule.applications }}
                </span>
                <span v-if="shouldShowSubtitle(rule)" class="rules-item-note">
                  {{ rule.name }}
                </span>
              </div>
            </div>

            <div class="rules-item-right">
              <SegmentedControl
                :model-value="rule.action"
                :options="actionOptions"
                size="compact"
                :aria-label="`${rule.applications} 分流动作`"
                @update:model-value="(val) => changeRuleAction(rule.id, val)"
              />
              <button
                type="button"
                class="sn-icon-btn rules-del-btn"
                title="删除规则"
                aria-label="删除规则"
                @click="removeRule(rule.id)"
              >
                <svg width="13" height="13" viewBox="0 0 12 12" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round">
                  <line x1="2.8" y1="2.8" x2="9.2" y2="9.2" />
                  <line x1="9.2" y1="2.8" x2="2.8" y2="9.2" />
                </svg>
              </button>
            </div>
          </div>
        </template>
        <div v-else class="rules-empty">
          暂无自定义规则，在上方输入或浏览程序即可添加
        </div>
      </div>

      <!-- Pinned Default Policy -->
      <div class="sn-card rules-default-card">
        <div class="rules-default-text">
          <span class="setting-title">其他程序</span>
          <span class="setting-desc">未命中以上规则时的默认转发方式</span>
        </div>
        <SegmentedControl
          :model-value="defaultAction"
          :options="actionOptions"
          size="compact"
          aria-label="默认转发方式"
          @update:model-value="changeDefaultAction"
        />
      </div>

      <footer class="rules-win-footer">
        <span class="sn-mono">已启用 {{ enabledCount }} 条规则 · 自动保存</span>
        <button type="button" class="sn-link-btn" style="font-size: 12px;" @click="restoreDefaults">
          恢复默认
        </button>
      </footer>
    </div>
  </div>
</template>
