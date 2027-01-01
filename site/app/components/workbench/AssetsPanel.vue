<script setup lang="ts">
import { useProject } from '~/stores/project'
import { useRun } from '~/stores/run'
import { key, mismatch, type Release } from '~/lib/market/card'
import { instance, type Row } from '~/lib/market/links'
import { useLibrary } from '~/lib/market/watch'
import AssetsDetail from './AssetsDetail.vue'
import AssetsDirectory from './AssetsDirectory.vue'
import AssetsPublish from './AssetsPublish.vue'

const files = useProject(), run = useRun()
const { refs, library, publisher, inbox, warn, error, notice, stop, sharing, refresh, update, detach } = useLibrary()
const { folder, supported, local, busy, fileError, folderError, choose, clear, disconnect, open, scan } = sharing
const views = ['Browse', 'Directory', 'Linked', 'Publish', 'Exchange'] as const
const site = 'livwerk.org/parts'
type View = typeof views[number]
const page = ref<View>('Browse'), search = ref(''), input = ref<HTMLInputElement>()
const detail = shallowRef<{ item: Release; from?: string; row?: Row }>()
const query = computed(() => search.value.toLowerCase().trim().split(/\s+/))
const found = computed(() => {
  const latest = new Map<string, Release>()
  for (const item of library.value) if (!latest.has(item.name)) latest.set(item.name, item)
  return [...latest.values()].filter(r => {
    const haystack = [key(r), r.title, r.note, r.provide, r.license, r.entry, ...Object.keys(r.presets),
      JSON.stringify(r.slots), ...r.params.map(p => [p.name, p.role, p.note].join(' '))].join(' ').toLowerCase()
    return query.value.every(word => haystack.includes(word))
  })
})
function go(to: View) {
  detail.value = undefined
  page.value = to
}
function view(item: Release) {
  page.value = 'Browse'
  detail.value = { item }
}
watch(() => files.epoch, () => go('Browse'))
watch(refs, ({ rows }) => {
  const prev = detail.value?.row
  if (!prev) return
  const row = rows.find(r => r.link.id === prev.link.id)
  if (!row || row.issue || JSON.stringify(row.link) !== JSON.stringify(prev.link)) go('Linked')
})
watch(inbox, list => {
  const selected = detail.value
  if (selected?.from && selected.from !== site && !list.some(o => o.release === selected.item)) go('Exchange')
})
function switchTo(row: Row, item: Release | undefined, pinned: boolean) {
  if (!item) return
  try {
    const reason = mismatch(item, row.link.values)
    if (reason && !confirm(reason + '. Reset all overrides to use this release?')) return
    update(row, item, pinned, reason ? {} : undefined)
  } catch (e) { warn(e) }
}
function restore(row: Row, e: Event) {
  const select = e.target as HTMLSelectElement
  const item = row.versions.find(v => v.version === select.value)
  select.value = row.link.version
  switchTo(row, item, true)
}
function drop(row: Row, remove: boolean) {
  if (!confirm(remove ? 'Remove this package and its generated call? Other imports may break.' : 'Stop tracking and keep all source files?')) return
  try { detach(row, remove) } catch (e) { warn(e) }
}
function locate(row: Row) {
  const p = files.project.entry
  const line = files.project.files[p]?.split('\n').findIndex(s => s.includes(instance(row.link.id) + '(')) ?? -1
  run.goto(p, line + 1 || 1)
}
function pick(e: Event) {
  const el = e.target as HTMLInputElement
  if (el.files?.length) void open([...el.files])
  el.value = ''
}
</script>

<template>
  <section class="space-y-3 p-3 text-xs break-words text-toned">
    <nav aria-label="Local assets" class="flex flex-wrap items-center gap-1">
      <UButton v-for="tab in views" :key="tab" size="xs" :variant="page === tab ? 'soft' : 'ghost'" :color="page === tab ? 'primary' : 'neutral'" @click="go(tab)">
        {{ tab }}<span v-if="tab === 'Linked' && refs.rows.length">{{ refs.rows.length }}</span><span v-if="tab === 'Exchange' && inbox.length">{{ inbox.length }}</span>
      </UButton>
    </nav>
    <p v-if="error" role="alert" class="text-error">{{ error }} <button class="cursor-pointer underline" @click="error = ''">Dismiss</button></p>
    <p v-else-if="notice" role="status" class="text-primary">{{ notice }} <button class="cursor-pointer underline" @click="notice = ''">Dismiss</button></p>
    <p v-if="publisher" class="rounded-md bg-elevated p-2">Watching {{ publisher.entry }} · {{ key(publisher) }} <button class="cursor-pointer underline" @click="stop">Stop</button></p>
    <AssetsDetail v-if="detail" :key="key(detail.item) + (detail.from || '')" v-bind="detail" @select="view" @close="detail = undefined" @linked="go('Linked')" />
    <template v-else-if="page === 'Browse'">
      <div class="flex gap-1">
        <input v-model="search" type="search" placeholder="Find a part, parameter or slot" aria-label="Search local library" class="min-w-0 flex-1 rounded-md border border-default px-2 py-1.5">
        <UButton size="xs" variant="ghost" icon="i-lucide-refresh-cw" aria-label="Reload library" @click="refresh" />
      </div>
      <div class="grid gap-1.5">
        <button v-for="item in found" :key="item.name" type="button" class="flex cursor-pointer items-center gap-2 rounded-lg border border-default p-2 text-start hover:bg-elevated" @click="view(item)">
          <UIcon name="i-lucide-box" class="size-5 shrink-0 text-primary" />
          <span class="min-w-0 flex-1"><strong class="block truncate text-highlighted">{{ item.title }}</strong><span class="figure block truncate text-muted">{{ key(item) }}</span></span>
          <span class="figure text-muted">{{ item.params.length }} controls</span>
        </button>
        <p v-if="!found.length">No matching parts. Try Publish or Exchange.</p>
      </div>
      <p class="text-muted">This browser only. Download source packages for backup or sharing.</p>
    </template>
    <template v-else-if="page === 'Directory'">
      <input v-model="search" type="search" placeholder="Find a part or parameter" aria-label="Search the parts directory" class="w-full rounded-md border border-default px-2 py-1.5">
      <AssetsDirectory :words="query" @select="detail = { item: $event, from: site }" @fail="warn" />
      <p class="text-muted">Official and community parts from <NuxtLink to="/parts" target="_blank" class="underline">livwerk.org/parts</NuxtLink>.</p>
    </template>
    <template v-else-if="page === 'Linked'">
      <p class="text-muted">{{ files.project.name }} · Live links follow trusted releases. Choosing a version restores and locks it. Edit the call in the entry to position it.</p>
      <p v-for="msg in refs.errors" :key="msg" role="alert" class="text-error">{{ msg }}</p>
      <p v-if="!refs.rows.length">No links yet. Browse a part and add it to this scene.</p>
      <div v-for="row in refs.rows" :key="row.link.id" class="space-y-2 rounded-lg border border-default p-2">
        <strong class="text-highlighted">{{ key(row.link) }}</strong>
        <span class="ms-2 text-muted">{{ row.link.pinned ? 'Locked' : 'Live' }}</span>
        <button type="button" class="figure block cursor-pointer underline" @click="locate(row)">{{ instance(row.link.id) }}()</button>
        <p v-if="row.issue" class="text-warning">Paused · {{ row.issue }}</p>
        <p v-else-if="row.pending" class="text-warning">Available: {{ row.pending.version }} {{ row.incompatible }}</p>
        <div v-if="row.current && !row.issue" class="flex flex-wrap items-center gap-1">
          <UButton size="xs" variant="outline" @click="detail = { item: row.current!, row }">Tune</UButton>
          <select :value="row.link.version" aria-label="Restore & lock version" class="rounded border border-default bg-default p-1" @change="restore(row, $event)">
            <option v-for="r in row.versions" :key="r.version" :value="r.version">v{{ r.version }}</option>
          </select>
          <UButton v-if="!row.link.pinned" size="xs" variant="ghost" @click="switchTo(row, row.current, true)">Lock</UButton>
          <UButton v-if="row.link.pinned || row.pending" size="xs" variant="soft" @click="switchTo(row, row.versions[0], false)">Follow latest</UButton>
        </div>
        <div class="flex items-center gap-3 text-muted">
          <button class="cursor-pointer hover:underline" @click="drop(row, false)">Detach copy</button>
          <button v-if="!row.issue" class="cursor-pointer hover:underline" @click="drop(row, true)">Remove</button>
        </div>
      </div>
    </template>
    <AssetsPublish v-else-if="page === 'Publish'" @published="view" />
    <template v-else>
      <div class="flex flex-wrap items-center gap-1">
        <input ref="input" type="file" accept=".json" multiple hidden @change="pick">
        <UButton size="xs" @click="input?.click()">Open packages</UButton>
        <UButton v-if="local.length || fileError" size="xs" variant="ghost" @click="clear">Clear files</UButton>
        <UButton v-if="supported && !folder" size="xs" variant="outline" @click="choose">Watch folder</UButton>
        <template v-if="folder">
          <span class="figure">{{ folder.name }}</span>
          <UButton size="xs" variant="ghost" :disabled="busy" @click="scan(true)">Rescan</UButton>
          <UButton size="xs" variant="ghost" @click="disconnect">Disconnect</UButton>
        </template>
      </div>
      <p class="text-muted">Open a livwerk.source/1 JSON file, or watch *.source.json and registry.json in a local directory. Nothing runs until trusted. Share from a part’s detail view.</p>
      <p v-if="!supported" class="text-muted">Folders need File System Access on localhost or HTTPS.</p>
      <p v-if="fileError || folderError" role="alert" class="text-error">{{ fileError }} {{ folderError }}</p>
      <p v-if="!inbox.length">No new releases to review.</p>
      <button v-for="(offer, i) in inbox" :key="i" class="block w-full cursor-pointer rounded-lg border border-default p-2 text-start hover:bg-elevated" @click="detail = { item: offer.release, from: offer.from }">
        <strong>{{ key(offer.release) }}</strong><span class="block text-muted">Review · {{ offer.from }}</span>
      </button>
    </template>
  </section>
</template>
