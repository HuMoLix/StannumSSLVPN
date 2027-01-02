<script setup lang="ts">
import { computed, nextTick, onMounted, onUnmounted, ref, watch } from 'vue';

export interface SegmentedOption {
  value: string;
  label: string;
  tone?: 'default' | 'direct' | 'proxy' | 'block';
}

const props = withDefaults(
  defineProps<{
    modelValue: string;
    options: SegmentedOption[];
    size?: 'default' | 'compact';
    ariaLabel?: string;
    disabled?: boolean;
  }>(),
  {
    size: 'default',
    ariaLabel: undefined,
    disabled: false,
  },
);

const emit = defineEmits<{
  'update:modelValue': [value: string];
}>();

const containerRef = ref<HTMLElement | null>(null);
const btnRefs = ref<Map<string, HTMLButtonElement>>(new Map());
const thumbLeft = ref(0);
const thumbWidth = ref(0);
const measured = ref(false);
const isReady = ref(false);

let resizeObserver: ResizeObserver | null = null;

function setBtnRef(value: string, el: unknown) {
  if (el instanceof HTMLButtonElement) {
    btnRefs.value.set(value, el);
  } else {
    btnRefs.value.delete(value);
  }
}

const activeOption = computed(() =>
  props.options.find((o) => o.value === props.modelValue),
);

const thumbToneClass = computed(() => {
  const tone = activeOption.value?.tone ?? 'default';
  if (tone === 'direct') return 'is-direct';
  if (tone === 'proxy') return 'is-proxy';
  if (tone === 'block') return 'is-block';
  return '';
});

const thumbStyle = computed(() => ({
  width: `${thumbWidth.value}px`,
  transform: `translateX(${thumbLeft.value}px)`,
  opacity: measured.value && thumbWidth.value > 0 ? '1' : '0',
}));

function updateThumb() {
  const activeBtn = btnRefs.value.get(props.modelValue);
  if (!activeBtn) {
    measured.value = false;
    return;
  }
  thumbLeft.value = activeBtn.offsetLeft;
  thumbWidth.value = activeBtn.offsetWidth;
  measured.value = true;
}

watch(
  () => [props.modelValue, props.options.length] as const,
  async () => {
    await nextTick();
    updateThumb();
  },
);

onMounted(async () => {
  await nextTick();
  updateThumb();
  if (typeof requestAnimationFrame !== 'undefined') {
    requestAnimationFrame(() => {
      isReady.value = true;
    });
  } else {
    isReady.value = true;
  }

  if (typeof ResizeObserver !== 'undefined' && containerRef.value) {
    resizeObserver = new ResizeObserver(() => updateThumb());
    resizeObserver.observe(containerRef.value);
  }
});

onUnmounted(() => {
  resizeObserver?.disconnect();
  resizeObserver = null;
});
</script>

<template>
  <div
    ref="containerRef"
    class="sn-segmented"
    :class="{
      'is-compact': size === 'compact',
      'is-animated': isReady,
      'is-disabled': disabled,
    }"
    role="radiogroup"
    :aria-label="ariaLabel"
    :aria-disabled="disabled ? 'true' : undefined"
  >
    <span
      class="sn-seg-thumb"
      :class="thumbToneClass"
      :style="thumbStyle"
      aria-hidden="true"
    />
    <button
      v-for="opt in options"
      :key="opt.value"
      :ref="(el) => setBtnRef(opt.value, el)"
      type="button"
      role="radio"
      :aria-checked="modelValue === opt.value"
      :disabled="disabled"
      class="sn-seg-btn"
      :class="{
        'is-active': modelValue === opt.value,
        'is-direct': opt.tone === 'direct',
        'is-proxy': opt.tone === 'proxy',
        'is-block': opt.tone === 'block',
      }"
      @click="!disabled && emit('update:modelValue', opt.value)"
    >
      {{ opt.label }}
    </button>
  </div>
</template>
