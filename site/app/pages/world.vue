<script setup lang="ts">
definePageMeta({ layout: false })
const { t } = useI18n()
useHead({ title: () => t('world.title'), meta: [{ name: 'robots', content: 'noindex' }, { name: 'viewport', content: 'width=device-width, initial-scale=1, viewport-fit=cover' }] })
</script>

<template>
  <ClientOnly><WorldApp /></ClientOnly>
</template>
