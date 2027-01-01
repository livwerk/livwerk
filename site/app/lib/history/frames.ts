import { shallowReactive } from 'vue'
import type { Project } from '~/lib/project'

type Splice = [number, number, string]

export interface Frame {
  id: string
  root: string
  branch: string
  name: string
  parent: string
  merged: string
  source: string
  depth: number
  at: number
  title: string
  edits: string[]
  data: Omit<Project, 'files'>
  files: Record<string, Splice | null>
}

const uid = () => Array.from(crypto.getRandomValues(new Uint32Array(4)), n => n.toString(36)).join('-')
const keys = (a: object, b: object) => [...new Set([...Object.keys(a), ...Object.keys(b)])]
export const read = <T>(map: Record<string, T>, key: string) => Object.prototype.hasOwnProperty.call(map, key) ? map[key] : undefined

export function equal(a: Project, b: Project) {
  return a.name === b.name && a.from === b.from && a.entry === b.entry
    && keys(a.vars, b.vars).every(k => read(a.vars, k) === read(b.vars, k))
    && keys(a.files, b.files).every(k => read(a.files, k) === read(b.files, k))
}

export function importedOrigin(current: Project, value?: string): Project | undefined {
  if (!value) return
  try {
    const [entry, entries, vars] = JSON.parse(value)
    if (typeof entry !== 'string' || !Array.isArray(entries) || !vars || typeof vars !== 'object') return
    const files = Object.fromEntries(entries)
    if (!Object.hasOwn(files, entry) || Object.values(files).some(s => typeof s !== 'string')) return
    const original = { ...current, entry, files, vars }
    if (!equal(original, current)) return original
  } catch {}
}

function splice(before = '', after?: string): Splice | null {
  if (after === undefined) return null
  let i = 0
  let n = 0
  const min = Math.min(before.length, after.length)
  while (i < min && before[i] === after[i]) i++
  while (n < min - i && before[before.length - n - 1] === after[after.length - n - 1]) n++
  return [i, before.length - n, after.slice(i, after.length - n)]
}

function expand(frame: Frame, prev?: Project): Project {
  const files: Project['files'] = Object.assign(Object.create(null), prev?.files)
  for (const [path, patch] of Object.entries(frame.files)) {
    if (!patch) delete files[path]
    else {
      const [a, b, add] = patch
      const before = files[path] ?? ''
      files[path] = before.slice(0, a) + add + before.slice(b)
    }
  }
  return { ...frame.data, files }
}

export function stamp(frame: Frame) {
  return new Date(frame.at).toLocaleString('en-US', { month: 'short', day: 'numeric', hour: '2-digit', minute: '2-digit', second: '2-digit', hour12: false })
}

export class Book {
  frames = new Map<string, Frame>()
  tips = shallowReactive(new Map<string, Frame>())
  private cache = new Map<string, Project>()

  private remember(id: string, value: Project) {
    if (this.cache.size >= 24) this.cache.delete(this.cache.keys().next().value!)
    this.cache.set(id, value)
    return value
  }

  index(f: Frame) {
    this.frames.set(f.id, f)
    this.tips.set(f.id, f)
    if (f.parent && this.frames.get(f.parent)?.branch === f.branch) this.tips.delete(f.parent)
  }

  project(frame: Frame) {
    const path: Frame[] = []
    let p = this.cache.get(frame.id)
    let f: Frame | undefined = frame
    while (f && !p) {
      path.push(f)
      p = this.cache.get(f.parent)
      f = this.frames.get(f.parent)
    }
    if (!path.length) return p!
    while (path.length) p = expand(path.pop()!, p)
    return this.remember(frame.id, p!)
  }

  append(next: Project, prev?: Frame, title = '', fork = '', source = '', merged = '', at = Date.now()) {
    const old = prev && this.project(prev)
    const { files, ...data } = next
    const edits: string[] = []
    const delta: Frame['files'] = Object.create(null)
    for (const k of keys(old?.vars ?? {}, next.vars)) {
      if (read(old?.vars ?? {}, k) !== read(next.vars, k)) edits.push('Parameter · ' + k + ' → ' + (JSON.stringify(read(next.vars, k))?.slice(0, 72) ?? 'default'))
    }
    for (const path of keys(old?.files ?? {}, files)) {
      const before = read<string>(old?.files ?? {}, path)
      const after = read(files, path)
      if (before === after) continue
      edits.push((before === undefined ? 'Add ' : after === undefined ? 'Delete ' : 'Edit ') + path)
      delta[path] = splice(before, after)
    }
    if (old?.entry !== next.entry) edits.push('Entry · ' + next.entry)
    if (old && old.name !== next.name) edits.push('Name · ' + next.name)
    const id = uid()
    const frame: Frame = {
      id, root: prev?.root ?? id, parent: prev?.id ?? '', merged, source, at,
      depth: Math.max(prev?.depth ?? 0, this.frames.get(merged)?.depth ?? 0) + 1,
      branch: fork ? id : prev?.branch ?? id, name: fork || prev?.name || 'Main',
      title: title || ((edits[0] ?? 'Project edit') + (edits.length > 1 ? ' +' + (edits.length - 1) : '')),
      data, files: delta, edits,
    }
    this.index(frame)
    this.remember(id, next)
    return frame
  }

  path(tip: Frame) {
    const out: Frame[] = []
    for (let f: Frame | undefined = tip; f; f = this.frames.get(f.parent)) out.push(f)
    return out.reverse()
  }

  private ancestors(frame: Frame) {
    const seen = new Set<string>()
    const todo = [frame.id]
    while (todo.length) {
      const id = todo.pop()!
      const node = this.frames.get(id)
      if (!node || seen.has(id)) continue
      seen.add(id)
      todo.push(node.parent, node.merged)
    }
    return seen
  }

  common(a: Frame, b: Frame) {
    const theirs = this.ancestors(b)
    let best = this.frames.get(a.root)!
    for (const id of this.ancestors(a)) {
      const node = this.frames.get(id)!
      if (theirs.has(id) && node.depth > best.depth) best = node
    }
    return best
  }
}
