<script setup lang="ts">
import { computed, ref } from 'vue'
import { axes, metrics, paired, usesAxis, type Metric, type Rule, type Axis } from '~/lib/guard/policy'
import { useGuardPanel } from '~/lib/guard/watch'

const props = defineProps<{ selected: string }>()
const { draft } = useGuardPanel()
const labels: Record<Metric, string> = {
  size: 'Dimension (m)', ratio: 'Dimension ratio', gap: 'Signed gap (m)', mate: 'Mate faces (m)',
  fit: 'Fit inside (m)', align: 'Center alignment (m)', triangles: 'Triangle count', parts: 'Part count',
}
const hint: Record<Metric, string> = {
  size: 'Span along the selected axis.', ratio: 'First span divided by the second. Leave B blank for the same part.',
  gap: 'Nearest distance between boxes. Negative inside; zero at contact.',
  mate: 'B min − A max on this axis. Requires overlap on both other axes. Use ± tolerance around zero.',
  fit: 'Smallest inset of A inside B. Set a minimum of 0 for containment.',
  align: 'Absolute center offset. Set a small maximum to keep centers aligned.',
  triangles: 'Exported triangles including instances.', parts: 'Matching mesh IDs. Set a minimum of 1 to require a part.',
}
const metric = ref<Metric>('size'), axis = ref<Axis>('x'), over = ref<Axis>('y')
const a = ref(props.selected), b = ref('')
const min = ref(''), max = ref('')
const error = computed(() => {
  if (paired(metric.value) && (!a.value.trim() || !b.value.trim() || a.value.trim() === b.value.trim())) return 'Choose two different parts.'
  if (!min.value && !max.value) return 'Set at least one limit.'
  if (min.value && max.value && Number(min.value) > Number(max.value)) return 'Minimum exceeds maximum.'
  return ''
})
function add() {
  if (error.value) return
  const m = metric.value
  const rule: Rule = { metric: m }
  if (a.value.trim()) rule.part = a.value.trim()
  if (paired(m) || (m === 'ratio' && b.value.trim())) rule.other = b.value.trim()
  if (usesAxis(m)) rule.axis = axis.value
  if (m === 'ratio') rule.over = over.value
  if (min.value) rule.min = Number(min.value)
  if (max.value) rule.max = Number(max.value)
  draft.value.rules ??= []
  draft.value.rules.push(rule)
  min.value = max.value = ''
}
</script>

<template>
  <div class="grid min-w-0 grid-cols-1 gap-2">
    <strong>Design intent</strong>
    <p class="text-muted">World bounding boxes, not surface tests. Limits are inclusive. Allow for floating-point rounding.</p>
    <div v-for="(r, i) in draft.rules" :key="i" class="flex items-start gap-1 rounded-md bg-muted p-2">
      <div class="me-auto grid gap-0.5">
        <strong>{{ i + 1 }} · {{ labels[r.metric] }}</strong>
        <span>{{ r.part || '*' }} {{ r.axis }} <template v-if="r.other || r.over">→ {{ r.other || r.part || '*' }} {{ r.over }}</template></span>
        <span class="figure">{{ r.min ?? '−∞' }} … {{ r.max ?? '∞' }}</span>
      </div>
      <button :aria-label="'Remove rule ' + (i + 1)" @click="draft.rules?.splice(i, 1)">×</button>
    </div>
    <select v-model="metric" aria-label="Measurement">
      <option v-for="m in metrics" :key="m" :value="m">{{ labels[m] }}</option>
    </select>
    <p>{{ hint[metric] }}</p>
    <div class="flex gap-1">
      <input v-model="a" list="guard-parts" :placeholder="paired(metric) ? 'Part A' : 'Part A · all by default'" aria-label="Part A">
      <select v-if="usesAxis(metric)" v-model="axis" style="width: 4rem" aria-label="Axis"><option v-for="k in axes" :key="k">{{ k }}</option></select>
    </div>
    <div v-if="paired(metric) || metric === 'ratio'" class="flex gap-1">
      <input v-model="b" list="guard-parts" placeholder="Part B" aria-label="Part B">
      <select v-if="metric === 'ratio'" v-model="over" style="width: 4rem" aria-label="Divisor axis"><option v-for="k in axes" :key="k">{{ k }}</option></select>
    </div>
    <div class="grid grid-cols-2 gap-1">
      <input :value="min" type="number" step="any" placeholder="Minimum" aria-label="Minimum" @input="min = ($event.target as HTMLInputElement).value">
      <input :value="max" type="number" step="any" placeholder="Maximum" aria-label="Maximum" @input="max = ($event.target as HTMLInputElement).value">
    </div>
    <span v-if="error" class="text-muted">{{ error }}</span>
    <button :disabled="!!error" @click="add">Add rule</button>
  </div>
</template>
