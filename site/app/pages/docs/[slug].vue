<script setup lang="ts">
import { study } from '~/lib/studies'
import { lists, pages } from 'virtual:docs/index'

definePageMeta({ key: (route) => route.path })
const { t, locale } = useI18n()
const localePath = useLocalePath()
const slug = String(useRoute().params.slug)
const textOf = useLocaleText()
const example = study(slug)
const list = lists[locale.value] ?? []
const at = list.findIndex((d) => d.slug === slug)
const meta = list[at]
if (!meta) throw createError({ status: 404, statusText: 'Not found', fatal: true })
const page = (await pages[`${locale.value}/${slug}`]!()).default!
const [prev, next] = [list[at - 1], list[at + 1]]
useSeo(meta.title, meta.description)

const here = ref('')
let watcher: IntersectionObserver | undefined
onMounted(() => {
  const marks = page.toc.map((h) => document.getElementById(h.id)).filter((e) => !!e)
  watcher = new IntersectionObserver(() => {
    const above = marks.filter((e) => e.getBoundingClientRect().top < 140)
    here.value = (above.at(-1) ?? marks[0])?.id ?? ''
  }, { rootMargin: '-60px 0px -70% 0px', threshold: [0, 1] })
  marks.forEach((e) => watcher!.observe(e))
})
onBeforeUnmount(() => watcher?.disconnect())
</script>

<template>
  <div class="page grid gap-x-12 lg:grid-cols-[13.5rem_minmax(0,1fr)] xl:grid-cols-[13.5rem_minmax(0,1fr)_13rem]">
    <aside class="scroll-thin sticky top-(--ui-header-height) hidden max-h-[calc(100dvh-var(--ui-header-height))] self-start overflow-y-auto py-10 lg:block">
      <DocNav />
    </aside>
    <article class="min-w-0 max-w-[46rem] py-8 lg:py-10">
      <details class="mb-8 border-y border-default lg:hidden">
        <summary class="cursor-pointer py-3 text-sm font-semibold text-highlighted">{{ t('docs.menu') }}</summary>
        <DocNav class="pb-5" />
      </details>
      <p v-if="meta!.fallback" class="mb-6 bg-elevated px-4 py-3 text-sm">{{ t('docs.untranslated') }}</p>
      <NuxtLink :to="localePath('/docs')" class="eyebrow mb-4 inline-flex items-center gap-2 text-muted hover:text-highlighted"><UIcon name="i-lucide-arrow-left" />{{ t('docs.title') }}</NuxtLink>
      <h1 class="wide text-3xl font-semibold text-highlighted sm:text-4xl">{{ meta!.title }}</h1>
      <p class="mt-3 text-lg text-muted">{{ meta!.description }}</p>
      <NuxtLink v-if="example" :to="localePath({ path: '/playground', query: { example: example.id } })" class="mt-6 flex items-center gap-4 overflow-hidden rounded-xl border border-default bg-muted pe-4 hover:border-accented">
        <img :src="example.cover" alt="" class="aspect-3/2 w-1/3 max-w-40 object-cover">
        <div class="flex-1"><p class="text-sm text-muted">{{ t('docs.case') }}</p><p class="font-semibold text-highlighted">{{ textOf(example.text).title }}</p></div>
        <UIcon name="i-lucide-arrow-up-right" />
      </NuxtLink>
      <DocBody class="mt-8" :html="page.html" />
      <nav class="mt-16 grid gap-4 border-t border-default pt-6 sm:grid-cols-2" :aria-label="t('docs.title')">
        <NuxtLink v-if="prev" :to="localePath(`/docs/${prev.slug}`)" class="group">
          <span class="block text-sm text-muted">{{ t('docs.prev') }}</span>
          <span class="font-semibold text-highlighted underline decoration-transparent underline-offset-4 group-hover:decoration-current">{{ prev.title }}</span>
        </NuxtLink>
        <NuxtLink v-if="next" :to="localePath(`/docs/${next.slug}`)" class="group sm:col-start-2 sm:text-end">
          <span class="block text-sm text-muted">{{ t('docs.next') }}</span>
          <span class="font-semibold text-highlighted underline decoration-transparent underline-offset-4 group-hover:decoration-current">{{ next.title }}</span>
        </NuxtLink>
      </nav>
    </article>
    <aside v-if="page.toc.length > 1" class="scroll-thin sticky top-(--ui-header-height) hidden max-h-[calc(100dvh-var(--ui-header-height))] self-start overflow-y-auto py-10 text-sm xl:block">
      <p class="font-semibold text-highlighted">{{ t('docs.onPage') }}</p>
      <ul class="mt-2">
        <li v-for="h in page.toc" :key="h.id">
          <a :href="`#${h.id}`" class="block py-1 hover:text-highlighted" :class="[h.depth === 3 && 'ps-3', here === h.id ? 'font-semibold text-highlighted' : 'text-muted']">{{ h.text }}</a>
        </li>
      </ul>
    </aside>
  </div>
</template>
