<script setup lang="ts">
import { useProject } from '~/stores/project'
import { useRun } from '~/stores/run'
import { initial } from '~/lib/params'
import { maxBytes, type Input, type Result } from '~/lib/reverse/mesh'
import type { ForgeParam, ForgeReport, ForgeRuntime, ForgeVar } from '~/forge/types'
import ReverseCompare from './ReverseCompare.vue'

const files = useProject(), run = useRun(), door = useDoor()
const picker = ref<HTMLInputElement>()
const selected = shallowRef<File>()
const scale = ref(1), up = ref<Input['up']>('Y'), exact = ref(false), link = ref(true)
const result = shallowRef<Result>()
const built = shallowRef<ArrayBuffer | null>(null)
const report = shallowRef<ForgeReport>()
const issue = ref(''), busy = ref(''), notice = ref('')
const applied = shallowRef<Record<string, ForgeVar>>({})
const edits = ref<Record<string, ForgeVar>>({})
const active = ref(0)
const part = computed(() => result.value?.parts[active.value])
const controls = computed(() => report.value?.params.filter(p => part.value?.controls.includes(p.name)) ?? [])
const count = computed(() => result.value?.parts.reduce((n, p) => n + p.count, 0) ?? 0)
const changed = computed(() => JSON.stringify(applied.value) !== JSON.stringify(edits.value))
const code = computed(() => result.value?.project.files[result.value.project.entry] ?? '')
const pretty = (ns: number[]) => ns.map(x => Number(x.toPrecision(5))).join(' × ')
let worker: Worker | undefined, engine: ForgeRuntime | undefined, seq = 0
let timer: ReturnType<typeof setTimeout> | undefined

function stop() {
  seq++
  clearTimeout(timer)
  worker?.terminate()
  worker = undefined
  engine?.dispose()
  engine = undefined
  busy.value = ''
}
function clear() {
  stop()
  result.value = undefined
  built.value = null
  report.value = undefined
  edits.value = {}
  applied.value = {}
  active.value = 0
  issue.value = notice.value = ''
}
function fail(message: string) {
  stop()
  issue.value = message
}
function choose(file?: File) {
  if (!file) return
  clear()
  selected.value = undefined
  if (file.size > maxBytes || !file.size) return fail('Choose a nonempty file up to 16 MiB.')
  if (!/\.(glb|gltf|obj|stl)$/i.test(file.name)) return fail('Choose a GLB, glTF, OBJ or STL file.')
  selected.value = file
  void analyze()
}
function browse(e: Event) {
  const input = e.target as HTMLInputElement
  choose(input.files?.[0])
  input.value = ''
}
async function analyze() {
  const file = selected.value
  if (!file) return
  clear()
  busy.value = 'Reading geometry…'
  const mine = seq
  timer = setTimeout(() => fail('Analysis timed out. Try a smaller mesh.'), 20000)
  try {
    const bytes = await file.arrayBuffer()
    if (mine !== seq) return
    const input: Input = { name: file.name, bytes, scale: scale.value, up: up.value, exact: exact.value, link: link.value }
    worker = new Worker(new URL('../../lib/reverse/worker.ts', import.meta.url), { type: 'module' })
    worker.onerror = e => { if (mine === seq) fail(e.message || 'Cannot start analysis.') }
    worker.onmessage = ({ data }: MessageEvent<{ result?: Result; error?: string }>) => {
      if (mine !== seq) return
      stop()
      if (!data.result) return fail(data.error || 'Cannot read mesh.')
      result.value = data.result
      void preview()
    }
    worker.postMessage(input, [bytes])
  } catch (e) {
    if (mine === seq) fail(String(e))
  }
}
async function preview() {
  if (!result.value || busy.value) return
  const { entry, files } = result.value.project
  const mine = ++seq, vars = { ...edits.value }
  busy.value = 'Building Livwerk preview…'
  notice.value = issue.value = ''
  timer = setTimeout(() => fail('Preview timed out. Reduce mesh density or try again.'), 45000)
  try {
    const { createForge } = await import('~/forge')
    if (mine !== seq) return
    engine ??= createForge({ locale: 'en' })
    await engine.ready
    if (mine !== seq) return
    const out = await engine.run({ files, entry, vars, preview: true })
    if (mine !== seq) return
    if (!out.ok || !out.glb || !out.report) return fail(out.error?.message || 'Build failed.')
    report.value = out.report
    built.value = out.glb
    applied.value = vars
    clearTimeout(timer)
    busy.value = ''
  } catch (e) {
    if (mine === seq) fail(String(e))
  }
}
function adjust(p: ForgeParam, e: Event) {
  const input = e.target as HTMLInputElement
  const value = input.type === 'color' ? input.value : input.valueAsNumber
  if (!input.validity.valid || typeof value === 'number' && !Number.isFinite(value)) {
    input.value = String(edits.value[p.name] ?? initial(p))
    return
  }
  if (value === initial(p)) delete edits.value[p.name]
  else edits.value[p.name] = value
  notice.value = ''
}
function open() {
  if (!result.value || !built.value || busy.value || changed.value || run.running || !files.loaded) return
  const project = { ...result.value.project, vars: { ...applied.value } }
  stop()
  door.enter(project, project.name)
  notice.value = 'Opened as a new project. Edit in Parameters or Code.'
}
watch([scale, up, exact, link], () => { if (selected.value) void analyze() })
onBeforeUnmount(stop)
</script>

<template>
  <section class="reverse scroll-thin h-full min-h-0 overflow-auto p-3 text-xs text-toned" aria-label="Reverse parameterization" @dragover.prevent.stop @drop.stop.prevent="choose($event.dataTransfer?.files[0])">
    <input ref="picker" type="file" hidden accept=".glb,.gltf,.obj,.stl" @change="browse">
    <button class="drop w-full" type="button" @click="picker?.click()">
      <strong class="block truncate">{{ selected?.name || 'Choose or drop a mesh' }}</strong>
      <span class="text-muted">GLB · embedded glTF · OBJ · STL · 16 MiB</span>
    </button>
    <div class="flex flex-wrap items-center gap-2">
      <label>Unit
        <select v-model="scale">
          <option :value="1">m</option><option :value="0.01">cm</option><option :value="0.001">mm</option><option :value="0.0254">in</option>
        </select>
      </label>
      <label>Up <select v-model="up"><option>Y</option><option>Z</option></select></label>
      <label><input v-model="link" type="checkbox" :disabled="exact"> Link repeats</label>
      <label><input v-model="exact" type="checkbox"> Keep all triangles</label>
    </div>
    <p class="text-muted">Local only · no external assets. Changing import options rebuilds and resets edits.</p>
    <p v-if="busy" role="status" class="flex items-center justify-between gap-1">{{ busy }} <button @click="stop">Stop</button></p>
    <p v-if="issue" role="alert" class="text-error">{{ issue }}</p>
    <button v-if="selected && !busy && !result" @click="analyze">Retry analysis</button>
    <template v-if="result">
      <ReverseCompare :source="result.source" :built="built" />
      <div class="figure">
        <div>Source · {{ pretty(result.size) }} m · {{ result.triangles.toLocaleString() }} tris</div>
        <div v-if="report">Rebuilt · {{ pretty(report.size) }} m · {{ report.tris.toLocaleString() }} tris</div>
      </div>
      <strong class="block text-highlighted">{{ count }} parts · {{ result.fitted }} fitted · {{ count - result.fitted }} mesh</strong>
      <p v-if="result.fitted < count" class="text-muted">Mesh parts retain triangles with local extent and tint controls.</p>
      <p v-for="warning in result.warnings" :key="warning" class="text-warning">{{ warning }}</p>
      <select v-model="active" aria-label="Part or family" class="w-full">
        <option v-for="(p, i) in result.parts" :key="p.title" :value="i">{{ p.title }}{{ p.count > 1 ? ' × ' + p.count + ' · ' + p.pattern : '' }}</option>
      </select>
      <p v-if="part">{{ part.pattern ? part.pattern + ' · ' : '' }}{{ part.dimensions }}</p>
      <div v-if="controls.length" class="space-y-1">
        <label v-for="p in controls" :key="p.name" class="flex items-center justify-between gap-1">
          <span>{{ p.name }}</span>
          <input :type="typeof p.value === 'number' ? 'number' : 'color'" :step="p.name.endsWith('Count') ? 1 : 'any'" :min="p.min" :max="p.max" :value="edits[p.name] ?? initial(p)" :disabled="!!busy" @change="adjust(p, $event)">
        </label>
      </div>
      <div v-if="!busy" class="flex flex-wrap gap-1">
        <button v-if="changed || !built || issue" @click="preview">Build preview</button>
        <button v-if="Object.keys(edits).length" @click="edits = {}">Reset edits</button>
      </div>
      <p v-if="changed" role="status">Edits pending. Build to compare.</p>
      <button class="primary w-full" :disabled="!built || !!busy || changed || run.running || !files.loaded" @click="open">Open as new project</button>
      <p v-if="notice" role="status" class="text-success">{{ notice }}</p>
      <p v-if="files.dirty" class="text-muted">Your current work will stay in Projects.</p>
      <details>
        <summary>Generated JavaScript · {{ result.project.entry }}</summary>
        <pre class="scroll-thin mt-2 max-h-56 overflow-auto">{{ code }}</pre>
      </details>
    </template>
    <details class="text-muted">
      <summary>Import limits</summary>
      <p>Uncompressed triangle geometry up to 120k faces, 240k vertices, 256 parts. No external buffers, textures, MTL or animation. Static materials are approximate.</p>
      <p>Closed surfaces are fitted to primitives where possible. Connected or multicolor shapes may stay meshes. Matching dimensions and placements suggest links, not design intent. Disable links for separate controls.</p>
    </details>
  </section>
</template>

<style scoped>
.reverse { overflow-wrap:anywhere; line-height:1.45; }
.reverse > * + *, details p { margin-top:.55rem; }
button, select, input:not([type=checkbox]) { border:1px solid var(--ui-border); border-radius:.35rem; padding:.25rem .42rem; background:var(--ui-bg); color:var(--ui-text-highlighted); }
button, select, summary, input[type=color] { cursor:pointer; }
button:disabled, input:disabled { opacity:.45; cursor:default; }
button.drop { border-style:dashed; padding:.65rem; }
button:hover:not(:disabled) { border-color:currentColor; }
button.primary { background:var(--ui-bg-inverted); color:var(--ui-text-inverted); }
input[type=number] { width:7.5rem; }
input[type=color] { padding:.1rem; }
pre { font-size:11px; }
</style>
