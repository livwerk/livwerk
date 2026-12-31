<script setup lang="ts">
import { showcases } from '~/lib/showcase'

const { t } = useI18n()
const localePath = useLocalePath()
const textOf = useLocaleText()
const clasp = showcases.find(s => s.id === 'vine-clasp')!
const clock = showcases.find(s => s.id === 'orrery')!
const editions = clock.shots.filter(s => s.finish)
const active = ref(0)
const shot = computed(() => editions[active.value]!)
const editor = computed(() => localePath({ path: '/playground', query: { example: clock.id, finish: shot.value.finish } }))
</script>

<template>
  <section class="page">
    <div class="mb-7 flex flex-wrap items-end justify-between gap-4">
      <h2 class="home-title">{{ t('home.examples.title') }}</h2>
      <NuxtLink :to="localePath('/showcase')" class="flex items-center gap-2 font-medium hover:underline">{{ t('home.showcase.all') }}<UIcon name="i-lucide-arrow-up-right" /></NuxtLink>
    </div>
    <div class="grid gap-4 lg:grid-cols-[1.32fr_1fr]">
      <article class="relative isolate flex aspect-[1.10] w-full flex-col justify-between overflow-hidden rounded-sm bg-[#dad7d1] text-[#181b1a]">
        <NuxtLink :to="editor" class="absolute inset-0 -z-10" :aria-label="t('home.examples.source')">
          <img :src="shot.src" :alt="textOf(shot.text).title" :width="shot.w" :height="shot.h" loading="lazy" decoding="async" class="size-full object-cover">
        </NuxtLink>
        <div class="flex items-center justify-between gap-2 bg-linear-to-b from-white/35 to-transparent p-4 sm:p-6">
          <h3 class="text-lg font-semibold tracking-tight sm:text-2xl">{{ textOf(clock.text).title }}</h3>
          <NuxtLink :to="editor" tabindex="-1" class="inline-flex items-center gap-2 text-sm font-medium hover:underline"><span class="hidden sm:inline">{{ t('home.examples.source') }}</span><UIcon name="i-lucide-arrow-up-right" class="size-5" /></NuxtLink>
        </div>
        <div class="mx-auto mb-2 flex gap-0.5 rounded-full bg-white/90 p-1 shadow-sm sm:mb-4" :aria-label="t('home.examples.body')" role="group">
          <button v-for="(s, i) in editions" :key="s.src" type="button" class="cursor-pointer rounded-full px-2.5 py-2 text-xs font-medium focus-visible:outline-black min-[380px]:text-sm sm:px-5" :aria-pressed="active === i" :class="active === i ? 'bg-[#181b1a] text-white' : 'hover:bg-black/10'" @click="active = i">{{ textOf(s.text).title }}</button>
        </div>
      </article>
      <NuxtLink :to="localePath({ path: '/playground', query: { example: clasp.id } })" class="group relative isolate flex min-h-88 flex-col justify-between overflow-hidden rounded-sm bg-black p-5 text-white sm:p-8">
        <img :src="clasp.shots[1]!.src" :alt="t('home.examples.close')" width="2400" height="1600" loading="lazy" decoding="async" class="absolute inset-0 -z-20 size-full object-cover transition-transform duration-700 group-hover:scale-105">
        <div class="absolute inset-0 -z-10 bg-linear-to-b from-black/80 via-transparent via-40% to-black/80" />
        <div class="flex items-center justify-between">
          <h3 class="text-xl font-semibold tracking-tight sm:text-2xl">{{ textOf(clasp.text).title }}</h3>
          <UIcon name="i-lucide-arrow-up-right" class="size-6" />
        </div>
        <p class="max-w-64 text-lg leading-snug">{{ t('home.examples.clasp') }}</p>
      </NuxtLink>
    </div>
    <p class="mt-4 max-w-prose text-sm text-muted">{{ t('home.examples.clock') }}</p>
  </section>
</template>
