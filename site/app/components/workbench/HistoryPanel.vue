<script setup lang="ts">
import { computed, onBeforeUnmount, onDeactivated, ref, watch } from 'vue'
import { stamp, type Frame } from '~/lib/history/frames'
import { useHistory } from '~/lib/history/record'
import { useRun } from '~/stores/run'
import HistoryMerge from './HistoryMerge.vue'

const run = useRun()
const {
  head, branches, tips, preview, reference, busy, loading, pending, message, book,
  failed, saving, retry, pin, snapshot, checkout, unique, seek, finish,
} = useHistory()
const timeline = ref<HTMLElement>()
const branch = ref('')
const point = ref('')
const merge = ref(false)
const label = ref('')
const fork = ref('')
const project = ref('')
const speed = ref(1)
const playing = ref(false)
const search = ref('')
const count = ref(30)
const archive = computed(() => tips.value.filter(f => f.root !== head.value?.root))
const tip = computed(() => branches.value.find(f => f.id === branch.value) ?? head.value)
const steps = computed(() => tip.value ? book.path(tip.value) : [])
const index = computed(() => {
  const i = steps.value.findIndex(f => f.id === point.value)
  return i < 0 ? steps.value.length - 1 : i
})
const selected = computed(() => steps.value[index.value])
const matches = computed(() => steps.value.slice().reverse().filter(f => !search.value
  || [f.title, f.name, ...f.edits].some(s => s.toLowerCase().includes(search.value.toLowerCase()))))
const duplicate = computed(() => branches.value.some(f => f.name.toLowerCase() === fork.value.toLowerCase()))
let sequence = 0
let timer: ReturnType<typeof setTimeout> | undefined

function pause() {
  playing.value = false
  sequence++
  clearTimeout(timer)
}

function stop() {
  pause()
  finish()
}

function select(f?: Frame) {
  point.value = f?.id ?? ''
  merge.value = false
}

function inspect(f: Frame) {
  stop()
  select(f)
  timeline.value?.scrollIntoView({ block: 'start' })
}

function currentPoint() {
  if (!point.value && !branch.value && !preview.value) snapshot()
  return selected.value
}

function reset() {
  pause()
  select()
  branch.value = ''
  project.value = ''
  label.value = ''
  fork.value = ''
  search.value = ''
}

function browse() {
  stop()
  select()
  search.value = ''
}

function savePoint() {
  snapshot(label.value || 'Checkpoint')
  label.value = ''
  branch.value = ''
  select()
}

async function switchTo(f?: Frame, action: 'switch' | 'fork' | 'restore' = 'switch') {
  if (action === 'fork') f = currentPoint()
  if (!f) return
  pause()
  if (await checkout(f, action === 'fork' ? fork.value || unique('Design') : '', action === 'restore')) reset()
}

function review() {
  if (!selected.value) return
  const source = selected.value
  stop()
  snapshot()
  select(source)
  merge.value = true
}

async function show(f: Frame) {
  pause()
  select(f)
  await seek(f)
}

function scrub(event: Event) {
  const f = steps.value[Number((event.target as HTMLInputElement).value)]
  if (f) void show(f)
}

function play() {
  pause()
  snapshot()
  const path = steps.value
  const token = sequence
  playing.value = true
  async function step(i: number) {
    const f = path[i]
    if (!f || token !== sequence) return
    select(f)
    const ok = await seek(f)
    if (token !== sequence) return
    const next = path[i + 1]
    if (!ok || !next) return pause()
    const delay = Math.min(3000, Math.max(500, next.at - f.at)) / speed.value
    timer = setTimeout(() => step(i + 1), delay)
  }
  void step(index.value >= path.length - 1 ? 0 : index.value)
}

watch(() => head.value?.branch, reset)
watch(preview, frame => { if (!frame) pause() })
watch([search, tip], () => { count.value = 30 })
onBeforeUnmount(stop)
onDeactivated(stop)
</script>

<template>
  <div class="history scroll-thin h-full min-h-0 min-w-0 overflow-y-auto px-3 pb-4 text-xs" aria-label="Design history">
    <div class="sticky top-0 z-10 border-b border-default bg-default py-2">
      <div class="row">
        <strong class="min-w-0 flex-1">{{ head?.name || 'History' }}</strong>
        <span role="status" class="text-muted">{{ failed ? 'Not saved' : loading ? 'Loading…' : preview ? 'Preview' : pending ? 'Recording…' : saving ? 'Saving…' : 'On device' }}</span>
      </div>
      <p v-if="failed" class="text-error">History storage unavailable. Changes may not survive reload. <button :disabled="loading" @click="retry">Retry</button></p>
      <div v-if="preview" class="row mt-1">
        <button class="solid" @click="stop">Return to work</button>
        <button v-if="playing" @click="pause">Pause</button>
        <span class="text-muted">Edits create a branch.</span>
      </div>
      <div v-if="message" class="row mt-1" role="status"><span class="min-w-0 flex-1">{{ message }}</span><button @click="message = ''">OK</button></div>
    </div>
    <template v-if="head && tip && selected">
      <section>
        <div class="row">
          <b class="min-w-0 flex-1">{{ head.data.name }}</b>
          <button :disabled="busy || !!preview" @click="savePoint">Save point</button>
        </div>
        <input v-model.trim="label" maxlength="72" placeholder="Checkpoint name (optional)" aria-label="Checkpoint name" :disabled="busy || !!preview" @keydown.enter.prevent="savePoint">
        <div class="row">
          <select v-model="branch" aria-label="Browse a branch" class="flex-1" :disabled="busy" @change="browse">
            <option value="">Working · {{ head.name }}</option>
            <option v-for="f in branches.filter(b => b !== head)" :key="f.id" :value="f.id">{{ f.name }} · {{ stamp(f) }}</option>
          </select>
          <button v-if="tip !== head" :disabled="busy" @click="switchTo(tip)">Switch</button>
        </div>
      </section>
      <section ref="timeline" class="scroll-mt-12">
        <div class="row">
          <strong class="flex-1">Timeline</strong>
          <span class="font-mono text-muted">{{ index + 1 }} / {{ steps.length }}</span>
          <button :disabled="busy" @click="show(steps[0]!)">Original</button>
          <button :disabled="busy" @click="stop(); select()">Latest</button>
        </div>
        <input type="range" min="0" :max="steps.length - 1" :value="index" aria-label="Scrub timeline" :disabled="busy || steps.length < 2" @change="scrub">
        <div class="row">
          <button :disabled="busy || index <= 0" aria-label="Previous frame" @click="show(steps[index - 1]!)">‹</button>
          <button :disabled="busy || steps.length < 2" class="solid" @click="playing ? pause() : play()">{{ playing ? 'Pause' : 'Play' }}</button>
          <button :disabled="busy || index >= steps.length - 1" aria-label="Next frame" @click="show(steps[index + 1]!)">›</button>
          <select v-model.number="speed" aria-label="Playback speed">
            <option v-for="s in [0.5, 1, 2, 4]" :key="s" :value="s">{{ s }}×</option>
          </select>
          <button :disabled="busy" @click="show(selected)">Preview</button>
        </div>
        <div class="min-w-0 rounded bg-muted p-2">
          <div class="text-muted">{{ selected.name }} · {{ stamp(selected) }}</div>
          <b>{{ selected.title }}</b>
          <details v-if="selected.edits.length" class="mt-1">
            <summary>{{ selected.edits.length }} tracked fields</summary>
            <div class="scroll-thin max-h-24 overflow-y-auto font-mono text-[11px]">
              <div v-for="(edit, i) in selected.edits" :key="i">{{ edit }}</div>
            </div>
          </details>
          <p v-if="preview && run.error" class="mt-1 text-error">{{ run.error.message }}</p>
          <p v-else-if="preview && run.running" class="text-muted">Rendering…</p>
        </div>
        <div class="row">
          <input v-model.trim="fork" class="flex-1" maxlength="48" placeholder="New branch name" aria-label="New branch name" @keydown.enter.prevent="!busy && !duplicate && switchTo(selected, 'fork')">
          <button :disabled="busy || duplicate" @click="switchTo(selected, 'fork')">Fork point</button>
        </div>
        <p v-if="duplicate" class="text-warning">Choose a unique branch name.</p>
        <div v-if="selected !== head" class="row">
          <button :disabled="busy" @click="review">Merge / replace</button>
          <button :disabled="busy" title="Copy this point into your working branch as a new step" @click="switchTo(selected, 'restore')">Restore copy</button>
        </div>
      </section>
      <HistoryMerge v-if="merge && !preview && selected !== head" :source="selected" :target="head" @close="merge = false" />
      <section>
        <div class="row">
          <strong class="flex-1">3D baseline</strong>
          <button @click="pin(steps[0])">Original</button>
          <button @click="pin(currentPoint())">Set point</button>
          <button v-if="reference" @click="pin()">Clear</button>
        </div>
        <span class="text-muted">{{ reference ? reference.name + ' · ' + reference.title + ' · ' + stamp(reference) : 'No baseline selected' }}</span>
      </section>
      <section>
        <input v-model.trim="search" type="search" aria-label="Filter timeline" placeholder="Find a point, file or parameter">
        <div class="grid min-w-0 grid-cols-1 gap-1">
          <button v-for="f in matches.slice(0, count)" :key="f.id" :aria-pressed="selected === f" class="point" :disabled="busy" @click="inspect(f)">
            <span class="block truncate">{{ f === reference ? '◆ ' : '' }}{{ f.title }}</span>
            <span class="block truncate text-[11px] opacity-75">{{ f.name }} · {{ stamp(f) }}</span>
          </button>
          <button v-if="count < matches.length" @click="count += 30">Older · {{ matches.length - count }}</button>
          <span v-if="!matches.length" class="text-muted">No matches</span>
        </div>
      </section>
      <section v-if="archive.length">
        <strong>Recover another project</strong>
        <div class="row">
          <select v-model="project" aria-label="Saved projects" class="flex-1">
            <option value="">Saved branches…</option>
            <option v-for="f in archive" :key="f.id" :value="f.id">{{ f.data.name }} · {{ f.name }} · {{ stamp(f) }}</option>
          </select>
          <button :disabled="!project || busy" @click="switchTo(book.frames.get(project))">Open</button>
        </div>
      </section>
    </template>
    <p v-else-if="!failed" class="py-3 text-muted">Waiting for project…</p>
  </div>
</template>

<style scoped>
.history { overflow-wrap: anywhere; accent-color: var(--ui-primary); }
.history :deep(section) { display: grid; grid-template-columns: minmax(0, 1fr); gap: 6px; padding: 10px 0; border-bottom: 1px solid var(--ui-border); }
.history :deep(.row) { display: flex; align-items: center; flex-wrap: wrap; gap: 5px; }
.history :deep(:is(button, input:not([type=checkbox], [type=range]), select)) {
  min-width: 0; max-width: 100%; border: 1px solid var(--ui-border-accented); border-radius: 5px;
  padding: 4px 7px; background: var(--ui-bg); line-height: 1.35; min-height: 26px;
}
.history :deep(:is(input:not([type=checkbox]), select).flex-1) { flex-basis: 96px; }
.history :deep(:is(button, select, summary, input[type=range]):not(:disabled)) { cursor: pointer; }
.history :deep(button:hover:enabled) { background: var(--ui-bg-elevated); }
.history :deep(button:is([aria-pressed=true], .solid):enabled) { background: var(--ui-bg-inverted); color: var(--ui-text-inverted); }
.history :deep(:disabled) { opacity: 0.5; }
.history button.point { text-align: left; min-width: 0; }
</style>
