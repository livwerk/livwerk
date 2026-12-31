<script setup lang="ts">
import { lists } from 'virtual:docs/index'

const { t, te, locale } = useI18n()
const localePath = useLocalePath()
const groups = computed(() => {
  const map = new Map<string, (typeof lists)[string]>()
  for (const d of lists[locale.value] ?? []) map.set(d.section, [...(map.get(d.section) ?? []), d])
  return [...map].map(([id, docs]) => ({ id, docs, label: te(`docs.section.${id}`) || te(`docs.section.${id}`, 'en') ? t(`docs.section.${id}`) : id }))
})
</script>

<template>
  <nav :aria-label="t('docs.title')" class="space-y-6 text-[0.9375rem]">
    <section v-for="g in groups" :key="g.id">
      <h2 class="eyebrow text-highlighted">{{ g.label }}</h2>
      <ul class="mt-1.5">
        <li v-for="d in g.docs" :key="d.slug">
          <NuxtLink :to="localePath(`/docs/${d.slug}`)" class="-ms-2 block rounded-md px-2 py-1.5 text-muted hover:bg-muted hover:text-highlighted" active-class="bg-elevated font-semibold text-highlighted!">{{ d.title }}</NuxtLink>
        </li>
      </ul>
    </section>
  </nav>
</template>
