import type { ForgeVar } from '~/forge/types'
import { plain, type Project } from '~/lib/project'
import { read } from './frames'
import { pieces } from './lines'

export interface Change {
  type: 'Parameter' | 'File' | 'Entry'
  key: string
  before?: ForgeVar
  mine?: ForgeVar
  theirs?: ForgeVar
  offset?: number
  line?: number
  column?: number
  context?: string
  conflict: boolean
}

export function differences(base: Project, mine: Project, theirs: Project) {
  const out: Change[] = []
  function add(item: Omit<Change, 'conflict'>) {
    if (item.theirs === item.before || item.theirs === item.mine) return
    out.push({ ...item, conflict: item.mine !== item.before })
  }
  add({ type: 'Entry', key: 'Entry point', before: base.entry, mine: mine.entry, theirs: theirs.entry })
  for (const field of ['vars', 'files'] as const) {
    const type = field === 'vars' ? 'Parameter' : 'File'
    const paths = new Set([...Object.keys(base[field]), ...Object.keys(theirs[field])])
    for (const key of [...paths].sort()) {
      const a = read<ForgeVar>(base[field], key)
      const b = read<ForgeVar>(mine[field], key)
      const c = read<ForgeVar>(theirs[field], key)
      if (a === c || b === c) continue
      if (field === 'files' && typeof a === 'string' && typeof b === 'string' && typeof c === 'string') {
        for (const p of pieces(a, b, c)) add({ type, key, ...p })
      } else add({ type, key, before: a, mine: b, theirs: c })
    }
  }
  return out
}

export function applyChanges(mine: Project, selected: Change[]) {
  const project = plain(mine)
  for (const item of [...selected].reverse()) {
    const { type, key, offset, theirs } = item
    if (type === 'Entry') project.entry = String(theirs)
    else if (offset !== undefined) {
      const text = project.files[key]!
      project.files[key] = text.slice(0, offset) + theirs + text.slice(offset + String(item.mine).length)
    } else {
      const obj = type === 'File' ? project.files : project.vars
      if (theirs === undefined) delete obj[key]
      else Object.defineProperty(obj, key, { value: theirs, enumerable: true, configurable: true, writable: true })
    }
  }
  return Object.hasOwn(project.files, project.entry) ? project : null
}
