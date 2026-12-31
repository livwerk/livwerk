<script setup lang="ts">
withDefaults(defineProps<{ size?: 'sm' | 'md' }>(), { size: 'sm' })
const { t } = useI18n()
const mode = useColorMode()
const dark = computed(() => mode.value === 'dark')
const flip = () => (mode.preference = dark.value ? 'light' : 'dark')
</script>

<template>
  <ClientOnly>
    <UTooltip :text="t(dark ? 'nav.toLight' : 'nav.toDark')">
      <UButton :icon="dark ? 'i-lucide-sun' : 'i-lucide-moon'" :size="size" :aria-label="t(dark ? 'nav.toLight' : 'nav.toDark')" @click="flip" />
    </UTooltip>
    <template #fallback>
      <span :class="size === 'md' ? 'size-8' : 'size-7'" />
    </template>
  </ClientOnly>
</template>
