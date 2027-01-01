<script setup lang="ts">
import type { Villa } from '~/lib/viewer/villa'
import { useProject } from '~/stores/project'
import { useRun } from '~/stores/run'

const emit = defineEmits<{ examples: [] }>()
const run = useRun()
const files = useProject()
const host = ref<HTMLElement>()
const panel = ref<HTMLElement>()
const expanded = ref(false)
const toggle = () => document.fullscreenElement ? document.exitFullscreen() : panel.value?.requestFullscreen()
const fullscreen = () => { expanded.value = document.fullscreenElement === panel.value }
const camera = computed(() => String(files.project.vars.shot ?? run.report?.params.find(p => p.name === 'shot')?.value ?? 'living'))
const views = ['living', 'hearth', 'parlour', 'table', 'terrace']
const status = ref<'check' | 'prepare' | 'drawing' | 'ready' | 'unsupported'>('check')
let stage: Villa | undefined
let retired = false
let device: GPUDevice | undefined
let generation = 0
const shown = ref(false)
const label = computed(() => {
  if (status.value === 'check') return 'Checking WebGPU…'
  if (status.value === 'drawing') return 'Preparing materials and lighting…'
  if (run.progress !== null) return 'Loading full scene · ' + Math.round(run.progress * 100) + '%'
  if (run.running) return 'Building villa…'
  return 'Ready to run'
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
  console.warn('Villa WebGPU', reason)
  status.value = 'unsupported'
  if (run.villa) run.clear()
  release()
}

async function draw(bytes: ArrayBuffer | null) {
  if (!stage || !bytes) return
  const mine = ++generation
  status.value = 'drawing'
  try {
    await stage.load(bytes, camera.value)
    if (mine === generation) {
      shown.value = true
      status.value = 'ready'
    }
  } catch (e) { if (mine === generation) failed(e) }
}

let press: { x: number; y: number } | null = null
function pick(e: MouseEvent) {
  if (!stage || !press || Math.hypot(e.clientX - press.x, e.clientY - press.y) > 5) return
  press = null
  const id = stage.pick(e.clientX, e.clientY)
  run.selected = id
  if (id) run.gotoPart(id)
}

function look(view: string) {
  const byKey: Record<string, string> = {home:'living',front:'hearth',side:'parlour',top:'terrace'}
  const shot = byKey[view] ?? view
  files.setVar('shot', shot)
  stage?.look(shot)
}
watch(camera, name => stage?.look(name))
watch(() => run.selected, id => stage?.select(id))
watch(() => run.glb, draw)

onMounted(async () => {
  try {
    document.addEventListener('fullscreenchange', fullscreen)
    if (!navigator.gpu) return failed('WebGPU not available')
    const { Villa: Make, connectGPU } = await import('~/lib/viewer/villa')
    if (retired) return
    device = await connectGPU()
    if (retired || !host.value) return device.destroy()
    stage = new Make(host.value, device, failed)
    await stage.init()
    if (retired || !stage) return
    status.value = 'prepare'
    run.gpuReady = true
    if (run.glb) await draw(run.glb)
    else await run.start()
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
  <section ref="panel" class="stage-host relative isolate h-full min-h-0 overflow-hidden bg-neutral-950 text-white" aria-label="Xianchi Villa · WebGPU">
    <div ref="host" class="absolute inset-0" @pointerdown="press = { x: $event.clientX, y: $event.clientY }" @click="pick" />
    <div v-if="status !== 'ready' && (status !== 'drawing' || !shown)" class="absolute inset-0 grid place-items-center bg-black/65 p-4">
      <img src="/showcase/villa/living-small.webp" alt="" class="absolute inset-0 -z-10 size-full object-cover">
      <div v-if="status === 'unsupported' || run.error" class="max-w-sm rounded-xl bg-neutral-950/85 p-6">
        <h2 class="text-xl font-semibold">{{ run.error ? 'Could not build this scene' : 'Full-detail WebGPU preview unavailable' }}</h2>
        <p class="mt-3 text-sm text-white/85">{{ run.error ? run.error.message : 'Use a high-performance computer with hardware WebGPU and enough graphics memory. You can still edit the code or explore a lighter example here.' }}</p>
        <button class="mt-5 cursor-pointer rounded-lg bg-(--mark) px-4 py-2 text-sm font-semibold text-black" @click="emit('examples')">Explore other examples →</button>
      </div>
      <div v-else role="status" class="text-center">
        <p class="eyebrow">Xianchi Villa · WebGPU</p>
        <p class="mt-3 text-lg font-semibold">{{ label }}</p>
        <progress v-if="run.progress !== null" class="mt-3 h-1 w-56 accent-(--mark)" :value="run.progress" max="1" />
        <p class="mt-2 text-sm text-white/80">Full detail · 144 MB download on first visit</p>
        <button class="mt-4 cursor-pointer text-sm underline" @click="emit('examples')">Explore other examples</button>
      </div>
    </div>
    <template v-else>
      <div class="absolute inset-x-2 top-3 flex flex-wrap justify-center gap-1">
        <button v-for="v in views" :key="v" class="cursor-pointer rounded-lg px-2.5 py-2 text-xs font-semibold capitalize" :class="camera === v ? 'bg-(--mark) text-black' : 'bg-black/70 hover:bg-black'" :aria-pressed="camera === v" @click="look(v)">{{ v }}</button>
      </div>
      <button v-if="!run.error" type="button" class="absolute start-3 bottom-3 cursor-pointer rounded-md bg-black/70 px-3 py-1 text-xs text-white hover:bg-black" @click="toggle">{{ expanded ? 'Exit fullscreen' : 'Fullscreen' }}</button>
      <p class="figure pointer-events-none absolute end-3 bottom-3 rounded-md bg-black/70 px-3 py-1 text-xs" role="status">WebGPU · {{ run.error ? 'Last good build' : run.running ? label : run.report?.tris.toLocaleString() + ' triangles' }}</p>
    </template>
  </section>
</template>
