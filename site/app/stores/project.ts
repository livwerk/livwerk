import { defineStore } from 'pinia'
import type { ForgeVar } from '~/forge/types'
import { type Project, blank, cleanPath, pickEntry, plain } from '~/lib/project'
import { vault } from '~/lib/vault'

export interface Kept extends Project {
  at: number
}

export const useProject = defineStore('project', () => {
  const project = ref<Project>(blank())
  const active = ref(project.value.entry)
  const tabs = ref<string[]>([project.value.entry])
  const origin = ref('')
  const shelf = ref<Kept[]>([])
  const loaded = ref(false)
  const saveFailed = ref(false)
  const epoch = ref(0)

  const paths = computed(() => Object.keys(project.value.files).sort(byPath))
  const print = (p: Project) => JSON.stringify([p.entry, Object.entries(p.files).sort(([a], [b]) => (a < b ? -1 : 1)), p.vars])
  const dirty = computed(() => print(project.value) !== origin.value)

  let timer: ReturnType<typeof setTimeout> | undefined
  async function save() {
    clearTimeout(timer)
    timer = undefined
    saveFailed.value = !(await vault.set('current', plain({ ...project.value })) && await vault.set('origin', origin.value))
  }
  watch(project, () => {
    if (!loaded.value) return
    clearTimeout(timer)
    timer = setTimeout(save, 400)
  }, { deep: true })
  const flush = () => timer && save()

  async function restore() {
    const [kept, from, rack] = await Promise.all([vault.get<Project>('current'), vault.get<string>('origin'), vault.get<Kept[]>('shelf')])
    shelf.value = rack ?? []
    if (!kept?.files || !(kept.entry in kept.files)) return false
    seat(kept, from ?? print(kept))
    return true
  }

  function seat(next: Project, from?: string) {
    project.value = plain(next)
    origin.value = from ?? print(next)
    tabs.value = [next.entry]
    active.value = next.entry
    epoch.value++
  }

  function open(next: Project) {
    const old = dirty.value && loaded.value ? { ...plain(project.value), at: Date.now() } : null
    if (old) {
      shelf.value = [old, ...shelf.value].slice(0, 12)
      vault.set('shelf', plain(shelf.value as never))
    }
    seat(next)
    loaded.value = true
    save()
    return old
  }

  function unshelve(kept: Kept) {
    shelf.value = shelf.value.filter((k) => k.at !== kept.at)
    const { at: _, ...next } = kept
    open(next)
    origin.value = ''
    vault.set('shelf', plain(shelf.value as never))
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

  return { project, active, tabs, shelf, loaded, saveFailed, epoch, paths, dirty, restore, open, unshelve, show, close, write, create, rename, remove, setVar, save, flush }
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
