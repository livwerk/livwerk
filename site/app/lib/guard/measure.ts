import { Box3 } from 'three'
import type { Snapshot } from '~/lib/review/snapshot'
import { axes, matches, paired, type Axis, type Rule } from './policy'

function group(s: Snapshot, pattern: string) {
  const box = new Box3(), ids = new Set<string>()
  let triangles = 0
  for (const part of s.parts.values()) {
    if (!matches(pattern, part.id)) continue
    ids.add(part.id)
    box.union(part.box)
    triangles += part.triangles
  }
  return { box, ids, triangles }
}

const span = (box: Box3, k: Axis) => box.max[k] - box.min[k]
const center = (box: Box3, k: Axis) => (box.max[k] + box.min[k]) / 2
const separation = (a: Box3, b: Box3, k: Axis) => Math.max(b.min[k] - a.max[k], a.min[k] - b.max[k])

function measure(s: Snapshot, r: Rule): number | string {
  const id = r.part ?? '*'
  const a = group(s, id)
  if (r.metric === 'parts') return a.ids.size
  if (!a.ids.size || a.box.isEmpty()) return 'Missing geometry: ' + id
  if (r.metric === 'triangles') return a.triangles
  const k = r.axis!
  if (r.metric === 'size') return span(a.box, k)
  const b = r.other ? group(s, r.other) : a
  if (!b.ids.size || b.box.isEmpty()) return 'Missing geometry: ' + r.other
  if (paired(r.metric)) for (const p of a.ids) if (b.ids.has(p)) return 'Both selections include ' + p
  const x = a.box, y = b.box
  switch (r.metric) {
    case 'ratio': {
      const divisor = span(y, r.over!)
      return divisor > 0 ? span(x, k) / divisor : 'Denominator is zero.'
    }
    case 'align': return Math.abs(center(x, k) - center(y, k))
    case 'mate': {
      if (axes.some(d => d !== k && separation(x, y, d) > 0)) return 'Faces do not overlap in projection.'
      return y.min[k] - x.max[k]
    }
    case 'gap': {
      const gaps = axes.map(d => separation(x, y, d))
      const deepest = Math.max(...gaps)
      return deepest <= 0 ? deepest : Math.hypot(...gaps.map(v => Math.max(v, 0)))
    }
    case 'fit': return Math.min(...axes.flatMap(d => [x.min[d] - y.min[d], y.max[d] - x.max[d]]))
  }
}

export function checkRule(before: Snapshot, after: Snapshot, rule: Rule) {
  const a = measure(before, rule), b = measure(after, rule)
  const old = typeof a === 'number' && Number.isFinite(a) ? a : null
  const actual = typeof b === 'number' && Number.isFinite(b) ? b : null
  const { min, max, metric } = rule
  const unit = metric === 'parts' || metric === 'triangles' || metric === 'ratio' ? metric : 'm'
  const error = actual === null ? (typeof b === 'string' ? b : 'Non-finite measurement.')
    : min !== undefined && actual < min ? 'Below minimum.'
      : max !== undefined && actual > max ? 'Above maximum.' : null
  return { rule, unit, before: old, actual, ok: !error, error }
}
