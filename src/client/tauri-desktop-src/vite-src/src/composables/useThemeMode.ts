import { computed, ref, watchEffect } from 'vue';
import { useOsTheme } from 'naive-ui';

export type ThemeMode = 'system' | 'light' | 'dark';

const STORAGE_KEY = 'stannum.themeMode';

function loadInitialMode(): ThemeMode {
  if (typeof window === 'undefined') return 'system';
  try {
    const saved = window.localStorage.getItem(STORAGE_KEY);
    if (saved === 'light' || saved === 'dark' || saved === 'system') {
      return saved;
    }
  } catch {
    // ignore storage access errors
  }
  return 'system';
}

const themeMode = ref<ThemeMode>(loadInitialMode());
let initialized = false;

export function useThemeMode() {
  const osTheme = useOsTheme();

  const isDark = computed(() => {
    if (themeMode.value === 'dark') return true;
    if (themeMode.value === 'light') return false;
    return osTheme.value === 'dark';
  });

  if (!initialized) {
    initialized = true;
    watchEffect(() => {
      if (typeof document === 'undefined') return;
      document.documentElement.setAttribute('data-theme', isDark.value ? 'dark' : 'light');
    });
    if (typeof window !== 'undefined') {
      window.addEventListener('storage', (ev) => {
        if (ev.key === STORAGE_KEY) {
          if (ev.newValue === 'light' || ev.newValue === 'dark' || ev.newValue === 'system') {
            themeMode.value = ev.newValue;
          }
        }
      });
    }
  }

  function setThemeMode(next: ThemeMode) {
    themeMode.value = next;
    try {
      window.localStorage.setItem(STORAGE_KEY, next);
    } catch {
      // ignore storage access errors
    }
  }

  return {
    themeMode,
    isDark,
    setThemeMode,
  };
}
