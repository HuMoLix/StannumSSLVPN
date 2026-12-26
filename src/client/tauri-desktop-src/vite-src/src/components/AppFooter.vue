<script setup lang="ts">
defineProps<{
  versionText: string;
  seamless?: boolean;
}>();
</script>

<template>
  <footer class="sn-footer" :class="{ 'is-seamless': seamless }">
    <span>{{ versionText }}</span>
  </footer>
</template>
