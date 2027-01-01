import * as T from 'three/webgpu'
import type { Live } from '../live/live'
import type { KindInfo, Node, WorldIndex } from './format'
import type { Doc, MoveDef } from './glb'
import { Layer } from './layer'
import type { Library } from './library'
import { type WorldState, placeOf } from './state'

export interface Batch {
  kind: string
  count: number
  fixed: number
  from: T.Vector3
  rows: Float32Array
  fade: () => number
  box: T.Box3
  node?: Node
  hidden?: Set<number>
  names?: string[]
}

interface Kind { name: string; info: KindInfo; lods: Layer[]; moves: Layer[]; defs: MoveDef[]; unit: number; mid: T.Vector3; batches: Set<Batch>; doc?: Doc; own?: Batch }
export interface Hit { id: string; part: string; kind: string; distance: number }

export const ROW = 17
const BAND = 0.75, INSIDE = 22, TOUCH = 40, ZERO = new T.Vector3()

export class Copies {
  private kinds = new Map<string, Kind>()
  private anchor = new T.Vector3()
  private cone = new T.Frustum()
  private seen = new T.Matrix4()
  private reach: { kind: Kind; batch: Batch; at: number }[] = []
  private closed = false
  drawn = 0
  tris = 0
  draws = 0

  constructor(private live: Live, private index: WorldIndex, private library: Library, private state: WorldState, private budget: () => boolean, private hides: (b: Batch) => boolean) {
    state.onMove = () => this.rearrange()
  }

  private of(name: string) {
    let k = this.kinds.get(name)
    if (!k) {
      const info = this.index.file.kinds[name]!
      const layer = (l: { files: number[] }, i: number | string) => {
        const file = l.files.map(f => this.index.name(f)).find(f => f.endsWith('.bin'))!
        return new Layer(this.live, this.library, 'world/copy/' + name + '/' + i, file, this.index.files.get(file)?.gpu ?? 0, typeof i === 'string' || i < 3)
      }
      k = { name, info, batches: new Set(), defs: [], unit: 1, mid: new T.Vector3(), lods: info.lods.map(layer), moves: (info.moves ?? []).map(m => layer(m, m.of)) }
      this.kinds.set(name, k)
      this.rearrange(k)
    }
    return k
  }

  learn(name: string, doc: Doc, own: { lods: { mesh: number }[]; moves?: MoveDef[]; unit?: number; mid?: number[] }) {
    const k = this.of(name)
    if (k.doc && own.lods.length < 2) return
    k.doc = doc
    k.defs = own.moves ?? k.defs
    k.unit = own.unit ?? 1
    k.mid.fromArray(own.mid ?? [0, 0, 0])
  }

  level(name: string, doc: Doc, mesh: number) {
    const file = doc.meshes[mesh]!.extras!.livwerk!.file!
    return Math.max(0, this.of(name).lods.findIndex(l => l.file === file))
  }

  add(b: Batch) {
    const k = this.of(b.kind)
    k.batches.add(b)
    this.hide(b)
  }

  remove(b: Batch) {
    const k = this.of(b.kind)
    k.batches.delete(b)
    if (!k.batches.size) this.release(k)
  }

  private release(k: Kind) {
    for (const l of [...k.lods, ...k.moves]) l.free()
  }

  private hide(b: Batch) {
    b.hidden = undefined
    for (const m of this.state.moved.values()) {
      if (m.kind !== b.kind && m.kind + ' inside' !== b.kind) continue
      const [x, , z] = m.home
      for (let n = 0; n < b.count; n++) if (Math.abs(b.rows[n * ROW + 12]! + b.from.x - x) < 0.4 && Math.abs(b.rows[n * ROW + 14]! + b.from.z - z) < 0.4) (b.hidden ??= new Set()).add(n)
    }
  }

  private rearrange(only?: Kind) {
    for (const k of only ? [only] : this.kinds.values()) {
      if (k.own) k.batches.delete(k.own)
      k.own = undefined
      const list = [...this.state.moved].filter(([, m]) => m.kind === k.name)
      for (const b of k.batches) this.hide(b)
      if (!list.length) continue
      const rows = new Float32Array(list.length * ROW), box = new T.Box3()
      list.forEach(([, m], n) => {
        rows.set(m.row, n * ROW)
        box.expandByPoint(new T.Vector3(m.row[12], m.row[13], m.row[14]))
      })
      k.own = { kind: k.name, count: list.length, fixed: -1, from: ZERO, rows, fade: () => 1, box: box.expandByScalar(k.info.wide), names: list.map(([id]) => id) }
      k.batches.add(k.own)
    }
  }

  private load(k: Kind, l: Layer) {
    if (k.doc && l.state === 'none') void l.load(k.doc, this.anchor, () => !this.closed && k.batches.size > 0)
  }

  private best(k: Kind, want: number, near: boolean) {
    const last = k.lods.length - 1
    let i = 0
    while (i < last && k.info.lods[i + 1]!.err <= want) i++
    k.lods[i]!.asked = true
    if (near || this.budget()) this.load(k, k.lods[i]!)
    if (k.lods[i]!.state === 'ready') return i
    for (let j = i + 1; j <= last; j++) if (k.lods[j]!.state === 'ready') return j
    for (let j = i - 1; j >= 0; j--) if (k.lods[j]!.state === 'ready') return j
    this.load(k, k.lods[last]!)
    return -1
  }

  name(b: Batch, n: number) {
    b.names ??= Array.from({ length: b.count }, (_, i) => placeOf(b.kind, b.rows[i * ROW + 12]! + b.from.x, b.rows[i * ROW + 14]! + b.from.z))
    return b.names[n]!
  }

  private swing(k: Kind, i: number, row: T.Matrix4, id: string) {
    const d = k.defs[i]!, p = this.state.at(id, d.of)
    if (!p) return row
    const s = p * p * (3 - 2 * p), goal = (Math.abs(d.range[1]) >= Math.abs(d.range[0]) ? d.range[1] : d.range[0]) * s, axis = new T.Vector3().fromArray(d.axis)
    if (d.slide) return row.multiply(new T.Matrix4().makeTranslation(axis.multiplyScalar(goal / k.unit)))
    const at = new T.Vector3().fromArray(d.at).sub(k.mid).divideScalar(k.unit)
    return row.multiply(new T.Matrix4().makeTranslation(at)).multiply(new T.Matrix4().makeRotationAxis(axis, T.MathUtils.degToRad(goal))).multiply(new T.Matrix4().makeTranslation(at.negate()))
  }

  private parts(k: Kind, b: Batch, n: number, x: number, y: number, z: number, fade: number, d: number) {
    const id = this.name(b, n)
    if (d < TOUCH) this.reach.push({ kind: k, batch: b, at: n })
    k.moves.forEach((l, i) => {
      l.asked = true
      this.load(k, l)
      if (l.state !== 'ready' || !k.defs[i]) return
      const m = this.swing(k, i, new T.Matrix4().fromArray(b.rows, n * ROW).setPosition(x, y, z), id).elements
      l.put(m, 0, m[12]!, m[13]!, m[14]!, fade)
    })
  }

  update(eye: T.Vector3, px: number, tau: number) {
    const { camera } = this.live, ball = new T.Sphere()
    this.cone.setFromProjectionMatrix(this.seen.multiplyMatrices(camera.projectionMatrix, camera.matrixWorldInverse), camera.coordinateSystem, camera.reversedDepth)
    this.anchor.set(Math.round(eye.x / 64) * 64, 0, Math.round(eye.z / 64) * 64)
    this.drawn = this.tris = this.draws = 0
    this.reach = []
    for (const k of this.kinds.values()) {
      if (!k.batches.size) continue
      for (const l of k.lods) l.begin()
      for (const l of k.moves) l.begin()
      const wide = k.info.wide
      for (const b of k.batches) {
        const whole = b.fade()
        if (whole === 0) continue
        const away = b.box.distanceToPoint(eye), inside = away < 60
        if (k.info.inside && away > wide + INSIDE || !inside && (!this.cone.intersectsBox(b.box) || this.hides(b))) continue
        const dx = b.from.x - this.anchor.x, dy = b.from.y, dz = b.from.z - this.anchor.z, { rows } = b
        for (let n = 0, o = 0; n < b.count; n++, o += ROW) {
          if (b.hidden?.has(n)) continue
          const x = rows[o + 12]! + dx, y = rows[o + 13]! + dy, z = rows[o + 14]! + dz, big = rows[o + 16]!
          const ex = x + this.anchor.x - eye.x, ey = y - eye.y, ez = z + this.anchor.z - eye.z
          const d = Math.max(0.3, Math.sqrt(ex * ex + ey * ey + ez * ez) - wide * big * 0.5)
          let show = whole
          if (k.info.inside) {
            if (d > INSIDE) continue
            show = Math.min(whole, Math.max(1e-3, (INSIDE - d) / 5))
          }
          if (inside && d > 45) {
            ball.center.set(x + this.anchor.x, y, z + this.anchor.z)
            ball.radius = wide * big
            if (!this.cone.intersectsSphere(ball)) continue
          }
          let i = b.fixed
          if (i >= 0) {
            if (k.lods[i]!.state !== 'ready') i = this.best(k, k.info.lods[i]!.err, false)
            if (i >= 0) k.lods[i]!.put(rows, o, x, y, z, show)
            continue
          }
          const want = k.info.inside || k.moves.length && d < TOUCH ? 0 : d * tau / px / big
          i = this.best(k, want, d < 80)
          if (i < 0) continue
          if (i < 2 && d < 120) k.lods[i]!.sharpen()
          const up = k.lods[i + 1], err = k.info.lods[i + 1]?.err ?? 0
          if (up && want > err * 0.5) this.load(k, up)
          if (up?.state === 'ready' && want > err * BAND && want < err && Math.abs(show) === 1) {
            const mix = Math.max((want / err - BAND) / (1 - BAND), 1e-4)
            up.asked = true
            up.put(rows, o, x, y, z, mix)
            show = -mix
          }
          k.lods[i]!.put(rows, o, x, y, z, show)
          if (i === 0 && k.moves.length) this.parts(k, b, n, x, y, z, show, d)
        }
      }
      k.lods.forEach((l, i) => {
        this.draws += l.flush(this.anchor)
        this.drawn += l.drawn
        this.tris += l.drawn * k.info.lods[i]!.tris
      })
      for (const l of k.moves) this.draws += l.flush(this.anchor)
    }
  }

  pick(ray: T.Ray): Hit | null {
    let best: Hit | null = null
    const inverse = new T.Matrix4(), local = new T.Ray(), at = new T.Vector3()
    for (const { kind, batch, at: n } of this.reach) kind.moves.forEach((l, i) => {
      if (l.state !== 'ready' || !kind.defs[i]) return
      const id = this.name(batch, n), row = new T.Matrix4().fromArray(batch.rows, n * ROW)
      row.setPosition(row.elements[12] + batch.from.x, row.elements[13] + batch.from.y, row.elements[14] + batch.from.z)
      this.swing(kind, i, row, id)
      if (!local.copy(ray).applyMatrix4(inverse.copy(row).invert()).intersectBox(l.box, at)) return
      const distance = at.applyMatrix4(row).distanceTo(ray.origin)
      if (!best || distance < best.distance) best = { id, part: kind.defs[i]!.of, kind: kind.name, distance }
    })
    return best
  }

  near(eye: T.Vector3, name: string) {
    let best: { id: string; kind: string; row: Float32Array; at: T.Vector3 } | null = null, far = Infinity
    const k = this.kinds.get(name)
    for (const b of k?.batches ?? []) if (b.fixed < 0) for (let n = 0; n < b.count; n++) {
      if (b.hidden?.has(n)) continue
      const at = new T.Vector3(b.rows[n * ROW + 12]! + b.from.x, b.rows[n * ROW + 13]! + b.from.y, b.rows[n * ROW + 14]! + b.from.z), d = at.distanceTo(eye)
      if (d < far) [best, far] = [{ id: this.name(b, n), kind: name, row: b.rows.slice(n * ROW, n * ROW + ROW), at }, d]
    }
    return best
  }

  status() {
    const all = [...this.kinds.values()].flatMap(k => [...k.lods, ...k.moves]), sum = (l: Layer) => Object.values(l.took).reduce((a, b) => a + b, 0)
    const slow = all.filter(l => l.state === 'ready').sort((a, b) => sum(b) - sum(a)).slice(0, 3).map(l => ({ id: l.id.slice(11), ...l.took }))
    return { ready: all.filter(l => l.state === 'ready').length, loading: all.filter(l => l.state === 'wait').map(l => l.id.slice(11)), slow }
  }

  tidy() {
    for (const k of this.kinds.values()) {
      if (!k.batches.size) this.release(k)
      else for (const l of [...k.lods.slice(0, -1), ...k.moves]) if (!l.asked && !l.count) l.free()
    }
  }

  dispose() {
    this.closed = true
    for (const k of [...this.kinds.values()]) this.release(k)
  }
}
