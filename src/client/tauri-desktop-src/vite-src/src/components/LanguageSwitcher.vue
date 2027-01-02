<script setup lang="ts">
import { computed, h } from 'vue';
import { CheckmarkOutline, LanguageOutline } from '@vicons/ionicons5';
import { NDropdown, NIcon, NTooltip, type DropdownOption } from 'naive-ui';
import { useI18n } from '../i18n';
import type { LocaleSetting } from '../types';

const { localeSetting, t, setLocale } = useI18n();

const NATIVE_LABELS: Array<{ key: LocaleSetting; label?: string }> = [
  { key: 'system' },
  { key: 'zh-CN', label: '简体中文' },
  { key: 'zh-TW', label: '繁體中文' },
  { key: 'en-US', label: 'English' },
  { key: 'ja-JP', label: '日本語' },
];

const options = computed<DropdownOption[]>(() =>
  NATIVE_LABELS.map((item) => {
    const active = localeSetting.value === item.key;
    const text = item.label ?? t('lang.system');
    return {
      key: item.key,
      label: text,
      icon: () =>
        h(
          'span',
          {
            style: {
              display: 'inline-flex',
              width: '14px',
              height: '14px',
              alignItems: 'center',
              justifyContent: 'center',
              color: active ? 'var(--sn-brand)' : 'transparent',
            },
          },
          [h(NIcon, { size: 14 }, { default: () => h(CheckmarkOutline) })],
        ),
    };
  }),
);

function handleSelect(key: string | number) {
  void setLocale(String(key) as LocaleSetting);
}
</script>

<template>
  <NDropdown
    trigger="click"
    placement="bottom-end"
    :options="options"
    @select="handleSelect"
  >
    <NTooltip trigger="hover" placement="bottom" :delay="1000">
      <template #trigger>
        <button
          type="button"
          class="sn-win-btn"
          :aria-label="t('lang.ariaLabel')"
        >
          <NIcon :size="15">
            <LanguageOutline />
          </NIcon>
        </button>
      </template>
      {{ t('lang.switchTooltip') }}
    </NTooltip>
  </NDropdown>
</template>
