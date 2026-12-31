<script setup lang="ts">
import type { Shot } from '~/lib/showcase'

const props = defineProps<{ shot: Shot; priority?: boolean }>()
const livingRoom = computed(() => props.shot.src === '/showcase/villa/villa-living.webp')
const { t } = useI18n()
const textOf = useLocaleText()
</script>

<template>
  <button type="button" aria-haspopup="dialog" class="block w-full cursor-zoom-in overflow-hidden rounded-sm bg-elevated" :aria-label="t('showcase.zoom', { name: textOf(shot.text).title })" :title="textOf(shot.text).title">
    <img
      :src="shot.src" :width="shot.w" :height="shot.h" :alt="textOf(shot.text).title ?? ''"
      :srcset="livingRoom ? '/showcase/villa/living-small.webp 960w, /showcase/villa/villa-living.webp 1920w' : undefined"
      :sizes="livingRoom ? '(min-width: 1344px) 790px, (min-width: 1024px) 58vw, 92vw' : undefined"
      :loading="priority ? 'eager' : 'lazy'" :fetchpriority="priority ? 'high' : 'auto'" decoding="async"
      class="h-auto w-full"
    >
  </button>
</template>
