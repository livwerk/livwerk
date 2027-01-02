<script setup lang="ts">
import { brand } from '~/brand'

const { t } = useI18n()
const localePath = useLocalePath()
</script>

<template>
  <footer class="mt-24 border-t border-default">
    <div class="page flex flex-wrap items-baseline gap-x-8 gap-y-3 py-8 text-sm text-muted">
      <span class="wide text-base font-bold text-highlighted">{{ brand.name }}</span>
      <p class="max-w-prose flex-1 basis-72">{{ t('footer.line') }}</p>
      <nav class="flex flex-wrap gap-x-6 gap-y-2" :aria-label="t('footer.nav')">
        <NuxtLink :to="localePath('/playground')" class="hover:text-highlighted">{{ t('nav.playground') }}</NuxtLink>
        <NuxtLink :to="localePath('/docs')" class="hover:text-highlighted">{{ t('nav.docs') }}</NuxtLink>
        <NuxtLink :to="localePath('/parts')" class="hover:text-highlighted">{{ t('nav.parts') }}</NuxtLink>
        <NuxtLink :to="localePath('/showcase')" class="hover:text-highlighted">{{ t('nav.showcase') }}</NuxtLink>
        <a :href="brand.repo" class="inline-flex items-center gap-1.5 hover:text-highlighted"><GithubMark class="size-4" />{{ t('nav.github') }}</a>
      </nav>
    </div>
  </footer>
</template>
