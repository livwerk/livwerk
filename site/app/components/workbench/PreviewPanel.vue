<script setup lang="ts">
import { isScript } from '~/lib/project'
import { useProject } from '~/stores/project'
import { useRun } from '~/stores/run'

interface Counts { hits: number; rebuilt: number; bypassed: number }
interface Node { path: string; layer: string; reason: string; reused: boolean; changed: string[] }
interface Incremental { counts: Record<string, Counts>; nodes: Node[]; omitted: number }

const run = useRun()
const files = useProject()
const modes = [
  ['progressive', 'Draft → full'], ['draft', 'Draft only'], ['full', 'Full'],
] as const
const sections = ['shell', 'living', 'dining', 'music', 'garden']
const scope = computed(() => {
  const t = run.target
  if (!t) return 'Whole project'
  if ('part' in t) return 'Part · ' + t.part
  if ('section' in t) return 'Section · ' + t.section
  return 'Entry · ' + t.file
})
const phase = computed(() => {
  if (run.phase === 'image' || run.phase === 'video') return 'Rendering'
  if (run.running) return run.phase === 'export' ? 'Exporting' : run.phase === 'sketch' ? 'Drafting' : 'Building'
  if (run.error) return 'Failed'
  if (run.stale) return 'Out of date'
  if (run.rough) return 'Draft'
  return run.report ? 'Ready' : 'Idle'
})
const selected = computed(() => run.selected && run.report?.objects.some(o => o.id === run.selected) ? run.selected : '')
const source = computed(() => {
  const linked = selected.value && run.report?.lines[selected.value]?.file
  const path = linked || files.active
  return path !== files.project.entry && isScript(path) && Object.hasOwn(files.project.files, path) ? path : ''
})
const stats = computed(() => run.report?.incremental as Incremental | undefined)
const filter = ref('')
const nodes = computed(() => {
  const query = filter.value.toLowerCase().trim()
  const all = stats.value?.nodes ?? []
  if (query) return all.filter(n => n.path.toLowerCase().includes(query))
  return all.filter(n => !n.reused || n.changed?.length)
})
const size = (n = 0) => n < 1024 ? n + ' B' : n < 1048576 ? (n / 1024).toFixed(1) + ' KB' : (n / 1048576).toFixed(1) + ' MB'
const time = (n: number) => Math.round(n) + ' ms'
function quality(value: typeof run.quality) {
  run.quality = value
  void run.start()
}
</script>

<template>
  <div class="scroll-thin h-full min-h-0 space-y-3 overflow-y-auto p-3 text-xs">
    <div class="flex items-center justify-between gap-2">
      <span class="min-w-0 truncate font-medium text-highlighted" :title="scope">{{ scope }}</span>
      <span role="status" :class="run.error ? 'text-error' : 'text-muted'">{{ phase }}</span>
    </div>
    <div class="flex flex-wrap gap-1">
      <UButton v-for="[id, label] in modes" :key="id" size="xs" :class="run.quality === id ? 'bg-inverted text-inverted' : ''" :aria-pressed="run.quality === id" @click="quality(id)">{{ label }}</UButton>
    </div>
    <div class="space-y-2 border-t border-default pt-3">
      <div class="flex flex-wrap items-center gap-1">
        <UButton v-if="run.target" size="xs" icon="i-lucide-layers" @click="run.preview(null)">Whole project</UButton>
        <UButton v-if="!run.villa" size="xs" icon="i-lucide-box" :disabled="!selected" @click="run.preview({ part: selected })">Build selection</UButton>
        <template v-if="run.villa">
          <UButton v-for="section in sections" :key="section" size="xs" class="capitalize" @click="run.preview({ section })">{{ section }}</UButton>
        </template>
      </div>
      <p class="text-muted">{{ run.villa ? 'Build a section without changing project parameters.' : 'Pick a part to limit mesh output. Drafts can skip unrelated roots. Linked parts may still build.' }}</p>
      <div v-if="source" class="flex items-center gap-2">
        <UButton size="xs" class="shrink-0" @click="run.preview({ file: source })">Run file alone</UButton>
        <span class="truncate" :title="source">{{ source }}</span>
      </div>
      <p v-if="source || (run.target && 'file' in run.target)" class="text-muted">Standalone entries run with their own imports and defaults. Helper files may have no output.</p>
      <p v-if="run.target || run.quality === 'draft'" class="text-toned">GLB export always uses the project entry and project parameters at full quality.</p>
    </div>
    <p v-if="run.error" class="break-words text-error">{{ run.error.message }}</p>
    <div v-if="run.ms && !run.stale" class="figure space-y-1 border-t border-default pt-3">
      <div class="flex justify-between gap-2"><strong>{{ run.ms.villa ? 'Villa cache' : run.rough ? 'Draft' : 'Full detail' }}</strong><span>{{ time(run.ms.total) }}</span></div>
      <div v-if="run.draftMs && !run.rough" class="flex justify-between gap-2"><span>First draft</span><span>{{ time(run.draftMs.total) }}</span></div>
      <template v-if="!run.ms.villa">
        <div class="flex justify-between gap-2"><span>Kernel</span><span>{{ run.ms.warm ? 'Warm' : 'Cold' }}</span></div>
        <div v-if="run.ms.threads" class="flex justify-between gap-2"><span>WASM threads</span><span>{{ run.ms.tasks ? run.ms.threads : 1 }}</span></div>
        <div class="flex justify-between gap-2"><span>Sources prepared</span><span>{{ run.draftMs?.changed ?? run.ms.changed }} / {{ files.paths.length }}</span></div>
        <div v-if="run.ms.reusedModules" class="flex justify-between gap-2"><span>Modules reused</span><span>{{ run.ms.reusedModules }}</span></div>
        <div class="flex justify-between gap-2"><span>Source data read</span><span>{{ size(run.ms.readBytes) }}</span></div>
        <div v-if="run.draftMs?.skippedRoots" class="flex justify-between gap-2"><span>Draft roots skipped</span><span>{{ run.draftMs.skippedRoots }}</span></div>
        <div class="flex justify-between gap-2"><span>GLB sent</span><span>{{ size(run.ms.sentBytes) }} / {{ size(run.ms.glbBytes) }}</span></div>
        <div v-if="run.ms.blocks" class="flex justify-between gap-2"><span>Blocks reused</span><span>{{ run.ms.reusedBlocks }} / {{ run.ms.blocks }}</span></div>
      </template>
    </div>
    <div v-if="stats?.nodes?.length && !run.stale" class="space-y-2 border-t border-default pt-3">
      <p class="font-semibold">Reused / built / skipped</p>
      <div v-for="(row, name) in stats.counts" :key="name" class="figure flex justify-between gap-2">
        <span class="capitalize">{{ name }}</span><span>{{ row.hits }} / {{ row.rebuilt }} / {{ row.bypassed }}</span>
      </div>
      <input v-model="filter" type="search" aria-label="Find part in build" placeholder="Find part · changed by default" class="w-full rounded-md border border-default px-2 py-1.5">
      <div v-for="(n, i) in nodes.slice(0, 40)" :key="i" class="flex items-start justify-between gap-2">
        <span class="min-w-0 truncate" :title="n.path">{{ n.path }}</span><span class="shrink-0 text-muted">{{ n.reason }}</span>
      </div>
      <p v-if="!nodes.length" class="text-muted">{{ filter ? 'No matches' : 'No changed nodes' }}</p>
      <p v-if="nodes.length > 40 || stats.omitted" class="text-muted">{{ Math.max(0, nodes.length - 40) + stats.omitted }} more nodes</p>
    </div>
  </div>
</template>
