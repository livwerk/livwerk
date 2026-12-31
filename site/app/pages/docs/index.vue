<script setup lang="ts">
import { lists } from 'virtual:docs/index'
import { study } from '~/lib/studies'

const { t, te, locale } = useI18n()
const localePath = useLocalePath()
useSeo(() => t('docs.title'), () => t('docs.description'))
const paths = computed(() => ['materials', 'parameters', 'parts-and-files'].map((slug) => ({
  slug,
  title: lists[locale.value]?.find((p) => p.slug === slug)?.title,
  cover: study(slug)?.cover,
})))
const groups = computed(() => {
  const map = new Map<string, (typeof lists)[string]>()
  for (const d of lists[locale.value] ?? []) map.set(d.section, [...(map.get(d.section) ?? []), d])
  return [...map].map(([id, docs]) => ({ id, docs, label: te(`docs.section.${id}`) || te(`docs.section.${id}`, 'en') ? t(`docs.section.${id}`) : id }))
})
</script>

<template>
  <div class="page py-12 sm:py-16">
    <h1 class="wide text-4xl font-semibold text-highlighted sm:text-5xl">{{ t('docs.title') }}</h1>
    <p class="mt-4 max-w-prose text-lg text-muted">{{ t('docs.lead') }}</p>
    <UButton class="mt-6" size="lg" variant="solid" trailing-icon="i-lucide-arrow-right" :to="localePath('/docs/first-model')">{{ t('docs.start') }}</UButton>
    <div class="mt-9 grid gap-3 sm:grid-cols-3 sm:gap-5">
      <NuxtLink v-for="p in paths" :key="p.slug" :to="localePath('/docs/' + p.slug)" class="group flex items-center gap-4 rounded-xl bg-muted pe-4 sm:block sm:bg-transparent sm:pe-0">
        <span class="block aspect-3/2 w-24 shrink-0 overflow-hidden rounded-xl sm:aspect-[2/1] sm:w-full"><img :src="p.cover" alt="" class="size-full object-cover transition-transform duration-300 group-hover:scale-105"></span>
        <span class="flex flex-1 items-center justify-between gap-2 font-semibold text-highlighted sm:mt-3 sm:text-lg">{{ p.title }}<UIcon name="i-lucide-arrow-up-right" class="shrink-0" /></span>
      </NuxtLink>
    </div>
    <p v-if="!groups.length" class="mt-10 text-muted">{{ t('docs.empty') }}</p>
    <section v-for="g in groups" :key="g.id" class="mt-12 grid gap-x-10 gap-y-3 border-t border-default pt-5 md:grid-cols-[14rem_1fr]">
      <h2 class="wide text-xl font-semibold text-highlighted">{{ g.label }}</h2>
      <ul class="grid gap-x-10 gap-y-5 lg:grid-cols-2">
        <li v-for="d in g.docs" :key="d.slug">
          <NuxtLink :to="localePath(`/docs/${d.slug}`)" class="group block">
            <span class="font-semibold text-highlighted underline decoration-transparent underline-offset-4 group-hover:decoration-current">{{ d.title }}</span>
            <span class="mt-0.5 block text-[0.9375rem] text-muted">{{ d.description }}</span>
          </NuxtLink>
        </li>
      </ul>
    </section>
  </div>
</template>
