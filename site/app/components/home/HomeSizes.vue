<script setup lang="ts">
import { brand } from '~/brand'

const sources = import.meta.glob<string>('../../../examples/stool/main.*.js', { eager: true, query: '?raw', import: 'default' })
const source = sources['../../../examples/stool/main.livwerk.js'] ?? sources['../../../examples/stool/main.forge.js']!
const { t } = useI18n()
const code = source.slice(source.indexOf('})\n') + 3).trim()
</script>

<template>
  <section class="page pt-20 sm:pt-28">
    <div class="grid gap-x-12 gap-y-6 lg:grid-cols-[minmax(0,5fr)_minmax(0,6fr)]">
      <div>
        <h2 class="wide text-3xl font-semibold text-highlighted sm:text-4xl">{{ t('home.sizes.title') }}</h2>
        <p class="mt-4 max-w-prose text-toned">{{ t('home.sizes.body') }}</p>
      </div>
      <HomeSnippet :code="code" :file="brand.entry" class="min-w-0 self-start" />
    </div>
    <figure class="mt-8">
      <HomeShot name="stools" :width="1600" :height="640" :alt="t('home.sizes.alt')" />
      <figcaption class="mt-2 text-sm text-muted">{{ t('home.sizes.caption') }}</figcaption>
    </figure>
  </section>
</template>
