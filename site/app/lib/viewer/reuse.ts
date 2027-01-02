import * as THREE from 'three'
import { type Model, drawable, imageBytes, materials, release, resources } from './model'

type Attribute = THREE.BufferAttribute | THREE.InterleavedBufferAttribute

function equalBytes(a: ArrayBufferView, b: ArrayBufferView) {
  if (a === b) return true
  const n = a.byteLength
  if (n !== b.byteLength || a.constructor !== b.constructor) return false
  if ((a.byteOffset | b.byteOffset | n) % 4 === 0) {
    const x = new Uint32Array(a.buffer, a.byteOffset, n / 4)
    const y = new Uint32Array(b.buffer, b.byteOffset, n / 4)
    for (let i = 0; i < x.length; ++i) if (x[i] !== y[i]) return false
  } else {
    const x = new Uint8Array(a.buffer, a.byteOffset, n)
    const y = new Uint8Array(b.buffer, b.byteOffset, n)
    for (let i = 0; i < n; ++i) if (x[i] !== y[i]) return false
  }
  return true
}

function attribute(a?: Attribute | null, b?: Attribute | null) {
  if (!a || !b) return a === b
  if (a.constructor !== b.constructor || a.itemSize !== b.itemSize || a.normalized !== b.normalized || a.count !== b.count) return false
  if (a instanceof THREE.InterleavedBufferAttribute && b instanceof THREE.InterleavedBufferAttribute) {
    if (a.offset !== b.offset || a.data.stride !== b.data.stride) return false
  }
  return equalBytes(a.array, b.array)
}

function geometry(a: THREE.BufferGeometry, b: THREE.BufferGeometry) {
  if (a.morphTargetsRelative !== b.morphTargetsRelative || a.name !== b.name) return false
  if (a.drawRange.start !== b.drawRange.start || a.drawRange.count !== b.drawRange.count) return false
  if (Object.keys(a.attributes).length !== Object.keys(b.attributes).length) return false
  if (JSON.stringify(a.groups) !== JSON.stringify(b.groups) || JSON.stringify(a.userData) !== JSON.stringify(b.userData)) return false
  const ma = a.morphAttributes as Record<string, Attribute[] | undefined>
  const mb = b.morphAttributes as Record<string, Attribute[] | undefined>
  if (Object.keys(ma).length !== Object.keys(mb).length) return false
  for (const k of Object.keys(ma)) {
    const x = ma[k], y = mb[k]
    if (!x || !y || x.length !== y.length || !x.every((v, i) => attribute(v, y[i]))) return false
  }
  for (const k in a.attributes) if (!attribute(a.attributes[k], b.attributes[k])) return false
  return attribute(a.index, b.index)
}

const ignore = new Set(['id', 'uuid', 'version', '_listeners', 'wireframe', 'source', 'mipmaps', 'pmremVersion', 'opacityNode'])

function properties(o: THREE.Material | THREE.Texture) {
  const entries = []
  for (const [k, v] of Object.entries(o)) {
    if (ignore.has(k) || v instanceof THREE.Texture) continue
    entries.push([k, v instanceof THREE.Color ? v.toArray() : v])
  }
  try { return JSON.stringify(entries) } catch { return o.uuid }
}

function texture(a: THREE.Texture, b: THREE.Texture) {
  const x = imageBytes.get(a), y = imageBytes.get(b)
  return x && y && properties(a) === properties(b) && equalBytes(x, y)
}

function material(a: THREE.Material, b: THREE.Material) {
  let same = a.constructor === b.constructor
  for (const k of new Set([...Object.keys(a), ...Object.keys(b)])) {
    const x = Reflect.get(a, k), y = Reflect.get(b, k)
    if (!(x instanceof THREE.Texture || y instanceof THREE.Texture)) continue
    if (x instanceof THREE.Texture && y instanceof THREE.Texture && texture(x, y)) Reflect.set(b, k, x)
    else same = false
  }
  return same && properties(a) === properties(b) ? a : b
}

function compatible(a: THREE.Object3D, b: THREE.Object3D) {
  if (a.constructor !== b.constructor || a.name !== b.name || a.children.length !== b.children.length) return false
  if (a.children.some((o, i) => o !== b.children[i])) return false
  if (a instanceof THREE.Group || a.constructor === THREE.Object3D) return true
  if (!drawable(a) || !drawable(b) || a.geometry !== b.geometry || a instanceof THREE.SkinnedMesh) return false
  const before = materials(a), after = materials(b)
  if (before.length !== after.length || !before.every((m, i) => m === after[i])) return false
  if (a instanceof THREE.InstancedMesh && b instanceof THREE.InstancedMesh) {
    if (a.count !== b.count || a.morphTexture || b.morphTexture) return false
    if (!attribute(a.instanceMatrix, b.instanceMatrix) || !attribute(a.instanceColor, b.instanceColor)) return false
  }
  return !('morphTargetInfluences' in a && a.morphTargetInfluences) && !('morphTargetInfluences' in b && b.morphTargetInfluences)
}

function walk(model: Model, visit: (node: THREE.Object3D, key: string) => THREE.Object3D) {
  const count = new Map<string, number>()
  function branch(o: THREE.Object3D, path: string): THREE.Object3D {
    const name = model.names.get(o)
    if (name) {
      const n = count.get(name) ?? 0
      count.set(name, n + 1)
      path = JSON.stringify([name, n])
    }
    for (let i = 0; i < o.children.length; i++) {
      const child = o.children[i]!
      const result = branch(child, path + '/' + i)
      if (result === child) continue
      o.children[i] = result
      result.parent = o
      child.parent = null
    }
    return o === model.root ? o : visit(o, path)
  }
  branch(model.root, '')
}

export function reuse(old: Model, next: Model) {
  const all = resources(next, resources(old))
  const index = new Map<string, THREE.Object3D>()
  const geometries = new Map<THREE.BufferGeometry, THREE.BufferGeometry>()
  const paints = new Map<THREE.Material, THREE.Material>()
  const moved = new Map<THREE.Object3D, THREE.Object3D>()
  const parents = new Set<THREE.Object3D>()
  const kept = new Set<THREE.Object3D>()
  walk(old, (o, key) => {
    index.set(key, o)
    return o
  })
  const failed = new Map<THREE.BufferGeometry, Set<THREE.BufferGeometry>>()
  const misses = new Map<THREE.Material, Set<THREE.Material>>()
  walk(next, (o, key) => {
    const prev = index.get(key)
    if (!prev || !drawable(o) || !drawable(prev)) return o
    const g = o.geometry
    if (!geometries.has(g) && !failed.get(g)?.has(prev.geometry)) {
      if (geometry(prev.geometry, g)) geometries.set(g, prev.geometry)
      else {
        if (!failed.has(g)) failed.set(g, new Set())
        failed.get(g)!.add(prev.geometry)
      }
    }
    const original = materials(prev)
    materials(o).forEach((m, i) => {
      const before = original[i]
      if (!before || paints.has(m) || misses.get(m)?.has(before)) return
      if (material(before, m) === before) paints.set(m, before)
      else {
        if (!misses.has(m)) misses.set(m, new Set())
        misses.get(m)!.add(before)
      }
    })
    return o
  })
  const paint = (m: THREE.Material) => paints.get(m) ?? m
  walk(next, (o, key) => {
    if (drawable(o)) {
      o.geometry = geometries.get(o.geometry) ?? o.geometry
      o.material = Array.isArray(o.material) ? o.material.map(paint) : paint(o.material)
    }
    const prev = index.get(key)
    if (!prev) return o
    if (!compatible(prev, o)) return o
    if (prev.parent) parents.add(prev.parent)
    for (const child of prev.children) child.parent = prev
    prev.position.copy(o.position)
    prev.quaternion.copy(o.quaternion)
    prev.scale.copy(o.scale)
    prev.userData = o.userData
    prev.castShadow = o.castShadow
    prev.receiveShadow = o.receiveShadow
    prev.visible = o.visible
    moved.set(o, prev)
    kept.add(prev)
    return prev
  })
  for (const p of parents) if (!kept.has(p)) p.children = p.children.filter(o => !kept.has(o))
  for (const [from, to] of moved) {
    const name = next.names.get(from)
    if (!name) continue
    next.names.delete(from)
    next.names.set(to, name)
  }
  for (const [name, list] of next.parts) next.parts.set(name, list.map(o => moved.get(o) ?? o))
  next.root.updateMatrixWorld(true)
  release(all, resources(next))
  return kept
}
