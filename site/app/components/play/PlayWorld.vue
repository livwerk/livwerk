<script setup lang="ts">
import type { WorldShow } from '~/lib/viewer/world/show'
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
let show: WorldShow | undefined
let timer: ReturnType<typeof setInterval> | undefined
let turn = 0

function close() {
  turn++
  clearInterval(timer)
  show?.dispose()
  show = undefined
  ready.value = false
}
async function open() {
  const eye = show?.live.camera.position.clone(), look = eye && show!.live.camera.getWorldDirection(eye.clone()).multiplyScalar(50).add(eye)
  close()
  problem.value = ''
  const mine = turn, project = files.project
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
    const made = await WorldShow.open(host.value, source, fail, { budget: 700, loads: 4 })
    if (mine !== turn) return made.dispose()
    show = made
    if (eye && look) made.pilot.face(eye.toArray(), look.toArray())
    ready.value = true
    timer = setInterval(() => {
      if (!show) return
      walking.value = show.pilot.walking
      building.value = show.world.report().tiles.loading
      making.value = source.left
    }, 400)
  } catch (e) { fail(e) }
}
function walk() {
  if (!show) return
  show.pilot.walking = walking.value = !show.pilot.walking
  show.live.canvas.focus()
}
function look() {
  const view = show?.live.setting.views.start
  if (view) show!.pilot.face(view.eye, view.look)
}

watch(() => run.report, () => void open())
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
      <p class="pointer-events-none absolute start-3 bottom-3 max-w-[90%] rounded-md bg-black/70 px-3 py-1 text-xs">{{ building ? t('world.building', { n: building }) : making ? t('world.making', { n: making }) : t('world.keys') }}</p>
    </template>
  </section>
</template>
