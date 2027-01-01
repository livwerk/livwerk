<script setup lang="ts">
import { computed, ref, shallowRef, watch } from 'vue'
import { useHistory } from '~/lib/history/record'
import { applyChanges, differences, type Change } from '~/lib/history/merge'
import { stamp, type Frame } from '~/lib/history/frames'
import HistoryRange from './HistoryRange.vue'

const props = defineProps<{ source: Frame, target: Frame }>()
const emit = defineEmits<{ close: [] }>()
const { book, commit, pending, busy } = useHistory()
const ancestor = computed(() => book.common(props.target, props.source))
const mode = ref<'merge' | 'replace' | 'range'>(ancestor.value === props.source ? 'replace' : 'merge')
const ours = computed(() => book.project(props.target))
const list = computed(() => mode.value === 'range' ? [] : differences(mode.value === 'merge' ? book.project(ancestor.value) : ours.value, ours.value, book.project(props.source)))
const conflicts = computed(() => list.value.filter(d => d.conflict).length)
const picked = shallowRef(new Set<Change>())
const query = ref('')
const onlyConflicts = ref(false)
const limit = ref(60)
const filtered = computed(() => list.value.filter(d => (!onlyConflicts.value || d.conflict)
  && (!query.value || [d.key, d.context, d.mine, d.theirs].some(txt => String(txt ?? '').toLowerCase().includes(query.value.toLowerCase())))))
const groups = computed(() => {
  const groups = new Map<string, Change[]>()
  for (const d of filtered.value.slice(0, limit.value)) {
    const title = d.type === 'File' ? 'File · ' + d.key : d.type === 'Entry' ? 'Project' : 'Parameters'
    if (!groups.has(title)) groups.set(title, [])
    groups.get(title)!.push(d)
  }
  return [...groups.entries()]
})
const selected = computed(() => list.value.filter(d => picked.value.has(d)))
const result = computed(() => selected.value.length ? applyChanges(ours.value, selected.value) : null)
watch(list, () => {
  picked.value = new Set()
  onlyConflicts.value = false
  query.value = ''
})
watch(filtered, () => { limit.value = 60 })

function choose(items: Change[], on = true) {
  const next = new Set(picked.value)
  for (const item of items) {
    if (on) next.add(item)
    else next.delete(item)
  }
  picked.value = next
}

function show(d: Change, side: 'before' | 'mine' | 'theirs') {
  const value = d[side]
  if (value === undefined) return '∅ absent'
  if (d.type === 'Parameter') return JSON.stringify(value)
  return String(value) || (d.offset !== undefined ? '∅' : '(empty file)')
}

async function apply() {
  if (!result.value || pending.value) return
  const full = mode.value === 'merge' && list.value.length === selected.value.length
  const title = (mode.value === 'merge' ? 'Merge' : 'Replace') + ' · ' + props.source.name + ' · ' + selected.value.length + '/' + list.value.length
  if (await commit(ours.value, result.value, title, props.source.id, full ? props.source.id : '')) emit('close')
}
</script>

<template>
  <section class="grid min-w-0 gap-2">
    <div class="row">
      <strong class="min-w-0 flex-1">{{ source.name }} → {{ target.name }}</strong>
      <button @click="emit('close')">Close</button>
    </div>
    <div class="row">
      <button :aria-pressed="mode === 'merge'" @click="mode = 'merge'">Merge changes</button>
      <button :aria-pressed="mode === 'replace'" @click="mode = 'replace'">Replace areas</button>
      <button :aria-pressed="mode === 'range'" @click="mode = 'range'">Line range</button>
    </div>
    <HistoryRange v-if="mode === 'range'" :key="target.id + source.id" :source="source" :target="target" @close="emit('close')" />
    <template v-else>
      <p v-if="mode === 'merge'" class="text-muted">Only changes since {{ ancestor.name }} · {{ stamp(ancestor) }}. Unchecked conflicts keep yours.</p>
      <p v-else class="text-warning">Direct overwrite from the selected point, including local-only edits. No common-base check.</p>
      <div v-if="!list.length" class="text-muted">No incoming changes. {{ mode === 'merge' ? 'Use Replace to bring back older work.' : '' }}</div>
      <template v-else>
        <div class="row">
          <input v-model.trim="query" type="search" placeholder="Filter by file, key or value" aria-label="Filter changes" class="flex-1">
          <button v-if="conflicts" class="text-warning" :aria-pressed="onlyConflicts" @click="onlyConflicts = !onlyConflicts">Conflicts · {{ conflicts }}</button>
        </div>
        <div class="row">
          <button @click="choose(filtered.filter(d => !d.conflict))">{{ mode === 'merge' ? 'All safe' : 'All matches' }}</button>
          <button @click="picked = new Set()">None</button>
          <span class="text-muted">{{ selected.length }}/{{ list.length }} selected</span>
        </div>
        <div class="scroll-thin grid max-h-80 min-w-0 gap-2 overflow-y-auto">
          <div v-for="[title, changes] in groups" :key="title" class="min-w-0">
            <div class="row">
              <strong class="min-w-0 flex-1">{{ title }}</strong>
              <button v-if="changes.length > 1" @click="choose(changes.filter(d => !d.conflict))">{{ mode === 'merge' ? 'Safe here' : 'Take shown' }}</button>
              <button v-if="changes.length > 1" @click="choose(changes, false)">Keep</button>
            </div>
            <div v-for="(d, i) in changes" :key="i" class="mt-1 rounded border border-default p-1.5" :class="{ 'bg-muted': picked.has(d) }">
              <label class="row cursor-pointer">
                <input type="checkbox" :checked="picked.has(d)" @change="choose([d], !picked.has(d))">
                <b v-if="d.conflict" class="text-warning">Conflict</b>
                <span v-if="d.type !== 'File'">{{ d.key }}</span>
                <span v-else-if="d.line">L{{ d.line }}{{ d.column ? ':' + d.column : '' }}</span>
                <span v-else>{{ d.theirs === undefined ? 'Delete file' : d.mine === undefined ? 'Add file' : 'Replace file' }}</span>
                <span class="ms-auto text-muted">{{ picked.has(d) ? 'Take source' : 'Keep mine' }}</span>
              </label>
              <pre v-if="d.context" class="text-muted">{{ d.context }}</pre>
              <pre v-if="d.conflict" class="text-muted">Base · {{ show(d, 'before') }}</pre>
              <pre class="text-error">− {{ show(d, 'mine') }}</pre>
              <pre class="text-(--code-token-string)">+ {{ show(d, 'theirs') }}</pre>
            </div>
          </div>
          <button v-if="limit < filtered.length" @click="limit += 60">More · {{ filtered.length - limit }}</button>
          <span v-if="!filtered.length" class="text-muted">No matches</span>
        </div>
        <p v-if="pending" class="text-warning">Editing in progress. Choices reset when the target changes.</p>
        <p v-else-if="selected.length && !result" class="text-warning">The entry file would be missing. Include its new path and content.</p>
        <button class="solid" :disabled="!result || busy || pending" @click="apply">Apply {{ selected.length }} to {{ target.name }} &amp; run</button>
      </template>
    </template>
  </section>
</template>

<style scoped>
pre { font-size: 11px; white-space: pre-wrap; overflow-wrap: anywhere; max-height: 7em; overflow: auto; margin-top: 3px; }
</style>
