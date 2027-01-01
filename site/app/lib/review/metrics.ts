import * as THREE from 'three'
import type { ForgeReport } from '~/forge'
import type { Model } from '~/lib/viewer/model'

export type Attribute = THREE.BufferAttribute | THREE.InterleavedBufferAttribute
export type Meter = 'triangles' | 'bytes' | 'ms' | 'uses'
export interface Unit {
  part: string
  ms: number
  uses: number
  reused: boolean
}
export interface Part {
  id: string
  meshes: THREE.Mesh[]
  box: THREE.Box3
  triangles: number
  bytes: number
  uses: number
  ms?: number
  unit?: Unit
}

export function units(report: ForgeReport | null): Unit[] {
  return Array.isArray(report?.parts) ? report.parts.filter((item): item is Unit =>
    typeof item?.part === 'string' && Number.isFinite(item.ms) && Number.isFinite(item.uses)) : []
}

export function attributes(g: THREE.BufferGeometry) {
  const attrs = new Map<string, Attribute>(Object.entries(g.attributes))
  if (g.index) attrs.set('#index', g.index)
  for (const [k, list] of Object.entries(g.morphAttributes)) {
    list?.forEach((a, i) => attrs.set('morph.' + k + i, a))
  }
  return attrs
}

function nameOf(model: Model, mesh: THREE.Mesh) {
  for (let o: THREE.Object3D | null = mesh; o; o = o.parent) {
    const name = model.names.get(o)
    if (name) return name
  }
  return mesh.name || '(unnamed)'
}

function newPart(id: string): Part {
  return { id, meshes: [], box: new THREE.Box3(), triangles: 0, bytes: 0, uses: 1 }
}

function parentName(id: string) {
  const last = id.lastIndexOf('.')
  return last < 0 ? '' : id.slice(0, last)
}

export function measure(model: Model, report: ForgeReport) {
  const parts = new Map<string, Part>()
  const counts = new Map<THREE.BufferGeometry, number>()
  const objects = new Map(report.objects.map(o => [o.id, o]))
  const links = new Map<string, string>()
  for (const [node, id] of model.names) {
    const note = node.userData.livwerk
    if (typeof note?.part !== 'string') continue
    links.set(id, note.part)
    if (Array.isArray(note.ids)) for (const child of note.ids) if (typeof child === 'string') links.set(child, note.part)
  }
  const times = new Map<string, Unit | null>()
  for (const unit of units(report)) times.set(unit.part, times.has(unit.part) ? null : unit)
  model.root.traverse(o => {
    if (!(o instanceof THREE.Mesh)) return
    const id = nameOf(model, o)
    const part = parts.get(id) ?? newPart(id)
    part.meshes.push(o)
    parts.set(id, part)
    const copies = o instanceof THREE.InstancedMesh ? o.count : 1
    const g = o.geometry
    counts.set(g, (counts.get(g) ?? 0) + copies)
    const indices = g.index?.count ?? g.attributes.position?.count ?? 0
    part.triangles += copies * Math.floor(Math.max(0, Math.min(indices - g.drawRange.start, g.drawRange.count)) / 3)
    part.box.expandByObject(o, true)
  })
  let triangles = 0, bytes = 0
  const all = new Set<ArrayBufferLike>()
  for (const p of parts.values()) {
    const buffers = new Set<ArrayBufferLike>()
    function add(a: Attribute) {
      const data = a.array.buffer
      if (!buffers.has(data)) p.bytes += data.byteLength
      if (!all.has(data)) bytes += data.byteLength
      buffers.add(data)
      all.add(data)
    }
    for (const mesh of p.meshes) {
      p.uses = Math.max(p.uses, counts.get(mesh.geometry) ?? 1)
      attributes(mesh.geometry).forEach(add)
      if (mesh instanceof THREE.InstancedMesh) {
        add(mesh.instanceMatrix)
        if (mesh.instanceColor) add(mesh.instanceColor)
      }
    }
    triangles += p.triangles
    const ms = objects.get(p.id)?.ms
    let key = p.id
    while (key && !times.has(key) && !links.has(key)) key = parentName(key)
    p.unit = times.get(links.get(key) ?? key) ?? undefined
    p.ms = typeof ms === 'number' && Number.isFinite(ms) ? ms : p.unit?.ms
  }
  return { parts, triangles, bytes }
}

const number = new Intl.NumberFormat('en-US', { maximumFractionDigits: 2 })
export function valueOf(meter: Meter, n?: number) {
  if (n === undefined) return '—'
  if (meter === 'ms') return number.format(n) + ' ms'
  if (meter === 'uses') return number.format(n) + '×'
  if (meter === 'triangles') return number.format(n) + ' tris'
  if (n < 1024) return n + ' B'
  return n < 1048576 ? number.format(n / 1024) + ' KiB' : number.format(n / 1048576) + ' MiB'
}

export function heat(n: number | undefined, max: number) {
  if (n === undefined) return '#93989b'
  const k = max > 0 ? Math.log1p(n) / Math.log1p(max) : 0
  return new THREE.Color().setHSL((1 - k) * 0.57, 0.86, 0.51, THREE.SRGBColorSpace).getStyle()
}
