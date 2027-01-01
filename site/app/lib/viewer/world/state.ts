import * as T from 'three/webgpu'

export interface Swing { goal: number; now: number }
export interface Moved { kind: string; home: [number, number, number]; row: number[] }
export interface Saved { version: 1; open: Record<string, Record<string, number>>; moved: Record<string, Moved> }

export const placeOf = (kind: string, x: number, z: number) => kind + '@' + x.toFixed(1) + ',' + z.toFixed(1)

export class WorldState {
  private open = new Map<string, Map<string, Swing>>()
  readonly moved = new Map<string, Moved>()
  private busy = false
  changed?: () => void
  onMove?: () => void

  at(id: string, part: string) {
    return this.open.get(id)?.get(part)?.now ?? 0
  }

  goal(id: string, part: string) {
    return this.open.get(id)?.get(part)?.goal ?? 0
  }

  set(id: string, part: string, goal: number) {
    let own = this.open.get(id)
    if (!own) this.open.set(id, own = new Map())
    const s = own.get(part)
    if (s) s.goal = goal
    else own.set(part, { goal, now: 0 })
    this.busy = true
    this.changed?.()
  }

  toggle(id: string, part: string) {
    this.set(id, part, this.goal(id, part) > 0.5 ? 0 : 1)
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
    for (const own of this.open.values()) for (const s of own.values()) {
      if (s.now === s.goal) continue
      s.now = s.goal > s.now ? Math.min(s.goal, s.now + dt * 1.6) : Math.max(s.goal, s.now - dt * 1.6)
      this.busy = true
    }
    return true
  }

  save(): Saved {
    const open: Saved['open'] = {}
    for (const [id, own] of this.open) {
      const list = [...own].filter(([, s]) => s.goal > 0)
      if (list.length) open[id] = Object.fromEntries(list.map(([k, s]) => [k, s.goal]))
    }
    return { version: 1, open, moved: Object.fromEntries(this.moved) }
  }

  load(saved: Saved) {
    if (saved?.version !== 1) return
    this.open = new Map(Object.entries(saved.open).map(([id, own]) => [id, new Map(Object.entries(own).map(([k, v]) => [k, { goal: v, now: v }]))]))
    this.moved.clear()
    for (const [id, m] of Object.entries(saved.moved)) this.moved.set(id, m)
    this.onMove?.()
    this.changed?.()
  }
}
