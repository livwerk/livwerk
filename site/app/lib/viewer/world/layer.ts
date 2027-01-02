import * as T from 'three/webgpu'
import type { Live } from '../live/live'
import type { Doc } from './glb'
import type { Library } from './library'
import type { Turns } from './turns'

const START = 1025, FAR = 4097
const EACH = 68

export class Layer {
  state: 'none' | 'wait' | 'ready' = 'none'
  count = 0
  drawn = 0
  asked = false
  used = 0
  took: Record<string, number> = {}
  box = new T.Box3()
  private meshes: T.InstancedMesh[] = []
  private room = 0
  private bytes = 0

  constructor(private live: Live, private library: Library, private turns: Turns, readonly id: string, private name: string, readonly file: string, private weight: number, private role: 'seen' | 'part' | 'cast', private ready: () => void = () => {}) {}

  async load(doc: Doc, anchor: T.Vector3, alive: () => boolean) {
    const at = doc.meshes.findIndex(m => m.name === this.name)
    if (at < 0 || this.state !== 'none') return
    this.state = 'wait'
    let from = performance.now()
    const lap = (name: string) => {
      this.took[name] = Math.round(performance.now() - from)
      from = performance.now()
    }
    try {
      const bin = await this.library.bytes(this.file)
      lap('read')
      const made = await Promise.all(doc.meshes[at]!.primitives.map(async p => [await this.library.geometry(doc, p, () => bin), await (this.role === 'cast' ? this.library.cast(doc, p.material) : this.library.material(doc, p.material, 'copy'))] as const))
      this.library.drop(this.file)
      lap('decode')
      if (!alive() || this.live.disposed) {
        for (const [g, m] of made) g.dispose(), this.library.leave(m)
        this.state = 'none'
        return
      }
      this.room ||= this.role === 'part' || made.length > 1 ? START : FAR
      this.box.makeEmpty()
      this.meshes = made.map(([g, m]) => {
        const p = g.getAttribute('position')
        if (this.role === 'part') for (let i = 0; i < p.count; i++) this.box.expandByPoint(new T.Vector3(p.getX(i), p.getY(i), p.getZ(i)))
        return this.mesh(g, m)
      })
      this.weigh()
      await this.show(anchor)
      lap('compile')
      this.state = 'ready'
      this.cast()
      this.ready()
      this.live.touch()
    } catch (e) {
      this.state = 'none'
      console.warn('World copies', this.id, e)
    }
  }

  private cast() {
    if (this.role !== 'seen') for (const m of this.meshes) void this.turns.alone(() => {
      m.castShadow = true
      this.live.shade()
    })
  }

  private weigh() {
    const now = this.meshes.length ? this.weight + this.room * EACH * this.meshes.length : 0
    this.library.gpu += now - this.bytes
    this.bytes = now
  }

  private mesh(g: T.BufferGeometry, m: T.Material) {
    const out = new T.InstancedMesh(g, m, this.room)
    g.setAttribute('fade', new T.InstancedBufferAttribute(new Float32Array(this.room), 1).setUsage(T.DynamicDrawUsage) as unknown as T.BufferAttribute)
    out.instanceMatrix.setUsage(T.DynamicDrawUsage)
    out.count = 0
    out.frustumCulled = false
    out.castShadow = false
    out.receiveShadow = true
    if (this.role === 'cast') out.layers.set(2)
    return out
  }

  private async show(anchor: T.Vector3) {
    const root = new T.Group(), { meshes } = this
    root.position.copy(anchor)
    root.add(...meshes)
    root.updateMatrixWorld(true)
    if (this.role !== 'cast') for (const m of meshes) await this.turns.alone(() => this.live.disposed ? undefined : this.live.compile(m))
    if (this.meshes === meshes) await this.live.blocks.add(this.id, root, { box: new T.Box3(), batch: false })
  }

  begin() {
    this.count = 0
    this.asked = false
  }

  put(row: ArrayLike<number>, o: number, x: number, y: number, z: number, fade: number) {
    const n = this.count++
    if (n >= this.room) return
    for (const m of this.meshes) {
      const to = m.instanceMatrix.array as Float32Array, at = n * 16
      for (let q = 0; q < 12; q++) to[at + q] = row[o + q]!
      to[at + 12] = x
      to[at + 13] = y
      to[at + 14] = z
      to[at + 15] = 1
      ;(m.geometry.getAttribute('fade').array as Float32Array)[n] = fade
    }
  }

  flush(anchor: T.Vector3) {
    if (this.state !== 'ready') return 0
    const count = this.drawn = Math.min(this.count, this.room)
    for (const m of this.meshes) {
      m.count = count
      m.visible = count > 0
      if (m.parent && !m.parent.position.equals(anchor)) {
        m.parent.position.copy(anchor)
        m.parent.updateMatrixWorld(true)
      }
      if (!count) continue
      const fade = m.geometry.getAttribute('fade') as unknown as T.InstancedBufferAttribute
      for (const [a, size] of [[m.instanceMatrix, 16], [fade, 1]] as const) {
        a.clearUpdateRanges()
        a.addUpdateRange(0, count * size)
        a.needsUpdate = true
      }
    }
    if (this.count > this.room) this.grow(anchor)
    return count ? this.meshes.length : 0
  }

  private grow(anchor: T.Vector3) {
    this.room = Math.max(this.count * 1.5 | 0, this.room * 2)
    this.meshes = this.meshes.map(old => {
      const next = this.mesh(old.geometry, old.material as T.Material)
      old.dispose()
      return next
    })
    this.weigh()
    void this.show(anchor).then(() => this.cast())
  }

  sharpen() {
    for (const m of this.meshes) this.library.sharpen(m.material as T.MeshStandardNodeMaterial)
  }

  free() {
    if (this.state !== 'ready') return
    this.live.blocks.remove(this.id)
    for (const m of this.meshes) {
      m.geometry.dispose()
      this.library.leave(m.material as T.Material)
      m.dispose()
    }
    this.meshes = []
    this.weigh()
    this.state = 'none'
    this.count = this.drawn = 0
  }
}
