import { computed, inject, onBeforeUnmount, onMounted, provide, ref, shallowRef, watch, type InjectionKey } from 'vue'
import { useProject } from '~/stores/project'
import { useRun } from '~/stores/run'
import type { Project } from '~/lib/project'
import { bundle, increment, message } from './bundle'
import { check, key, newest, same, type Release, type Values } from './card'
import { exchange } from './exchange'
import { samples, storage } from './library'
import { insert, references, replace, unlink, type Row } from './links'

function market() {
  const files = useProject(), run = useRun()
  const sharing = exchange()
  const library = shallowRef<Release[]>([])
  const publisher = shallowRef<Release>()
  const error = ref(''), notice = ref(''), ready = ref(false), saving = ref(false)
  const refs = computed(() => references(files.project, library.value))
  const inbox = computed(() => sharing.offers.value.filter(({ release }) =>
    !library.value.some(r => key(r) === key(release) && same(r, release))))
  let db: ReturnType<typeof storage> | undefined, channel: BroadcastChannel | undefined
  let turn = 0, closed = false
  let starter: Release[] = []
  const find = (r: Release) => library.value.find(x => key(x) === key(r))
  const latest = (name: string) => library.value.find(r => r.name === name)
  function warn(e: unknown) {
    error.value = message(e)
    notice.value = ''
  }
  function tell(text: string) {
    notice.value = text
    error.value = ''
  }
  async function refresh() {
    if (!db || closed) return
    const mine = ++turn
    try {
      const saved = await db.list()
      if (mine !== turn || closed) return
      library.value = [...starter, ...saved].sort(newest)
      ready.value = true
    } catch (e) { warn(e) }
  }
  onMounted(() => {
    try { starter = samples() } catch (e) { warn(e) }
    library.value = starter
    db = storage()
    void refresh()
    window.addEventListener('focus', refresh)
    try {
      channel = new BroadcastChannel('livwerk-market')
      channel.onmessage = refresh
    } catch {}
  })
  onBeforeUnmount(() => {
    closed = true
    publisher.value = undefined
    window.removeEventListener('focus', refresh)
    channel?.close()
    void db?.close()
  })

  async function approve(item: Release) {
    check(db && ready.value && !saving.value, 'Local library unavailable or busy.')
    check(!item.name.startsWith('@starter/'), 'Reserved sample name. Choose a new package name.')
    check(!find(item), 'Version already exists. Choose a new version.')
    saving.value = true
    try {
      await db.add(item)
      if (closed) return
      channel?.postMessage('changed')
      await refresh()
      tell('Saved locally: ' + key(item))
    } finally { saving.value = false }
  }
  function stop() { publisher.value = undefined }
  watch(() => files.epoch, stop, { flush: 'sync' })
  function noFeedback(r: Release) {
    check(!Object.keys(r.files).some(p => /^packages\/lw-[a-f0-9]{12}\//.test(p)), 'Detach and move linked dependencies outside packages/lw-* before watching. Use manual publish instead.')
  }
  async function publish(item: Release, live: boolean) {
    if (live) noFeedback(item)
    const epoch = files.epoch
    const existing = find(item)
    if (!existing || !same(existing, item)) await approve(item)
    else tell('Already saved: ' + key(item))
    if (closed || epoch !== files.epoch) return
    if (live) {
      check(latest(item.name)?.version === item.version, 'To watch, publish or select the latest version.')
      publisher.value = item
    } else if (publisher.value?.name === item.name) stop()
  }
  watch(() => run.report, async report => {
    const source = publisher.value
    if (!source || !report || saving.value || run.stale || run.target || run.rough || run.owner !== files.epoch) return
    try {
      const current = bundle(files.project, source.entry, source.name, increment(source.version), source.license)
      if (same(source, current)) return
      noFeedback(current)
      if (latest(source.name)?.version !== source.version) {
        stop()
        throw new Error('A different release was published. Reconnect the source manually.')
      }
      await approve(current)
      if (publisher.value === source) publisher.value = current
    } catch (e) { warn(e) }
  })

  function apply(next: Project['files'], text: string) {
    files.project.files = next
    files.tabs = files.tabs.filter(p => Object.hasOwn(next, p))
    if (!files.tabs.includes(files.active)) files.show(files.project.entry)
    tell(text)
  }
  function sync() {
    if (!files.loaded || !ready.value || run.phase === 'export') return
    try {
      let next = files.project.files
      const changed: string[] = []
      for (const row of refs.value.rows) {
        if (!row.pending || row.issue || row.incompatible || row.link.pinned) continue
        next = replace({ ...files.project, files: next }, row, row.pending, false)
        changed.push(key(row.pending))
      }
      if (changed.length) apply(next, 'Synced ' + changed.join(', '))
    } catch (e) { warn(e) }
  }
  watch([library, () => files.epoch, () => files.loaded, () => run.phase === 'export'], sync, { flush: 'post' })

  function add(item: Release, values: Values, pinned: boolean) {
    const trusted = find(item)
    check(files.loaded && trusted && same(trusted, item), 'Approve this exact release first.')
    apply(insert(files.project, trusted, values, pinned), 'Added ' + key(item) + ' at the scene origin.')
  }
  function update(row: Row, item: Release, pinned: boolean, values?: Values) {
    const trusted = find(item)
    check(trusted && same(trusted, item), 'Missing local release.')
    apply(replace(files.project, row, trusted, pinned, values), (pinned ? 'Locked ' : 'Following ') + key(item))
  }
  function detach(row: Row, remove: boolean) {
    apply(unlink(files.project, row, remove), (remove ? 'Removed ' : 'Kept a local copy of ') + row.link.name)
  }
  return { library, refs, inbox, error, notice, ready, publisher, saving, sharing, find, latest, tell, warn,
    refresh, publish, approve, add, update, detach, stop, sync }
}
const token: InjectionKey<ReturnType<typeof market>> = Symbol('market')
export function useMarket() {
  const state = market()
  provide(token, state)
  return state
}
export const useLibrary = () => inject(token, null) ?? useMarket()
