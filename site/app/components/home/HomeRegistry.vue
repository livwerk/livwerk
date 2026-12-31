<script setup lang="ts">
const { t } = useI18n()
</script>

<template>
  <aside class="grid gap-x-10 gap-y-2 border-t border-accented pt-5 md:grid-cols-[auto_minmax(0,1fr)]">
    <p class="flex items-center gap-3 self-start font-semibold text-highlighted">{{ t('home.registry.title') }}<span class="border border-inverted px-1.5 text-sm leading-6 font-medium">{{ t('home.registry.state') }}</span></p>
    <p class="max-w-prose text-toned">{{ t('home.registry.body') }}</p>
  </aside>
</template>
