import { defineStore } from 'pinia'
import type { ForgeVar } from '~/forge/types'
import { type Project, blank, cleanPath, pickEntry, plain } from '~/lib/project'
import { vault, projectId, summary, type SavedProject, type ProjectInfo } from '~/lib/vault'

export const useProject = defineStore('project', () => {
  const project = ref<Project>(blank())
  const active = ref(project.value.entry)
  const tabs = ref<string[]>([project.value.entry])
  const origin = ref('')
  const currentId = ref('')
  const recent = shallowRef<ProjectInfo[]>([])
  const loaded = ref(false)
  const saveFailed = ref(false)
  const saving = ref(false)
  const epoch = ref(0)

  const paths = computed(() => Object.keys(project.value.files).sort(byPath))
  const print = (p: Project) => JSON.stringify([p.entry, Object.entries(p.files).sort(([a], [b]) => (a < b ? -1 : 1)), p.vars])
  const dirty = computed(() => print(project.value) !== origin.value)
  const empty = computed(() => !project.value.files[project.value.entry]?.trim() && paths.value.length === 1)
  const pending = new Map<string, SavedProject>()
  const failed = new Set<string>()
  let timer: ReturnType<typeof setTimeout> | undefined
  let switching = false
  let revision = 0

  function update(items: ProjectInfo[]) {
    const rows = new Map(items.map(item => [item.id, item]))
    for (const item of pending.values()) rows.set(item.id, summary(item))
    recent.value = [...rows.values()].sort((a, b) => b.at - a.at)
  }

  async function refresh() {
    try {
      update(await vault.list())
    } catch {
      saveFailed.value = true
    }
  }

  async function persist(item: SavedProject, current: boolean) {
    pending.set(item.id, item)
    update(recent.value)
    const ok = await vault.save(item, current).catch(() => false)
    if (pending.get(item.id) === item) {
      if (ok) {
        pending.delete(item.id)
        failed.delete(item.id)
      } else failed.add(item.id)
      saveFailed.value = failed.size > 0
    }
    return ok
  }

  async function save() {
    if (!loaded.value) return
    clearTimeout(timer)
    timer = undefined
    const mine = ++revision
    saving.value = true
    await persist({ id: currentId.value, project: plain(project.value), at: Date.now(), origin: origin.value }, true)
    if (revision === mine) saving.value = false
  }

  watch(project, () => {
    if (!loaded.value || switching) return
    revision++
    saving.value = true
    clearTimeout(timer)
    timer = setTimeout(save, 400)
  }, { deep: true, flush: 'sync' })
  const flush = () => timer && save()

  function seat(next: Project, id: string, from: string) {
    switching = true
    currentId.value = id
    project.value = plain(next)
    origin.value = from
    tabs.value = [next.entry]
    active.value = next.entry
    epoch.value++
    switching = false
  }

  async function restore() {
    if (loaded.value) return true
    try {
      const kept = await vault.restore()
      await refresh()
      if (kept) seat(kept.project, kept.id, kept.origin)
      return !!kept
    } catch {
      saveFailed.value = true
      return false
    }
  }

  function freshName(raw: string) {
    const base = raw.trim().slice(0, 80) || 'untitled'
    const names = new Set(recent.value.map(item => item.name))
    if (loaded.value) names.add(project.value.name)
    let name = base
    for (let i = 2; names.has(name); i++) {
      const suffix = ' (' + i + ')'
      name = base.slice(0, 80 - suffix.length) + suffix
    }
    return name
  }

  function open(next: Project, saved?: SavedProject) {
    const old = loaded.value && dirty.value ? { id: currentId.value, name: project.value.name } : null
    flush()
    seat(next, saved?.id ?? projectId(), saved?.origin ?? print(next))
    loaded.value = true
    void save()
    return old
  }

  async function read(id: string) {
    if (id === currentId.value) return { id, project: plain(project.value), origin: origin.value, at: Date.now() }
    return pending.get(id) ?? await vault.read(id).catch(() => undefined)
  }

  async function renameProject(id: string, name: string) {
    if (id === currentId.value) {
      project.value.name = name
      await save()
      return true
    }
    const item = await read(id)
    if (!item) return false
    return persist({ ...item, at: Date.now(), project: { ...item.project, name } }, false)
  }

  async function deleteProject(id: string) {
    if (currentId.value === id) return false
    const ok = await vault.remove(id).catch(() => false)
    if (ok) {
      pending.delete(id)
      failed.delete(id)
      saveFailed.value = failed.size > 0
      recent.value = recent.value.filter(row => row.id !== id)
    }
    return ok
  }

  function show(path: string) {
    if (!(path in project.value.files)) return false
    if (!tabs.value.includes(path)) tabs.value.push(path)
    active.value = path
    return true
  }

  function close(path: string) {
    const i = tabs.value.indexOf(path)
    if (i < 0 || tabs.value.length === 1) return
    tabs.value.splice(i, 1)
    if (active.value === path) active.value = tabs.value[Math.min(i, tabs.value.length - 1)]!
  }

  function write(path: string, text: string) {
    if (project.value.files[path] !== text) project.value.files[path] = text
  }

  function create(raw: string, text = '') {
    const path = cleanPath(raw)
    if (!path) return 'name'
    if (path in project.value.files) return 'taken'
    project.value.files[path] = text
    show(path)
    return ''
  }

  function rename(from: string, raw: string) {
    const to = cleanPath(raw)
    if (!to) return 'name'
    if (to === from) return ''
    const moves = Object.keys(project.value.files).filter((p) => p === from || p.startsWith(from + '/')).map((p) => [p, to + p.slice(from.length)] as const)
    if (moves.some(([a, b]) => b in project.value.files && !moves.some(([m]) => m === b) && a !== b)) return 'taken'
    const map = new Map(moves)
    project.value.files = Object.fromEntries(Object.entries(project.value.files).map(([p, v]) => [map.get(p) ?? p, v]))
    tabs.value = tabs.value.map((p) => map.get(p) ?? p)
    active.value = map.get(active.value) ?? active.value
    project.value.entry = map.get(project.value.entry) ?? project.value.entry
    return ''
  }

  function remove(path: string) {
    const gone = Object.keys(project.value.files).filter((p) => p === path || p.startsWith(path + '/'))
    if (gone.length === Object.keys(project.value.files).length) return null
    const before = plain(project.value)
    project.value.files = Object.fromEntries(Object.entries(project.value.files).filter(([p]) => !gone.includes(p)))
    if (gone.includes(project.value.entry)) project.value.entry = pickEntry(Object.keys(project.value.files)) || Object.keys(project.value.files)[0]!
    tabs.value = tabs.value.filter((p) => !gone.includes(p))
    if (!tabs.value.length) tabs.value = [project.value.entry]
    if (gone.includes(active.value)) active.value = tabs.value[0]!
    return () => {
      project.value.files = { ...project.value.files, ...Object.fromEntries(gone.map((p) => [p, before.files[p]!])) }
      project.value.entry = before.entry
    }
  }

  function setVar(name: string, value: ForgeVar | undefined) {
    if (value === undefined) delete project.value.vars[name]
    else project.value.vars[name] = value
  }

  return { project, active, tabs, origin, currentId, recent, loaded, saving, saveFailed, epoch, paths, dirty, empty, freshName, restore, open, refresh, read, renameProject, deleteProject, show, close, write, create, rename, remove, setVar, save, flush }
})

export function byPath(a: string, b: string) {
  const [x, y] = [a.split('/'), b.split('/')]
  for (let i = 0; i < Math.min(x.length, y.length); i++) {
    if (x[i] === y[i]) continue
    const [lastX, lastY] = [i === x.length - 1, i === y.length - 1]
    return lastX === lastY ? x[i]!.localeCompare(y[i]!) : lastX ? 1 : -1
  }
  return x.length - y.length
}
