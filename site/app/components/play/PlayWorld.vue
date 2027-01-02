<script setup lang="ts">
import type { Early, WorldShow } from '~/lib/viewer/world/show'
import type { Sketch } from '~/lib/viewer/world/format'
import { useProject } from '~/stores/project'
import { useRun } from '~/stores/run'

const { t } = useI18n()
const files = useProject()
const run = useRun()
const host = ref<HTMLElement>()
const problem = ref('')
const ready = ref(false)
const walking = ref(false)
const building = ref(0)
const making = ref(0)
const stage = ref<'near' | 'filling' | 'finish'>('near')
const part = ref(0)
let most = 0
let show: WorldShow | undefined
let early: Early | undefined
let timer: ReturnType<typeof setInterval> | undefined
let turn = 0
let built = ''

const recipe = () => JSON.stringify([files.project.files, files.project.entry, files.project.vars])

function close() {
  turn++
  clearInterval(timer)
  if (!show) early?.live.dispose()
  show?.dispose()
  show = early = undefined
  most = part.value = 0
  ready.value = false
}
function first() {
  const own = () => (run.report?.worlds as Sketch[] | undefined)?.[0]
  return new Promise<Sketch | undefined>(done => {
    if (run.report) return done(own())
    const off = watch(() => run.report, now => {
      if (!now) return
      off()
      done(own())
    })
  })
}
async function open() {
  const old = show ?? early, eye = old?.live.camera.position.clone(), look = eye && old!.live.camera.getWorldDirection(eye.clone()).multiplyScalar(50).add(eye)
  close()
  problem.value = ''
  const mine = turn, project = files.project
  built = recipe()
  const fail = (cause: unknown) => {
    if (mine !== turn) return
    close()
    problem.value = cause instanceof Error ? cause.message : String(cause)
  }
  try {
    if (!navigator.gpu) throw new Error(t('live.noGpuWhy'))
    const [{ WorldShow }, { RecipeSource }] = await Promise.all([import('~/lib/viewer/world/show'), import('~/lib/viewer/world/maker')])
    if (mine !== turn || !host.value) return
    const source = new RecipeSource({ files: toRaw(project.files), entry: project.entry, vars: { ...project.vars } })
    source.trouble = e => { problem.value = e instanceof Error ? e.message : String(e) }
    source.index().catch(() => undefined)
    const made = await WorldShow.open(host.value, source, fail, {
      budget: 700, loads: 4, sketch: first(), begun: view => {
        if (mine !== turn) return view.live.dispose()
        early = view
        ready.value = true
      },
    })
    if (mine !== turn) return made.dispose()
    show = made
    if (eye && look) made.pilot.face(eye.toArray(), look.toArray())
    ready.value = true
    timer = setInterval(() => {
      if (!show) return
      walking.value = show.pilot.walking
      building.value = show.world.left
      making.value = source.left
      stage.value = source.stage === 'finish' && building.value ? 'filling' : source.stage
      const left = building.value + making.value * 4
      most = left ? Math.max(most, left) : 0
      part.value = most ? 1 - left / most : 1
    }, 400)
  } catch (e) { fail(e) }
}
function walk() {
  const on = show ?? early
  if (!on) return
  on.pilot.walking = walking.value = !on.pilot.walking
  on.live.canvas.focus()
}
function look() {
  const on = show ?? early, view = on?.live.setting.views.start
  if (view) on!.pilot.face(view.eye, view.look)
}

watch(() => run.report, now => { if (now && recipe() !== built) void open() })
onMounted(() => void open())
onBeforeUnmount(close)
defineExpose({ look, focus: look, picture: () => show?.live.picture() })
</script>

<template>
  <section class="relative isolate h-full min-h-0 overflow-hidden bg-neutral-950 text-white" :aria-label="t('world.title')">
    <div ref="host" class="absolute inset-0" />
    <div v-if="problem || !ready" role="status" class="pointer-events-none absolute inset-x-0 bottom-12 grid place-items-center p-4 text-center">
      <p class="max-w-md rounded-lg bg-black/75 px-4 py-3 text-sm">{{ problem || t('world.loading') }}</p>
    </div>
    <template v-if="ready">
      <div class="absolute start-3 top-3 flex gap-1">
        <button type="button" class="cursor-pointer rounded-md bg-black/70 px-3 py-2 text-xs hover:bg-black" :aria-pressed="walking" @click="walk">{{ t(walking ? 'world.fly' : 'world.walk') }}</button>
        <button type="button" class="cursor-pointer rounded-md bg-black/70 px-3 py-2 text-xs hover:bg-black" @click="look">{{ t('world.start') }}</button>
      </div>
      <div class="pointer-events-none absolute start-3 bottom-3 max-w-[90%] overflow-hidden rounded-md bg-black/70 text-xs">
        <p class="px-3 py-1">{{ part === 1 ? t('world.keys') : building + making ? t('world.' + stage, { tiles: building, kinds: making }) : t('world.loading') }}</p>
        <div v-if="part < 1" class="h-0.5 bg-white transition-[width]" role="progressbar" :aria-label="t('world.loading')" :aria-valuenow="Math.round(part * 100)" aria-valuemin="0" aria-valuemax="100" :style="{ width: `${Math.round(part * 100)}%` }" />
      </div>
    </template>
  </section>
</template>
