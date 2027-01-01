import { Box3, Matrix4, Vector3 } from 'three'
import { axes, xyz } from './mesh'
import type { Island } from './components'

export type Kind = 'box' | 'ball' | 'ellipsoid' | 'cylinder' | 'cone' | 'frustum' | 'torus' | 'lathe' | 'mesh'
export interface Fit {
  mesh: Island
  kind: Kind
  center: Vector3
  dims: Record<string, number>
  up: Vector3
  spin: number
  sides?: number
  levels?: number[]
}
const basis = (up: Vector3, front = Math.abs(up.y) > 0.9 ? axes[2] : new Vector3(0, -1, 0)) => {
  const x = new Vector3().crossVectors(up, front).normalize()
  return new Matrix4().makeBasis(x, up, x.clone().cross(up))
}
function pose(frame: Matrix4) {
  const up = new Vector3().setFromMatrixColumn(frame, 1)
  const base = basis(up), front = new Vector3().setFromMatrixColumn(frame, 2)
  const spin = Math.atan2(front.dot(new Vector3().setFromMatrixColumn(base, 0)), front.dot(new Vector3().setFromMatrixColumn(base, 2))) * 180 / Math.PI
  return { up, spin }
}
const aligned = (a: Vector3, b: Vector3) => Math.abs(a.dot(b)) > 0.999999999
function measures(m: Island, center: Vector3) {
  const planes = new Map<string, { normal: Vector3; area: number }>()
  let volume = 0, area = 0
  const normal = new Vector3(), edge = new Vector3()
  for (let i = 0; i < m.tris.length; i += 3) {
    const a = m.pos[m.tris[i]!]!, b = m.pos[m.tris[i + 1]!]!, c = m.pos[m.tris[i + 2]!]!
    normal.subVectors(b, a).cross(edge.subVectors(c, a))
    const size = normal.length() / 2
    area += size
    volume += Math.abs(normal.dot(edge.subVectors(a, center))) / 6
    if (planes.size > 4096) continue
    normal.normalize()
    const key = normal.toArray().map(v => Math.round(v * 10000)).join(',')
    const face = planes.get(key)
    if (face) face.area += size
    else planes.set(key, { normal: normal.clone(), area: size })
  }
  const normals: Vector3[] = []
  for (const f of [...planes.values()].sort((a, b) => b.area - a.area)) {
    if (normals.length >= 8 || f.area < area * 0.002) break
    if (!normals.some(n => aligned(n, f.normal))) normals.push(f.normal)
  }
  return { area, volume, normals }
}
function boxFaces(p: Vector3[], tris: number[], r: Vector3) {
  for (let i = 0; i < tris.length; i += 3) {
    const a = p[tris[i]!]!, b = p[tris[i + 1]!]!, c = p[tris[i + 2]!]!
    if (!xyz.some(k => Math.abs(Math.abs(a[k]) - r[k]) + Math.abs(a[k] - b[k]) + Math.abs(a[k] - c[k]) < 0.001 * r[k])) return false
  }
  return true
}
const near = (a: number, b: number, tolerance = 0.001) => Math.abs(a - b) <= b * tolerance
const lengths = (s: Vector3) => ({ width: s.x, height: s.y, depth: s.z })

type Turned = Pick<Fit, 'kind' | 'dims' | 'sides' | 'levels'> & { phase: number; invert?: boolean; origin?: Vector3 }
function turned(points: Vector3[], half: Vector3, area: number): Turned | undefined {
  const h = 2 * half.y, tol = h * 0.0001
  let outer = 0, inner = Infinity
  for (const p of points) {
    const r = Math.hypot(p.x, p.z)
    outer = Math.max(outer, r)
    inner = Math.min(inner, r)
  }
  if (points.length >= 48 && inner > 0.01 * outer) {
    const radius = (outer + inner) / 2, tube = (outer - inner) / 2
    if (tube > 1e-8 && near(area, 4 * Math.PI ** 2 * radius * tube, 0.08) && points.every(p => near(Math.hypot(Math.hypot(p.x, p.z) - radius, p.y), tube, 0.012))) {
      return { kind: 'torus' as Kind, dims: { radius, tube }, phase: 0 }
    }
  }
  const rings: { y: number; r: number; points: Vector3[] }[] = []
  for (const p of points) {
    let ring = rings.find(q => Math.abs(p.y - q.y) <= tol)
    if (!ring) {
      if (rings.length === 32) return
      rings.push(ring = { y: p.y, r: 0, points: [] })
    }
    ring.r = Math.max(ring.r, Math.hypot(p.x, p.z))
    ring.points.push(p)
  }
  if (rings.length < 2) return
  rings.sort((a, b) => a.y - b.y)
  const cap = rings[0]!.r > rings.at(-1)!.r ? rings[0]! : rings.at(-1)!
  const rim = new Map<string, Vector3>()
  for (const p of cap.points) {
    const key = Math.round(1e5 * p.x / outer) + ':' + Math.round(1e5 * p.z / outer)
    rim.set(key, p)
    if (rim.size > 257) return
  }
  if (rim.size < 5) return
  const origin = new Vector3()
  for (const p of rim.values()) origin.add(p)
  origin.divideScalar(rim.size).setY(0)
  if (origin.length() > outer * 0.15) return
  for (const ring of rings) {
    ring.r = 0
    for (const p of ring.points) {
      p.sub(origin)
      ring.r = Math.max(ring.r, Math.hypot(p.x, p.z))
    }
  }
  let sides = 0, phase = 0
  for (const [i, ring] of rings.entries()) {
    const end = i === 0 || i === rings.length - 1
    if (ring.r < 0.0001 * outer) {
      if (!end) return
      ring.r = 0
      continue
    }
    const angles: number[] = []
    for (const p of ring.points) {
      const d = Math.hypot(p.x, p.z)
      if (d < 0.0001 * outer && end) continue
      if (!near(d, ring.r, 0.0005)) return
      angles.push(Math.atan2(p.z, p.x))
    }
    angles.sort((a, b) => a - b)
    const clean = angles.filter((a, j) => !j || a - angles[j - 1]! > 0.0002)
    if (clean.length > 1 && clean[0]! + 2 * Math.PI - clean.at(-1)! < 0.0002) clean.pop()
    sides ||= clean.length
    if (clean.length !== sides || sides < 5 || sides > 256) return
    const step = 2 * Math.PI / sides
    if (!i || !rings[i - 1]!.r) {
      phase = (clean[0]! % step + step) % step
      if (phase < 0.00001 || step - phase < 0.00001) phase = 0
    }
    if (clean.some(a => Math.abs((a - phase) / step - Math.round((a - phase) / step)) > 0.004)) return
  }
  if (!sides) return
  let expected = 0
  for (const [i, q] of rings.entries()) {
    if (!i || i === rings.length - 1) expected += sides * Math.sin(2 * Math.PI / sides) * q.r ** 2 / 2
    if (i) {
      const prev = rings[i - 1]!, angle = Math.PI / sides
      expected += sides * Math.sin(angle) * (prev.r + q.r) * Math.hypot((prev.r - q.r) * Math.cos(angle), q.y - prev.y)
    }
  }
  if (!near(area, expected, 0.003)) return
  const start = rings[0]!.r, stop = rings.at(-1)!.r
  const linear = rings.every(q => Math.abs(q.r - (start + (stop - start) * (q.y / h + 0.5))) < outer * 0.0005)
  if (!linear) {
    if (rings.length > 12 || rings.some(q => q.r < 1e-8)) return
    const dims: Record<string, number> = { height: h }
    rings.forEach((q, i) => { dims['radius' + (i + 1)] = q.r })
    return { kind: 'lathe' as Kind, dims, levels: rings.map(q => q.y / h), sides, phase, origin }
  }
  const radius = start || stop, top = start ? stop : 0
  if (radius < 1e-8 || top && top < 1e-8) return
  const kind: Kind = !top ? 'cone' : near(top, radius, 0.0005) ? 'cylinder' : 'frustum'
  const dims: Record<string, number> = { radius, height: h }
  if (kind === 'frustum') dims.top = top
  return { kind, dims, sides, phase, origin, invert: !start }
}

export function fit(mesh: Island, exact: boolean): Fit {
  const box = new Box3().setFromPoints(mesh.pos)
  const center = box.getCenter(new Vector3()), size = box.getSize(new Vector3())
  const raw: Fit = { mesh, kind: 'mesh', center, dims: lengths(size), up: axes[1], spin: 0 }
  if (exact || !mesh.closed || mesh.rgb || mesh.tris.length < 12) return raw
  const { volume, area, normals } = measures(mesh, center)
  const frames = [new Matrix4()]
  if (mesh.frame) {
    const up = axes[1].clone().transformDirection(mesh.frame), front = axes[2].clone().transformDirection(mesh.frame)
    if (Math.abs(up.dot(front)) < 0.00001) frames.push(basis(up, front))
  }
  if (normals.length === 3 && normals.every((a, i) => normals.every((b, j) => i === j || Math.abs(a.dot(b)) < 0.00001))) {
    frames.push(basis(normals[0]!, normals[1]!))
  }
  const candidates = [axes[1], axes[0], axes[2], ...normals.slice(0, 4)]
  for (const up of candidates) {
    if (!frames.some(f => aligned(up, new Vector3().setFromMatrixColumn(f, 1)))) frames.push(basis(up))
  }
  for (const frame of frames) {
    const back = frame.clone().transpose(), points = mesh.pos.map(p => p.clone().sub(center).applyMatrix4(back))
    const bounds = new Box3().setFromPoints(points), offset = bounds.getCenter(new Vector3())
    const half = bounds.getSize(new Vector3()).multiplyScalar(0.5)
    if (Math.min(...half.toArray()) <= 1e-7) continue
    for (const p of points) p.sub(offset)
    const data = { mesh, center: offset.applyMatrix4(frame).add(center), ...pose(frame) }
    const product = half.x * half.y * half.z
    if (near(volume, 8 * product) && boxFaces(points, mesh.tris, half)) {
      return { ...data, kind: 'box', dims: lengths(half.multiplyScalar(2)) }
    }
    if (points.length >= 24 && near(volume, 4 * Math.PI * product / 3, 0.09) && points.every(p => near(Math.hypot(p.x / half.x, p.y / half.y, p.z / half.z), 1, 0.008))) {
      if (near(half.x, half.y) && near(half.z, half.y)) return { ...data, kind: 'ball', dims: { radius: half.y } }
      return { ...data, kind: 'ellipsoid', dims: { radiusX: half.x, radiusY: half.y, radiusZ: half.z } }
    }
    const round = turned(points, half, area)
    if (round) {
      const { phase, invert, origin, ...shape } = round
      if (origin) data.center.add(origin.applyMatrix4(frame))
      const orientation = frame.clone().multiply(new Matrix4().makeRotationY(-phase))
      if (invert) orientation.multiply(new Matrix4().makeRotationX(Math.PI))
      return { ...data, ...shape, ...pose(orientation) }
    }
  }
  return raw
}
