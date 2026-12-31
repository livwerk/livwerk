<script setup lang="ts">
import { useClipboard } from '@vueuse/core'
import { LONG_LINK, MAX_LINK, packLink } from '~/lib/share'
import { useProject } from '~/stores/project'

const open = defineModel<boolean>('open', { required: true })
const { t } = useI18n()
const f = useFormat()
const files = useProject()
const localePath = useLocalePath()
const { copy, copied } = useClipboard({ legacy: true })
const link = ref('')
watch(open, (v) => {
  if (v) link.value = location.origin + localePath('/playground') + packLink(files.project)
})
const state = computed(() => (link.value.length > MAX_LINK ? 'over' : link.value.length > LONG_LINK ? 'long' : 'fine'))
</script>

<template>
  <UModal v-model:open="open" :title="t('share.title')" :description="t('share.hint')">
    <template #body>
      <template v-if="state !== 'over'">
        <div class="flex gap-2">
          <input readonly :value="link" class="figure h-9 min-w-0 flex-1 truncate border border-default bg-(--sheet) px-2 text-xs" :aria-label="t('share.link')" @focus="($event.target as HTMLInputElement).select()">
          <UButton variant="solid" size="md" :icon="copied ? 'i-lucide-check' : 'i-lucide-copy'" @click="copy(link)">{{ t(copied ? 'share.copied' : 'share.copy') }}</UButton>
        </div>
        <p class="mt-3 text-sm" :class="state === 'long' ? 'text-warning' : 'text-muted'">{{ t(state === 'long' ? 'share.long' : 'share.size', { n: f.count(link.length) }) }}</p>
      </template>
      <p v-else class="text-sm text-error">{{ t('share.over', { n: f.count(link.length), max: f.count(MAX_LINK) }) }}</p>
    </template>
  </UModal>
</template>
