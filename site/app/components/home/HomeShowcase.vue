<script setup lang="ts">
import { showcases } from '~/lib/showcase'

const { t } = useI18n()
const localePath = useLocalePath()
const textOf = useLocaleText()
const villa = showcases.find((s) => s.id === 'villa')!
const index = ref(0)
const scene = computed(() => villa.shots[index.value]!)
const move = (step: number) => { index.value = (index.value + step + villa.shots.length) % villa.shots.length }
</script>

<template>
  <section class="villa relative isolate overflow-hidden bg-neutral-950 text-white" :aria-label="t('home.showcase.views')">
    <img :src="scene.src" :srcset="index === 0 ? '/showcase/villa/living-small.webp 960w, /showcase/villa/villa-living.webp 1920w' : undefined" sizes="100vw" :width="scene.w" :height="scene.h" :alt="textOf(scene.text).title" fetchpriority="high" class="absolute inset-0 -z-20 size-full object-cover">
    <div class="page flex min-h-[inherit] flex-col">
      <div class="my-auto py-10 sm:py-14">
        <p class="eyebrow flex items-center gap-3"><span class="size-2 bg-(--mark)" />{{ t('home.showcase.title') }}</p>
        <h1 class="mt-6 text-[clamp(2.6rem,6vw,6rem)] leading-[0.98] font-semibold tracking-[-0.05em]">{{ t('home.headline') }}<br><em class="font-serif font-normal tracking-[-0.045em] [word-spacing:0.08em]">{{ t('home.medium') }}</em></h1>
        <p class="mt-6 max-w-[28rem] leading-relaxed text-white/90 sm:text-lg">{{ t('home.lead') }}</p>
        <div class="mt-7 flex flex-wrap items-center gap-x-6 gap-y-4 text-sm font-semibold sm:text-base">
          <a href="#try" class="inline-flex items-center gap-3 rounded-lg bg-(--mark) px-4 py-3 text-(--on-mark) transition-colors hover:bg-white sm:px-5">{{ t('home.open') }}<UIcon name="i-lucide-arrow-down" class="size-4" /></a>
          <NuxtLink :to="localePath({ path: '/playground', query: { example: 'orrery' } })" class="inline-flex items-center gap-2 hover:text-(--mark)">{{ t('home.clockAction') }}<UIcon name="i-lucide-arrow-up-right" class="size-4" /></NuxtLink>
          <a href="#install" class="inline-flex items-center gap-2 hover:text-(--mark)">{{ t('home.install.link') }}<UIcon name="i-lucide-arrow-down" class="size-4" /></a>
        </div>
      </div>
      <div class="flex items-center justify-between gap-3 border-t border-white/30 py-5 sm:py-6">
        <NuxtLink :to="{ path: localePath('/showcase'), hash: '#villa' }" class="group flex flex-wrap items-baseline gap-x-4 gap-y-0.5" aria-live="polite">
          <span class="flex items-center gap-2 font-semibold group-hover:text-(--mark)">{{ textOf(villa.text).title }}<UIcon name="i-lucide-arrow-up-right" class="size-4" /></span>
          <span class="text-sm text-white/85">{{ textOf(scene.text).title }}</span>
        </NuxtLink>
        <div class="flex shrink-0 items-center gap-2">
          <div class="me-4 hidden gap-2 md:flex">
            <button v-for="(shot, i) in villa.shots" :key="shot.src" type="button" class="cursor-pointer border-b-2 pb-1.5" :class="index === i ? 'border-(--mark)' : 'border-transparent opacity-65 hover:opacity-100'" :aria-pressed="index === i" :aria-label="textOf(shot.text).title" @click="index = i">
              <img :src="i ? shot.src : '/showcase/villa/living-small.webp'" alt="" width="64" height="40" class="h-10 w-16 rounded-xs object-cover">
            </button>
          </div>
          <span class="figure me-2 text-xs">{{ String(index + 1).padStart(2, '0') }} <span class="text-white/65">/ {{ String(villa.shots.length).padStart(2, '0') }}</span></span>
          <button v-for="by in [-1, 1]" :key="by" type="button" class="grid size-10 cursor-pointer place-items-center rounded-full border border-white/50 bg-black/15 hover:bg-white hover:text-black" :aria-label="t(by < 0 ? 'showcase.prev' : 'showcase.next')" @click="move(by)"><UIcon :name="by < 0 ? 'i-lucide-arrow-left' : 'i-lucide-arrow-right'" class="size-5" /></button>
        </div>
      </div>
    </div>
  </section>
</template>

<style scoped>
.villa { height: auto; min-height: min(48vw, 43rem); }
.villa img { object-position: 52% 52%; }
.villa::after {
  content: '';
  position: absolute;
  inset: 0;
  z-index: -1;
  background: linear-gradient(90deg, #100e0aec, #141009b3 35%, transparent 74%), linear-gradient(transparent 70%, #100e0ae0);
}
.villa :focus-visible { outline-color: var(--mark); }
@media (max-width: 640px) {
  .villa { height: auto; }
  .villa > div { min-height: 32rem; }
  .villa img { object-position: 58% center; }
  .villa h1 { font-size: clamp(2.35rem, 10.8vw, 4.5rem); }
  .villa a:first-child { text-shadow: none; }
  .villa::after { background: linear-gradient(120deg, #100e0ae6, #100e0a96 58%, #100e0a33 88%), linear-gradient(transparent 60%, #100e0ae6); }
}
</style>
