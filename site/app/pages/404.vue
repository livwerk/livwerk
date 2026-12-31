<script setup lang="ts">
const { t } = useI18n()
useHead({ title: () => t('notFound.title'), meta: [{ name: 'robots', content: 'noindex' }] })
</script>

<template>
  <NotFound />
</template>
