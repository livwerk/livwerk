import { Vector3 } from 'three'
import { tuple, xyz } from './mesh'
import type { Fit } from './fit'

export type Control = (key: string, value: number, unit?: string, min?: number, max?: number) => string
const vec = (p: Vector3) => JSON.stringify(tuple(p))
function translated(a: Fit, b: Fit) {
  const x = a.mesh, y = b.mesh
  if (x.pos.length !== y.pos.length || x.tris.length !== y.tris.length || !!x.nrm !== !!y.nrm || !!x.rgb !== !!y.rgb) return false
  const delta = b.center.clone().sub(a.center), q = new Vector3()
  const tol = Math.max(...Object.values(a.dims)) * 1e-7
  return x.pos.every((p, i) => q.copy(p).add(delta).distanceTo(y.pos[i]!) <= tol)
    && x.tris.every((v, i) => v === y.tris[i])
    && !x.nrm?.some((v, i) => v.distanceTo(y.nrm![i]!) > 1e-6)
    && !x.rgb?.some((v, i) => v.some((c, j) => c !== y.rgb![i]![j]))
}
function matches(a: Fit, b: Fit) {
  if (a.kind !== b.kind || a.sides !== b.sides) return false
  if (JSON.stringify(a.mesh.mat) !== JSON.stringify(b.mesh.mat)) return false
  if (a.kind === 'mesh') return translated(a, b)
  if (a.up.distanceTo(b.up) > 0.00001 || Math.abs(a.spin - b.spin) > 0.001) return false
  if (a.levels?.length !== b.levels?.length || a.levels?.some((v, i) => Math.abs(v - b.levels![i]!) > 0.00001)) return false
  return Object.entries(a.dims).every(([key, n]) => Math.abs(n - b.dims[key]!) <= n * 0.00005)
}
export function families(parts: Fit[], link: boolean) {
  const groups: Fit[][] = []
  for (const p of parts) {
    const family = link && groups.find(g => matches(p, g[0]!))
    if (family) family.push(p)
    else groups.push([p])
  }
  return groups
}

function grid(offsets: Vector3[], tol: number, control: Control) {
  const lanes = xyz.map(k => {
    const rows = offsets.map(q => q[k]).sort((a, b) => a - b)
    const values = rows.filter((n, i) => !i || n - rows[i - 1]! > tol)
    const pitch = (values.at(-1)! - values[0]!) / Math.max(1, values.length - 1)
    if (values.some((n, i) => Math.abs(n - pitch * (i - (values.length - 1) / 2)) > tol)) return null
    return { pitch, count: values.length }
  })
  if (lanes.some(l => !l) || lanes.reduce((p, l) => p * l!.count, 1) !== offsets.length) return
  const cells = offsets.map(q => xyz.map((k, j) => lanes[j]!.pitch ? Math.round(q[k] / lanes[j]!.pitch * 2) : 0))
  if (new Set(cells.map(row => row.join())).size !== cells.length) return
  const pitches = lanes.map((lane, i) => lane!.pitch ? control('Pitch' + xyz[i]!.toUpperCase(), lane!.pitch) : 0)
  return { label: 'Grid ' + lanes.filter(l => l!.count > 1).map(l => l!.count).join(' × '), expression: JSON.stringify(cells) + '.map(cell => cell.map((n, k) => n * [' + pitches.join(', ') + '][k] / 2))' }
}

export function pattern(group: Fit[], control: Control) {
  const n = group.length
  const center = group.reduce((p, q) => p.add(q.center), new Vector3()).multiplyScalar(1 / n)
  if (n === 1) return { label: '', center, expression: '' }
  const offsets = group.map(p => p.center.clone().sub(center))
  const span = Math.max(...offsets.map(d => d.length()))
  const tol = Math.max(span * 0.00001, 1e-9)
  if (span > tol) {
    const u = offsets.find(p => p.length() > span * 0.99)!.clone().normalize()
    const pitch = 2 * span / (n - 1)
    offsets.sort((a, b) => a.dot(u) - b.dot(u))
    const linear = offsets.every((p, i) => p.distanceTo(u.clone().multiplyScalar(i * pitch - span)) <= tol)
    if (linear) {
      const axis = xyz.find(k => Math.abs(u[k]) > 0.999999)
      const p = group[0]!
      const symmetric = ['box', 'ellipsoid', 'torus'].includes(p.kind) || (p.sides && p.sides % 2 === 0 && (p.kind === 'cylinder' || axis !== 'y'))
      const pair = n === 2 && axis && (p.kind === 'ball' || p.spin === 0 && p.up.y === 1 && symmetric)
      const count = n === 2 ? '2' : control('Count', n, '', 1, n + Math.min(n, 12))
      const step = control('Pitch', pitch)
      return { label: pair ? 'Mirror ' + axis!.toUpperCase() : 'Row', center, expression: 'Array.from({ length: ' + count + ' }, (_, i) => ' + vec(u) + '.map(d => d * ' + step + ' * (i - (' + count + ' - 1) / 2)))' }
    }
    const regular = grid(offsets, tol, control)
    if (regular) return { ...regular, center }
    if (n >= 3 && offsets.every(p => Math.abs(p.length() - span) < tol)) {
      const a = u.clone(), b = offsets.find(p => Math.abs(p.dot(a) / span) < 0.999999)
      if (b) {
        const v = b.clone().addScaledVector(a, -a.dot(b)).normalize()
        const angles = offsets.map(p => Math.atan2(p.dot(v), p.dot(a)))
        const ids = angles.map(t => Math.round(t * n / (2 * Math.PI)))
        if (new Set(ids.map(i => (i + n) % n)).size === n && ids.every((id, i) => {
          const t = 2 * Math.PI * id / n
          return offsets[i]!.distanceTo(a.clone().multiplyScalar(span * Math.cos(t)).addScaledVector(v, span * Math.sin(t))) < tol
        })) {
          const count = control('Count', n, '', 3, n + Math.min(n, 12))
          const radius = control('Orbit', span)
          const expression = 'Array.from({ length: ' + count + ' }, (_, i) => {\n    const t = i * 2 * Math.PI / ' + count + '\n    return ' + vec(a) + '.map((d, k) => ' + radius + ' * (d * Math.cos(t) + ' + vec(v) + '[k] * Math.sin(t)))\n  })'
          return { label: 'Ring', center, expression }
        }
      }
    }
  }
  return { label: 'Repeated', center, expression: JSON.stringify(offsets.map(tuple)) + '.map(p => p.map(v => v * ' + control('Spread', 1, '') + '))' }
}
