<script setup lang="ts">
import { useProject } from '~/stores/project'
import { useRun } from '~/stores/run'
import { key, mismatch, same, type Release, type Values } from '~/lib/market/card'
import { asProject, download } from '~/lib/market/exchange'
import { useLibrary } from '~/lib/market/watch'
import type { Row } from '~/lib/market/links'
import { longHex, stepOf } from '~/lib/params'
import AssetsPreview from './AssetsPreview.vue'

const props = defineProps<{ item: Release; from?: string; row?: Row }>()
const emit = defineEmits<{ close: []; linked: []; select: [item: Release] }>()
const files = useProject(), run = useRun()
const { add, update, library, latest, find, approve, saving, ready, warn, tell, sharing } = useLibrary()
const { folder } = sharing
const preview = ref(false)
const values = ref<Values>({ ...props.row?.link.values })
const versions = computed(() => library.value.filter(v => v.name === props.item.name))
const invalid = computed(() => mismatch(props.item, values.value))
const existing = computed(() => find(props.item))
const trusted = computed(() => existing.value && same(existing.value, props.item) ? existing.value : undefined)
const pinned = ref(latest(props.item.name)?.version !== props.item.version)
const reviewed = ref(false)
const isLatest = computed(() => latest(props.item.name)?.version === props.item.version)
const paths = computed(() => [props.item.entry, ...Object.keys(props.item.files).filter(p => p !== props.item.entry)])
function choose(e: Event) {
  const item = versions.value.find(v => v.version === (e.target as HTMLSelectElement).value)
  if (item) emit('select', item)
}
async function trust() {
  if (!props.from || !reviewed.value || !confirm('Trust this exact source and its dependencies? Matching live links may update and run in local projects.')) return
  try {
    await approve(props.item)
    emit('select', props.item)
  } catch (e) { warn(e) }
}
function apply() {
  try {
    if (!trusted.value) return
    if (props.row) update(props.row, trusted.value, props.row.link.pinned, { ...values.value })
    else add(trusted.value, { ...values.value }, pinned.value || !isLatest.value)
    emit('linked')
  } catch (e) { warn(e) }
}
async function share() {
  if (!trusted.value || !folder.value || !confirm('Write a new source package to ' + folder.value.name + '?')) return
  try {
    await sharing.share(trusted.value)
    tell('Package written to the selected folder.')
  } catch (e) { warn(e) }
}
function exportRelease(zip: boolean) {
  try {
    if (trusted.value) download(trusted.value, zip)
  } catch (e) { warn(e) }
}
function copy() {
  const r = trusted.value
  if (!r || !files.loaded || !confirm('Open this trusted source as a separate project? Only unsaved changes in the current project go to the recent shelf.')) return
  files.open(asProject(r))
  void run.start()
  emit('close')
}
</script>

<template>
  <section class="space-y-2">
    <div class="flex flex-wrap items-center gap-2">
      <UButton size="xs" variant="ghost" icon="i-lucide-arrow-left" @click="emit('close')">Back</UButton>
      <strong class="min-w-0 flex-1 text-sm text-highlighted">{{ item.title }}</strong>
      <select v-if="trusted && !row" :value="item.version" aria-label="Release" class="rounded border border-default bg-default p-1" @change="choose">
        <option v-for="r in versions" :key="r.version" :value="r.version">v{{ r.version }}</option>
      </select>
    </div>
    <p class="figure text-muted">{{ key(item) }} · {{ item.license }}</p>
    <p v-if="item.note">{{ item.note }}</p>
    <p v-if="item.provide">Provides <strong>{{ item.provide }}</strong></p>
    <p v-for="(slot, name) in item.slots" :key="name">Slot {{ name }} · {{ slot.type }} {{ slot.note }} {{ slot.match }}</p>
    <div v-if="trusted" class="flex flex-wrap items-center gap-1.5">
      <UButton size="xs" variant="outline" icon="i-lucide-box" @click="preview = !preview">{{ preview ? 'Close 3D' : 'Preview 3D' }}</UButton>
      <UButton size="xs" :disabled="!!invalid || !!row?.issue || !files.loaded" @click="apply">{{ row ? 'Apply overrides' : 'Add to scene' }}</UButton>
      <label v-if="!row" class="flex items-center gap-1"><input type="checkbox" :checked="pinned || !isLatest" :disabled="!isLatest" @change="pinned = !pinned"> Lock version</label>
      <span v-else class="figure">{{ row.link.id }}</span>
    </div>
    <p v-if="!trusted" class="text-warning">Untrusted · {{ from }}. Static preview only. Review every file before trusting.</p>
    <p v-else-if="!row" class="text-muted">{{ pinned || !isLatest ? 'Fixed at this release.' : 'Follows newer trusted versions.' }} Adds files and a factory call to {{ files.project.entry }}.</p>
    <p v-if="invalid" role="alert" class="text-error">{{ invalid }}</p>
    <AssetsPreview v-if="trusted && preview" :key="key(trusted)" :release="trusted" :values="values" />
    <div v-if="item.params.length" class="space-y-2 rounded-lg border border-default p-2">
      <div class="flex flex-wrap items-center gap-2">
        <strong class="me-auto">Parameters · {{ item.params.length }}</strong>
        <button v-for="(set, name) in item.presets" :key="name" class="cursor-pointer underline" @click="values = { ...set }">{{ name }}</button>
        <button class="cursor-pointer text-muted hover:underline" @click="values = {}">Defaults</button>
      </div>
      <div v-for="p in item.params" :key="p.name" class="space-y-1">
        <div class="flex items-center gap-2">
          <span class="min-w-0 flex-1" :title="p.note">{{ p.note || p.name }} <span class="text-muted">{{ p.unit }}</span></span>
          <button v-if="p.name in values" class="cursor-pointer text-primary" :aria-label="'Reset ' + p.name" @click="delete values[p.name]">↺</button>
          <select v-if="p.of" :aria-label="p.name" class="max-w-1/2 rounded border border-default bg-default px-1 py-0.5" :value="p.of.indexOf(values[p.name] ?? p.value)" @change="values[p.name] = p.of![Number(($event.target as HTMLSelectElement).value)]!">
            <option v-for="(choice, i) in p.of" :key="i" :value="i">{{ choice }}</option>
          </select>
          <input v-else-if="p.type === 'bool'" type="checkbox" :aria-label="p.name" :checked="!!(values[p.name] ?? p.value)" @change="values[p.name] = ($event.target as HTMLInputElement).checked">
          <input v-else-if="p.type === 'color'" type="color" class="h-6 w-10" :aria-label="p.name" :value="longHex(values[p.name] ?? p.value)" @input="values[p.name] = ($event.target as HTMLInputElement).value">
          <input v-else-if="typeof p.value === 'number'" type="number" :aria-label="p.name" :value="values[p.name] ?? p.value" :min="p.min" :max="p.max" :step="stepOf(p)" class="figure w-22 rounded border border-default p-1" @change="values[p.name] = ($event.target as HTMLInputElement).valueAsNumber">
          <input v-else type="text" :aria-label="p.name" :value="values[p.name] ?? p.value" class="w-1/2 rounded border border-default p-1" maxlength="2048" @input="values[p.name] = ($event.target as HTMLInputElement).value">
        </div>
        <input v-if="!p.of && typeof p.value === 'number' && p.min != null && p.max != null" type="range" class="block h-3 w-full" :aria-label="p.name" :min="p.min" :max="p.max" :step="stepOf(p)" :value="values[p.name] ?? p.value" @input="values[p.name] = ($event.target as HTMLInputElement).valueAsNumber">
      </div>
    </div>
    <details :open="!trusted" class="rounded-md border border-default p-2">
      <summary class="cursor-pointer font-medium">Package source · {{ paths.length }} files</summary>
      <details v-for="p in paths" :key="p" class="mt-2">
        <summary class="figure cursor-pointer">{{ p }}</summary>
        <pre class="scroll-thin mt-1 max-h-56 overflow-auto rounded bg-elevated p-2 text-xs whitespace-pre-wrap">{{ item.files[p] }}</pre>
      </details>
    </details>
    <template v-if="!trusted">
      <p v-if="existing" class="text-error">Version conflict: the local copy has different content. Request a new version.</p>
      <template v-else>
        <label class="flex items-center gap-2"><input v-model="reviewed" type="checkbox"> I reviewed the code and trust this release.</label>
        <UButton size="xs" :disabled="!reviewed || saving || !ready" @click="trust">Trust &amp; save locally</UButton>
      </template>
    </template>
    <div v-else class="flex flex-wrap items-center gap-1">
      <UButton size="xs" variant="ghost" @click="copy">Edit source copy</UButton>
      <UButton size="xs" variant="ghost" @click="exportRelease(false)">Package JSON</UButton>
      <UButton size="xs" variant="ghost" @click="exportRelease(true)">Source ZIP</UButton>
      <UButton v-if="folder" size="xs" variant="ghost" @click="share">Write to {{ folder.name }}</UButton>
    </div>
  </section>
</template>
