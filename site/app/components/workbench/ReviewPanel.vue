<script setup lang="ts">
import { computed, ref, watch, watchEffect } from 'vue'
import { activeView } from '~/lib/viewer/active'
import { baseline } from '~/lib/history/baseline'
import { colors, materialFields, paintsOf, type Change, type Kind } from '~/lib/review/diff'
import { draw, frame, type Tint } from '~/lib/review/layer'
import { heat, units, valueOf, type Part, type Meter } from '~/lib/review/metrics'
import { useReview } from '~/lib/review/session'
import type { Snapshot } from '~/lib/review/snapshot'
import ReviewImpact from './ReviewImpact.vue'

const { run, files, pin, record, unpin, state, preview, apply, changes, caption, from, to, current, error, busy, retry } = useReview()
const modes = ['Compare', 'Heatmap', 'Impact'] as const
const mode = ref<typeof modes[number]>('Compare')
const performanceMode = computed(() => mode.value === 'Heatmap')
const meters: Record<Meter, string> = { triangles: 'Triangles', bytes: 'Memory', ms: 'Time', uses: 'Reuse' }
const meter = ref<Meter>('triangles')
const filter = ref<Kind>()
const search = ref('')
const limit = ref(60)
const selected = ref('')
const show = ref(true), old = ref(true), xray = ref(false)
const counts = computed(() => {
  const out = { Added: 0, Removed: 0, Moved: 0, Deformed: 0, Material: 0 }
  for (const c of changes.value) for (const k of c.kinds) out[k]++
  return out
})
const ordered = computed(() => {
  const key = meter.value
  return [...(current.value?.parts.values() ?? [])].sort((a, b) => (b[key] ?? -1) - (a[key] ?? -1))
})
const max = computed(() => ordered.value[0]?.[meter.value])
const timing = computed(() => units(run.report).sort((a, b) => b.ms - a.ms))
const stages = computed(() => Object.entries<number>(run.ms ?? {}).filter(([name]) => name !== 'memory'))
const matches = (id: string) => id.toLowerCase().includes(search.value.trim().toLowerCase())
const hot = computed(() => ordered.value.filter(p => matches(p.id)))
const visible = computed(() => changes.value.filter(c => matches(c.id) && (!filter.value || c.kinds.includes(filter.value))))
const tint = (part: Part) => heat(part[meter.value], max.value ?? 0)
const color = (c: Change) => colors[filter.value ?? c.kinds[0]!]
const amount = computed(() => performanceMode.value ? hot.value.length : visible.value.length)
const part = computed(() => current.value?.parts.get(selected.value))
const change = computed(() => visible.value.find(c => c.id === selected.value))
const selectedParts = computed(() => {
  if (performanceMode.value) return part.value ? [part.value] : []
  return [change.value?.before, change.value?.after].filter((p): p is Part => !!p)
})
const file = computed(() => {
  const line = run.report?.lines[selected.value]
  return line && Object.hasOwn(files.project.files, line.file) ? line : null
})
const paint = (snap?: Snapshot, p?: Part) => snap && p ? paintsOf(snap, p) : []
const fields = computed(() => from.value && to.value && change.value ? materialFields(from.value, to.value, change.value) : [])
const info = computed(() => {
  if (performanceMode.value) return []
  return [
    { label: 'Before', p: change.value?.before, snapshot: from.value },
    { label: 'After', p: change.value?.after, snapshot: to.value },
  ].filter(row => !!row.p)
})
function vector(part?: Part, center = false) {
  if (!part || part.box.isEmpty()) return '—'
  const v = part.box.min.clone()
  if (center) part.box.getCenter(v)
  else part.box.getSize(v)
  return v.toArray().map(x => +x.toFixed(5)).join(center ? ', ' : ' × ') + ' m'
}
const ready = computed(() => !state.value && !!current.value)
const comparing = computed(() => !performanceMode.value && !!from.value && !!to.value && !state.value)
const tints = computed(() => {
  const list: Tint[] = []
  if (!ready.value || !show.value) return list
  const include = (id: string) => !selected.value || id === selected.value
  if (performanceMode.value) {
    if (max.value !== undefined) for (const p of hot.value) if (include(p.id)) list.push({ part: p, color: tint(p) })
    return list
  }
  for (const c of visible.value) {
    if (!include(c.id)) continue
    if (c.after) list.push({ part: c.after, color: color(c) })
    if (c.before && (!c.after || old.value && (c.kinds.includes('Moved') || c.kinds.includes('Deformed')))) {
      list.push({ part: c.before, color: c.after ? '#ee607c' : colors.Removed, old: true })
    }
  }
  return list
})
watchEffect(cleanup => {
  const remove = draw(tints.value, xray.value)
  if (remove) cleanup(remove)
}, { flush: 'post' })
watch([from, to, filter, meter, mode, search], () => {
  selected.value = ''
  limit.value = 60
})
watch(mode, () => {
  preview.value = undefined
  filter.value = undefined
  search.value = ''
})
watch([from, to], () => { filter.value = undefined })
function choose(id: string) {
  selected.value = selected.value === id ? '' : id
}
function commit() {
  apply()
  mode.value = 'Compare'
}
</script>

<template>
  <section class="review scroll-thin h-full min-h-0 min-w-0 overflow-y-auto text-xs" aria-label="Model review">
    <nav class="sticky top-0 z-10 flex flex-wrap gap-1 border-b border-default bg-default p-2">
      <button v-for="item in modes" :key="item" type="button" class="grow" :aria-pressed="mode === item" @click="mode = item">{{ item }}</button>
    </nav>
    <div class="grid min-w-0 grid-cols-1 gap-3 p-3">
      <div v-if="state" class="flex flex-wrap items-center gap-1" role="status">
        <span>{{ state }}</span>
        <button v-if="!run.running && !run.villa" @click="run.start()">Run</button>
      </div>
      <template v-if="mode === 'Compare'">
        <div class="flex flex-wrap items-center gap-1">
          <button class="primary" :disabled="!ready" @click="record">Pin current</button>
          <button v-if="pin" @click="unpin">{{ baseline ? 'Use history' : 'Unpin' }}</button>
          <span class="min-w-0 truncate text-muted" :title="caption">{{ caption }}</span>
        </div>
        <p v-if="!caption" class="text-muted">Pin this build or pick a baseline in History. Otherwise, compare consecutive full builds while Review is open.</p>
      </template>
      <template v-else-if="mode === 'Impact'">
        <ReviewImpact :key="files.epoch" :ready="ready" :proposed="!!preview" :can-apply="comparing && !busy" @preview="preview = $event" @apply="commit" />
        <p v-if="!preview && caption" class="text-muted">Last comparison · {{ caption }}</p>
        <p v-if="preview" class="font-semibold">{{ caption }}</p>
      </template>
      <p v-if="busy && !state && (!performanceMode || !current)" role="status">Analyzing geometry…</p>
      <div v-if="error && (!performanceMode || !current)" role="alert" class="text-error">
        <p class="max-h-32 overflow-y-auto whitespace-pre-wrap">{{ error }}</p>
        <button @click="retry">Retry</button>
      </div>
      <template v-if="performanceMode && ready && current">
        <div class="flex flex-wrap gap-1">
          <button v-for="(label, key) in meters" :key="key" :aria-pressed="meter === key" @click="meter = key">{{ label }}</button>
        </div>
        <div class="figure flex flex-wrap gap-x-3 text-toned">
          <span>{{ valueOf('triangles', current.triangles) }}</span><span>{{ valueOf('bytes', current.bytes) }}</span>
          <span v-if="run.ms">{{ valueOf('ms', run.ms.total) }} total</span>
        </div>
        <p class="text-muted">
          <template v-if="meter === 'bytes'">Decoded geometry and instance buffers. Shared buffers count once in the total. Excludes textures.</template>
          <template v-else-if="meter === 'ms'">Reported object or whole part build time, mapped by metadata, name or parent prefix. Gray means unavailable; no estimates.</template>
          <template v-else-if="meter === 'uses'">Peak placements of one shared geometry, including GPU instances. 1× means no reuse.</template>
          <template v-else>Exported mesh triangles across all instances, including hidden surfaces.</template>
        </p>
        <div v-if="max !== undefined">
          <div class="h-1.5 rounded-full" :style="{ background: max ? 'linear-gradient(to right,#167eff,#12e7c2,#5beb19,#ffe617,#ed1919)' : heat(0, 0) }" />
          <div class="figure mt-1 flex justify-between text-muted"><span>0 · log scale</span><span>{{ valueOf(meter, max) }}</span></div>
        </div>
        <p v-else>No mapped measurements for this metric.</p>
        <details v-if="timing.length || run.ms">
          <summary>Build stages &amp; part reuse</summary>
          <div class="mt-2 max-h-52 overflow-auto">
            <div v-for="[key, n] in stages" :key="key" class="flex justify-between"><span>{{ key }}</span><span class="figure">{{ valueOf('ms', n) }}</span></div>
            <p v-if="run.ms?.memory != null">Worker memory · {{ run.ms.memory }} MiB</p>
            <div v-for="(unit, i) in timing" :key="i" class="mt-1 flex flex-wrap justify-between gap-x-2 border-t border-default pt-1">
              <span>{{ unit.part }}{{ unit.reused ? ' · cached' : '' }}</span>
              <span class="figure">{{ unit.uses }}× · {{ valueOf('ms', unit.ms) }}</span>
            </div>
          </div>
        </details>
      </template>
      <template v-if="comparing && from && to">
        <div>
          <p class="font-semibold">{{ changes.length }} changed · {{ from.parts.size }} → {{ to.parts.size }} parts</p>
          <p class="figure mt-1 text-muted">{{ valueOf('triangles', from.triangles) }} → {{ valueOf('triangles', to.triangles) }}</p>
          <p class="figure text-muted">{{ valueOf('bytes', from.bytes) }} → {{ valueOf('bytes', to.bytes) }}</p>
        </div>
        <div v-if="changes.length" class="flex flex-wrap gap-1">
          <button v-for="(c, key) in colors" :key="key" :disabled="!counts[key]" :aria-pressed="filter === key" @click="filter = filter === key ? undefined : key">
            <i :style="{ background: c }" />{{ key }} {{ counts[key] }}
          </button>
        </div>
        <p v-else class="text-muted">No geometry or material changes detected.</p>
      </template>
      <template v-if="ready && (performanceMode || changes.length)">
        <div class="flex flex-wrap gap-x-3 gap-y-1 text-muted">
          <label><input v-model="show" type="checkbox"> Overlay</label>
          <label><input v-model="xray" type="checkbox"> X-ray</label>
          <label v-if="!performanceMode"><input v-model="old" type="checkbox"> Old shapes</label>
        </div>
        <p v-if="!activeView && show" class="text-muted">Open the 3D view to see highlights.</p>
        <p v-else-if="!performanceMode && show" class="text-muted">Red wire = removed or previous shape. Select a part to isolate its highlight.</p>
        <p v-if="current?.report && activeView?.model.clips.length" class="text-muted">Comparing exported poses, not animation playback.</p>
        <input v-model="search" type="search" aria-label="Filter parts" placeholder="Filter parts…">
        <div v-if="selected" class="grid min-w-0 gap-1 rounded-md border border-default bg-muted p-2">
          <div class="flex items-center justify-between gap-1"><strong>{{ selected }}</strong><button @click="choose(selected)">Clear</button></div>
          <template v-if="performanceMode && part">
            <span v-for="(label, key) in meters" :key="key">{{ label }} · {{ valueOf(key, part[key]) }}</span>
            <span v-if="part.unit">Part {{ part.unit.part }} · {{ part.unit.uses }} uses{{ part.unit.reused ? ' · cached' : '' }}</span>
          </template>
          <div v-for="row in info" :key="row.label" class="grid gap-0.5">
            <strong>{{ row.label }} · {{ valueOf('triangles', row.p?.triangles) }}</strong>
            <span>Size {{ vector(row.p) }}</span><span>Center {{ vector(row.p, true) }}</span>
            <span v-for="m in paint(row.snapshot, row.p)" :key="m.name + m.key"><i :style="{ background: m.color }" />{{ m.name }} · {{ m.color }}</span>
          </div>
          <span v-if="fields.length">Changed · {{ fields.join(', ') }}</span>
          <div class="mt-1 flex flex-wrap gap-1">
            <button v-if="activeView" @click="frame(selectedParts)">Frame</button>
            <button v-if="file" @click="run.gotoPart(selected, true)">{{ file.file }}:{{ file.line }}</button>
          </div>
        </div>
        <div class="grid min-w-0 gap-0.5">
          <p v-if="!amount" class="text-muted">No matching parts.</p>
          <template v-if="performanceMode">
            <button v-for="p in hot.slice(0, limit)" :key="p.id" class="row" :aria-pressed="selected === p.id" @click="choose(p.id)">
              <span class="truncate" :title="p.id"><i :style="{ background: tint(p) }" />{{ p.id }}</span>
              <span class="figure shrink-0">{{ valueOf(meter, p[meter]) }}</span>
            </button>
          </template>
          <template v-else>
            <button v-for="c in visible.slice(0, limit)" :key="c.id" class="row" :aria-pressed="selected === c.id" @click="choose(c.id)">
              <span class="truncate" :title="c.id"><i :style="{ background: color(c) }" />{{ c.id }}</span>
              <span class="max-w-1/2 text-end">{{ c.kinds.join(' · ') }}</span>
            </button>
          </template>
          <button v-if="amount > limit" @click="limit += 60">More · {{ amount - limit }}</button>
        </div>
      </template>
    </div>
  </section>
</template>

<style scoped>
.review { overflow-wrap: anywhere; line-height: 1.5; }
.review :deep(button), .review :deep(select), .review :deep(textarea), .review :deep(input:not([type=checkbox])) {
  min-width: 0; max-width: 100%; background: var(--sheet); padding: 4px 7px; border-radius: 5px; border: 1px solid var(--ui-border);
}
.review :deep(select), .review :deep(textarea), .review :deep(input:not([type=checkbox])) { width: 100%; }
.review :deep(button), summary, label { cursor: pointer; }
.review :deep(button:hover:not(:disabled)) { border-color: var(--ui-text-muted); }
.review :deep(button[aria-pressed=true]) { background: var(--ui-bg-inverted); color: var(--ui-text-inverted); }
.review :deep(button.primary) { background: var(--mark); color: var(--on-mark); }
.review :deep(button:disabled) { cursor: default; opacity: .5; }
.review button.row { display: flex; align-items: center; justify-content: space-between; gap: 4px; text-align: start; border-color: transparent; }
i { display: inline-block; width: 9px; height: 9px; margin-right: 5px; border-radius: 2px; box-shadow: inset 0 0 0 1px #0002; }
label { display: inline-flex; align-items: center; gap: 4px; }
</style>
