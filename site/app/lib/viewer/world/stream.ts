import * as T from 'three/webgpu'
import { KTX2Loader } from 'three/examples/jsm/loaders/KTX2Loader.js'
import { drift } from '../live/air/air'
import type { Live } from '../live/live'
import { Coast } from './coast'
import { Copies } from './copies'
import { type Node, type Point, WorldIndex } from './format'
import { ready } from './glb'
import { Library } from './library'
import { Meadow } from './meadow'
import { Meter } from './meter'
import { type Look, Selector, type Wanted } from './select'
import type { Source } from './source'
import { wind } from './placed'
import { Relief } from './relief'
import { Turns } from './turns'
import { WorldState } from './state'
import { type Made, free, make } from './tile'

export interface Options { budget?: number; error?: number; fade?: number; loads?: number }

interface Held { node: Node; gpu: number; seq: number; stop: AbortController; made?: Made; on: boolean; placed: boolean; mix: number; used: number; asked: number }

const MB = 1024 * 1024

export class World {
  readonly selector: Selector
  readonly library: Library
  readonly copies: Copies
  readonly meter = new Meter()
  readonly state = new WorldState()
  readonly relief: Relief
  readonly meadow: Meadow
  readonly coast: Coast
  private stamp = 0
  private held = new Map<string, Held>()
  private tau: number
  private off: () => void
  private last = new T.Vector3(NaN)
  private pace = new T.Vector3()
  readonly turns = new Turns()
  private busy = 0
  left = 0
  private dirty = true
  private gone = false
  private eye: Point = [0, 0, 0]
  private clock = 0
  private swept = 0
  gpu = 0
  pinned = false
  onChange?: () => void

  static async open(live: Live, source: Source, options: Options = {}) {
    const [file] = await Promise.all([source.index(), ready()])
    return new World(live, source, new WorldIndex(file), options)
  }

  constructor(private live: Live, private source: Source, readonly index: WorldIndex, private options: Options) {
    this.tau = options.error ?? 1.25
    this.live.renderer.highPrecision = true
    const ktx = new KTX2Loader().setTranscoderPath('/vendor/basis/').detectSupport(live.renderer as never)
    this.selector = new Selector(index)
    this.library = new Library(index, source, ktx, () => live.grade.anisotropy, t => this.turns.run(() => { if (!this.gone) live.renderer.initTexture(t) }), () => this.wake())
    this.relief = new Relief(index)
    this.state.changed = () => this.wake()
    this.copies = new Copies(live, index, this.library, this.turns, this.state, () => this.used < this.budget, b => b.node ? this.relief.hides(b.node, this.eye) : false)
    const { step, sketch, sea } = index.file.world
    this.meadow = new Meadow(live, step, () => this.grids())
    this.coast = new Coast(live, step, sketch, sea, () => this.grids())
    source.attach?.(index)
    source.renew = key => this.renew(key)
    source.rank = key => this.rank(key)
    this.off = live.every(dt => this.step(dt), 40)
  }

  async covered() {
    const until = performance.now() + 20000
    this.turns.limit = 40
    this.turns.width = 12
    while (!this.gone && performance.now() < until && !this.index.roots.every(r => this.held.get(r.key)?.on)) await new Promise(done => setTimeout(done, 30))
    this.turns.limit = 4
    setTimeout(() => { this.turns.width = 3 }, 6000)
    this.meter.reset()
  }

  get budget() { return (this.options.budget ?? 900) * MB }
  get used() { return this.gpu + this.library.gpu }
  get error() { return this.tau }
  get tiles() { return this.held }

  private *grids() {
    for (const h of this.held.values()) if (h.on && h.made?.grid) yield h.made.grid
  }

  wake() {
    this.dirty = true
    this.live.touch()
  }

  private look(dt: number): Look {
    const { camera, renderer } = this.live, eye = camera.position, high = renderer.getDrawingBufferSize(new T.Vector2()).y
    if (Number.isNaN(this.last.x)) this.last.copy(eye)
    const step = eye.clone().sub(this.last)
    if (step.length() > 400) step.set(0, 0, 0)
    this.pace.lerp(step.divideScalar(Math.max(dt, 1e-3)), Math.min(1, dt * 4))
    this.last.copy(eye)
    const way = camera.getWorldDirection(new T.Vector3()), t = Math.tan(T.MathUtils.degToRad(camera.fov / 2)), ahead = eye.clone().addScaledVector(this.pace, 1.2)
    return { eyes: [eye.toArray() as Point, ahead.toArray() as Point], way: way.toArray() as Point, cone: Math.atan(t * Math.hypot(1, camera.aspect)) + 0.1, px: Math.min(high, 1440) / 2 / t, tau: this.tau }
  }

  private step(dt: number) {
    if (this.gone) return false
    this.clock += dt
    const look = this.look(dt), { cut, need, open } = this.selector.run(look), fading = this.fades(dt)
    const swinging = this.state.step(dt)
    this.eye = look.eyes[0]!
    this.relief.begin(this.clock)
    this.show(open)
    for (const h of this.held.values()) if (h.placed) h.made!.root.visible = !this.relief.hides(h.node, this.eye)
    this.load(need)
    this.left = 0
    for (const key of need.keys()) if (!this.held.get(key)?.made) this.left++
    this.balance(dt, need)
    this.turns.step(dt)
    const { sky } = this.live.setting, [wx, wz] = sky.kind === 'air' ? drift(sky.wind) : [0.7, 0.7], long = Math.hypot(wx, wz) || 1
    wind.value.set(wx / long, wz / long, Math.min(2.5, long * 0.25), this.live.time)
    this.copies.update(this.live.camera.position, look.px, this.tau, dt)
    this.meadow.update(this.live.camera.position, Math.max(this.ground(this.live.camera.position.x, this.live.camera.position.z), this.index.file.world.sea ?? -1e9), this.stamp)
    this.coast.update(this.live.camera.position, this.pace.length(), this.stamp, dt)
    this.meter.frame(dt, cut, this, look)
    const moving = this.pace.lengthSq() > 1e-4 || fading || swinging || this.busy > 0 || this.turns.waiting > 0 || this.dirty
    this.dirty = false
    return moving
  }

  private fades(dt: number) {
    let any = false
    const speed = dt / (this.options.fade ?? 0.45)
    for (const h of this.held.values()) {
      const goal = h.on ? 1 : 0
      if (!h.placed || h.mix === goal) continue
      any = true
      h.mix = goal ? Math.min(1, h.mix + speed) : Math.max(0, h.mix - speed)
      this.paint(h)
      if (h.mix > 0 || h.on) continue
      this.live.blocks.remove('world/' + h.node.key)
      h.placed = false
      h.made!.batches.forEach(b => this.copies.remove(b))
      h.used = this.clock
    }
    return any
  }

  private paint(h: Held) {
    for (const m of h.made!.parts) m.userData.fade = this.fade(h)
  }

  private fade(h: Held) {
    if (!h.placed) return 0
    return h.on ? h.mix : -Math.max(1e-4, 1 - h.mix)
  }

  private show(open: (n: Node) => boolean) {
    const pick = new Set<string>()
    const can = (n: Node): boolean => !!this.held.get(n.key)?.made || open(n) && n.kids.length > 0 && n.kids.every(can)
    const go = (n: Node) => {
      const own = this.held.get(n.key)?.made
      if (open(n) && (n.kids.every(can) || !own)) n.kids.forEach(go)
      else if (own) pick.add(n.key)
    }
    this.index.roots.forEach(go)
    for (const [key, h] of this.held) {
      const on = pick.has(key)
      if (on === h.on) continue
      h.on = on
      if (!h.node.level) this.stamp++
      if (on && !h.placed) this.place(h)
      else if (h.placed) this.paint(h)
    }
  }

  private place(h: Held) {
    const made = h.made!, first = this.clock < 3 && !this.under(h.node)
    h.placed = true
    h.mix = first ? 1 : 0.02
    this.paint(h)
    made.batches.forEach(b => this.copies.add(b))
    void this.live.blocks.add('world/' + h.node.key, made.root, { box: this.boxOf(h.node), batch: false })
  }

  private under(n: Node) {
    for (let p = n.up; p; p = p.up) if (this.held.get(p.key)?.placed) return true
    return false
  }

  private load(need: Map<string, Wanted>) {
    for (const [key, h] of this.held) if (!h.made && !need.has(key) && !this.pinned) {
      h.stop.abort()
      this.held.delete(key)
    }
    for (const key of need.keys()) {
      const h = this.held.get(key)
      if (h) h.used = this.clock
    }
    const most = this.options.loads ?? 6
    if (this.busy >= most) return
    const queue = [...need.values()].filter(w => !this.held.has(w.node.key) && !this.wait.has(w.node.key)).sort((a, b) => b.weight - a.weight)
    for (const w of queue.slice(0, most - this.busy)) void this.fetch(w.node)
  }

  private wait = new Map<string, ReturnType<typeof setTimeout>>()

  private async fetch(node: Node) {
    const h: Held = { node, gpu: 0, seq: 0, stop: new AbortController(), on: false, placed: false, mix: 0, used: this.clock, asked: performance.now() }
    this.held.set(node.key, h)
    this.busy++
    try {
      const data = await this.source.read(node.info.file, h.stop.signal)
      const made = await make(node, data, this.library, this.copies, () => this.fade(h))
      if (this.gone || this.held.get(node.key) !== h) return free(made, this.library)
      await this.turns.compile(() => this.gone ? undefined : this.live.compile(made.root))
      if (this.gone || this.held.get(node.key) !== h) return free(made, this.library)
      h.made = made
      this.gpu += h.gpu = node.info.gpu
      this.meter.arrived(performance.now() - h.asked)
      this.onChange?.()
    } catch (e) {
      if (this.held.get(node.key) === h) this.held.delete(node.key)
      if ((e as Error).name === 'AbortError' || this.gone) return
      this.meter.failures++
      console.warn('World tile ' + node.key, e)
      this.wait.set(node.key, setTimeout(() => { this.wait.delete(node.key); this.wake() }, 4000))
    } finally {
      this.busy--
      this.wake()
    }
  }

  private async renew(key: string) {
    const h = this.held.get(key)
    while (h && !h.made && !this.gone && this.held.get(key) === h) await new Promise(done => setTimeout(done, 50))
    if (!h?.made || this.held.get(key) !== h) return
    const seq = ++h.seq
    try {
      const data = await this.source.read(h.node.info.file, h.stop.signal)
      const made = await make(h.node, data, this.library, this.copies, () => this.fade(h))
      await this.turns.compile(() => this.gone ? undefined : this.live.compile(made.root))
      if (this.gone || this.held.get(key) !== h || h.seq !== seq) return free(made, this.library)
      const old = h.made
      h.made = made
      this.gpu += h.node.info.gpu - h.gpu
      h.gpu = h.node.info.gpu
      if (h.placed) {
        old.batches.forEach(b => this.copies.remove(b))
        made.batches.forEach(b => this.copies.add(b))
        this.paint(h)
        await this.live.blocks.add('world/' + key, made.root, { box: this.boxOf(h.node), batch: false })
      }
      free(old, this.library)
      this.wake()
    } catch (e) { if (!this.gone && (e as Error).name !== 'AbortError') console.warn('World tile ' + key, e) }
  }

  private rank(key: string) {
    const n = this.index.nodes.get(key)
    return n && this.held.has(key) ? Math.hypot(...n.mid.map((m, a) => Math.max(0, Math.abs(m - this.eye[a]!) - n.half[a]!))) + n.half[0] : 1e9
  }

  private boxOf(n: Node) {
    const [a, b, c, d, e, f] = n.info.box
    return new T.Box3(new T.Vector3(a, b, c), new T.Vector3(d, e, f))
  }

  private balance(dt: number, need: Map<string, Wanted>) {
    const over = this.used > this.budget, base = this.options.error ?? 1.25
    this.library.lean = this.used > this.budget * 0.9
    if (over) this.tau = Math.min(base * 8, this.tau * (1 + dt * 0.4))
    else if (this.used < this.budget * 0.75) this.tau = Math.max(base, this.tau * (1 - dt * (this.used < this.budget * 0.5 ? 0.5 : 0.1)))
    if (this.clock - this.swept < 0.5) return
    this.swept = this.clock
    this.copies.tidy(this.clock, this.used > this.budget * 0.7)
    const idle = [...this.held.values()].filter(h => h.node.up && h.made && !h.placed && !h.on && !need.has(h.node.key)).sort((a, b) => a.used - b.used)
    for (const h of idle) if (this.used > this.budget * 0.7 || this.clock - h.used > 25) this.drop(h)
  }

  private drop(h: Held) {
    this.held.delete(h.node.key)
    this.gpu -= h.gpu
    free(h.made!, this.library)
  }

  ground(x: number, z: number) {
    const { step } = this.index.file.world
    for (const g of this.grids()) {
      const u = (x - g.x) / step, v = (z - g.z) / step, i = Math.floor(u), j = Math.floor(v)
      if (i < 0 || j < 0 || i >= g.side - 1 || j >= g.side - 1) continue
      const at = (a: number, b: number) => g.high[(j + b) * g.side + i + a]!, s = u - i, t = v - j
      return (at(0, 0) * (1 - s) + at(1, 0) * s) * (1 - t) + (at(0, 1) * (1 - s) + at(1, 1) * s) * t
    }
    const ray = new T.Raycaster(new T.Vector3(x, 5000, z), new T.Vector3(0, -1, 0))
    let best = -Infinity
    for (const h of this.held.values()) {
      const b = h.node.info.box
      if (!h.placed || !h.on || x < b[0] || x > b[3] || z < b[2] || z > b[5]) continue
      for (const hit of ray.intersectObjects(h.made!.ground, false)) best = Math.max(best, hit.point.y)
    }
    return best
  }

  report() {
    return this.meter.report(this)
  }

  dispose() {
    if (this.gone) return
    this.gone = true
    this.off()
    for (const t of this.wait.values()) clearTimeout(t)
    for (const h of this.held.values()) {
      h.stop.abort()
      if (h.placed) this.live.blocks.remove('world/' + h.node.key)
      if (h.made) free(h.made, this.library)
    }
    this.held.clear()
    this.copies.dispose()
    this.meadow.dispose()
    this.coast.dispose()
    this.turns.clear()
    this.library.dispose()
    this.source.dispose?.()
  }
}
