<script setup lang="ts">
const { t, locale, locales } = useI18n()
const switchPath = useSwitchLocalePath()
const items = computed(() => locales.value.map((l) => ({ label: l.name, to: switchPath(l.code), locale: false, active: l.code === locale.value })))
</script>

<template>
  <UDropdownMenu v-if="items.length > 1" :items="items">
    <UButton icon="i-lucide-languages" size="md" :aria-label="t('nav.language')" />
  </UDropdownMenu>
</template>
