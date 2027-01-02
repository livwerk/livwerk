import * as T from 'three/webgpu'
import type { Live } from '../live/live'
import { type Cast, Casts } from './casts'
import type { KindInfo, Node, WorldIndex } from './format'
import type { Interact } from '../operate'
import type { Doc } from './glb'
import { Layer } from './layer'
import type { Library } from './library'
import { type WorldState, placeOf } from './state'
import { swing } from './swing'
import type { Turns } from './turns'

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

interface Kind { name: string; casts: Cast[]; info: KindInfo; lods: Layer[]; moves: Layer[]; interact?: Interact; unit: number; mid: T.Vector3; batches: Set<Batch>; doc?: Doc; own?: Batch }
export interface Hit { id: string; part: number; kind: string; distance: number }

export const ROW = 17
const BAND = 0.75, INSIDE = 22, TOUCH = 40, SPECK = 4, ZERO = new T.Vector3()

export class Copies {
  private kinds = new Map<string, Kind>()
  private anchor = new T.Vector3()
  private cone = new T.Frustum()
  private seen = new T.Matrix4()
  private reach: { kind: Kind; batch: Batch; at: number }[] = []
  private closed = false
  private homes = new WeakMap<Batch, Kind>()
  private turn = 0
  private casts: Casts
  drawn = 0
  tris = 0
  draws = 0

  constructor(private live: Live, private index: WorldIndex, private library: Library, private turns: Turns, private state: WorldState, private budget: () => boolean, private hides: (b: Batch) => boolean) {
    this.casts = new Casts(live)
    state.onMove = () => {
      this.rearrange()
      this.casts.touch()
    }
  }

  private of(name: string) {
    const info = this.index.file.kinds[name]!
    let k = this.kinds.get(name)
    if (k && k.info !== info) {
      this.kinds.set(name + '~' + ++this.turn, k)
      k = undefined
    }
    if (!k) {
      const mark = name + (this.turn ? '~' + this.turn : '')
      const layer = (l: { files: number[] }, i: number) => {
        const file = l.files.map(f => this.index.name(f)).find(f => f.endsWith('.bin'))!
        return new Layer(this.live, this.library, this.turns, 'world/copy/' + mark + '/' + i, name + '~' + (i + 1), file, this.index.files.get(file)?.gpu ?? 0, i < info.lods.length ? 'seen' : 'part', info.sway ? info.high : 0)
      }
      const last = (err: number) => info.lods.reduce((at, l, i) => (l.err <= err ? i : at), 0), bands = info.wide < 1.6 ? [[0.015, 0, 40]] as const : [[0.015, 0, 45], [0.1, 45, 160], [0.35, 160, 420]] as const
      const cast = (i: number, from: number, to: number) => {
        const l = layer(info.lods[i]!, i)
        return { layer: new Layer(this.live, this.library, this.turns, 'world/cast/' + mark + '/' + i + '/' + from, name + '~' + (i + 1), l.file, 0, 'cast', 0, () => this.casts.touch()), from, to }
      }
      const casts = info.inside || info.wide < 0.8 || info.high < 0.3 ? [] : bands.map(([err, from, to]) => cast(last(err), from, to))
      k = { name, info, casts, batches: new Set(), unit: 1, mid: new T.Vector3(), lods: info.lods.map(layer), moves: (info.moves ?? []).map((m, i) => layer(m, info.lods.length + i)) }
      this.kinds.set(name, k)
      this.rearrange(k)
    }
    return k
  }

  learn(name: string, doc: Doc, own: { lods: { mesh: number }[]; interact?: Interact; unit?: number; mid?: number[] }) {
    const k = this.of(name)
    if (k.doc && own.lods.length < 2) return
    k.doc = doc
    k.interact = own.interact ?? k.interact
    k.unit = own.unit ?? 1
    k.mid.fromArray(own.mid ?? [0, 0, 0])
  }

  level(name: string, doc: Doc, mesh: number) {
    return Math.min(this.of(name).lods.length, Number(doc.meshes[mesh]!.name.split('~').at(-1))) - 1
  }

  add(b: Batch) {
    const k = this.of(b.kind)
    k.batches.add(b)
    this.homes.set(b, k)
    this.hide(b)
    if (k.casts.length) this.casts.touch()
  }

  remove(b: Batch) {
    this.homes.get(b)?.batches.delete(b)
  }

  private release(k: Kind) {
    for (const l of [...k.lods, ...k.moves, ...k.casts.map(c => c.layer)]) l.free()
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
    const last = k.lods.length - 1, poor = near ? k.info.wide * 0.02 : Infinity
    let i = 0
    while (i < last && k.info.lods[i + 1]!.err <= want) i++
    const own = k.lods[i]!
    own.asked = true
    own.near ||= near
    if (own.state === 'ready') return i
    let some = i
    while (some < last && k.info.lods[some + 1]!.err <= poor) some++
    if (near) k.lods[some]!.near = true
    if (k.lods[some]!.state !== 'ready') this.load(k, k.lods[some]!)
    else if (near || this.budget()) this.load(k, own)
    for (let j = i + 1; j <= some; j++) if (k.lods[j]!.state === 'ready') return j
    for (let j = i - 1; j >= 0; j--) if (k.lods[j]!.state === 'ready') return j
    return -1
  }

  name(b: Batch, n: number) {
    b.names ??= Array.from({ length: b.count }, (_, i) => placeOf(b.kind, b.rows[i * ROW + 12]! + b.from.x, b.rows[i * ROW + 14]! + b.from.z))
    return b.names[n]!
  }

  private row(k: Kind, b: Batch, n: number, i: number) {
    const m = new T.Matrix4().fromArray(b.rows, n * ROW), by = k.interact && swing(k.interact, i, this.state, this.name(b, n), k.unit, k.mid)
    return by === 'hidden' ? null : by ? m.multiply(by) : m
  }

  private parts(k: Kind, b: Batch, n: number, x: number, y: number, z: number, fade: number, d: number) {
    if (d < TOUCH) this.reach.push({ kind: k, batch: b, at: n })
    k.moves.forEach((l, i) => {
      l.asked = l.near = true
      this.load(k, l)
      const m = l.state === 'ready' && this.row(k, b, n, i)?.elements
      if (m) l.put(m, 0, m[12]! - b.rows[n * ROW + 12]! + x, m[13]! - b.rows[n * ROW + 13]! + y, m[14]! - b.rows[n * ROW + 14]! + z, fade)
    })
  }

  update(eye: T.Vector3, px: number, tau: number, dt: number) {
    this.casts.step(eye, dt, () => [...this.kinds.values()].filter(k => k.batches.size && k.casts.length).map(k => () => this.casts.fill(k.casts, k.batches, k.info.wide, ROW, this.anchor)))
    const { camera } = this.live, ball = new T.Sphere()
    this.cone.setFromProjectionMatrix(this.seen.multiplyMatrices(camera.projectionMatrix, camera.matrixWorldInverse), camera.coordinateSystem, camera.reversedDepth)
    this.anchor.set(Math.round(eye.x / 64) * 64, 0, Math.round(eye.z / 64) * 64)
    this.drawn = this.tris = this.draws = 0
    this.reach = []
    for (const k of this.kinds.values()) {
      for (const l of k.lods) l.begin()
      for (const l of k.moves) l.begin()
      const wide = k.info.wide, end = Math.max(k.info.high, wide * 0.12) * px / SPECK
      for (const b of k.batches) {
        const whole = b.fade()
        if (whole === 0) continue
        const away = b.box.distanceToPoint(eye), inside = away < 60
        if (b.fixed < 0 && away > end * 2.5 || k.info.inside && away > wide + INSIDE || !inside && (!this.cone.intersectsBox(b.box) || this.hides(b))) continue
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
          } else if (b.fixed < 0 && d > end * big * 0.85) {
            if (d > end * big) continue
            if (show === 1) show = Math.max(1e-3, (1 - d / (end * big)) / 0.15)
          }
          if (inside && d > 45) {
            ball.center.set(x + this.anchor.x, y, z + this.anchor.z)
            ball.radius = wide * big
            if (!this.cone.intersectsSphere(ball)) continue
          }
          let i = b.fixed
          if (i >= 0) {
            if (k.lods[i]!.state !== 'ready') i = this.best(k, k.info.lods[i]!.err, away < 80)
            if (i >= 0) k.lods[i]!.put(rows, o, x, y, z, show, big)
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
            up.put(rows, o, x, y, z, mix, big)
            show = -mix
          }
          k.lods[i]!.put(rows, o, x, y, z, show, big)
          if (i === 0 && k.moves.length) this.parts(k, b, n, x, y, z, show, d)
        }
      }
      k.lods.forEach((l, i) => {
        this.draws += l.flush(this.anchor)
        this.drawn += l.drawn
        this.tris += l.drawn * k.info.lods[i]!.tris
      })
      for (const l of k.moves) this.draws += l.flush(this.anchor)
      if (k.batches.size) for (const c of k.casts) this.load(k, c.layer)
    }
  }

  pick(ray: T.Ray): Hit | null {
    let best: Hit | null = null
    const inverse = new T.Matrix4(), local = new T.Ray(), at = new T.Vector3()
    for (const { kind, batch, at: n } of this.reach) kind.moves.forEach((l, i) => {
      const row = l.state === 'ready' && this.row(kind, batch, n, i)
      if (!row) return
      row.premultiply(new T.Matrix4().makeTranslation(batch.from))
      if (!local.copy(ray).applyMatrix4(inverse.copy(row).invert()).intersectBox(l.box, at)) return
      const distance = at.applyMatrix4(row).distanceTo(ray.origin)
      if (!best || distance < best.distance) best = { id: this.name(batch, n), part: i, kind: kind.name, distance }
    })
    return best
  }

  press({ id, kind, part }: Hit) {
    const data = this.kinds.get(kind)?.interact, control = data?.controls.find(c => c.nodes.includes(part))
    if (data && control) this.state.press(id, data, control)
    return control?.name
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

  room(eye: T.Vector3, now: string) {
    let best: { id: string; box: T.Box3 } | null = null, far = Infinity
    for (const k of this.kinds.values()) if (k.info.inside) for (const b of k.batches) {
      const { wide } = k.info
      if (b.box.distanceToPoint(eye) > wide * 2.2) continue
      for (let n = 0; n < b.count; n++) {
        const at = new T.Vector3(b.rows[n * ROW + 12]! + b.from.x, b.rows[n * ROW + 13]! + b.from.y, b.rows[n * ROW + 14]! + b.from.z), d = at.distanceTo(eye), id = this.name(b, n)
        if (d > wide * (id === now ? 2.2 : 1.6) || d * (id === now ? 0.8 : 1) > far) continue
        far = d
        best = { id, box: new T.Box3(new T.Vector3(at.x - wide * 0.53, at.y - wide * 0.3, at.z - wide * 0.53), new T.Vector3(at.x + wide * 0.53, at.y + wide * 0.5, at.z + wide * 0.53)) }
      }
    }
    return best
  }

  status() {
    const all = [...this.kinds.values()].flatMap(k => [...k.lods, ...k.moves]), sum = (l: Layer) => Object.values(l.took).reduce((a, b) => a + b, 0)
    const slow = all.filter(l => l.state === 'ready').sort((a, b) => sum(b) - sum(a)).slice(0, 3).map(l => ({ id: l.id.slice(11), ...l.took }))
    return { ready: all.filter(l => l.state === 'ready').length, loading: all.filter(l => l.state === 'wait').map(l => l.id.slice(11)), slow }
  }

  tidy(now: number, tight: boolean) {
    for (const [key, k] of this.kinds) if (key !== k.name && !k.batches.size) {
      this.release(k)
      this.kinds.delete(key)
    }
    for (const k of this.kinds.values()) for (const l of [...k.lods, ...k.moves, ...k.casts.map(c => c.layer)]) {
      if (k.batches.size && (l.asked || l.count)) l.used = now
      else if (now - l.used > (tight ? 2 : 90)) l.free()
    }
  }

  dispose() {
    this.closed = true
    for (const k of [...this.kinds.values()]) this.release(k)
  }
}
