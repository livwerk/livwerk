<script setup lang="ts">
import { computed, reactive } from 'vue'
import { useProject } from '~/stores/project'
import { useRun } from '~/stores/run'
import { useHistory } from '~/lib/history/record'
import type { Frame } from '~/lib/history/frames'

const props = defineProps<{ source: Frame, target: Frame }>()
const emit = defineEmits<{ close: [] }>()
const { book, busy, pending, commit } = useHistory()
const run = useRun()
const files = useProject()
const source = book.project(props.source)
const target = book.project(props.target)
const picked = computed(() => !run.stale && !run.running && !run.error && run.selected ? run.report?.lines[run.selected] : undefined)
const start = Object.hasOwn(target.files, files.active) ? files.active : target.entry
const rows = reactive([
  { name: 'From source', path: Object.hasOwn(source.files, start) ? start : source.entry, first: 1, last: 1 },
  { name: 'Replace in work', path: start, first: 1, last: 1 },
])
const sides = [source, target]
const lines = computed(() => rows.map((r, i) => sides[i]!.files[r.path]!.split('\n')))
const valid = computed(() => rows.every((r, i) => Number.isInteger(r.first) && Number.isInteger(r.last)
  && r.first > 0 && r.last >= r.first && r.last <= lines.value[i]!.length))
const spans = computed(() => rows.map((r, i) => lines.value[i]!.slice(r.first - 1, r.last)))
const next = computed(() => {
  if (!valid.value) return
  const dst = rows[1]!
  const text = [...lines.value[1]!.slice(0, dst.first - 1), ...spans.value[0]!, ...lines.value[1]!.slice(dst.last)].join('\n')
  if (text === target.files[dst.path]) return
  return { ...target, files: { ...target.files, [dst.path]: text } }
})

function locate() {
  const at = picked.value
  if (!at) return
  rows.forEach((row, i) => {
    if (!Object.hasOwn(sides[i]!.files, at.file)) return
    row.path = at.file
    row.first = row.last = Math.min(lines.value[i]!.length, Math.max(1, at.line))
  })
}

async function apply() {
  const dst = rows[1]!
  if (next.value && !pending.value && await commit(target, next.value, 'Replace · ' + dst.path + ':' + dst.first + '–' + dst.last, props.source.id)) emit('close')
}
</script>

<template>
  <p class="text-warning">Copy whole lines directly, without a merge check. Verify both ranges.</p>
  <button v-if="picked" @click="locate">Start at selected part · {{ run.selected }}</button>
  <div v-for="(row, i) in rows" :key="i" class="grid min-w-0 gap-1">
    <b>{{ row.name }}</b>
    <select v-model="row.path" :aria-label="row.name + ' file'" @change="row.first = row.last = 1">
      <option v-for="path in Object.keys(sides[i]!.files).sort()" :key="path" :value="path">{{ path }}</option>
    </select>
    <div class="row">
      <input v-model.number="row.first" type="number" min="1" :max="lines[i]!.length" class="w-16" :aria-label="row.name + ' first line'">
      to
      <input v-model.number="row.last" type="number" min="1" :max="lines[i]!.length" class="w-16" :aria-label="row.name + ' last line'">
      / {{ lines[i]!.length }}
    </div>
    <pre class="scroll-thin max-h-28 min-w-0 overflow-auto rounded bg-muted p-1.5 text-[11px]">{{ spans[i]!.join('\n') }}</pre>
  </div>
  <p v-if="!valid" class="text-warning">Enter valid line numbers, first to last.</p>
  <p v-else-if="!next" class="text-muted">Identical lines.</p>
  <button :disabled="!next || busy || pending" class="solid" @click="apply">Replace lines &amp; run</button>
</template>
