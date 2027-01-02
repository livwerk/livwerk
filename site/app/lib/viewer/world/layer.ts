import * as T from 'three/webgpu'
import type { Live } from '../live/live'
import type { Doc } from './glb'
import type { Library } from './library'
import { WIDE, instanced, places } from './placed'
import type { Turns } from './turns'

const START = 1025, FAR = 4097
const EACH = WIDE * 4

export class Layer {
  state: 'none' | 'wait' | 'ready' = 'none'
  count = 0
  drawn = 0
  asked = false
  used = 0
  near = false
  took: Record<string, number> = {}
  box = new T.Box3()
  private meshes: T.Mesh<T.InstancedBufferGeometry>[] = []
  private data = places(0)
  private room = 0
  private bytes = 0

  constructor(private live: Live, private library: Library, private turns: Turns, readonly id: string, private name: string, readonly file: string, private weight: number, private role: 'seen' | 'part' | 'cast', private sway: number, private ready: () => void = () => {}) {}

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
      this.data = places(this.room)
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
    if (this.role !== 'seen') for (const m of this.meshes) void this.turns.run(() => {
      m.castShadow = true
      this.live.shade()
    })
  }

  private weigh() {
    const now = this.meshes.length ? this.weight + this.room * EACH : 0
    this.library.gpu += now - this.bytes
    this.bytes = now
  }

  private mesh(g: T.BufferGeometry, m: T.Material) {
    const out = new T.Mesh(instanced(g, this.data), m)
    Object.assign(out, { frustumCulled: false, castShadow: false, receiveShadow: true })
    out.userData.still = true
    if (this.role === 'cast') out.layers.set(2)
    return out
  }

  private async show(anchor: T.Vector3) {
    const root = new T.Group(), { meshes } = this
    root.position.copy(anchor)
    root.add(...meshes)
    root.updateMatrixWorld(true)
    this.live.looks.dress(root)
    if (this.role !== 'cast') await Promise.all(meshes.map(m => this.turns.compile(() => this.live.disposed ? undefined : this.live.compile(m), this.near ? -1 : 1)))
    if (this.meshes === meshes) await this.live.blocks.add(this.id, root, { box: new T.Box3(), batch: false })
  }

  begin() {
    this.count = 0
    this.asked = false
  }

  put(row: ArrayLike<number>, o: number, x: number, y: number, z: number, fade: number, big = 1) {
    const n = this.count++
    if (n >= this.room) return
    const to = this.data.array as Float32Array, at = n * WIDE
    for (let q = 0; q < 3; q++) {
      to[at + q * 4] = row[o + q]!
      to[at + q * 4 + 1] = row[o + q + 4]!
      to[at + q * 4 + 2] = row[o + q + 8]!
    }
    to[at + 3] = x
    to[at + 7] = y
    to[at + 11] = z
    to[at + 12] = fade
    to[at + 13] = this.sway * big
  }

  flush(anchor: T.Vector3) {
    if (this.state !== 'ready') return 0
    const count = this.drawn = Math.min(this.count, this.room)
    for (const m of this.meshes) {
      m.geometry.instanceCount = count
      m.visible = count > 0
      if (m.parent && !m.parent.position.equals(anchor)) {
        m.parent.position.copy(anchor)
        m.parent.updateMatrixWorld(true)
      }
    }
    if (count) {
      this.data.clearUpdateRanges()
      this.data.addUpdateRange(0, count * WIDE)
      this.data.needsUpdate = true
    }
    if (this.count > this.room) this.grow(anchor)
    return count ? this.meshes.length : 0
  }

  private grow(anchor: T.Vector3) {
    this.room = Math.max(this.count * 1.5 | 0, this.room * 2)
    this.data = places(this.room)
    const old = this.meshes
    this.meshes = old.map(m => this.mesh(m.geometry, m.material as T.Material))
    this.weigh()
    void this.show(anchor).then(() => {
      this.cast()
      for (const m of old) m.geometry.dispose()
    })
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
    }
    this.meshes = []
    this.data = places(0)
    this.weigh()
    this.state = 'none'
    this.count = this.drawn = 0
  }
}
