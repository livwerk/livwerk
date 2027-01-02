<script setup lang="ts">
const parts = import.meta.glob<string>('../../../examples/platform-shelter/packages/tram/tram.livwerk.js', { eager: true, query: '?raw', import: 'default' })
const code = Object.values(parts)[0]!.trim()
const { t } = useI18n()
const localePath = useLocalePath()
const points = ['import', 'params', 'swap', 'lock']
</script>

<template>
  <section id="community" class="mt-20 scroll-mt-16 border-y border-default bg-muted sm:mt-28">
    <div class="page py-14 md:py-20">
      <p class="eyebrow mb-5 text-muted">{{ t('home.packages.eyebrow') }}</p>
      <div class="grid items-end gap-5 lg:grid-cols-2 lg:gap-12">
        <h2 class="home-title max-w-xl">{{ t('home.packages.title') }}</h2>
        <p class="max-w-prose leading-relaxed text-toned">{{ t('home.packages.body') }}</p>
      </div>
      <div class="mt-9 grid overflow-hidden rounded-sm lg:grid-cols-2">
        <HomeShot name="benches" :width="1200" :height="640" :alt="t('home.packages.alt')" />
        <HomeSnippet :code="code" file="@yu/tram  /  tram.livwerk.js" class="min-w-0" />
      </div>
      <ol class="mt-10 grid gap-7 sm:grid-cols-2 lg:grid-cols-4">
        <li v-for="(p, i) in points" :key="p" class="border-t border-accented pt-4">
          <h3 class="font-semibold text-highlighted"><span class="figure me-2 text-xs text-muted">0{{ i + 1 }}</span>{{ t('home.packages.' + p + '.title') }}</h3>
          <p class="mt-2 text-[0.9375rem] leading-relaxed text-muted">{{ t('home.packages.' + p + '.body') }}</p>
        </li>
      </ol>
      <div class="mt-10 flex flex-wrap items-center justify-between gap-5 border-t border-accented pt-6">
        <p class="max-w-prose text-sm text-muted">{{ t('home.registry.body') }}</p>
        <div class="flex flex-wrap items-center gap-5">
          <NuxtLink :to="localePath('/docs/package-tutorial')" class="text-sm font-medium hover:underline">{{ t('home.packages.guide') }}</NuxtLink>
          <UButton :to="localePath({ path: '/playground', query: { example: 'two-makers' } })" trailing-icon="i-lucide-arrow-up-right" size="lg">{{ t('home.packages.open') }}</UButton>
        </div>
      </div>
    </div>
  </section>
</template>
