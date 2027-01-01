import * as T from 'three/webgpu'
import type { Control, Interact, Joint } from '../operate'

interface Swing { from: number; to: number; now: number; t: number; secs: number; back?: boolean }
interface Own { joints: Map<string, Swing>; states: Map<string, string> }
export interface Moved { kind: string; home: [number, number, number]; row: number[] }
export interface Saved { version: 1; open: Record<string, { joints: Record<string, number>; states: Record<string, string> }>; moved: Record<string, Moved> }

export const placeOf = (kind: string, x: number, z: number) => kind + '@' + x.toFixed(1) + ',' + z.toFixed(1)
const shut = (j: Joint) => T.MathUtils.clamp(0, ...j.range)
const wide = (j: Joint) => Math.abs(j.range[1] - shut(j)) >= Math.abs(j.range[0] - shut(j)) ? j.range[1] : j.range[0]

export class WorldState {
  private all = new Map<string, Own>()
  readonly moved = new Map<string, Moved>()
  private busy = false
  changed?: () => void
  onMove?: () => void

  private of(id: string) {
    let own = this.all.get(id)
    if (!own) this.all.set(id, own = { joints: new Map(), states: new Map() })
    return own
  }

  value(id: string, j: Joint) {
    return this.all.get(id)?.joints.get(j.name)?.now ?? j.value
  }

  isOpen(id: string, j: Joint) {
    return Math.abs((this.all.get(id)?.joints.get(j.name)?.to ?? j.value) - shut(j)) > 1e-9
  }

  pose(id: string, state: string) {
    return this.all.get(id)?.states.get(state) ?? ''
  }

  go(id: string, data: Interact, j: Joint, to: number, secs = 0.6, back = false) {
    const own = this.of(id).joints, now = this.value(id, j)
    own.set(j.name, { from: now, to, now, t: 0, secs, back })
    for (const x of data.joints) if (x.lead?.joint === j.name) this.go(id, data, x, this.value(id, x) + (to - now) * x.lead.ratio, secs)
    this.busy = true
    this.changed?.()
  }

  press(id: string, data: Interact, control: Control) {
    const named = (n: string) => data.joints.find(j => j.name === n)
    const open = control.do.some(d => 'open' in d && d.open.some(n => { const j = named(n); return !!j && this.isOpen(id, j) }))
    for (const j of data.joints) if (j.press && j.nodes.some(i => control.nodes.includes(i))) this.go(id, data, j, wide(j), 0.09, true)
    for (const d of control.do) {
      if ('open' in d) for (const n of d.open) { const j = named(n); if (j) this.go(id, data, j, open ? shut(j) : wide(j)) }
      if ('state' in d && d.toggle.length) this.of(id).states.set(d.state, d.toggle[(d.toggle.indexOf(this.pose(id, d.state)) + 1) % d.toggle.length]!)
    }
    this.changed?.()
  }

  move(id: string, kind: string, row: ArrayLike<number>, home: T.Vector3, by: T.Vector3, turn = 0) {
    const old = this.moved.get(id), m = new T.Matrix4().fromArray(old?.row ?? Array.from({ length: 16 }, (_, k) => row[k]!))
    if (!old) m.setPosition(home)
    const at = new T.Vector3().setFromMatrixPosition(m)
    m.setPosition(0, 0, 0).premultiply(new T.Matrix4().makeRotationY(turn)).setPosition(at.add(by))
    this.moved.set(id, { kind, home: old?.home ?? home.toArray(), row: [...m.toArray(), old?.row[16] ?? row[16] ?? 1] })
    this.onMove?.()
    this.changed?.()
  }

  step(dt: number) {
    if (!this.busy) return false
    this.busy = false
    for (const own of this.all.values()) for (const s of own.joints.values()) {
      if (s.t >= 1) continue
      s.t = Math.min(1, s.t + dt / s.secs)
      s.now = T.MathUtils.lerp(s.from, s.to, s.t * s.t * (3 - 2 * s.t))
      if (s.t === 1 && s.back) Object.assign(s, { from: s.to, to: s.from, t: 0, secs: 0.16, back: false })
      this.busy = true
    }
    return true
  }

  save(): Saved {
    const open = Object.fromEntries([...this.all].map(([id, own]) => [id, { joints: Object.fromEntries([...own.joints].map(([k, s]) => [k, s.back ? s.from : s.to])), states: Object.fromEntries(own.states) }]))
    return { version: 1, open, moved: Object.fromEntries(this.moved) }
  }

  load(saved: Saved) {
    if (saved?.version !== 1) return
    this.all = new Map(Object.entries(saved.open).map(([id, own]) => [id, { joints: new Map(Object.entries(own.joints).map(([k, v]) => [k, { from: v, to: v, now: v, t: 1, secs: 1 }])), states: new Map(Object.entries(own.states)) }]))
    this.moved.clear()
    for (const [id, m] of Object.entries(saved.moved)) this.moved.set(id, m)
    this.onMove?.()
    this.changed?.()
  }
}
