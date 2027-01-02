<script setup lang="ts">
import { useRun } from '~/stores/run'

const tool = defineModel<string>({ required: true })
const run = useRun()
const modules = import.meta.glob<import('vue').Component>('../workbench/*Panel.vue', { import: 'default' })
const tools = [
  { id: 'Preview', group: 'Build', label: 'Build & reuse' },
  { id: 'Scene', group: 'Build', label: 'Scene & focus' },
  { id: 'Edit', group: 'Design', label: 'Direct edit' },
  { id: 'Design', group: 'Design', label: 'Design relations' },
  { id: 'Explore', group: 'Design', label: 'Parts & variants' },
  { id: 'Review', group: 'Review', label: 'Compare & profile' },
  { id: 'Guard', group: 'Review', label: 'Rules & protection' },
  { id: 'History', group: 'Project', label: 'Branches & replay' },
  { id: 'Team', group: 'Project', label: 'Collaboration' },
  { id: 'Assets', group: 'Library', label: 'Asset library' },
  { id: 'Reverse', group: 'Library', label: 'Model import' },
].flatMap((item) => {
  const load = modules['../workbench/' + item.id + 'Panel.vue']
  return load ? [{ ...item, panel: defineAsyncComponent(load) }] : []
})
const groups = [...new Set(tools.map((t) => t.group))].map((name) => ({ name, items: tools.filter((t) => t.group === name) }))
const current = computed(() => tools.find((t) => t.id === tool.value) ?? tools[0]!)
if (tool.value !== current.value.id) tool.value = current.value.id
const failure = ref('')
const attempt = ref(0)
function retry() {
  failure.value = ''
  attempt.value++
}
watch(tool, retry)
onErrorCaptured((e) => {
  failure.value = e instanceof Error ? e.message : String(e)
  return false
})
</script>

<template>
  <section class="flex h-full min-h-0 flex-col text-sm">
    <header class="flex shrink-0 items-center gap-3 border-b border-muted px-3 py-1.5">
      <label class="relative inline-flex min-w-0 shrink-0 items-center rounded-md border border-default bg-elevated">
        <select v-model="tool" aria-label="Tool" class="cursor-pointer appearance-none rounded-md py-1 ps-2 pe-7 text-xs font-semibold text-highlighted">
          <optgroup v-for="g in groups" :key="g.name" :label="g.name" class="bg-default">
            <option v-for="item in g.items" :key="item.id" :value="item.id">{{ item.label }}</option>
          </optgroup>
        </select>
        <UIcon name="i-lucide-chevron-down" class="pointer-events-none absolute end-2 size-3.5" />
      </label>
      <span v-if="run.selected" class="figure min-w-0 truncate text-xs text-toned" :title="run.selected">{{ run.selected }}</span>
      <span v-else-if="run.report" class="truncate text-xs text-muted">{{ run.report.objects.length.toLocaleString() }} objects</span>
    </header>
    <div class="scroll-thin min-h-0 flex-1 overflow-auto" @drop.stop>
      <p v-if="failure" role="alert" class="p-3 text-sm text-error">{{ failure }} <button type="button" class="cursor-pointer underline" @click="retry">Retry</button></p>
      <Suspense v-else :key="attempt" :timeout="0">
        <component :is="current.panel" :key="current.id" />
        <template #fallback><p role="status" class="p-4 text-muted">Loading {{ current.label }}…</p></template>
      </Suspense>
    </div>
  </section>
</template>
