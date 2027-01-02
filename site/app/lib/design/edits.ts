import type { Project } from '~/lib/project'

export const STORE = '$edits'
export interface DesignEdit { path: string; relation: string; change: Record<string, unknown> }

export function readEdits(vars: Project['vars']): DesignEdit[] {
  try {
    const list = JSON.parse(String(vars[STORE] ?? '[]'))
    return Array.isArray(list) ? list.filter(e => e && typeof e.path === 'string' && e.change && typeof e.change === 'object') : []
  } catch { return [] }
}

export function writeEdits(list: DesignEdit[]) {
  const kept = list.filter(e => Object.keys(e.change).length)
  return kept.length ? JSON.stringify(kept) : undefined
}

export function put(list: DesignEdit[], path: string, relation: string, field: string, value: unknown) {
  const found = list.some(e => e.path === path && e.relation === relation)
  const next = list.map(e => e.path === path && e.relation === relation ? { ...e, change: { ...e.change, [field]: value } } : e)
  return found ? next : [...next, { path, relation, change: { [field]: value } }]
}

export function drop(list: DesignEdit[], at: number, field: string) {
  return list.flatMap((e, i) => {
    if (i !== at) return [e]
    const { [field]: _, ...change } = e.change
    return Object.keys(change).length ? [{ ...e, change }] : []
  })
}

export function shown(value: unknown) {
  return value === null || value === undefined ? '' : typeof value === 'string' ? value : JSON.stringify(value)
}

export function typed(text: string): unknown {
  const raw = text.trim()
  if (!raw) return undefined
  try { return JSON.parse(raw) } catch { return raw }
}
