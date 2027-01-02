import { computed, ref, watchEffect } from 'vue';
import {
  dateEnUS,
  dateJaJP,
  dateZhCN,
  dateZhTW,
  enUS,
  jaJP,
  zhCN,
  zhTW,
  type NDateLocale,
  type NLocale,
} from 'naive-ui';
import {
  isTauri,
  loadLocaleFiles,
  setLocale as invokeSetLocale,
  subscribeLocaleChanged,
} from '../api';
import type { LocaleSetting, ResolvedLocale } from '../types';
import enUSMessages from './locales/en-US.json';
import jaJPMessages from './locales/ja-JP.json';
import zhCNMessages from './locales/zh-CN.json';
import zhTWMessages from './locales/zh-TW.json';

export type MessageKey = keyof typeof zhCNMessages;

const STORAGE_KEY = 'stannum.locale';

const BASE_DICTIONARIES: Record<ResolvedLocale, Record<MessageKey, string>> = {
  'zh-CN': zhCNMessages,
  'zh-TW': zhTWMessages,
  'en-US': enUSMessages,
  'ja-JP': jaJPMessages,
};

const dictionaries = ref<Record<ResolvedLocale, Record<MessageKey, string>>>({
  'zh-CN': { ...BASE_DICTIONARIES['zh-CN'] },
  'zh-TW': { ...BASE_DICTIONARIES['zh-TW'] },
  'en-US': { ...BASE_DICTIONARIES['en-US'] },
  'ja-JP': { ...BASE_DICTIONARIES['ja-JP'] },
});
let externalLoaded = false;

async function mergeExternalLocales(): Promise<void> {
  if (!isTauri() || externalLoaded) return;
  externalLoaded = true;
  try {
    const loaded = await loadLocaleFiles();
    const next = { ...dictionaries.value };
    for (const code of ['zh-CN', 'zh-TW', 'en-US', 'ja-JP'] as ResolvedLocale[]) {
      const override = loaded[code];
      if (override && typeof override === 'object') {
        next[code] = { ...BASE_DICTIONARIES[code], ...(override as Partial<Record<MessageKey, string>>) };
      }
    }
    dictionaries.value = next;
  } catch {
    // Keep built-in defaults if langs/ cannot be read.
  }
}

const NAIVE_LOCALES: Record<ResolvedLocale, { locale: NLocale; dateLocale: NDateLocale }> = {
  'zh-CN': { locale: zhCN, dateLocale: dateZhCN },
  'zh-TW': { locale: zhTW, dateLocale: dateZhTW },
  'en-US': { locale: enUS, dateLocale: dateEnUS },
  'ja-JP': { locale: jaJP, dateLocale: dateJaJP },
};

export function normalizeLocaleSetting(raw: string | undefined | null): LocaleSetting {
  if (!raw) return 'system';
  const tag = raw.trim().toLowerCase().replace('_', '-');
  if (tag === 'system') return 'system';
  if (
    tag.startsWith('zh-tw') ||
    tag.startsWith('zh-hk') ||
    tag.startsWith('zh-mo') ||
    tag.startsWith('zh-hant')
  ) {
    return 'zh-TW';
  }
  if (tag.startsWith('zh')) return 'zh-CN';
  if (tag.startsWith('ja')) return 'ja-JP';
  if (tag.startsWith('en')) return 'en-US';
  return 'system';
}

function detectSystemLocale(): ResolvedLocale {
  if (typeof navigator === 'undefined') return 'zh-CN';
  const candidates =
    Array.isArray(navigator.languages) && navigator.languages.length > 0
      ? navigator.languages
      : [navigator.language];
  for (const raw of candidates) {
    if (!raw) continue;
    const tag = raw.trim().toLowerCase().replace('_', '-');
    if (
      tag.startsWith('zh-tw') ||
      tag.startsWith('zh-hk') ||
      tag.startsWith('zh-mo') ||
      tag.startsWith('zh-hant')
    ) {
      return 'zh-TW';
    }
    if (tag.startsWith('zh')) return 'zh-CN';
    if (tag.startsWith('ja')) return 'ja-JP';
    if (tag.startsWith('en')) return 'en-US';
  }
  return 'en-US';
}

function loadInitialLocale(): LocaleSetting {
  if (typeof window === 'undefined') return 'system';
  try {
    return normalizeLocaleSetting(window.localStorage.getItem(STORAGE_KEY));
  } catch {
    return 'system';
  }
}

const localeSetting = ref<LocaleSetting>(loadInitialLocale());
let initialized = false;
let unlistenTauri: (() => void) | undefined;

function applyLocal(next: LocaleSetting): void {
  localeSetting.value = next;
  try {
    window.localStorage.setItem(STORAGE_KEY, next);
  } catch {
    // ignore storage errors
  }
}

export function useI18n() {
  const resolvedLocale = computed<ResolvedLocale>(() =>
    localeSetting.value === 'system' ? detectSystemLocale() : localeSetting.value,
  );

  const naiveLocale = computed<NLocale>(() => NAIVE_LOCALES[resolvedLocale.value].locale);
  const naiveDateLocale = computed<NDateLocale>(
    () => NAIVE_LOCALES[resolvedLocale.value].dateLocale,
  );

  if (!initialized) {
    initialized = true;
    watchEffect(() => {
      if (typeof document === 'undefined') return;
      document.documentElement.lang = resolvedLocale.value;
    });
    if (typeof window !== 'undefined') {
      window.addEventListener('storage', (ev) => {
        if (ev.key === STORAGE_KEY) {
          localeSetting.value = normalizeLocaleSetting(ev.newValue);
        }
      });
    }
  }

  function t(key: MessageKey, params?: Record<string, string | number>): string {
    const dict = dictionaries.value[resolvedLocale.value];
    let text = dict[key] ?? dictionaries.value['zh-CN'][key] ?? zhCNMessages[key];
    if (params) {
      for (const [k, v] of Object.entries(params)) {
        text = text.replace(new RegExp(`\\{${k}\\}`, 'g'), String(v));
      }
    }
    return text;
  }

  function tRole(role: string): string {
    switch (role) {
      case '超级管理员':
        return t('role.superAdmin');
      case '管理员':
        return t('role.admin');
      case 'VIP':
        return t('role.vip');
      case '普通用户':
        return t('role.user');
      case '封禁':
        return t('role.banned');
      default:
        return role;
    }
  }

  function formatLicenseDuration(raw: string): string {
    const m = raw.match(/^\s*(\d+)\s*(?:天|d)\s*$/i);
    if (m) return t('common.daysUnit', { count: Number(m[1]) });
    return raw;
  }

  function syncLocaleSetting(raw: string | undefined | null): void {
    const normalized = normalizeLocaleSetting(raw);
    if (localeSetting.value !== normalized) {
      applyLocal(normalized);
    }
  }

  async function setLocale(next: LocaleSetting): Promise<void> {
    const normalized = normalizeLocaleSetting(next);
    applyLocal(normalized);
    if (isTauri()) {
      await invokeSetLocale(normalized);
    }
  }

  async function initI18nSync(): Promise<void> {
    await mergeExternalLocales();
    if (isTauri() && !unlistenTauri) {
      unlistenTauri = await subscribeLocaleChanged((next) => {
        syncLocaleSetting(next);
      });
    }
  }

  return {
    localeSetting,
    resolvedLocale,
    naiveLocale,
    naiveDateLocale,
    t,
    tRole,
    formatLicenseDuration,
    setLocale,
    syncLocaleSetting,
    initI18nSync,
  };
}
