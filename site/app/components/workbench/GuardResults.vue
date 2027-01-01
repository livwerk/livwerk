<script setup lang="ts">
import { computed, ref, watch } from 'vue'
import type { Assessment } from '~/lib/guard'
import type { Finding } from '~/lib/guard/quality'
import { useGuardPanel } from '~/lib/guard/watch'

const props = defineProps<{ report: Assessment }>()
const { run } = useGuardPanel()
const limit = ref(30)
const changes = computed(() => [...props.report.changes].sort((a, b) => +!!b.reason - +!!a.reason))
const lists = computed(() => {
  const q = props.report.quality
  return [
    { label: 'New', items: q.added }, { label: 'Worse', items: q.worsened.map(x => x.after) },
    { label: 'Current', items: q.current }, { label: 'Resolved', items: q.resolved },
  ]
})
const amount = (v: number | null) => v == null ? '—' : String(+v.toPrecision(7))
const vector = (v: number[]) => v.map(amount).join(', ')
function description(f: Finding) {
  const words = [f.kind, f.who, f.with, f.text]
  for (const k of ['deep', 'gap']) if (typeof f[k] === 'number') words.push(k + ' ' + f[k] + ' m')
  if (f.count > 1) words.push('×' + f.count)
  return words.filter(Boolean).join(' · ')
}
watch(() => props.report, () => { limit.value = 30 })
</script>

<template>
  <div class="grid min-w-0 grid-cols-1 gap-3">
    <div class="figure">
      <strong>{{ report.ok ? 'Passed' : 'Blocked' }} · {{ report.changes.length }} changed · {{ report.blocked }} restricted</strong>
      <p>{{ report.before.parts }} → {{ report.after.parts }} parts · {{ report.before.triangles }} → {{ report.after.triangles }} tris</p>
      <p class="text-muted">Protected baseline → checked model</p>
    </div>
    <div v-if="changes.length" class="grid min-w-0 gap-1">
      <details v-for="c in changes.slice(0, limit)" :key="c.id" class="border-b border-muted pb-1">
        <summary>
          <b v-if="c.reason" class="text-error">{{ c.reason }} · </b>{{ c.id }}
          <span class="text-muted"> · {{ c.kinds.join(', ') }}</span>
        </summary>
        <div class="my-1 grid gap-1 ps-2 text-toned">
          <p v-if="c.materialFields.length">Material · {{ c.materialFields.join(', ') }}</p>
          <div v-for="side in (['before', 'after'] as const)" :key="side">
            <template v-if="c[side]">
              <b>{{ side }} · {{ c[side].triangles }} tris</b>
              <p>Size {{ vector(c[side].size) }} m</p>
              <p>Center {{ vector(c[side].center) }} m</p>
            </template>
          </div>
          <button v-if="run.report?.objects.some(o => o.id === c.id)" @click="run.selected = c.id">Select in view</button>
        </div>
      </details>
    </div>
    <div v-if="report.checks.length" class="grid gap-1">
      <strong>Design intent · {{ report.failed }} failed</strong>
      <div v-for="(c, i) in report.checks" :key="i" class="rounded-md bg-muted p-2">
        <b :class="c.ok ? 'text-success' : 'text-error'">{{ i + 1 }} · {{ c.ok ? 'Pass' : 'Fail' }}</b>
        {{ c.rule.metric }} · {{ c.rule.part ?? '*' }} {{ c.rule.axis }} {{ c.rule.other }} {{ c.rule.over }}
        <p class="figure">{{ amount(c.before) }} → {{ amount(c.actual) }} {{ c.unit }}</p>
        <p>Range {{ c.rule.min ?? '−∞' }} … {{ c.rule.max ?? '∞' }}</p>
        <p v-if="c.error" class="text-error">{{ c.error }}</p>
      </div>
    </div>
    <div class="grid gap-1">
      <strong>Quality · {{ report.regressions }} new or worse</strong>
      <p v-if="report.quality.truncated" class="text-warning">Engine findings truncated. Only reported issues were compared.</p>
      <p v-if="!report.quality.current.length">No current findings.</p>
      <template v-for="(list, n) in lists" :key="list.label">
        <details v-if="list.items.length" :open="n < 2">
          <summary>{{ list.label }} · {{ list.items.length }}</summary>
          <div v-for="(f, i) in list.items.slice(0, limit)" :key="i" class="border-b border-muted py-1">
            <p>{{ description(f) }}</p>
            <button v-if="n < 3 && f.file && f.line" @click="run.goto(f.file, f.line)">{{ f.file }}:{{ f.line }}</button>
          </div>
        </details>
      </template>
    </div>
    <button v-if="changes.length > limit || lists.some(list => list.items.length > limit)" @click="limit += 50">Show more</button>
  </div>
</template>
