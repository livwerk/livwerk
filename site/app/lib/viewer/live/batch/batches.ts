import * as T from 'three/webgpu'
import { type Made, coarse } from './coarse'
import type { Hidden } from './hidden'

const HELD = 1
const HEAVY = 150

interface Entry { batch: T.BatchedMesh; id: number; local?: T.Matrix4; ball: T.Sphere }
interface Item { node: T.Mesh; entries: Entry[]; seen: boolean; at: T.Matrix4 }
interface Row { start: number; count: number; z: number; index: number }
interface Lot { mesh: T.Mesh; flip: boolean }

export interface Eye { position: T.Vector3; scale: number; limit: number; hidden?: Hidden; frustum: T.Frustum }

const signature = (g: T.BufferGeometry) => Object.entries(g.attributes).map(([k, a]) => k + a.itemSize + a.array.constructor.name + a.normalized).sort().join()

function fit(o: T.Object3D): o is T.Mesh {
  if (!(o instanceof T.Mesh) || o instanceof T.SkinnedMesh || o instanceof T.BatchedMesh || Array.isArray(o.material)) return false
  if (o.morphTargetInfluences?.length || o.renderOrder || o.geometry.drawRange.start || o.customDepthMaterial) return false
  if (o instanceof T.InstancedMesh && o.morphTexture) return false
  return !(o.material as T.Material).transparent && !(o.material as T.MeshPhysicalMaterial).transmission && !!o.geometry.attributes.position
}

export class Batches {
  readonly group = new T.Group()
  private items: Item[] = []
  private made: T.BatchedMesh[] = []
  private balls = new Map<T.BatchedMesh, T.Sphere[]>()

  private constructor(private root: T.Object3D, private eye: Eye) {
    this.group.name = 'batches'
  }

  static async build(root: T.Object3D, eye: Eye, detail: boolean) {
    const self = new Batches(root, eye), lots = new Map<string, Lot[]>(), uses = new Map<T.BufferGeometry, number>()
    root.updateMatrixWorld(true)
    root.traverse(o => {
      if (!fit(o)) return
      const flip = o.matrixWorld.determinant() < 0
      const key = [(o.material as T.Material).uuid, signature(o.geometry), o.castShadow, o.receiveShadow, flip, o instanceof T.InstancedMesh && !!o.instanceColor].join()
      const lot = lots.get(key)
      if (lot) lot.push({ mesh: o, flip })
      else lots.set(key, [{ mesh: o, flip }])
      uses.set(o.geometry, (uses.get(o.geometry) ?? 0) + (o instanceof T.InstancedMesh ? o.count : 1))
    })
    const fine = new Map<T.BufferGeometry, Made>()
    if (detail) await Promise.all([...uses].map(async ([g, n]) => {
      const tris = (g.index?.count ?? g.attributes.position!.count) / 3
      if (tris < HEAVY || tris * n < (tris < 700 ? 20000 : 2500)) return
      const made = await coarse(g)
      if (made) fine.set(g, made)
    }))
    for (const lot of lots.values()) self.pack(lot, fine)
    return self
  }

  private pack(lot: Lot[], fine: Map<T.BufferGeometry, Made>) {
    const first = lot[0]!.mesh, shapes = new Map<T.BufferGeometry, number>()
    let vertices = 0, indices = 0, many = 0
    const shape = (g: T.BufferGeometry) => fine.get(g)?.geometry ?? (g.index ? g : fill(g))
    for (const { mesh } of lot) {
      many += mesh instanceof T.InstancedMesh ? mesh.count : 1
      if (shapes.has(mesh.geometry)) continue
      shapes.set(mesh.geometry, -1)
      const g = shape(mesh.geometry)
      vertices += g.attributes.position!.count
      indices += g.index!.count
    }
    const batch = new T.BatchedMesh(many, vertices, indices, first.material as T.Material)
    batch.name = (first.material as T.Material).name
    batch.castShadow = first.castShadow
    batch.receiveShadow = first.receiveShadow
    batch.frustumCulled = false
    batch.raycast = () => {}
    if (lot[0]!.flip) batch.scale.x = -1
    batch.updateMatrixWorld()
    const levels: (Made['ranges'] | undefined)[] = []
    for (const g of shapes.keys()) {
      const id = batch.addGeometry(shape(g))
      shapes.set(g, id)
      levels[id] = fine.get(g)?.ranges
    }
    const owner: number[] = [], balls: T.Sphere[] = []
    for (const { mesh } of lot) {
      const id = shapes.get(mesh.geometry)!, entries: Entry[] = []
      const many = mesh instanceof T.InstancedMesh ? mesh.count : 1
      for (let i = 0; i < many; i++) {
        const at = batch.addInstance(id), entry: Entry = { batch, id: at, ball: new T.Sphere() }
        owner[at] = id
        balls[at] = entry.ball
        if (mesh instanceof T.InstancedMesh) {
          mesh.getMatrixAt(i, entry.local = new T.Matrix4())
          if (mesh.instanceColor) { mesh.getColorAt(i, tint); batch.setColorAt(at, tint) }
        }
        entries.push(entry)
      }
      const item: Item = { node: mesh, entries, seen: true, at: new T.Matrix4() }
      this.place(item)
      this.items.push(item)
      mesh.layers.mask = mesh.layers.mask ? 1 << HELD : 0
    }
    batch.setCustomSort(this.sort(batch, levels, owner, balls))
    this.made.push(batch)
    this.balls.set(batch, balls)
    this.group.add(batch)
  }

  private place(item: Item) {
    item.at.copy(item.node.matrixWorld)
    const { geometry } = item.node
    if (!geometry.boundingSphere) geometry.computeBoundingSphere()
    for (const e of item.entries) {
      matrix.copy(item.at)
      if (e.local) matrix.multiply(e.local)
      e.ball.copy(geometry.boundingSphere!).applyMatrix4(matrix)
      if (e.batch.scale.x < 0) matrix.premultiply(mirror)
      e.batch.setMatrixAt(e.id, matrix)
    }
  }

  private sort(batch: T.BatchedMesh, levels: (Made['ranges'] | undefined)[], owner: number[], balls: T.Sphere[]) {
    return (rows: { start: number; count: number; z: number }[], camera: T.Camera) => {
      const list = rows as Row[], ortho = camera as T.OrthographicCamera, flat = ortho.isOrthographicCamera
      const { hidden } = this.eye
      if (hidden && !flat) {
        let n = 0
        for (const row of list) if (!hidden.covers(balls[row.index]!.center, balls[row.index]!.radius)) list[n++] = row
        list.length = n
      }
      const grain = flat ? (ortho.right - ortho.left) / 2048 * 0.9 : 0
      for (const row of list) {
        const id = owner[row.index]!, ranges = levels[id]
        if (!ranges) continue
        batch.getMatrixAt(row.index, matrix)
        batch.getBoundingSphereAt(id, ball)
        const size = Math.sqrt(Math.max(matrix.elements[0]! ** 2 + matrix.elements[1]! ** 2 + matrix.elements[2]! ** 2, matrix.elements[4]! ** 2 + matrix.elements[5]! ** 2 + matrix.elements[6]! ** 2))
        ball.applyMatrix4(matrix)
        if (batch.scale.x < 0) ball.center.x *= -1
        const far = Math.max(ball.center.distanceTo(this.eye.position) - ball.radius, 0.02)
        const allowed = (flat ? grain : far * this.eye.limit / this.eye.scale) / size
        let k = 0
        while (k + 1 < ranges.length && ranges[k + 1]!.error <= allowed) k++
        row.start += ranges[k]!.start
        row.count = ranges[k]!.count
      }
      list.sort((a, b) => a.start - b.start || a.z - b.z)
    }
  }

  cull(all: boolean) {
    const { frustum, hidden } = this.eye
    for (const [batch, balls] of this.balls) batch.visible = all || balls.some(b => frustum.intersectsSphere(b) && !hidden?.covers(b.center, b.radius))
  }

  sync() {
    let changed = false
    for (const item of this.items) {
      const { node } = item
      let seen = (node.layers.mask & 1 << HELD) !== 0
      for (let o: T.Object3D | null = node; seen && o; o = o === this.root ? null : o.parent) seen = o.visible
      if (seen !== item.seen) {
        item.seen = seen
        changed = true
        for (const e of item.entries) e.batch.setVisibleAt(e.id, seen)
      }
      if (!node.matrixWorld.equals(item.at)) {
        this.place(item)
        changed = true
      }
    }
    return changed
  }

  dispose() {
    for (const { node } of this.items) if (node.layers.mask) node.layers.mask = 1
    for (const b of this.made) b.dispose()
    this.group.removeFromParent()
  }
}

const matrix = new T.Matrix4(), ball = new T.Sphere(), tint = new T.Color(), mirror = new T.Matrix4().makeScale(-1, 1, 1)
const filled = new WeakMap<T.BufferGeometry, T.BufferGeometry>()

function fill(g: T.BufferGeometry) {
  let out = filled.get(g)
  if (!out) {
    out = new T.BufferGeometry()
    for (const [name, a] of Object.entries(g.attributes)) out.setAttribute(name, a)
    out.setIndex(new T.BufferAttribute(new Uint32Array(g.attributes.position!.count).map((_, i) => i), 1))
    filled.set(g, out)
  }
  return out
}
