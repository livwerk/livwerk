<script setup lang="ts">
import { directory, type Part } from '~/lib/parts/directory'

const { t } = useI18n()
const route = useRoute()
const localePath = useLocalePath()
const parts = shallowRef<Part[]>()
const problem = ref('')
const query = ref(''), origin = ref<'all' | 'official' | 'community'>('all')
const name = computed(() => typeof route.query.name === 'string' ? route.query.name : '')
const part = computed(() => parts.value?.find((p) => p.spec === name.value))
useSeo(() => part.value?.title ?? t('parts.title'), () => t('parts.description'))

const found = computed(() => {
  const words = query.value.toLowerCase().split(/\s+/).filter(Boolean)
  return (parts.value ?? []).filter((p) => {
    if (origin.value !== 'all' && p.listing.official !== (origin.value === 'official')) return false
    const text = [p.spec, p.title, p.card.provide, ...Object.keys(p.card.params ?? {}), ...Object.values(p.card.slots ?? {}).map((s) => s.type)].join(' ').toLowerCase()
    return words.every((w) => text.includes(w))
  })
})
async function open() {
  problem.value = ''
  try {
    parts.value = await directory()
  } catch (e) { problem.value = e instanceof Error ? e.message : String(e) }
}
onMounted(open)
</script>

<template>
  <div class="page py-12 sm:py-20">
    <template v-if="!name">
      <header class="mb-9 grid items-end gap-5 sm:mb-12 lg:grid-cols-[2fr_1fr] lg:gap-16">
        <h1 class="text-[clamp(2.75rem,7vw,6rem)] leading-none font-semibold tracking-[-0.05em] text-highlighted">{{ t('parts.title') }}</h1>
        <p class="max-w-md leading-relaxed text-muted lg:pb-1">{{ t('parts.lead') }}</p>
      </header>
      <div class="mb-8 flex flex-wrap items-center gap-3">
        <input v-model="query" type="search" :placeholder="t('parts.search')" :aria-label="t('parts.search')" class="min-w-0 flex-1 basis-64 rounded-lg border border-accented bg-default px-3 py-2">
        <div role="group" :aria-label="t('parts.filter')" class="flex gap-1">
          <UButton v-for="o in (['all', 'official', 'community'] as const)" :key="o" size="md" :variant="origin === o ? 'solid' : 'ghost'" :aria-pressed="origin === o" @click="origin = o">{{ t('parts.origin.' + o) }}</UButton>
        </div>
        <NuxtLink :to="localePath('/parts') + '#submit'" class="text-sm font-semibold hover:underline">{{ t('parts.submit.link') }}</NuxtLink>
      </div>
    </template>
    <div v-if="problem" role="alert" class="rounded-xl bg-muted p-6">
      <p class="font-semibold text-highlighted">{{ t('parts.failed') }}</p>
      <p class="mt-1 text-sm break-words text-muted">{{ problem }}</p>
      <UButton class="mt-4" variant="outline" @click="open">{{ t('parts.retry') }}</UButton>
    </div>
    <p v-else-if="!parts" role="status" class="text-muted">{{ t('parts.loading') }}</p>
    <PartsPartDetail v-else-if="part" :part="part" :parts="parts" />
    <div v-else-if="name">
      <h1 class="wide text-3xl font-semibold text-highlighted">{{ t('parts.missing', { name }) }}</h1>
      <NuxtLink :to="localePath('/parts')" class="mt-4 inline-block font-medium underline underline-offset-4">{{ t('parts.all') }}</NuxtLink>
    </div>
    <template v-else>
      <div v-if="found.length" class="grid grid-cols-2 gap-x-4 gap-y-8 sm:grid-cols-3 sm:gap-x-6 lg:grid-cols-4">
        <PartsPartTile v-for="(p, i) in found" :key="p.spec" :part="p" :eager="i < 4" />
      </div>
      <p v-else class="text-muted">{{ t(origin === 'community' && !query ? 'parts.first' : 'parts.none') }}</p>
    </template>
    <PartsPartSubmit v-if="!name" :parts="parts ?? []" />
  </div>
</template>
