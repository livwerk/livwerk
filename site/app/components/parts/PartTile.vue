<script setup lang="ts">
import type { Part } from '~/lib/parts/directory'

defineProps<{ part: Part; eager?: boolean }>()
const { t } = useI18n()
const localePath = useLocalePath()
</script>

<template>
  <NuxtLink :to="localePath({ path: '/parts', query: { name: part.spec } })" class="group block min-w-0">
    <span class="block overflow-hidden rounded-xl"><PartsPartImage :part="part" :eager="eager" class="transition-transform duration-300 group-hover:scale-105" /></span>
    <span class="mt-3 flex items-baseline justify-between gap-3">
      <span class="truncate font-semibold text-highlighted">{{ part.title }}</span>
      <span v-if="part.listing.official" class="marked shrink-0 px-1.5 text-xs font-medium">{{ t('parts.official') }}</span>
    </span>
    <span class="figure block truncate text-xs text-muted">{{ part.spec }}</span>
  </NuxtLink>
</template>
