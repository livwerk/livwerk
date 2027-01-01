import type { ForgeIssue } from '~/forge/types'
import type { Snapshot } from '~/lib/review/snapshot'

export interface Finding extends ForgeIssue {
  source: 'issue' | 'mesh' | 'warning'
  count: number
}

function findings(s: Snapshot) {
  const out: Finding[] = []
  for (const issue of s.report.issues) {
    const count = typeof issue.same === 'number' && issue.same > 0 ? issue.same + 1 : 1
    out.push({ ...issue, source: 'issue', count })
  }
  for (const object of s.report.objects) {
    const source = s.report.lines[object.id]
    if (Array.isArray(object.problems)) {
      for (const problem of object.problems) {
        out.push({ ...source, kind: 'Mesh problem', source: 'mesh', who: object.id, text: String(problem), count: 1 })
      }
    }
    if (object.closed === false && !(Array.isArray(object.problems) && object.problems.length)) {
      out.push({ ...source, kind: 'Open mesh', source: 'mesh', who: object.id, count: 1 })
    }
  }
  for (const text of s.report.warnings) out.push({ kind: 'Warning', text, source: 'warning', count: 1 })
  return out
}

function key(f: Finding) {
  const pair = [f.who, f.with]
  if (f.kind === 'Intersection' || f.kind === 'Overlapping faces') pair.sort()
  const text = f.source === 'mesh' ? f.text?.replace(/^\d+\s+/, '') : f.text
  return JSON.stringify([f.source, f.kind, pair, text])
}

function worse(old: Finding, next: Finding) {
  if (next.count > old.count) return true
  if (next.source === 'mesh' && parseInt(next.text ?? '') > parseInt(old.text ?? '')) return true
  for (const k of ['deep', 'gap']) {
    const a = old[k], b = next[k]
    if (typeof b === 'number' && b > (typeof a === 'number' ? a : 0)) return true
  }
  return false
}

export function quality(before: Snapshot, after: Snapshot) {
  const previous = findings(before), current = findings(after)
  const remaining = new Map<string, Finding[]>()
  for (const f of previous) {
    const id = key(f), list = remaining.get(id) ?? []
    list.push(f)
    remaining.set(id, list)
  }
  const added: Finding[] = [], worsened: { before: Finding; after: Finding }[] = []
  for (const f of current) {
    const list = remaining.get(key(f))
    if (!list?.length) added.push(f)
    else {
      const i = list.findIndex(old => !worse(old, f))
      const old = list.splice(i < 0 ? 0 : i, 1)[0]!
      if (i < 0) worsened.push({ before: old, after: f })
    }
  }
  return {
    previous: previous.length, current, added, worsened, resolved: [...remaining.values()].flat(),
    truncated: [...previous, ...current].some(item => item.kind === 'more'),
  }
}
