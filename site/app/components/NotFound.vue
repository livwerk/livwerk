<script setup lang="ts">
const { t } = useI18n()
const localePath = useLocalePath()
</script>

<template>
  <section class="page py-24 sm:py-32">
    <p class="figure text-sm text-muted">404</p>
    <h1 class="wide mt-3 text-4xl font-semibold text-highlighted sm:text-5xl">{{ t('notFound.title') }}</h1>
    <p class="mt-4 max-w-prose text-muted">{{ t('notFound.body') }}</p>
    <div class="mt-8 flex flex-wrap gap-2">
      <UButton :to="localePath('/')" variant="solid" size="lg">{{ t('notFound.home') }}</UButton>
      <UButton :to="localePath('/docs')" variant="outline" size="lg">{{ t('nav.docs') }}</UButton>
    </div>
  </section>
</template>
