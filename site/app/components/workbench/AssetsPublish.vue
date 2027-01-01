<script setup lang="ts">
import { useProject } from '~/stores/project'
import { useRun } from '~/stores/run'
import { bundle, increment, message, parent, validEntry, validName } from '~/lib/market/bundle'
import { check, key, same, type Release } from '~/lib/market/card'
import { useLibrary } from '~/lib/market/watch'

const emit = defineEmits<{ published: [item: Release] }>()
const files = useProject(), run = useRun()
const { latest, publish, publisher, ready, saving, warn } = useLibrary()
const candidates = computed(() => files.paths.filter(p => validEntry(p) && /export\s+const\s+part\b/.test(files.project.files[p]!)))
const selected = computed(() => run.report?.lines[run.selected]?.file)
const entry = ref(publisher.value?.entry || [selected.value, files.active].find(p => p && candidates.value.includes(p)) || candidates.value[0] || '')
const name = ref(''), version = ref(''), license = ref('UNLICENSED')
const live = ref(false), draft = shallowRef<Release>(), problem = ref('')
function suggest() {
  const prev = latest(name.value)
  version.value = prev ? increment(prev.version) : '1.0.0'
  if (prev) {
    license.value = prev.license
    try {
      const current = bundle(files.project, entry.value, name.value, prev.version, license.value)
      if (same(prev, current)) version.value = prev.version
    } catch {}
  }
}
watch(entry, file => {
  let id = '@local/' + (file.split('/').pop() || 'part').replace('.livwerk.js', '').toLowerCase()
  license.value = 'UNLICENSED'
  try {
    const text = files.project.files[parent(file) + 'package.json'] ?? files.project.files['package.json']
    const pkg = JSON.parse(text || '{}')
    if (validName(pkg.name) && !pkg.name.startsWith('@starter/') && !pkg.name.startsWith('@market/') &&
      [pkg.exports, pkg.exports?.['.'], pkg.main].some(v => v === './' + file || v === './' + file.split('/').pop())) id = pkg.name
    if (typeof pkg.license === 'string') license.value = pkg.license
  } catch {}
  name.value = publisher.value?.entry === file ? publisher.value.name : id
  suggest()
}, { immediate: true })
watch([entry, name, version, license, () => files.project.files], () => {
  draft.value = undefined
  problem.value = ''
}, { deep: true })
function prepare() {
  try {
    const item = bundle(files.project, entry.value, name.value, version.value, license.value)
    check(!item.name.startsWith('@starter/'), 'Choose a non-starter name.')
    draft.value = item
    problem.value = ''
  } catch (e) { problem.value = message(e) }
}
async function submit() {
  const item = draft.value
  if (!item || !confirm('Publish this trusted source locally? Live links can run it automatically.' + (live.value ? ' Future edits and dependencies in this open project will also be trusted.' : ''))) return
  try {
    await publish(item, live.value)
    emit('published', item)
  } catch (e) { warn(e) }
}
</script>

<template>
  <section class="space-y-2">
    <p class="text-muted">Publish a trusted .livwerk.js factory with a literal <code>export const part</code> card and a default export. Local JS and JSON imports are bundled.</p>
    <p v-if="!candidates.length">No part found. Browse a starter and choose Edit source copy, or open the Tide Lamp example.</p>
    <template v-else>
      <select v-model="entry" aria-label="Part entry" class="w-full rounded border border-default bg-default p-1.5">
        <option v-for="p in candidates" :key="p" :value="p">{{ p }}</option>
      </select>
      <label class="block">Package name
        <input v-model.trim="name" class="w-full rounded border border-default p-1.5" placeholder="@local/bench" @change="suggest">
      </label>
      <div class="grid grid-cols-2 gap-2">
        <label>Version<input v-model.trim="version" class="w-full rounded border border-default p-1.5"></label>
        <label>License<input v-model.trim="license" class="w-full rounded border border-default p-1.5"></label>
      </div>
      <p v-if="latest(name)" class="figure text-muted">Latest: {{ key(latest(name)!) }}</p>
      <label class="flex items-start gap-2"><input v-model="live" type="checkbox" class="mt-0.5"> Watch this trusted project until closed. Publish changed source as a patch after successful full scene runs.</label>
      <p v-if="problem" role="alert" class="text-error">{{ problem }}</p>
      <template v-if="draft">
        <strong>{{ draft.title }} · {{ draft.params.length }} controls</strong>
        <details v-for="(code, path) in draft.files" :key="path">
          <summary class="figure cursor-pointer">{{ path }}</summary>
          <pre class="max-h-44 overflow-auto rounded bg-elevated p-2 whitespace-pre-wrap">{{ code }}</pre>
        </details>
        <UButton size="xs" :disabled="saving || !ready" @click="submit">{{ live ? 'Publish & watch' : 'Publish locally' }}</UButton>
      </template>
      <UButton v-else size="xs" variant="outline" @click="prepare">Review package</UButton>
    </template>
  </section>
</template>
