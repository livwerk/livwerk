import * as THREE from 'three'
import { attributes, type Attribute, type Part } from './metrics'
import type { Paint, Snapshot } from './snapshot'

export const colors = {
  Added: '#10b981', Removed: '#f04456', Moved: '#268bff', Deformed: '#ff9c16', Material: '#c16df6',
}
export type Kind = keyof typeof colors
export interface Change {
  id: string
  kinds: Kind[]
  before?: Part
  after?: Part
}

function same(a: ArrayLike<number>, b: ArrayLike<number>) {
  if (a.length !== b.length) return false
  for (let i = 0; i < a.length; i++) if (a[i] !== b[i]) return false
  return true
}

function equal(a?: Attribute | null, b?: Attribute | null) {
  if (!a || !b) return a === b
  if (a.itemSize !== b.itemSize || a.count !== b.count || a.normalized !== b.normalized) return false
  if (a.array.constructor !== b.array.constructor) return false
  if (!('data' in a) && !('data' in b)) return same(a.array, b.array)
  for (let i = 0; i < a.count; i++) {
    for (let j = 0; j < a.itemSize; j++) if (a.getComponent(i, j) !== b.getComponent(i, j)) return false
  }
  return true
}

type Matches = Map<Paint, Map<Paint, boolean>>

function imagesMatch(a: Paint, b: Paint) {
  return a.images.length === b.images.length && a.images.every((bytes, j) => same(bytes, b.images[j]!))
}

export function paintsOf(snap: Snapshot, part: Part) {
  const names = new Set(part.meshes.flatMap(m => [m.material].flat().map(x => x.name)))
  return [...names].flatMap(k => snap.paints.get(k) ?? [])
}

export function materialFields(base: Snapshot, next: Snapshot, change: Change) {
  if (!change.before || !change.after || !change.kinds.includes('Material')) return []
  const left = paintsOf(base, change.before), right = paintsOf(next, change.after)
  const labels = new Set<string>()
  function visit(a: unknown, b: unknown, label: string) {
    if (a === b) return
    if (a && b && typeof a === 'object' && typeof b === 'object' && !Array.isArray(a) && !Array.isArray(b)) {
      for (const key of new Set([...Object.keys(a), ...Object.keys(b)])) visit(Reflect.get(a, key), Reflect.get(b, key), key)
    } else if (JSON.stringify(a) !== JSON.stringify(b)) labels.add(label)
  }
  if (left.length !== right.length) labels.add('Material slots')
  left.forEach((a, i) => {
    const b = right[i]
    if (!b) return
    if (a.key !== b.key) visit(JSON.parse(a.key), JSON.parse(b.key), 'Material')
    if (!imagesMatch(a, b)) labels.add('Texture content')
  })
  if (!labels.size) labels.add('Vertex colors, UVs or assignments')
  return [...labels]
}

function samePaint(left: THREE.Mesh, right: THREE.Mesh, base: Snapshot, next: Snapshot, cache: Matches) {
  const a = [left.material].flat() as THREE.Material[]
  const b = [right.material].flat() as THREE.Material[]
  return a.length === b.length && a.every((mat, i) => {
    const x = base.paints.get(mat.name), y = next.paints.get(b[i]!.name)
    if (!x || !y) return !x && !y && mat.name === b[i]!.name
    if (x.key !== y.key) return false
    const known = cache.get(x) ?? new Map<Paint, boolean>()
    if (!known.has(y)) known.set(y, imagesMatch(x, y))
    cache.set(x, known)
    return known.get(y)
  })
}

const point = (a: Attribute, i: number) => new THREE.Vector3(a.getX(i), a.getY(i), a.getZ(i))

function frame(a: Attribute, i: number, j: number) {
  const origin = point(a, 0)
  const x = point(a, i).sub(origin).normalize()
  const z = new THREE.Vector3().crossVectors(x, point(a, j).sub(origin)).normalize()
  return new THREE.Matrix4().makeBasis(x, new THREE.Vector3().crossVectors(z, x), z).setPosition(origin)
}

function rigid(a: Attribute, b: Attribute) {
  if (a.count !== b.count || a.count < 3) return null
  const start = point(a, 0)
  const delta = point(b, 0).sub(start)
  let move = new THREE.Matrix4().makeTranslation(delta.x, delta.y, delta.z)
  const p = new THREE.Vector3(), q = new THREE.Vector3()
  function fits() {
    for (let k = 0; k < a.count; k++) {
      p.set(a.getX(k), a.getY(k), a.getZ(k)).applyMatrix4(move)
      q.set(b.getX(k), b.getY(k), b.getZ(k))
      if (p.distanceToSquared(q) > 1e-12 * Math.max(1, q.lengthSq())) return false
    }
    return true
  }
  if (fits()) return move
  let i = 1, j = 2
  while (i < a.count && point(a, i).distanceToSquared(start) < 1e-14) i++
  if (i >= a.count) return null
  const axis = point(a, i).sub(start).normalize()
  while (j < a.count && point(a, j).sub(start).cross(axis).lengthSq() < 1e-14) j++
  if (j >= a.count) return null
  move = frame(b, i, j).multiply(frame(a, i, j).invert())
  return fits() ? move : null
}

function transforms(left: THREE.Matrix4, right: THREE.Matrix4, flags: Set<Kind>) {
  if (left.equals(right)) return
  const p = new THREE.Vector3(), r = new THREE.Quaternion(), s = new THREE.Vector3()
  const t = new THREE.Vector3(), u = new THREE.Quaternion(), v = new THREE.Vector3()
  left.decompose(p, r, s)
  right.decompose(t, u, v)
  const moved = !p.equals(t) || !r.equals(u)
  if (moved) flags.add('Moved')
  if (!moved || s.distanceToSquared(v) > 1e-12 * Math.max(1, s.lengthSq())) flags.add('Deformed')
}

function compareMesh(a: THREE.Mesh, b: THREE.Mesh, flags: Set<Kind>) {
  const left = attributes(a.geometry), right = attributes(b.geometry)
  const x = left.get('position'), y = right.get('position')
  const matrix = b.matrixWorld.clone()
  let baked = false
  if (x && y && !equal(x, y)) {
    const change = rigid(x, y)
    if (change) {
      matrix.multiply(change)
      baked = true
    } else flags.add('Deformed')
  }
  transforms(a.matrixWorld, matrix, flags)
  if (baked && matrix.equals(a.matrixWorld) && b.matrixWorld.equals(a.matrixWorld)) flags.add('Deformed')
  for (const k of new Set([...left.keys(), ...right.keys()])) {
    if (k === 'position' || (baked && (k === 'normal' || k === 'tangent'))) continue
    if (!equal(left.get(k), right.get(k))) flags.add(/color|^uv/.test(k) ? 'Material' : 'Deformed')
  }
  if (!same(a.morphTargetInfluences ?? [], b.morphTargetInfluences ?? [])) flags.add('Deformed')
  const ai = a instanceof THREE.InstancedMesh ? a : null
  const bi = b instanceof THREE.InstancedMesh ? b : null
  if ((ai?.count ?? 1) !== (bi?.count ?? 1)) flags.add('Deformed')
  if (ai && bi && !equal(ai.instanceMatrix, bi.instanceMatrix)) {
    const old = new THREE.Matrix4(), next = new THREE.Matrix4()
    for (let i = 0; i < Math.min(ai.count, bi.count); i++) {
      ai.getMatrixAt(i, old)
      bi.getMatrixAt(i, next)
      transforms(old, next, flags)
      if (flags.has('Moved') && flags.has('Deformed')) break
    }
  }
  if (!equal(ai?.instanceColor ?? null, bi?.instanceColor ?? null)) flags.add('Material')
  if (a instanceof THREE.SkinnedMesh && b instanceof THREE.SkinnedMesh) {
    if (a.skeleton.bones.length !== b.skeleton.bones.length || a.skeleton.bones.some((bone, i) =>
      !bone.matrixWorld.equals(b.skeleton.bones[i]!.matrixWorld) || !a.skeleton.boneInverses[i]!.equals(b.skeleton.boneInverses[i]!))) flags.add('Deformed')
  } else if (a.type !== b.type) flags.add('Deformed')
}

export function differences(base: Snapshot, next: Snapshot): Change[] {
  const changes: Change[] = []
  const cache: Matches = new Map()
  for (const id of new Set([...base.parts.keys(), ...next.parts.keys()])) {
    const before = base.parts.get(id), after = next.parts.get(id)
    const flags = new Set<Kind>()
    if (!before) flags.add('Added')
    else if (!after) flags.add('Removed')
    else {
      if (before.meshes.length !== after.meshes.length) {
        flags.add('Deformed')
        flags.add('Material')
      }
      before.meshes.forEach((left, i) => {
        const right = after.meshes[i]
        if (!right) return
        compareMesh(left, right, flags)
        if (!samePaint(left, right, base, next, cache)) flags.add('Material')
      })
    }
    if (flags.size) changes.push({ id, kinds: [...flags], before, after })
  }
  return changes
}
