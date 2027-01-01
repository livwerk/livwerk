<script setup lang="ts">
import { computed, ref, watch } from 'vue'
import { useExplore } from '~/lib/explore/session'
import { topic } from '~/lib/explore'
import type { Position } from '~/lib/explore/source'

const { run, answer, trace, choices, results, shown, strength, busy, error, issue, note, blocked, canRestore, inspect, build, stop, original, adopt, restore } = useExplore()
const tabs = ['Why','Controls','Links','Impact','Resize','Variants'] as const
const tab = ref<typeof tabs[number]>('Why')
const query = ref(''), hint = ref('')
const checked = computed(() => Object.keys(results.value).length)
const list = computed(() => choices.value.map(v => ({ v, result:results.value[v.key] })))
const links = computed(() => [
  {title:'Depends on', rows:answer.value?.inputs ?? []},
  {title:'Used by', rows:answer.value?.dependents ?? []},
])
const indirect = computed(() => [
  {title:'Indirect inputs', rows:answer.value?.upstream ?? []},
  {title:'Indirect dependents', rows:answer.value?.downstream ?? []},
])
const size = (dims: number[]) => dims.map(n => +(n * 1000).toFixed(2)).join(' × ') + ' mm'
const value = (v: unknown) => typeof v === 'number' ? +v.toPrecision(6) : Array.isArray(v) ? v.join(', ') : String(v ?? '—')
const location = (p: Position) => p.file + ':' + p.line
function jump(p?: Position) { if (p) run.goto(p.file,p.line,p.column,true) }
function ask() {
  if (busy.value && trace.value) return
  const next = topic(query.value)
  if (next) tab.value = next
  hint.value = next ? '' : 'Try “What drives it?” or choose a topic.'
}
watch(tab, () => {
  if (tab.value !== 'Variants') original()
  hint.value = ''
})
watch(() => run.selected, () => { hint.value = query.value = '' })
async function copy() {
  const data = {answer:answer.value, strength:strength.value, choices:choices.value, results:results.value, preview:shown.value?.key}
  try {
    await navigator.clipboard.writeText(JSON.stringify(data,null,2))
    hint.value = 'Copied answers and proposals with source excerpts.'
  } catch { hint.value = 'Clipboard unavailable.' }
}
</script>

<template>
  <section class="explore scroll-thin h-full min-h-0 overflow-auto p-3 text-xs text-toned" aria-label="Explore selection">
    <div class="row">
      <strong class="grow">Explore</strong>
      <button v-if="answer" title="Includes source excerpts" @click="copy">Copy JSON</button>
      <button :disabled="!canRestore" title="Undo the last adoption if the project is unchanged" @click="restore">Restore</button>
    </div>
    <p v-if="note" role="status">{{ note }}</p>
    <p v-if="blocked" role="status">{{ blocked }}</p>
    <template v-else>
      <select v-model="run.selected" aria-label="Explore part" class="w-full">
        <option value="">Pick a part here or in the viewport</option>
        <option v-for="part in run.report?.objects" :key="part.id" :value="part.id">{{ part.id }}</option>
      </select>
      <p v-if="!run.selected">Select a part to trace its inputs, check dependencies and try local shape changes.</p>
      <div v-if="busy" class="row" role="status">
        <span class="grow">{{ busy }}</span><button @click="stop">Stop</button>
      </div>
      <p v-if="error" class="text-error" role="alert">{{ error }}</p>
      <p v-if="issue" class="text-muted" role="status">{{ issue }}</p>
      <button v-if="answer && !busy && !trace && !issue" @click="inspect">Trace with local Forge</button>
      <template v-if="answer">
        <div>
          <strong>{{ answer.path }}</strong>
          <p v-if="!trace" class="text-muted">Source estimate · not verified</p>
          <p class="figure text-muted">{{ answer.shape }} · {{ answer.triangles }} tris</p>
          <p class="figure">{{ size(answer.size) }}</p>
          <button v-if="answer.source" class="link" @click="jump(answer?.source)">{{ location(answer.source) }}</button>
        </div>
        <form class="flex gap-1" @submit.prevent="ask">
          <input v-model.trim="query" type="text" class="min-w-0 grow" placeholder="Why is it here?" maxlength="200" aria-label="Ask by keyword" @input="hint = ''">
          <button type="submit" :disabled="!query || (!!busy && !!trace)">Ask</button>
        </form>
        <p v-if="hint" role="status">{{ hint }}</p>
        <nav class="row" aria-label="Explore topics">
          <button v-for="k in tabs" :key="k" :aria-pressed="k === tab" :disabled="!!busy && !!trace" @click="tab = k">{{ k }}</button>
        </nav>
        <template v-if="tab === 'Why'">
          <p>{{ answer.why }}</p>
          <p v-if="answer.owner">Owner · {{ answer.ownerTitle || answer.owner.part }} {{ answer.owner.path }}</p>
          <p v-if="answer.slot">Slot · {{ answer.slot.part }} / {{ answer.slot.name }}</p>
          <p v-if="answer.tags?.length">Tags · {{ answer.tags.join(', ') }}</p>
          <div v-if="answer.source">
            <strong>Source {{ answer.binding ? '· ' + answer.binding : '' }}</strong>
            <pre>{{ answer.source.code }}</pre>
            <div v-for="e in answer.edits" :key="e.line + ':' + e.column">
              <button class="link" @click="jump(e)">{{ location(e) }}</button><pre>{{ e.code }}</pre>
            </div>
          </div>
          <p v-if="answer.siblings.length">Same constructor · {{ answer.siblings.length }} other parts</p>
        </template>
        <template v-else-if="tab === 'Controls'">
          <p v-if="!answer.controls.length">No exposed parameter traced here. Check Resize for local dimensions.</p>
          <div v-for="c in answer.controls" :key="c.name" class="card">
            <div class="row">
              <strong>{{ c.name }} · {{ value(c.value) }} {{ c.unit }}</strong>
              <span class="text-muted">{{ c.inherited ? 'group' : c.scope }}</span>
            </div>
            <p>{{ c.note }} <span v-if="c.min != null || c.max != null">[{{ c.min ?? '—' }} … {{ c.max ?? '—' }}]</span></p>
            <p v-if="c.drives.length">Drives {{ c.drives.join(', ') }}</p>
            <button class="link" @click="jump(c.at)">{{ location(c.at) }}</button>
            <details v-if="c.also.length">
              <summary>Also referenced · {{ c.also.length }} parts</summary>
              <p>{{ c.also.join(', ') }}</p>
            </details>
          </div>
          <details v-if="answer.values.length">
            <summary>Local definitions · {{ answer.values.length }}</summary>
            <div v-for="d in answer.values" :key="d.name">
              <button class="link" @click="jump(d.at)">{{ location(d.at) }}</button><pre>{{ d.at.code }}</pre>
            </div>
          </details>
        </template>
        <template v-else-if="tab === 'Links'">
          <p v-if="answer.parent">Container · {{ answer.parent }}</p>
          <div v-for="l in links" :key="l.title">
            <strong>{{ l.title }} · {{ l.rows.length }}</strong>
            <p v-if="!l.rows.length" class="text-muted">No link found</p>
            <div v-for="e in l.rows" :key="e.id" class="row my-1">
              <button @click="run.selected = e.id">{{ e.id }}</button>
              <span>{{ e.kind }}</span>
              <button v-if="e.evidence" class="link" :title="location(e.evidence)" @click="jump(e.evidence)">{{ e.evidence.code }}</button>
            </div>
          </div>
          <details v-for="l in indirect" :key="l.title">
            <summary>{{ l.title }} · {{ l.rows.length }}</summary>
            <div v-for="e in l.rows" :key="e.id" class="row my-1">
              <button @click="run.selected = e.id">{{ e.id }}</button> via {{ e.via }}
            </div>
          </details>
          <p class="text-muted">Placement, path and drape come from the trace. Source and family links are inferred.</p>
        </template>
        <template v-else-if="tab === 'Impact'">
          <div><strong>Change</strong><p>{{ answer.impact.change }}</p></div>
          <div><strong>Delete</strong><p>{{ answer.impact.deletion }}</p></div>
          <div v-if="answer.impact.affected.length" class="row">
            <button v-for="id in answer.impact.affected" :key="id" @click="run.selected = id">{{ id }}</button>
          </div>
          <p v-if="answer.siblings.length">Same source · {{ answer.siblings.join(', ') }}</p>
          <p v-for="(i,index) in answer.issues" :key="index" class="text-warning">{{ i.text || i.kind }}</p>
          <button @click="tab = 'Variants'">Check a concrete change</button>
        </template>
        <template v-else-if="tab === 'Resize'">
          <p>{{ answer.resize }}</p>
          <p class="text-muted">Local inputs in metres, before placement and scale. Reported bounds may differ.</p>
          <div v-for="f in answer.dimensions" :key="f.key">
            <strong>{{ f.key }}</strong>
            <span v-if="answer.fields?.[f.key] != null"> · {{ value(answer.fields?.[f.key]) }}</span>
            <pre>{{ f.expression }}</pre>
            <button v-if="f.controls.length" class="link" @click="tab = 'Controls'">{{ f.controls.join(', ') }}</button>
          </div>
          <p v-if="!answer.dimensions.length && answer.fields" class="figure">{{ JSON.stringify(answer.fields) }}</p>
          <button @click="tab = 'Variants'">Try a different proportion</button>
        </template>
        <template v-else-if="choices.length && !issue">
          <div class="row">
            <select v-model="strength" :disabled="!!busy" aria-label="Variation strength">
              <option value="subtle">Subtle</option><option value="bold">Bold</option>
            </select>
            <button :disabled="!!busy || checked === choices.length" @click="build()">Check all · {{ checked }}/{{ choices.length }}</button>
          </div>
          <div v-if="shown" class="card space-y-1 sticky top-0 bg-default" role="status">
            <strong>Preview · {{ shown.name }}</strong>
            <p>Only this part changed in the compared meshes. Not saved.</p>
            <details><summary>Insertion · {{ location(shown.patch) }}</summary><pre>{{ shown.patch.insert }}</pre></details>
            <p v-for="(text,i) in results[shown.key]?.diagnostics" :key="i" class="text-warning">{{ text }}</p>
            <div class="row">
              <button class="primary" @click="adopt">Adopt &amp; run</button><button @click="original">Original</button>
            </div>
          </div>
          <p v-else class="text-muted">Preview one or compare all against the original. Other parts must match. Esc cancels.</p>
          <div v-for="{v,result} in list" :key="v.key" class="card space-y-1" :class="{current:shown?.key === v.key}">
            <div class="row">
              <strong class="grow">{{ v.name }}</strong>
              <button :disabled="!!busy || shown?.key === v.key" @click="build(v)">{{ shown?.key === v.key ? 'Showing' : result?.blocked ? 'Retry' : 'Preview' }}</button>
            </div>
            <p>{{ v.note }}</p>
            <p v-if="result?.size" class="figure">{{ size(result.size) }} · {{ result.triangles }} tris</p>
            <p v-if="result?.blocked" class="text-warning">Blocked · {{ result.blocked }} {{ result.affected?.join(', ') }}</p>
            <p v-else-if="result" class="text-success">{{ result.kinds?.join(' · ') }} · Target only</p>
          </div>
        </template>
        <details class="border-t border-muted pt-2 text-muted">
          <summary>Local analysis &amp; limits</summary>
          <p v-for="w in answer.warnings" :key="w">{{ w }}</p>
          <p>Keyword questions, no remote AI. Variants need a reproducible static build and one unmerged piece. Checks compare exports, not fit or function. Restore covers the last adoption while project content is unchanged.</p>
        </details>
      </template>
    </template>
  </section>
</template>

<style scoped>
.explore { line-height:1.45; overflow-wrap:anywhere; }
.explore > * + * { margin-top:.65rem; }
.row { display:flex; flex-wrap:wrap; align-items:center; gap:.3rem; }
.card,button,select,input { border:1px solid var(--ui-border); border-radius:.375rem; padding:.3rem .45rem; }
.card { padding:.5rem; }
strong,button,select,input { color:var(--ui-text-highlighted); }
button,select,input { background:var(--ui-bg); }
button,select,summary { cursor:pointer; }
button:hover:not(:disabled),.current { border-color:currentColor; }
button:disabled { cursor:default; opacity:.5; }
button.primary,button[aria-pressed=true] { background:var(--ui-bg-inverted); color:var(--ui-text-inverted); }
button.link { padding:0; border:0; background:none; text-decoration:underline; color:var(--ui-text-muted); text-align:left; }
pre { white-space:pre-wrap; max-height:10rem; overflow:auto; font-size:11px; padding:.4rem; border-radius:.3rem; background:var(--ui-bg-elevated); }
summary + p,details p,pre { margin-top:.3rem; }
</style>
