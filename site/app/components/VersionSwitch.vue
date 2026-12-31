<script setup lang="ts">
import { brand } from '~/brand'

const { t } = useI18n()
const versions = [{ version: brand.version, base: '/' }]
function switchVersion(event: Event) {
  const target = versions.find(row => row.version === (event.target as HTMLSelectElement).value)
  if (!target || target.version === brand.version) return
  const { pathname, search, hash } = window.location
  window.location.assign(target.base + pathname.replace(/^\/(?:v\d+\.\d+\.\d+\/)?/, '') + search + hash)
}
</script>

<template>
  <label class="relative inline-flex shrink-0 items-center rounded-md border border-default bg-muted text-highlighted">
    <span class="sr-only">{{ t('nav.version') }}</span>
    <select :value="brand.version" class="figure h-8 cursor-pointer appearance-none rounded-md ps-2.5 pe-6 text-xs" @change="switchVersion">
      <option v-for="row in versions" :key="row.version" class="bg-default" :value="row.version">v{{ row.version }}</option>
    </select>
    <UIcon class="pointer-events-none absolute end-1.5 size-3.5" name="i-lucide-chevron-down" />
  </label>
</template>
