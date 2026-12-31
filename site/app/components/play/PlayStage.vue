<script setup lang="ts">
import { examples } from '~/lib/examples'
import { useProject } from '~/stores/project'
import type { Stage, View } from '~/lib/viewer/stage'
import { usePrefs } from '~/stores/prefs'
import { useRun } from '~/stores/run'

const { t } = useI18n()
const f = useFormat()
const run = useRun()
const prefs = usePrefs()
const mode = useColorMode()
const files = useProject()
const preset = computed(() => examples.find((e) => files.project.from === 'example:' + e.id)?.stage)
const night = computed(() => preset.value === 'snownight')
const host = ref<HTMLElement>()
const lost = ref('')
const animated = ref(false)
const playing = ref(true)
let stage: Stage | undefined
let drawn = -1

const known = (id: string) => !!run.report?.lines[id]

function pick(id: string, twice: boolean) {
  if (twice) return stage?.focus(id)
  run.selected = id
  if (id) run.gotoPart(id)
}

async function draw() {
  if (!stage) return
  if (!run.glb) return stage.clear()
  const fresh = drawn !== run.owner
  drawn = run.owner
  try {
    await stage.load(run.glb.slice(0), fresh)
    animated.value = stage.animated
    lost.value = ''
  } catch (e) {
    lost.value = String((e as Error)?.message ?? e)
  }
}

onMounted(async () => {
  try {
    const { Stage: Make } = await import('~/lib/viewer/stage')
    if (!host.value) return
    stage = new Make(host.value, { format: f.length, known, onPick: pick })
  } catch {
    lost.value = t('stage.noWebgl')
    return
  }
  const light = () => stage!.setDark(night.value || mode.value === 'dark')
  light()
  watch(() => [prefs.saved.grid, prefs.saved.dims, prefs.saved.spin, prefs.saved.wire], ([grid, dims, spin, wire]) => stage!.set({ grid, dims, spin, wire }), { immediate: true })
  watch([night, () => mode.value], light, { flush: 'post' })
  watch(() => run.glb, draw, { immediate: true })
  watch(() => run.selected, (id) => stage!.highlight(id))
  watch(playing, (p) => {
    stage!.playing = p
  })
})
onBeforeUnmount(() => stage?.dispose())

const selected = computed(() => {
  const id = run.selected
  if (!id || !run.report) return null
  const size = stage?.sizeOf(id) ?? run.report.objects.find((o) => o.id === id)?.size
  return { id, size, at: run.report.lines[id] }
})

const views: { id: View; icon: string }[] = [
  { id: 'home', icon: 'i-lucide-box' },
  { id: 'front', icon: 'i-lucide-square' },
  { id: 'side', icon: 'i-lucide-panel-right' },
  { id: 'top', icon: 'i-lucide-panel-top' },
]
const flags = computed(() => [
  { id: 'dims' as const, icon: 'i-lucide-ruler' },
  { id: 'grid' as const, icon: 'i-lucide-grid-3x3' },
  { id: 'wire' as const, icon: 'i-lucide-triangle' },
  { id: 'spin' as const, icon: 'i-lucide-rotate-3d' },
])

const late = ref(false)
const spent = useElapsed()
let wait: ReturnType<typeof setTimeout> | undefined
watch(() => run.running, (on) => {
  clearTimeout(wait)
  late.value = false
  if (on) wait = setTimeout(() => (late.value = true), 350)
})

defineExpose({
  look: (v: View) => stage?.look(v),
  focus: () => stage?.focus(run.selected),
  picture: () => stage?.picture(),
})
</script>

<template>
  <section :class="{ moonlit: night }" class="stage-host relative h-full min-h-0 overflow-hidden bg-(--stage-low)" :aria-label="t('stage.label')">
    <div ref="host" class="absolute inset-0" />

    <div class="pointer-events-none absolute inset-x-0 top-0 flex flex-wrap items-start justify-between gap-1 p-1 sm:p-3">
      <div class="pointer-events-auto flex rounded-lg border border-default bg-default/90 p-0.5 shadow-sm" role="group" :aria-label="t('stage.views')">
        <UTooltip v-for="v in views" :key="v.id" :text="t(`stage.view.${v.id}`)">
          <UButton :icon="v.icon" :aria-label="t(`stage.view.${v.id}`)" @click="stage?.look(v.id)" />
        </UTooltip>
      </div>
      <div class="pointer-events-auto flex rounded-lg border border-default bg-default/90 p-0.5 shadow-sm" role="group" :aria-label="t('stage.display')">
        <UTooltip v-if="animated" :text="t(playing ? 'stage.pause' : 'stage.play')">
          <UButton :icon="playing ? 'i-lucide-pause' : 'i-lucide-play'" :aria-label="t(playing ? 'stage.pause' : 'stage.play')" @click="playing = !playing" />
        </UTooltip>
        <UTooltip v-for="x in flags" :key="x.id" :text="t(`stage.show.${x.id}`)">
          <UButton :icon="x.icon" :aria-label="t(`stage.show.${x.id}`)" :aria-pressed="prefs.saved[x.id]" :class="prefs.saved[x.id] ? 'bg-inverted text-inverted hover:bg-inverted' : ''" @click="prefs.saved[x.id] = !prefs.saved[x.id]" />
        </UTooltip>
      </div>
    </div>

    <PlayBoot v-if="!run.glb && !lost" class="absolute inset-0" />
    <p v-if="lost" class="absolute inset-x-4 top-14 mx-auto w-fit max-w-md bg-default p-3 text-sm text-error">{{ lost }}</p>

    <div class="pointer-events-none absolute inset-x-0 bottom-0 flex flex-wrap items-end justify-between gap-2 p-2">
      <div v-if="selected" class="pointer-events-auto flex max-w-full items-center gap-2 rounded-xs bg-default/95 py-1 ps-2.5 pe-1 text-[0.8125rem]">
        <span class="marked figure truncate px-1 font-semibold">{{ selected.id }}</span>
        <span v-if="selected.size" class="whitespace-nowrap text-muted">{{ f.size(selected.size) }}</span>
        <button v-if="selected.at" type="button" class="figure cursor-pointer truncate text-toned underline decoration-accented underline-offset-3 hover:text-highlighted" @click="run.gotoPart(selected.id, true)">{{ selected.at.file }}:{{ selected.at.line }}</button>
        <UButton icon="i-lucide-x" size="xs" :aria-label="t('stage.deselect')" @click="run.selected = ''" />
      </div>
      <span v-else />
      <p v-if="run.error && run.glb" class="rounded-xs bg-default px-2 py-1 text-xs text-error" role="status">{{ t('stage.old') }}</p>
      <p v-else-if="run.report" class="figure rounded-xs bg-default/90 px-2 py-1 text-xs text-toned" aria-live="polite">
        <span v-if="late" class="me-3 text-highlighted">{{ t('stage.updating') }}<span v-if="spent > 1" class="ms-1">{{ f.seconds(spent) }}</span></span>
        <span v-if="run.rough">{{ t('stage.rough') }}</span><template v-else><span>{{ t('stage.tris', { n: f.count(run.report.tris) }, run.report.tris) }}</span><span v-if="run.ms" class="ms-3">{{ f.time(run.ms.total) }}</span></template>
      </p>
    </div>
    <div v-if="late && run.glb" class="absolute inset-x-0 top-0 h-0.5 overflow-hidden"><span class="busy block h-full w-1/3 bg-(--mark)" /></div>
  </section>
</template>
