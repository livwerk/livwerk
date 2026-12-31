<script setup lang="ts">
definePageMeta({ layout: false })
const { t } = useI18n()
useSeo(() => t('play.title'), () => t('play.description'))
useHead({ meta: [{ name: 'viewport', content: 'width=device-width, initial-scale=1, viewport-fit=cover, interactive-widget=resizes-content' }] })
</script>

<template>
  <div>
    <ClientOnly>
      <PlayApp />
      <template #fallback>
        <div class="grid h-dvh place-items-center text-sm text-muted">{{ t('play.loading') }}</div>
      </template>
    </ClientOnly>
  </div>
</template>
