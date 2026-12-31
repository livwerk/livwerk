<script setup lang="ts">
const { t } = useI18n()
const route = useRoute()
const localePath = useLocalePath()
</script>

<template>
  <div class="flex min-h-dvh flex-col">
    <SiteHeader />
    <div v-if="route.path.startsWith(localePath('/docs'))" class="border-b border-default bg-muted">
      <p class="page flex items-center gap-3 py-3 text-sm text-toned"><UIcon name="i-lucide-triangle-alert" class="size-4 shrink-0 text-warning" />{{ t('nav.unstable') }}</p>
    </div>
    <main id="main" class="flex-1">
      <slot />
    </main>
    <SiteFooter />
  </div>
</template>
