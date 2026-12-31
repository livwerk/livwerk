<script setup lang="ts">
import { showcases } from '~/lib/showcase'

const { t } = useI18n()
const route = useRoute()
useSeo(() => t('showcase.title'), () => t('showcase.description'))

const selection = ['villa', 'vine-clasp', 'tide-lamp']
const featured = selection.flatMap((id) => showcases.filter((s) => s.id === id))
const studies = showcases.filter((s) => !selection.includes(s.id))
const archive = ref<HTMLDetailsElement>()

function revealStudy() {
  const id = route.hash.slice(1)
  if (!archive.value || !studies.some((s) => s.id === id)) return
  archive.value.open = true
  document.getElementById(id)?.scrollIntoView()
}

onMounted(revealStudy)
watch(() => route.hash, revealStudy, { flush: 'post' })
</script>

<template>
  <div class="page py-12 sm:py-20">
    <header class="mb-9 grid items-end gap-5 sm:mb-14 lg:grid-cols-[2fr_1fr] lg:gap-16">
      <div>
        <p class="eyebrow flex items-center gap-3 text-muted"><span class="h-0.5 w-9 bg-(--mark)" />{{ t('showcase.title') }}</p>
        <h1 class="mt-4 text-[clamp(2.75rem,7vw,6rem)] leading-none font-semibold tracking-[-0.05em] text-highlighted">{{ t('showcase.selected') }}</h1>
      </div>
      <p class="max-w-md leading-relaxed text-muted lg:pb-1">{{ t(showcases.length ? 'showcase.lead' : 'showcase.empty') }}</p>
    </header>

    <div class="grid gap-16 sm:gap-24 lg:gap-32">
      <ShowcaseProject v-for="(s, i) in featured" :key="s.id" :project="s" :number="i + 1" />
    </div>

    <details v-if="studies.length" ref="archive" class="group/archive mt-16 border-y border-default sm:mt-24 lg:mt-32">
      <summary class="flex cursor-pointer list-none items-center gap-4 py-6 text-highlighted sm:py-8 [&::-webkit-details-marker]:hidden">
        <span class="wide text-2xl font-semibold sm:text-3xl">{{ t('showcase.studies') }}</span>
        <span class="figure text-sm text-muted">{{ String(studies.length).padStart(2, '0') }}</span>
        <UIcon name="i-lucide-plus" class="ms-auto size-6 group-open/archive:rotate-45" />
      </summary>
      <ShowcaseProject v-for="s in studies" :key="s.id" :project="s" />
    </details>
  </div>
</template>
