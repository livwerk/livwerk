<script setup lang="ts">
import { useDirectEdit } from '~/lib/directedit/session'
import type { Mode } from '~/lib/directedit/handles'
import type { Triple } from '~/lib/directedit/trace'
import { clean, type Action } from '~/lib/directedit/change'

const { run, index, mode, target, selected, issue, note, pending, blocked, busy, live, study, affected, accept, canUndo, undo, propose, discard, commit, map } = useDirectEdit()
const modes: Mode[] = ['Move', 'Rotate', 'Scale', 'Points']
const hints: Record<Mode,string> = {
  Move: 'Drag the part in the view plane or pull an axis. World distances in m.',
  Rotate: 'Drag a ring or axis label. Drag the part horizontally for yaw. World angles in °.',
  Scale: 'Drag the part for uniform scale or an axis for local stretch. Native placement sets the final pivot.',
  Points: 'Drag a numbered control or its axes. Local coordinates in m. Geometry rebuilds on release.',
}
const text = ref('')
const color = ref('#2374ed')
const values = ref<number[]>([0,0,0])
const point = computed(() => target.value?.points.find(q => q.index === index.value))
const labels = computed(() => mode.value === 'Points' && target.value?.curve === 'profile' ? ['R','H'] : ['X','Y','Z'])
const examples = ['move up 2 cm', '绕 Y 轴旋转 30 度', 'make 20% wider', '高度改为 12 厘米', 'paint teal', '变成圆柱体', '圆角 3 毫米', 'taper to 70%', '扭转 15 度']
const at = computed(() => target.value?.site ?? run.report?.lines[run.selected])
const canAsk = computed(() => !blocked.value && !!study.value && !pending.value && !busy.value)
const liveText = computed(() => {
  const a = live.value
  if (!a || a.kind === 'shape') return ''
  const v = a.kind === 'point' ? a.point.xy : a.value
  return Array.isArray(v) ? v.map(clean).join(' · ') : String(v)
})
watch([point, mode, target], () => {
  values.value = mode.value === 'Points' ? [...(point.value?.xy ?? [])] : Array(3).fill(mode.value === 'Scale' ? 1 : 0)
}, {immediate:true})
function submit() {
  if (!values.value.every(Number.isFinite)) { issue.value = 'Fill all coordinates.'; return }
  const value = values.value.slice() as Triple
  const kind = mode.value.toLowerCase() as 'move' | 'scale' | 'rotate'
  const a: Action = mode.value === 'Points' ? { kind:'point', point:{index:index.value,xy:values.value.slice()} } : { kind,value }
  void propose(a)
}
function locate() {
  const pos = at.value
  if (pos) run.goto(pos.file,pos.line,target.value?.site?.column,true)
}
</script>

<template>
  <section class="direct scroll-thin h-full min-h-0 overflow-auto p-3 text-xs text-toned" aria-label="Direct edit">
    <header class="flex items-center gap-2">
      <div class="min-w-0 flex-1">
        <strong class="block truncate text-highlighted" :title="target?.path">{{ target?.path || run.selected || 'Pick a part' }}</strong>
        <button v-if="at" class="link figure block max-w-full truncate" :title="at.file" @click="locate">{{ at.file }}:{{ at.line }}</button>
      </div>
      <button :disabled="!canUndo || !!busy || !!pending || run.running" @click="undo">Undo edit</button>
    </header>
    <p v-if="blocked" role="status">{{ blocked }}</p>
    <div v-if="busy" class="flex items-center justify-between gap-2" role="status">
      <span>{{ busy }}</span><button @click="discard">Stop</button>
    </div>
    <button v-if="!busy && !study && !blocked" @click="map">Locate source</button>
    <p v-if="issue" class="text-error" role="alert">{{ issue }}</p>
    <p v-if="note" role="status">{{ note }}</p>
    <template v-if="pending">
      <div class="space-y-2 rounded-md border border-default p-2">
        <strong class="text-highlighted">Preview · not saved</strong>
        <div class="figure text-muted">{{ pending.file }}:{{ pending.line }}</div>
        <pre v-if="pending.before" class="text-error">− {{ pending.before }}</pre>
        <pre class="text-success">+ {{ pending.after }}</pre>
        <p v-if="pending.note">{{ pending.note }}</p>
        <label v-if="affected.length" class="block text-warning">
          <input v-model="accept" type="checkbox"> Include related changes ({{ affected.length }}): {{ affected.join(', ') }}
        </label>
        <div class="flex flex-wrap gap-1">
          <button class="primary" :disabled="!!busy || (!!affected.length && !accept)" @click="commit">Apply edit</button>
          <button @click="discard">Cancel</button>
        </div>
      </div>
    </template>
    <template v-else-if="study && !blocked">
      <select v-model="run.selected" class="w-full" aria-label="Edit target">
        <option value="">Select in viewport or here</option>
        <option v-for="o in study.report.objects" :key="o.id" :value="o.id">{{ o.id }}</option>
      </select>
      <p v-if="selected.problem" role="alert">{{ selected.problem }}</p>
      <template v-if="target">
        <div class="flex flex-wrap gap-1" role="group" aria-label="Transform">
          <button v-for="m in modes" :key="m" :aria-pressed="mode === m" :disabled="m === 'Points' && !target.points.length" @click="mode = m">{{ m }}</button>
        </div>
        <p class="text-muted">{{ hints[mode] }} Shift for fine control. Esc cancels.</p>
        <select v-if="mode === 'Points'" v-model.number="index" class="w-full" aria-label="Control point">
          <option v-for="q in target.points" :key="q.index" :value="q.index">{{ target.curve }} · {{ q.index + 1 }}</option>
        </select>
        <form class="space-y-2" @submit.prevent="submit">
          <div class="flex gap-1">
            <label v-for="(_,i) in values" :key="i" class="min-w-0 flex-1 text-muted">
              {{ labels[i] }}
              <input v-model.number="values[i]" type="number" class="w-full" step="any" required>
            </label>
          </div>
          <div class="flex flex-wrap items-center gap-1">
            <button type="submit">Preview {{ mode.toLowerCase() }}</button>
            <input v-model="color" type="color" class="ms-auto h-7 w-8" aria-label="Part color">
            <button type="button" @click="propose({ kind:'color', value:color })">Paint</button>
          </div>
          <output v-if="liveText" class="figure block">{{ liveText }}</output>
        </form>
      </template>
    </template>
    <form v-if="!pending" class="space-y-2 border-t border-muted pt-3" @submit.prevent="propose(text)">
      <label class="flex items-center justify-between gap-1" for="direct-command"><strong>Local command</strong><span class="text-muted">Offline · EN / 中文</span></label>
      <input id="direct-command" v-model="text" type="text" class="w-full" :placeholder="target ? 'move up 20 mm' : 'paint &quot;seat&quot; blue'" maxlength="240" autocomplete="off" required>
      <button class="primary" type="submit" :disabled="!canAsk || !text.trim()">Preview command</button>
      <p class="text-muted">One change at a time. Use the selection or quote a unique path. Dimensions in m, cm or mm. Left = +X, up = +Y, front = +Z.</p>
      <details>
        <summary class="cursor-pointer font-medium">Examples &amp; limits</summary>
        <div class="my-2 flex flex-wrap gap-1">
          <button v-for="example in examples" :key="example" type="button" @click="text = example">{{ example }}</button>
        </div>
        <p>Exact rules, not an AI service. Named colors or #rrggbb. Convert single named JS primitives with inline options to box, ball, cylinder or cone. Sizes edit local dimensions before scale; box sizes can freeze parameter values.</p>
        <p>Static Livwerk parts only. No merged instances, animated rigs or cached scenes. Points: numeric path, outline and lathe profile entries (up to 150). Generated parts may use a guarded override in the entry file.</p>
        <p>Preview runs a separate local Forge worker. Check linked geometry before applying. Changing selection or source discards a preview.</p>
      </details>
    </form>
  </section>
</template>

<style scoped>
.direct { overflow-wrap:anywhere; line-height:1.45; }
.direct > * + * { margin-top:.65rem; }
button, select, input:not([type=checkbox]) { border:1px solid var(--ui-border); border-radius:.35rem; padding:.27rem .45rem; background:var(--ui-bg); color:var(--ui-text-highlighted); }
button, select, input[type=color] { cursor:pointer; }
button:disabled { cursor:default; opacity:.45; }
button:hover:not(:disabled) { border-color:currentColor; }
button.primary, button[aria-pressed=true] { background:var(--ui-bg-inverted); color:var(--ui-text-inverted); }
button.link { padding:0; border:none; background:none; text-decoration:underline; color:var(--ui-text-muted); }
pre { white-space:pre-wrap; max-height:8rem; overflow:auto; font-size:11px; background:var(--ui-bg-elevated); padding:.35rem; }
input[type=color] { padding:.12rem; }
details p { margin-top:.5rem; }
</style>
