<script setup lang="ts">
import { effectScope } from 'vue'
import { examples } from '~/lib/examples'
import { useProject } from '~/stores/project'
import { activeView, sceneStage, sceneInfo } from '~/lib/viewer/active'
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
const first = computed(() => examples.find((e) => files.project.from === 'example:' + e.id)?.first)
const night = computed(() => preset.value === 'snownight')
const dim = computed(() => first.value?.light === 'dark')
const host = ref<HTMLElement>()
const lost = ref('')
const animated = ref(false)
const playing = ref(true)
let stage: Stage | undefined
let drawn = -1
let ticket = 0
const scope = effectScope()

const known = (id: string) => !!run.sheet?.lines[id]

function pick(id: string, twice: boolean) {
  if (twice) return stage?.focus(id)
  run.selected = id
  if (id) run.gotoPart(id)
}

function disconnect() {
  if (sceneStage.value !== stage) return
  activeView.value = null
  sceneInfo.value = null
}

async function draw() {
  if (!stage) return
  const mine = ++ticket
  if (!run.glb) {
    drawn = -1
    lost.value = ''
    animated.value = false
    disconnect()
    return stage.clear()
  }
  const owner = run.owner
  stage.first = first.value
  try {
    const model = await stage.load(run.glb, drawn !== owner)
    if (!model || mine !== ticket || sceneStage.value !== stage) return
    if (run.initialDirection) {
      stage.orient(run.initialDirection)
      run.initialDirection = undefined
    }
    drawn = owner
    animated.value = stage.animated
    lost.value = ''
    if (run.selected && model.parts.has(run.selected) && stage.selected !== run.selected) stage.highlight(run.selected)
    activeView.value = stage.view()
  } catch (e) {
    if (mine === ticket) lost.value = String((e as Error)?.message ?? e)
  }
}

onMounted(async () => {
  try {
    const { Stage: Make } = await import('~/lib/viewer/stage')
    if (!host.value) return
    stage = new Make(host.value, {
      format: f.length, known, onPick: pick,
      onDisplay(info) {
        if (stage === sceneStage.value) sceneInfo.value = info
      },
    })
    sceneStage.value = stage
  } catch {
    lost.value = t('stage.noWebgl')
    return
  }
  scope.run(() => {
    const light = () => stage!.setDark(night.value || dim.value || mode.value === 'dark')
    light()
    watch(() => [prefs.saved.grid, prefs.saved.dims, prefs.saved.spin, prefs.saved.wire], ([grid, dims, spin, wire]) => stage!.set({ grid, dims, spin, wire }), { immediate: true })
    watch([night, dim, () => mode.value], light, { flush: 'post' })
    watch(() => run.glb, draw, { immediate: true })
    watch(() => run.selected, id => stage!.highlight(id))
    watch(playing, p => { stage!.playing = p })
  })
})
onBeforeUnmount(() => {
  ticket++
  clearTimeout(wait)
  scope.stop()
  disconnect()
  if (sceneStage.value === stage) sceneStage.value = null
  stage?.dispose()
})

const selected = computed(() => {
  const id = run.selected
  if (!id || !run.sheet) return null
  const size = (activeView.value && stage?.sizeOf(id)) ?? run.report?.objects.find((o) => o.id === id)?.size
  return { id, size, at: run.sheet.lines[id] }
})

const turns = ref(0)
const handle = computed(() => (turns.value, activeView.value && selected.value && stage?.operable(selected.value.id)) || null)
function operate() {
  playing.value = false
  if (selected.value) stage?.operate(selected.value.id)
  turns.value++
}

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

const gpu = 'gpu' in navigator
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
  <section :class="{ moonlit: night, dim }" class="stage-host relative h-full min-h-0 overflow-hidden bg-(--stage-low)" :aria-label="t('stage.label')">
    <div ref="host" class="absolute inset-0" />

    <div class="pointer-events-none absolute inset-x-0 top-0 flex flex-wrap items-start justify-between gap-1 p-1 sm:p-3">
      <div class="pointer-events-auto flex rounded-lg border border-default bg-default/90 p-0.5 shadow-sm" role="group" :aria-label="t('stage.views')">
        <UTooltip v-for="v in views" :key="v.id" :text="t(`stage.view.${v.id}`)">
          <UButton :icon="v.icon" :aria-label="t(`stage.view.${v.id}`)" @click="stage?.look(v.id)" />
        </UTooltip>
      </div>
      <div class="pointer-events-auto flex rounded-lg border border-default bg-default/90 p-0.5 shadow-sm" role="group" :aria-label="t('stage.display')">
        <PlayMotion v-if="animated" v-model="playing" />
        <UTooltip v-if="gpu" :text="t('live.enter')">
          <UButton icon="i-lucide-sun" :aria-label="t('live.enter')" @click="prefs.live = true" />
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
        <UButton v-if="handle" size="xs" :icon="!handle.opens ? 'i-lucide-pointer' : handle.open ? 'i-lucide-door-closed' : 'i-lucide-door-open'" :label="t(!handle.opens ? 'stage.use' : handle.open ? 'stage.shut' : 'stage.open')" @click="operate" />
        <UButton icon="i-lucide-x" size="xs" :aria-label="t('stage.deselect')" @click="run.selected = ''" />
      </div>
      <span v-else />
      <button v-if="sceneInfo && sceneInfo.scope !== 'All'" type="button" class="pointer-events-auto cursor-pointer rounded-xs bg-default/95 px-2 py-1 text-xs" @click="stage?.configure({ scope: 'All', anchor: '' })">{{ sceneInfo.scope }} · Show all</button>
      <p v-if="run.error && run.glb" class="rounded-xs bg-default px-2 py-1 text-xs text-error" role="status">{{ t('stage.old') }}</p>
      <p v-else-if="run.glb && !run.report && run.running" class="rounded-xs bg-default/90 px-2 py-1 text-xs text-toned" role="status">{{ t('stage.updating') }}</p>
      <p v-else-if="run.report" class="figure rounded-xs bg-default/90 px-2 py-1 text-xs text-toned" aria-live="polite">
        <span v-if="sceneInfo && (sceneInfo.pending || sceneInfo.demand)" class="me-3">{{ sceneInfo.visible }}/{{ sceneInfo.total }} meshes</span>
        <span v-if="late" class="me-3 text-highlighted">{{ t('stage.updating') }}<span v-if="spent > 1" class="ms-1">{{ f.seconds(spent) }}</span></span>
        <span v-if="run.rough">{{ t('stage.rough') }}</span><template v-else><span>{{ t('stage.tris', { n: f.count(run.report.tris) }, run.report.tris) }}</span><span v-if="run.ms" class="ms-3">{{ f.time(run.ms.total) }}</span></template>
      </p>
    </div>
    <div v-if="(late || !run.report && run.running) && run.glb" class="absolute inset-x-0 top-0 h-0.5 overflow-hidden"><span class="busy block h-full w-1/3 bg-(--mark)" /></div>
  </section>
</template>
