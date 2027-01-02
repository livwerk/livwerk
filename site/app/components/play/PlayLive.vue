<script setup lang="ts">
import type { LiveStage } from '~/lib/viewer/live/viewer'
import type { Quality } from '~/lib/viewer/live/live'
import type { Tier } from '~/lib/viewer/live/tier'
import { examples } from '~/lib/examples'
import { cards, choices, describe } from '~/lib/viewer/settings'
import { useProject } from '~/stores/project'
import { usePrefs } from '~/stores/prefs'
import { type StyleSpec, styleIn, styleNames } from '~/lib/viewer/style/pack'
import { useRun } from '~/stores/run'

const emit = defineEmits<{ examples: []; leave: [] }>()
const { t } = useI18n()
const run = useRun()
const prefs = usePrefs()
const files = useProject()
const mode = useColorMode()
const host = ref<HTMLElement>()
const panel = ref<HTMLElement>()
const expanded = ref(false)
const shown = ref(false)
const animated = ref(false)
const playing = ref(true)
const tier = ref<Tier>('high')
const named = ref<string[]>([])
const side = ref('home')
const open = ref(false)
const hour = ref(13)
const walking = ref(false)
const status = ref<'check' | 'prepare' | 'drawing' | 'ready' | 'unsupported'>('check')
const preset = computed(() => examples.find(e => files.project.from === 'example:' + e.id))
const scene = computed(() => run.villa ? 'villa' : preset.value?.stage ?? '')
const dim = computed(() => preset.value?.first?.light === 'dark' && prefs.saved.light === 'auto')
const lit = computed(() => {
  const { light } = preset.value?.first ?? {}
  return (prefs.saved.light !== 'auto' || !light ? prefs.saved.light : light === 'dark' ? 'studio' : light) as typeof choices[number]
})
const card = computed(() => cards[scene.value])
const night = computed(() => scene.value === 'snownight')
const camera = computed(() => run.villa ? String(files.project.vars.shot ?? run.report?.params.find(p => p.name === 'shot')?.value ?? 'living') : side.value)
const icons: Record<string, string> = { home: 'i-lucide-box', front: 'i-lucide-square', side: 'i-lucide-panel-right', top: 'i-lucide-panel-top' }
const qualities: Quality[] = ['auto', 'high', 'medium', 'low']
let stage: LiveStage | undefined
let retired = false
let device: GPUDevice | undefined
let generation = 0
let drawn = -1
const looks = ['model', ...styleNames]
const notice = ref('')
let dressing = 0

const toggle = () => document.fullscreenElement ? document.exitFullscreen() : panel.value?.requestFullscreen()
const fullscreen = () => { expanded.value = document.fullscreenElement === panel.value }
const label = computed(() => {
  if (status.value === 'check') return t('live.check')
  if (status.value === 'drawing') return t('live.prepare')
  if (run.progress !== null) return t('live.loading', { n: Math.round(run.progress * 100) })
  return t(run.running ? 'live.building' : 'live.idle')
})

function release() {
  run.gpuReady = false
  generation++
  stage?.dispose()
  stage = undefined
  device?.destroy()
  device = undefined
}

function failed(reason: unknown) {
  if (retired || status.value === 'unsupported') return
  console.warn('Realtime view', reason)
  status.value = 'unsupported'
  if (run.villa) run.clear()
  release()
  if (!run.villa) emit('leave')
}

async function dress() {
  const live = stage?.live, mine = ++dressing
  if (!live) return
  notice.value = ''
  const { builtinStyle, makeStyle } = await import('~/lib/viewer/style')
  const spec = prefs.saved.style === 'model' ? run.glb && (styleIn(run.glb) ?? (run.report as { style?: StyleSpec } | null)?.style) : builtinStyle(prefs.saved.style)
  try {
    const made = spec ? await makeStyle(spec, live) : null
    if (mine !== dressing || stage?.live !== live) return made?.style.dispose?.()
    live.style(made?.style ?? null)
    if (made?.notes.length) notice.value = t('live.styleSimpler', { why: made.notes.join('; ') })
  } catch (e) {
    if (mine !== dressing) return
    live.style(null)
    notice.value = t('live.styleFailed', { why: e instanceof Error ? e.message : String(e) })
  }
}

async function draw(bytes: ArrayBuffer | null) {
  if (!stage || !bytes) return
  const mine = ++generation, owner = run.owner
  status.value = 'drawing'
  stage.first = preset.value?.first
  try {
    await stage.load(bytes, camera.value, drawn !== owner)
    if (mine !== generation || !stage) return
    drawn = owner
    await dress()
    animated.value = stage.animated
    named.value = run.villa ? Object.keys(stage.live.setting.views) : []
    open.value = stage.live.setting.sky.kind === 'air'
    hour.value = stage.live.hour ?? 13
    shown.value = true
    status.value = 'ready'
    if (run.selected) stage.select(run.selected)
  } catch (e) { if (mine === generation) failed(e) }
}

const splats = ref(0)
async function scan() {
  if (!stage) return
  notice.value = ''
  try {
    splats.value = await stage.open(run.cloud) ?? 0
    if (run.cloud) {
      shown.value = true
      status.value = 'ready'
    }
  } catch (e) {
    run.cloud = null
    notice.value = t('live.badSplats', { why: e instanceof Error ? e.message : String(e) })
  }
}

const turns = ref(0)
const handle = computed(() => (turns.value, shown.value && run.selected && stage?.operable(run.selected)) || null)
function operate() {
  stage?.operate(run.selected)
  turns.value++
}

function walk() {
  stage?.walk(walking.value = !walking.value)
}

let press: { x: number; y: number } | null = null
function pick(e: MouseEvent) {
  if (!stage || !press || run.cloud || Math.hypot(e.clientX - press.x, e.clientY - press.y) > 5) return
  press = null
  const id = stage.pick(e.clientX, e.clientY)
  run.selected = id
  if (walking.value && stage.operable(id)) return operate()
  if (id) run.gotoPart(id)
}

function look(view: string) {
  const byKey: Record<string, string> = { home: 'living', front: 'hearth', side: 'parlour', top: 'terrace' }
  const name = run.villa ? byKey[view] ?? view : view
  if (run.villa) files.setVar('shot', name)
  else side.value = name
  stage?.look(name)
}

watch(camera, name => stage?.look(name))
watch(() => run.selected, id => stage?.select(id))
watch(() => run.glb, draw)
watch(() => run.cloud, scan)
watch(playing, on => { if (stage) stage.playing = on })
watch(() => prefs.saved.style, dress)
watch(() => prefs.saved.quality, q => { if (stage) stage.quality = q as Quality })
watch(() => [lit.value, dim.value, prefs.saved.cinema, mode.value, scene.value], () => { stage?.refresh(); void dress() }, { flush: 'post' })

onMounted(async () => {
  try {
    document.addEventListener('fullscreenchange', fullscreen)
    if (!navigator.gpu) return failed('WebGPU not available')
    const [{ LiveStage: Make }, { connect }] = await Promise.all([import('~/lib/viewer/live/viewer'), import('~/lib/viewer/live/device')])
    if (retired) return
    device = await connect(run.villa)
    if (retired || !host.value) return device.destroy()
    const box = host.value
    stage = new Make(box, device, (bounds, weather) => describe(scene.value, lit.value, bounds, box, mode.value === 'dark' || night.value || dim.value, prefs.saved.cinema, weather), failed)
    stage.live.onTier = now => { tier.value = now }
    await stage.init()
    if (retired || !stage) return
    stage.quality = prefs.saved.quality as Quality
    status.value = 'prepare'
    run.gpuReady = true
    if (run.cloud) await scan()
    if (run.glb) await draw(run.glb)
    else if (run.villa) await run.start()
  } catch (e) { failed(e) }
})
onBeforeUnmount(() => {
  document.removeEventListener('fullscreenchange', fullscreen)
  retired = true
  release()
})
defineExpose({ look, focus: () => stage?.focus(run.selected), picture: () => stage?.picture() })
</script>

<template>
  <section ref="panel" :class="{ moonlit: night, dim }" class="stage-host relative isolate h-full min-h-0 overflow-hidden bg-neutral-950 text-white" :aria-label="(card?.title ?? t('stage.label')) + ' · WebGPU'">
    <div ref="host" class="absolute inset-0" @pointerdown="press = { x: $event.clientX, y: $event.clientY }" @click="pick" />
    <div v-if="status !== 'ready' && (status !== 'drawing' || !shown)" class="absolute inset-0 grid place-items-center bg-black/65 p-4">
      <img v-if="card?.poster" :src="card.poster" alt="" class="absolute inset-0 -z-10 size-full object-cover">
      <div v-if="status === 'unsupported' || run.error" class="max-w-sm rounded-xl bg-neutral-950/85 p-6">
        <h2 class="text-xl font-semibold">{{ t(run.error ? 'live.noBuild' : 'live.noGpu') }}</h2>
        <p class="mt-3 text-sm text-white/85">{{ run.error ? run.error.message : t('live.noGpuWhy') }}</p>
        <button class="mt-5 cursor-pointer rounded-lg bg-(--mark) px-4 py-2 text-sm font-semibold text-black" @click="emit('examples')">{{ t('live.others') }} →</button>
      </div>
      <div v-else role="status" class="text-center">
        <p class="eyebrow">{{ card?.title ?? t('live.title') }} · WebGPU</p>
        <p class="mt-3 text-lg font-semibold">{{ label }}</p>
        <progress v-if="run.progress !== null" class="mt-3 h-1 w-56 accent-(--mark)" :value="run.progress" max="1" />
        <p v-if="card?.note" class="mt-2 text-sm text-white/80">{{ card.note }}</p>
        <button class="mt-4 cursor-pointer text-sm underline" @click="emit('examples')">{{ t('live.others') }}</button>
      </div>
    </div>
    <template v-else>
      <div class="pointer-events-none absolute inset-x-2 top-3 flex flex-wrap items-start justify-center gap-1 *:pointer-events-auto">
        <template v-if="named.length">
          <button v-for="v in named" :key="v" class="cursor-pointer rounded-lg px-2.5 py-2 text-xs font-semibold capitalize" :class="camera === v ? 'bg-(--mark) text-black' : 'bg-black/70 hover:bg-black'" :aria-pressed="camera === v" @click="look(v)">{{ v }}</button>
        </template>
        <template v-else>
          <button v-for="(icon, v) in icons" :key="v" class="grid cursor-pointer place-items-center rounded-lg bg-black/70 p-2 hover:bg-black" :title="t('stage.view.' + v)" :aria-label="t('stage.view.' + v)" @click="look(v)"><UIcon :name="icon" class="size-4" /></button>
        </template>
        <PlayMotion v-if="animated" v-model="playing" class="rounded-lg bg-black/70" />
        <button class="grid cursor-pointer place-items-center rounded-lg p-2" :class="prefs.saved.cinema ? 'bg-(--mark) text-black' : 'bg-black/70 hover:bg-black'" :title="t('live.cinema')" :aria-label="t('live.cinema')" :aria-pressed="prefs.saved.cinema" @click="prefs.saved.cinema = !prefs.saved.cinema"><UIcon name="i-lucide-aperture" class="size-4" /></button>
        <select v-model="prefs.saved.light" :aria-label="t('live.light')" :title="t('live.light')" class="cursor-pointer rounded-lg bg-black/70 px-2 py-2 text-xs">
          <option v-for="c in choices" :key="c" :value="c" class="bg-neutral-900">{{ t('live.lights.' + c) }}</option>
        </select>
        <select v-model="prefs.saved.style" :aria-label="t('live.style')" :title="t('live.style')" class="cursor-pointer rounded-lg bg-black/70 px-2 py-2 text-xs">
          <option v-for="s in looks" :key="s" :value="s" class="bg-neutral-900">{{ t('live.styles.' + s) }}</option>
        </select>
        <label v-if="open" class="flex items-center gap-1.5 rounded-lg bg-black/70 px-2 py-2 text-xs" :title="t('live.hour')"><UIcon name="i-lucide-clock" class="size-4" /><input v-model.number="hour" type="range" min="0" max="24" step="0.1" :aria-label="t('live.hour')" class="h-1 w-20 cursor-pointer accent-(--mark)" @input="stage?.at(hour)"></label>
        <select v-model="prefs.saved.quality" :aria-label="t('live.quality')" :title="t('live.quality')" class="cursor-pointer rounded-lg bg-black/70 px-2 py-2 text-xs">
          <option v-for="q in qualities" :key="q" :value="q" class="bg-neutral-900">{{ t('live.tiers.' + q) }}{{ q === 'auto' && prefs.saved.quality === 'auto' ? ' · ' + t('live.tiers.' + tier) : '' }}</option>
        </select>
      </div>
      <p v-if="notice" role="status" class="absolute inset-x-3 bottom-12 mx-auto w-fit max-w-lg rounded-md bg-black/80 px-3 py-2 text-xs">{{ notice }}</p>
      <div class="absolute start-3 bottom-3 flex gap-1">
        <button v-if="run.cloud" type="button" class="cursor-pointer rounded-md bg-(--mark) px-3 py-1 text-xs font-semibold text-black" @click="run.cloud = null">{{ t('live.model') }}</button>
        <button v-if="!run.villa" type="button" class="cursor-pointer rounded-md bg-black/70 px-3 py-1 text-xs hover:bg-black" @click="emit('leave')">{{ t('live.leave') }}</button>
        <button v-if="open" type="button" class="cursor-pointer rounded-md px-3 py-1 text-xs" :class="walking ? 'bg-(--mark) text-black' : 'bg-black/70 hover:bg-black'" :aria-pressed="walking" @click="walk">{{ t(walking ? 'live.orbit' : 'live.walk') }}</button>
        <button v-if="handle" type="button" class="cursor-pointer rounded-md bg-(--mark) px-3 py-1 text-xs font-semibold text-black" @click="operate">{{ t(!handle.opens ? 'stage.use' : handle.open ? 'stage.shut' : 'stage.open') }}</button>
        <button v-if="!run.error" type="button" class="cursor-pointer rounded-md bg-black/70 px-3 py-1 text-xs hover:bg-black" @click="toggle">{{ t(expanded ? 'live.shrink' : 'live.expand') }}</button>
      </div>
      <p v-if="walking" class="pointer-events-none absolute start-3 bottom-12 rounded-md bg-black/70 px-3 py-1 text-xs">{{ t('live.steps') }}</p>
      <p class="figure pointer-events-none absolute end-3 bottom-3 rounded-md bg-black/70 px-3 py-1 text-xs" role="status">WebGPU · {{ run.cloud ? t('live.splats', { n: splats.toLocaleString() }) : run.error ? t('live.last') : run.running ? label : t('stage.tris', { n: run.report?.tris.toLocaleString() ?? 0 }, run.report?.tris ?? 0) }}</p>
    </template>
  </section>
</template>
