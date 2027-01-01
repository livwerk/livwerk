<script setup lang="ts">
import { address, matches, type Param, type Part } from '~/lib/parts/directory'
import { usage } from '~/lib/parts/project'

const props = defineProps<{ part: Part; parts: Part[] }>()
const { t, n } = useI18n()
const localePath = useLocalePath()
const choice = shallowRef<{ slot: string; part: Part }>()
watch(() => props.part, () => { choice.value = undefined })
const source = computed(() => address(props.part.listing.registry))
const link = computed(() => {
  const { repo, commit } = source.value
  return props.part.listing.official
    ? 'https://github.com/' + repo + '/tree/main/packages/' + props.part.card.package.name.split('/')[1]
    : 'https://github.com/' + repo + '/tree/' + commit
})
const slots = computed(() => Object.entries(props.part.card.slots ?? {}).map(([name, slot]) => ({
  name, slot, options: props.parts.filter((p) => p.spec !== props.part.spec && matches(p.card, slot)),
})))
const hosts = computed(() => props.parts.filter((p) => p.spec !== props.part.spec && Object.values(p.card.slots ?? {}).some((s) => matches(props.part.card, s))))
const params = computed(() => Object.entries(props.part.card.params ?? {}))
const requires = computed(() => Object.keys(props.part.listing.requires))
const install = computed(() => 'npx livwerk add ' + [...new Set([props.part.spec, ...(choice.value ? [choice.value.part.spec] : [])])].join(' '))
const script = computed(() => {
  const { imports, derived } = usage(props.part, choice.value)
  return [...imports, '', derived + '()'].join('\n')
})
const play = computed(() => localePath({ path: '/playground', query: { part: props.part.spec, ...(choice.value ? { slot: choice.value.slot, with: choice.value.part.spec } : {}) } }))
function range(p: Param) {
  if (p.of) return p.of.join(' · ')
  if (p.min === undefined && p.max === undefined) return ''
  return [p.min, p.max].map((v) => v ?? '…').join(' – ')
}
function pick(slot: string, part: Part) {
  choice.value = choice.value?.slot === slot && choice.value.part === part ? undefined : { slot, part }
}
</script>

<template>
  <article>
    <NuxtLink :to="localePath('/parts')" class="inline-flex items-center gap-2 text-sm font-medium text-muted hover:text-highlighted"><UIcon name="i-lucide-arrow-left" />{{ t('parts.all') }}</NuxtLink>
    <div class="mt-6 grid gap-8 lg:grid-cols-2 lg:gap-14">
      <div class="self-start overflow-hidden rounded-xl"><PartsPartImage :key="part.spec" :part="part" eager /></div>
      <div class="min-w-0">
        <p class="flex flex-wrap items-center gap-x-3 gap-y-1 text-sm text-muted">
          <span v-if="part.listing.official" class="marked px-1.5 font-medium">{{ t('parts.official') }}</span>
          <span v-else>{{ t('parts.by', { name: source.owner }) }}</span>
          <span class="figure">{{ part.card.package.version }}</span><span>{{ part.card.package.declaredLicense }}</span>
        </p>
        <h1 class="wide mt-3 text-4xl font-semibold text-highlighted sm:text-5xl">{{ part.title }}</h1>
        <p class="figure mt-3 text-sm break-all text-muted">{{ part.spec }}</p>
        <p v-if="part.card.note" class="mt-4 max-w-prose text-toned">{{ part.card.note }}</p>
        <p class="mt-4 text-toned">{{ part.view.size.map((v) => v.toFixed(2)).join(' × ') }} m, {{ t('parts.triangles', { n: n(part.view.tris) }) }}</p>
        <div class="mt-7 grid gap-2">
          <PartsPartCode :code="install" :label="t('parts.install')" />
          <PartsPartCode :code="script" :label="t('parts.use')" />
        </div>
        <p v-if="!part.listing.official" class="mt-4 border-s-2 border-(--mark) ps-3 text-sm text-toned">{{ t('parts.community') }}</p>
        <div class="mt-6 flex flex-wrap items-center gap-6">
          <UButton :to="play" size="lg" variant="solid" trailing-icon="i-lucide-arrow-up-right">{{ t('docs.run') }}</UButton>
          <a :href="link" class="font-medium hover:underline">{{ t('parts.source') }}</a>
        </div>
        <p v-if="requires.length" class="mt-6 text-sm text-muted">{{ t('parts.requires') }}
          <template v-for="(name, i) in requires" :key="name">{{ i ? ', ' : '' }}<NuxtLink :to="localePath({ path: '/parts', query: { name } })" class="figure underline underline-offset-2">{{ name }}</NuxtLink></template>
        </p>
      </div>
    </div>

    <section v-for="s in slots" :key="s.name" class="mt-16 border-t border-default pt-6">
      <h2 class="wide text-2xl font-semibold text-highlighted">{{ t('parts.swap', { slot: s.name }) }}</h2>
      <p class="mt-1 text-muted">{{ s.slot.note }} <span class="figure text-sm">{{ s.slot.type }}</span></p>
      <div v-if="s.options.length" class="mt-5 grid grid-cols-2 gap-4 sm:grid-cols-4 lg:grid-cols-6">
        <button v-for="option in s.options" :key="option.spec" type="button" class="min-w-0 cursor-pointer text-start" :aria-pressed="choice?.part === option && choice.slot === s.name" @click="pick(s.name, option)">
          <span class="block overflow-hidden rounded-xl border-2" :class="choice?.part === option && choice.slot === s.name ? 'border-inverted' : 'border-transparent'"><PartsPartImage :part="option" /></span>
          <span class="mt-2 block truncate text-sm font-semibold text-highlighted">{{ option.title }}</span>
          <span class="figure block truncate text-xs text-muted">{{ option.spec }}</span>
        </button>
      </div>
      <p v-else class="mt-4 text-sm text-muted">{{ t('parts.noFit', { type: s.slot.type }) }}</p>
      <p v-if="choice?.slot === s.name" role="status" class="mt-4 text-sm text-toned">{{ t('parts.chosen', { name: choice.part.title }) }} <NuxtLink :to="play" class="font-semibold text-highlighted underline underline-offset-2">{{ t('docs.run') }}</NuxtLink></p>
    </section>

    <section v-if="hosts.length" class="mt-16 border-t border-default pt-6">
      <h2 class="wide text-2xl font-semibold text-highlighted">{{ t('parts.hosts') }}</h2>
      <div class="mt-5 grid grid-cols-2 gap-4 sm:grid-cols-4 lg:grid-cols-6"><PartsPartTile v-for="host in hosts" :key="host.spec" :part="host" /></div>
    </section>

    <section v-if="params.length" class="mt-16 border-t border-default pt-6">
      <h2 class="wide text-2xl font-semibold text-highlighted">{{ t('parts.params') }}</h2>
      <div class="scroll-thin mt-4 overflow-x-auto">
        <table class="w-full min-w-xl text-start text-sm">
          <thead class="text-muted"><tr><th v-for="h in ['name', 'default', 'range', 'about']" :key="h" class="py-2 pe-6 text-start font-medium">{{ t('parts.column.' + h) }}</th></tr></thead>
          <tbody>
            <tr v-for="[name, p] in params" :key="name" class="border-t border-muted">
              <td class="figure py-2.5 pe-6 font-semibold text-highlighted">{{ name }}</td>
              <td class="figure py-2.5 pe-6 whitespace-nowrap"><span v-if="p.type === 'color'" class="me-2 inline-block size-3.5 rounded-full border border-accented align-[-0.15em]" :style="{ background: String(p.value ?? p.default) }" />{{ p.value ?? p.default }} {{ p.unit }}</td>
              <td class="figure py-2.5 pe-6 whitespace-nowrap text-muted">{{ range(p) }}</td>
              <td class="py-2.5 text-toned">{{ p.note }}</td>
            </tr>
          </tbody>
        </table>
      </div>
    </section>
  </article>
</template>
