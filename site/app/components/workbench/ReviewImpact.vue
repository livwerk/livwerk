<script setup lang="ts">
import { computed, ref, watch } from 'vue'
import { useProject } from '~/stores/project'
import { useRun } from '~/stores/run'
import { plain, type Project } from '~/lib/project'
import { initial, controlOf, longHex } from '~/lib/params'
import type { ForgeVar } from '~/forge'

const props = defineProps<{ ready: boolean; proposed: boolean; canApply: boolean }>()
const emit = defineEmits<{ preview: [project?: Project]; apply: [] }>()
const files = useProject(), run = useRun()
const params = computed(() => run.report?.params ?? [])
const fileMode = ref(!params.value.length)
const name = ref('')
const path = ref(files.active)
const text = ref('')
const value = ref<ForgeVar>('')
const param = computed(() => params.value.find(p => p.name === name.value) ?? params.value[0])
const kind = computed(() => param.value && controlOf(param.value))
const original = computed(() => param.value && (files.project.vars[param.value.name] ?? param.value.value))
const source = computed(() => files.project.files[path.value])
const valid = computed(() => {
  if (fileMode.value) return source.value !== undefined && source.value !== text.value
  const p = param.value, v = value.value
  if (!p || original.value === v) return false
  if (typeof original.value === 'number') return typeof v === 'number' && Number.isFinite(v) && v >= (p.min ?? -Infinity) && v <= (p.max ?? Infinity)
  return true
})
watch(original, v => { value.value = v ?? '' }, { immediate: true })
watch(param, p => {
  if (p) name.value = p.name
  else fileMode.value = true
  value.value = original.value ?? ''
}, { immediate: true })
watch([path, source], ([, v]) => { text.value = v ?? '' }, { immediate: true })
watch([fileMode, name, path, text, value], () => { if (props.proposed) emit('preview') })

function propose() {
  if (!props.ready || !valid.value) return
  const p = plain(files.project)
  if (fileMode.value) p.files[path.value] = text.value
  else if (param.value) {
    if (initial(param.value) === value.value) delete p.vars[name.value]
    else p.vars[name.value] = value.value
  }
  emit('preview', p)
}
</script>

<template>
  <form class="grid min-w-0 grid-cols-1 gap-2" @submit.prevent="propose">
    <div class="flex flex-wrap gap-1">
      <button type="button" :aria-pressed="!fileMode" :disabled="!params.length" @click="fileMode = false">Parameter</button>
      <button type="button" :aria-pressed="fileMode" @click="fileMode = true">File draft</button>
    </div>
    <template v-if="fileMode">
      <select v-model="path" aria-label="File to preview">
        <option v-for="key in files.paths" :key="key">{{ key }}</option>
      </select>
      <textarea v-model="text" aria-label="Proposed file contents" spellcheck="false" rows="8" wrap="off" class="figure resize-y" />
    </template>
    <template v-else-if="param">
      <select v-model="name" aria-label="Parameter">
        <option v-for="p in params" :key="p.name" :value="p.name">{{ p.name }}{{ p.note ? ' · ' + p.note : '' }}</option>
      </select>
      <div class="flex items-center gap-2">
        <span class="figure max-w-1/2 truncate">{{ original }}</span><span>→</span>
        <select v-if="kind === 'choice'" v-model="value" aria-label="Proposed choice">
          <option v-for="(opt, i) in param.of" :key="i" :value="opt">{{ opt }}</option>
        </select>
        <select v-else-if="kind === 'switch'" v-model="value" aria-label="Proposed switch">
          <option :value="true">true</option><option :value="false">false</option>
        </select>
        <input v-else-if="typeof original === 'number'" v-model.number="value" type="number" aria-label="Proposed number" :min="param.min" :max="param.max" :step="param.step ?? 'any'">
        <input v-else-if="kind === 'color'" type="color" :value="longHex(value)" aria-label="Proposed color" @input="value = ($event.target as HTMLInputElement).value">
        <input v-else v-model="value" aria-label="Proposed text">
      </div>
    </template>
    <p class="text-muted">Preview runs a copy. Only Apply changes the project and pins the previous build.</p>
    <div class="flex flex-wrap gap-1">
      <button v-if="!proposed" type="submit" class="primary" :disabled="!ready || !valid">Preview impact</button>
      <template v-else>
        <button type="button" class="primary" :disabled="!canApply || !valid" @click="emit('apply')">Apply &amp; run</button>
        <button type="button" @click="emit('preview')">Cancel</button>
      </template>
    </div>
  </form>
</template>
