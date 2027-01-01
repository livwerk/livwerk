<script setup lang="ts">
import { computed } from 'vue'
import { useDesign } from '~/lib/design/session'
import { shown } from '~/lib/design/edits'

const { run, data, part, path, edits, busy, error, blocked, fresh, load, stop, change, undo, clear } = useDesign()
const check = computed(() => data.value?.check)
const counts = computed(() => check.value ? ([['satisfied', check.value.satisfied], ['violated', check.value.violated], ['unresolved', check.value.unresolved], ['not measured', check.value.unchecked]] as const).filter(([, n]) => n) : [])
const quiet = new Set(['kind', 'sources', 'derived'])
const facts = (r: Record<string, unknown>) => Object.entries(r).filter(([k, v]) => !quiet.has(k) && v !== null && typeof v !== 'object').map(([k, v]) => k + ' ' + shown(v)).join(' · ')
const edited = (relation: string, field: string) => edits.value.some(e => e.path === path.value && e.relation === relation && field in e.change)
function enter(relation: string, field: string, e: Event) {
  change(relation, field, (e.target as HTMLInputElement).value)
}
</script>

<template>
  <section class="design scroll-thin h-full min-h-0 overflow-auto p-3 text-xs text-toned" aria-label="Design relations">
    <div class="row">
      <strong class="grow">Relations</strong>
      <button v-if="busy" @click="stop">Stop</button>
      <button v-else :disabled="!!blocked" @click="load">{{ data ? 'Refresh' : 'Read design' }}</button>
    </div>
    <p v-if="blocked" role="status">{{ blocked }}</p>
    <p v-else-if="busy" role="status">Reading the design…</p>
    <p v-if="error" class="text-error" role="alert">{{ error }}</p>
    <p v-if="run.error && edits.length && run.error.message !== error" class="text-error" role="alert">{{ run.error.message }}</p>
    <div v-if="edits.length" class="card space-y-1">
      <div class="row"><strong class="grow">Edits saved with this project · {{ edits.length }}</strong><button @click="clear">Clear all</button></div>
      <div v-for="(e, i) in edits" :key="e.path + e.relation">
        <button class="link" @click="path = e.path">{{ e.path }}</button> {{ e.relation }}
        <div v-for="(v, k) in e.change" :key="k" class="row"><span class="figure grow">{{ k }} = {{ shown(v) }}</span><button :aria-label="'Undo ' + k" @click="undo(i, String(k))">Undo</button></div>
      </div>
    </div>
    <template v-if="data && check">
      <div class="card space-y-1" :class="{ 'opacity-60': !fresh }">
        <strong :class="check.ok ? 'text-success' : 'text-error'">{{ check.ok ? 'Design holds' : 'Design is broken' }}</strong>
        <p class="figure">{{ counts.map(([k, n]) => n + ' ' + k).join(' · ') || 'No relations to check' }}</p>
        <div v-for="(i, n) in check.issues" :key="n">
          <button class="link" @click="path = i.path">{{ i.path }}</button>
          <p>{{ i.message || i.relation + ': ' + i.reason }}</p>
        </div>
      </div>
      <select v-model="path" class="w-full" aria-label="Design part">
        <option v-for="p in data.parts" :key="p.path" :value="p.path">{{ p.path }}</option>
      </select>
      <template v-if="part">
        <p v-if="!Object.keys(part.editable).length" class="text-muted">Nothing to edit here. Its size and place follow from other parts.</p>
        <fieldset v-for="(fields, relation) in part.editable" :key="relation" class="card space-y-1">
          <legend><strong>{{ relation }}</strong></legend>
          <label v-for="(value, field) in fields" :key="field" class="row">
            <span class="grow"><span :class="{ marked: edited(String(relation), String(field)) }">{{ field }}</span></span>
            <input type="text" class="figure w-36" :value="shown(value)" placeholder="—" :disabled="busy || !fresh || !!blocked" @change="enter(String(relation), String(field), $event)">
          </label>
        </fieldset>
        <div v-if="part.relations.length">
          <strong>Why it is here</strong>
          <div v-for="(r, n) in part.relations" :key="n" class="my-1">
            <p><b>{{ r.kind }}</b> <span class="text-muted">{{ facts(r) }}</span></p>
            <span v-if="r.sources.length">follows <button v-for="s in r.sources" :key="s" class="link" @click="path = s">{{ s }}</button></span>
          </div>
        </div>
      </template>
      <p class="text-muted">Lengths in metres, angles in degrees. Lists use [width, depth]. Everything that follows from a value updates with it.</p>
    </template>
  </section>
</template>

<style scoped>
.design { line-height: 1.45; overflow-wrap: anywhere; }
.design > * + * { margin-top: .65rem; }
.row { display: flex; flex-wrap: wrap; align-items: center; gap: .3rem; }
.card, button, select, input { border: 1px solid var(--ui-border); border-radius: .375rem; padding: .3rem .45rem; }
.card { padding: .5rem; }
strong, b, button, select, input { color: var(--ui-text-highlighted); }
button, select, input { background: var(--ui-bg); }
button, select { cursor: pointer; }
button:hover:not(:disabled) { border-color: currentColor; }
button:disabled, input:disabled { cursor: default; opacity: .5; }
button.link { padding: 0; border: 0; background: none; text-decoration: underline; color: var(--ui-text-muted); text-align: left; margin-inline-end: .3rem; }
legend { padding-inline: .25rem; }
</style>
