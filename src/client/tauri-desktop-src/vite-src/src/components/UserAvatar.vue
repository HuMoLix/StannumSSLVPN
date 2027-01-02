<script setup lang="ts">
import { Person } from '@vicons/ionicons5';
import { NIcon } from 'naive-ui';

withDefaults(
  defineProps<{
    src: string | null;
    alt: string;
    iconSize?: number;
  }>(),
  {
    iconSize: 22,
  },
);
</script>

<template>
  <img v-if="src" :src="src" :alt="alt" />
  <span v-else class="sn-avatar-fallback" role="img" :aria-label="alt">
    <NIcon :size="iconSize">
      <Person />
    </NIcon>
  </span>
</template>
