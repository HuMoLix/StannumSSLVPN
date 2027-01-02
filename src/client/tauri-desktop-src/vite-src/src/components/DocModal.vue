<script setup lang="ts">
import { ref, watch } from 'vue';
import { CloseOutline } from '@vicons/ionicons5';
import { NButton, NIcon, NModal } from 'naive-ui';
import { useI18n } from '../i18n';

const props = defineProps<{
  doc: 'tos' | 'privacy' | null;
}>();

const emit = defineEmits<{
  close: [];
}>();

const { t } = useI18n();
const renderedDoc = ref<'tos' | 'privacy'>('tos');
watch(
  () => props.doc,
  (val) => {
    if (val) renderedDoc.value = val;
  },
  { immediate: true },
);
</script>

<template>
  <NModal
    :show="doc !== null"
    :mask-closable="true"
    @update:show="(val) => { if (!val) emit('close'); }"
  >
    <div class="sn-modal-card">
      <div class="sn-modal-header">
        <span>{{ renderedDoc === 'tos' ? t('agreement.tos') : t('agreement.privacy') }}</span>
        <button
          type="button"
          class="sn-modal-close"
          :aria-label="t('common.close')"
          @click="emit('close')"
        >
          <NIcon :size="15"><CloseOutline /></NIcon>
        </button>
      </div>
      <div class="sn-modal-body">
        {{ renderedDoc === 'tos' ? t('doc.tosBody') : t('doc.privacyBody') }}
      </div>
      <div class="sn-modal-footer">
        <NButton class="sn-btn-action" size="small" type="primary" @click="emit('close')">
          {{ t('common.close') }}
        </NButton>
      </div>
    </div>
  </NModal>
</template>
