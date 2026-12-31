<script setup lang="ts">
import type MiniSearch from 'minisearch'
import type { DocHit } from 'virtual:docs/index'
import { search as sources } from 'virtual:docs/index'

const { t, locale } = useI18n()
const localePath = useLocalePath()
const open = useState('search-open', () => false)
const query = ref('')
const picked = ref(0)
const list = ref<HTMLElement>()
const engine = shallowRef<MiniSearch<DocHit>>()
const texts = new Map<string, DocHit>()

const cut = (s: string) => {
  const cjk = s.match(/[\u3040-\u30ff\u3400-\u9fff\uac00-\ud7af]/g) ?? []
  return [...s.toLowerCase().split(/[^\p{L}\p{N}_]+/u).filter(Boolean), ...cjk]
}

async function load() {
  const [{ default: Mini }, { default: docs }] = await Promise.all([import('minisearch'), sources[locale.value]!()])
  const mini = new Mini<DocHit>({ fields: ['heading', 'page', 'text'], tokenize: cut, searchOptions: { boost: { heading: 4, page: 2 }, prefix: true, fuzzy: 0.15, combineWith: 'AND' } })
  texts.clear()
  docs.forEach((d) => texts.set(d.id, d))
  mini.addAll(docs)
  engine.value = mini
}

watch(open, (v) => v && !engine.value && load())
watch(locale, () => (engine.value = undefined))
watch(query, () => (picked.value = 0))

const hits = computed(() => {
  const q = query.value.trim()
  if (!engine.value || !q) return []
  return engine.value.search(q).slice(0, 12).map((r) => {
    const d = texts.get(r.id as string)!
    const at = Math.max(0, d.text.toLowerCase().indexOf((r.terms[0] ?? '').toLowerCase()) - 40)
    return { ...d, bit: (at ? '…' : '') + d.text.slice(at, at + 140).trim(), to: localePath(`/docs/${d.slug}`) + (d.anchor ? `#${d.anchor}` : '') }
  })
})

const focus = (node: { el: unknown }) => setTimeout(() => (node.el as HTMLInputElement).focus(), 30)

function move(by: number) {
  if (!hits.value.length) return
  picked.value = (picked.value + by + hits.value.length) % hits.value.length
  nextTick(() => list.value?.querySelector('[aria-selected=true]')?.scrollIntoView({ block: 'nearest' }))
}

function go(i = picked.value) {
  const hit = hits.value[i]
  if (!hit) return
  open.value = false
  navigateTo(hit.to)
}

defineShortcuts({ meta_k: { usingInput: true, handler: () => (open.value = !open.value) } })
</script>

<template>
  <UModal v-model:open="open" :title="t('search.title')" :description="t('search.hint')" :ui="{ header: 'sr-only', body: 'p-0 sm:p-0', content: 'top-[12dvh] translate-y-0 max-w-2xl' }">
    <template #body>
      <div class="flex items-center gap-3 border-b border-default px-4">
        <UIcon name="i-lucide-search" class="size-4 text-dimmed" />
        <input v-model="query" type="search" class="h-13 w-full bg-transparent text-base text-highlighted outline-none! placeholder:text-dimmed" :placeholder="t('search.placeholder')"  :aria-label="t('search.title')" @vue:mounted="focus" @keydown.down.prevent="move(1)" @keydown.up.prevent="move(-1)" @keydown.enter.prevent="go()">
      </div>
      <ul v-if="hits.length" ref="list" role="listbox" class="scroll-thin max-h-[60dvh] overflow-y-auto py-2">
        <li v-for="(h, i) in hits" :key="h.id" role="option" :aria-selected="i === picked" class="cursor-pointer px-4 py-2.5 aria-selected:bg-elevated" @mousemove="picked = i" @click="go(i)">
          <p class="text-sm font-semibold text-highlighted">{{ h.heading || h.page }}<span v-if="h.heading" class="ms-2 font-normal text-muted">{{ h.page }}</span></p>
          <p class="mt-0.5 line-clamp-2 text-sm text-muted">{{ h.bit }}</p>
        </li>
      </ul>
      <p v-else class="px-4 py-6 text-sm text-muted">{{ query.trim() ? t('search.none', { q: query }) : t('search.hint') }}</p>
    </template>
  </UModal>
</template>
