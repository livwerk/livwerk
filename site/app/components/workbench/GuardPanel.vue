<script setup lang="ts">
import { computed, ref, watch } from 'vue'
import { useGuardPanel } from '~/lib/guard/watch'
import { parsePolicy } from '~/lib/guard/policy'
import GuardRules from './GuardRules.vue'
import GuardResults from './GuardResults.vue'

const { run, files, pin, arming, safe, protect, disable, full, apply, restore, ids, draft, policy, changed, report, error } = useGuardPanel()
const tabs = ['Scope', 'Rules', 'Results', 'JSON'] as const
const tab = ref<typeof tabs[number]>('Scope')
const part = ref('')
const json = ref(''), feedback = ref('')
const guarding = computed(() => arming.value || !!pin.value)
const issue = computed(() => error.value || run.error?.message)
const state = computed(() => {
  if (arming.value) return 'Protecting…'
  if (!pin.value) return 'Off'
  if (run.running) return 'Building…'
  if (run.target) return 'Isolated preview'
  if (issue.value) return 'Blocked'
  if (!report.value) return 'Not checked'
  return report.value.ok ? 'Passed' : 'Blocked'
})
const parts = computed(() => [...new Set([...ids.value, ...(report.value?.changes.map(c => c.id) ?? [])])])
const target = computed(() => part.value.trim())
const quality = computed({
  get: () => draft.value.quality ?? 'new',
  set: (mode: NonNullable<typeof policy.value.quality>) => { draft.value.quality = mode },
})
const only = computed({
  get: () => !!draft.value.only,
  set: use => {
    if (use) draft.value.only = []
    else delete draft.value.only
  },
})
function add(mode: 'only' | 'freeze') {
  const list: string[] = draft.value[mode] ??= []
  if (target.value && !list.includes(target.value)) list.push(target.value)
}
function resetDraft() {
  draft.value = parsePolicy(policy.value)
  showPolicy()
}
function showPolicy() {
  json.value = JSON.stringify(draft.value, null, 2)
  feedback.value = ''
}
function load() {
  try {
    draft.value = parsePolicy(JSON.parse(json.value))
    feedback.value = 'Loaded into draft. Apply to activate.'
  } catch (e) { feedback.value = String(e) }
}
async function copy(text: string) {
  try {
    await navigator.clipboard.writeText(text)
    feedback.value = 'Copied.'
  } catch { feedback.value = 'Select the JSON and copy manually.' }
}
function rollback(last: boolean) {
  const to = last ? safe.value : pin.value?.project
  if (to && window.confirm('Replace all working files, entry and parameters with the ' + (last ? 'last passed version' : 'protected baseline') + '?')) void restore(to)
}
function stop() {
  if (window.confirm('Remove Guard, its rules and both restore points?')) disable()
}
watch(pin, () => {
  tab.value = 'Scope'
  part.value = run.selected
  feedback.value = ''
  json.value = ''
})
watch(() => run.selected, id => { if (id) part.value = id })
watch(tab, to => { if (to === 'JSON') showPolicy() })
</script>

<template>
  <section aria-label="Guard" class="guard grid min-w-0 grid-cols-1 gap-3 px-3 pb-4 text-xs">
    <header class="sticky top-0 z-10 grid gap-2 border-b border-default bg-default py-2">
      <div class="flex flex-wrap items-center gap-1.5" role="status">
        <UIcon :name="guarding ? 'i-lucide-shield-check' : 'i-lucide-shield'" class="size-4" />
        <strong class="me-auto">Guard</strong>
        <span :class="{ 'text-error': state === 'Blocked', 'text-success': state === 'Passed' }">{{ state }}</span>
        <button v-if="pin" :disabled="run.running || changed" @click="full()">Check</button>
      </div>
      <template v-if="pin">
        <nav class="flex flex-wrap gap-1">
          <button v-for="t in tabs" :key="t" class="grow" :aria-pressed="tab === t" @click="tab = t">{{ t }}</button>
        </nav>
        <div v-if="changed" class="flex flex-wrap items-center gap-1">
          <span class="me-auto text-warning">Draft not active</span>
          <button @click="resetDraft">Discard</button>
          <button class="primary" :disabled="run.running" @click="apply()">Apply &amp; check</button>
        </div>
      </template>
    </header>
    <p v-if="issue" role="alert" class="max-h-28 overflow-auto whitespace-pre-wrap text-error">{{ issue }}</p>
    <template v-if="!pin">
      <p>Start from a model you trust. Guard compares full builds and GLB exports against it, including edits by AI.</p>
      <p class="text-muted">New quality findings block by default. Your source stays editable. Protection lasts until you open another project or leave this session.</p>
      <p v-if="run.villa">The Villa viewer is not supported.</p>
      <button v-else-if="run.target" :disabled="run.running" @click="full()">Return to full scene</button>
      <button v-else class="primary" :disabled="!files.loaded || run.running || arming" @click="protect">Protect current source</button>
    </template>
    <template v-else>
      <datalist id="guard-parts"><option v-for="id in parts.slice(0, 1500)" :key="id" :value="id" /></datalist>
      <p v-if="run.target" class="text-warning">Isolated previews are not accepted builds. Check to return to the full scene.</p>
      <template v-if="tab === 'Scope'">
        <div class="grid gap-1.5">
          <strong>Editable parts</strong>
          <input v-model="part" list="guard-parts" placeholder="Part ID or group.*" aria-label="Target part">
          <div class="flex flex-wrap gap-1">
            <button :disabled="!target" @click="add('only')">Add to only</button>
            <button :disabled="!target" @click="add('freeze')">Freeze</button>
            <button v-if="run.selected" @click="part = run.selected">Use selected</button>
          </div>
          <p class="text-muted">Exact IDs, group.* for a group and descendants, * for all. Includes additions and removals. Frozen IDs win.</p>
          <label><input v-model="only" type="checkbox"> Only allow listed parts</label>
          <small v-if="only && !draft.only?.length">Empty list: no changes allowed.</small>
          <div v-for="mode in (['only', 'freeze'] as const)" :key="mode" class="flex flex-wrap items-center gap-1">
            <template v-if="draft[mode]?.length">
              <span class="text-muted">{{ mode === 'only' ? 'Only' : 'Frozen' }}</span>
              <button v-for="(id, i) in draft[mode]" :key="id" :aria-label="'Remove ' + id" @click="draft[mode]?.splice(i, 1)">{{ id }} ×</button>
            </template>
          </div>
        </div>
        <div class="grid gap-1.5">
          <strong>Model quality</strong>
          <select v-model="quality" aria-label="Quality policy">
            <option value="new">Block new or worse findings</option>
            <option value="all">Block every finding</option>
            <option value="report">Report only</option>
          </select>
          <p class="text-muted">Checks engine issues, mesh problems and warnings. Empty models and invalid bounds always fail.</p>
        </div>
      </template>
      <GuardRules v-else-if="tab === 'Rules'" :selected="target" />
      <GuardResults v-else-if="tab === 'Results' && report" :report="report" />
      <p v-else-if="tab === 'Results'">Check the full model for a current report.</p>
      <template v-else>
        <strong>Policy draft</strong>
        <textarea v-model="json" rows="8" aria-label="Policy JSON" spellcheck="false" class="font-mono" />
        <div class="flex flex-wrap gap-1"><button @click="load">Load JSON</button><button @click="copy(json)">Copy</button><button @click="showPolicy">Show draft</button></div>
        <p v-if="feedback" role="status">{{ feedback }}</p>
        <template v-if="report">
          <button @click="copy(JSON.stringify(report, null, 2))">Copy active report</button>
          <textarea readonly rows="6" aria-label="Report JSON" class="font-mono" :value="JSON.stringify(report, null, 2)" />
        </template>
        <p class="text-muted">Browser API: window.livwerkGuard.status() or await window.livwerkGuard.audit({ before, after, policy }) with two full projects.</p>
      </template>
      <footer class="grid gap-1.5 border-t border-default pt-2">
        <span class="text-muted">Baseline · {{ ids.length }} parts · {{ new Date(pin.at).toLocaleTimeString('en-US') }}</span>
        <div class="flex flex-wrap gap-1">
          <button @click="rollback(false)">Restore baseline</button>
          <button v-if="safe && safe !== pin.project" @click="rollback(true)">Restore last pass</button>
          <button class="text-error" @click="stop">Turn off</button>
        </div>
        <p class="text-muted">Session only. Applying rules clears the last pass, not the baseline.</p>
      </footer>
    </template>
  </section>
</template>

<style scoped>
.guard { line-height: 1.5; overflow-wrap: anywhere; }
.guard :deep(button), .guard :deep(input:not([type=checkbox])), .guard :deep(select), .guard :deep(textarea) {
  min-width: 0; max-width: 100%; padding: 4px 7px; border: 1px solid var(--ui-border); border-radius: 5px; background: var(--sheet);
}
.guard :deep(input:not([type=checkbox])), .guard :deep(select), .guard :deep(textarea) { width: 100%; }
.guard :deep(button), .guard :deep(summary), .guard :deep(select), label { cursor: pointer; }
.guard :deep(button:hover:not(:disabled)) { border-color: var(--ui-text-muted); }
.guard :deep(button:disabled) { opacity: .5; cursor: default; }
.guard :deep(button[aria-pressed=true]) { background: var(--ui-bg-inverted); color: var(--ui-text-inverted); }
.guard :deep(button.primary) { background: var(--mark); color: var(--on-mark); }
</style>
