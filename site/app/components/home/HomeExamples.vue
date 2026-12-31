<script setup lang="ts">
import { showcases } from '~/lib/showcase'
import { loadExample } from '~/lib/examples'
import { packLink } from '~/lib/share'

const { t } = useI18n()
const localePath = useLocalePath()
const textOf = useLocaleText()
const clasp = showcases.find(s => s.id === 'vine-clasp')!
const lamp = showcases.find(s => s.id === 'tide-lamp')!
const finishes = ['walnut', 'porcelain', 'dusk']
const active = ref(0)
const shot = computed(() => lamp.shots[active.value]!)
async function editLamp() {
  const model = await loadExample(lamp.id)
  if (!model) return
  return navigateTo(localePath('/playground') + packLink({ ...model, vars: { finish: finishes[active.value]! } }))
}
</script>

<template>
  <section class="page">
    <div class="mb-7 flex flex-wrap items-end justify-between gap-4">
      <h2 class="home-title">{{ t('home.examples.title') }}</h2>
      <NuxtLink :to="localePath('/showcase')" class="flex items-center gap-2 font-medium hover:underline">{{ t('home.showcase.all') }}<UIcon name="i-lucide-arrow-up-right" /></NuxtLink>
    </div>
    <div class="grid gap-4 lg:grid-cols-[1.32fr_1fr]">
      <article class="relative isolate flex min-h-84 flex-col justify-between overflow-hidden rounded-sm bg-[#dad7d1] text-[#181b1a] sm:min-h-132 xl:min-h-148">
        <img :src="shot.src" :alt="textOf(shot.text).title" width="2400" height="1600" loading="lazy" decoding="async" class="absolute inset-0 -z-10 size-full object-cover">
        <div class="flex items-center justify-between gap-2 bg-linear-to-b from-white/45 to-transparent p-5 sm:p-8">
          <h3 class="text-xl font-semibold tracking-tight sm:text-2xl">{{ textOf(lamp.text).title }}</h3>
          <button type="button" class="inline-flex cursor-pointer items-center gap-2 text-sm font-medium hover:underline" @click="editLamp">{{ t('home.examples.source') }}<UIcon name="i-lucide-arrow-up-right" /></button>
        </div>
        <div class="mx-auto mb-5 flex gap-0.5 rounded-full bg-white/90 p-1 sm:mb-8" :aria-label="t('home.examples.body')" role="group">
          <button v-for="(s, i) in lamp.shots" :key="s.src" type="button" class="cursor-pointer rounded-full px-3 py-2 text-sm font-medium focus-visible:outline-black sm:px-5" :aria-pressed="active === i" :class="active === i ? 'bg-[#181b1a] text-white' : 'hover:bg-black/10'" @click="active = i">{{ textOf(s.text).title }}</button>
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
    <p class="mt-4 max-w-prose text-sm text-muted">{{ t('home.examples.tide') }}</p>
  </section>
</template>
