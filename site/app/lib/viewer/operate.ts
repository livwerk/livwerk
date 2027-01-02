import { Group, MathUtils, Matrix4, type Object3D, Quaternion, Vector3 } from 'three'

type Triple = [number, number, number]
export interface Joint { name: string; kind: 'hinge' | 'rail'; nodes: number[]; at: Triple; axis: Triple; range: [number, number]; value: number; press?: boolean; lead?: { joint: string; ratio: number } }
export interface Pose { nodes: number[]; move: Triple; pivot: Triple; up: Triple; spin: number; lean: [Triple, number][]; grow: number; hide?: boolean }
export type Deed = { open: string[] } | { state: string; toggle: string[] } | { glow: string[] }
export interface Control { name: string; nodes: number[]; do: Deed[] }
export interface Interact { version: number; joints: Joint[]; controls: Control[]; states: { name: string; secs: number; poses: Record<string, Pose[]> }[] }

interface Moving { joint: Joint; objects: Object3D[]; value: number; from: number; to: number; t: number; secs: number; back?: boolean; shift?: Matrix4 }
interface Shown { name: string; objects: Map<Object3D, Matrix4>; state: string }

const closed = (j: Joint) => MathUtils.clamp(0, ...j.range)
const open = (j: Joint) => Math.abs(j.range[1] - closed(j)) >= Math.abs(j.range[0] - closed(j)) ? j.range[1] : j.range[0]
const ease = (t: number) => t * t * (3 - 2 * t)

export function interactOf(root: Object3D): Interact | null {
  for (const o of [root, ...root.children]) {
    const data = o.userData.livwerk?.interact as Interact | undefined
    if (data?.version === 1) return data
  }
  return null
}

export class Operator {
  private joints = new Map<string, Moving>()
  private chains = new Map<Object3D, Moving[]>()
  private movers: Object3D[] = []
  private homes = new Map<Object3D, Matrix4>()
  private shown = new Map<string, Shown>()
  private order: Moving[] = []
  private base: Matrix4

  constructor(private data: Interact, private nodes: Map<number, Object3D>, root: Object3D) {
    root.updateMatrixWorld(true)
    this.base = root.matrixWorld.clone()
    const top = (list: number[]) => {
      const all = new Set(list.flatMap(i => nodes.get(i) ?? []))
      return [...all].filter((o) => { for (let p = o.parent; p; p = p.parent) if (all.has(p)) return false; return true })
    }
    for (const joint of data.joints) this.joints.set(joint.name, { joint, objects: top(joint.nodes), value: joint.value, from: joint.value, to: joint.value, t: 1, secs: 0.6 })
    this.order = [...this.joints.values()].sort((a, b) => b.joint.nodes.length - a.joint.nodes.length)
    const sets = new Map(this.order.map(m => [m, new Set(m.objects)]))
    const keep = (o: Object3D) => {
      if (this.homes.has(o)) return
      this.homes.set(o, this.base.clone().invert().multiply(o.matrixWorld))
      this.chains.set(o, this.order.filter((m) => { for (let p: Object3D | null = o; p; p = p.parent) if (sets.get(m)!.has(p)) return true; return false }))
    }
    this.movers = [...new Set(this.order.flatMap(m => m.objects))]
    for (const o of this.movers) { keep(o); if (o.parent && o !== root) keep(o.parent) }
    for (const s of data.states) this.shown.set(s.name, { name: s.name, objects: new Map(), state: '' })
  }

  get parts() {
    return [...this.joints.values()].map(m => ({ objects: m.objects, shut: () => Math.abs(m.value - closed(m.joint)) < 1e-3 }))
  }

  control(hit: Object3D | null): Control | null {
    const chain = new Set<Object3D>()
    for (let o = hit; o; o = o.parent) chain.add(o)
    return this.data.controls.find(c => c.nodes.some(i => chain.has(this.nodes.get(i)!))) ?? null
  }

  get values() {
    return Object.fromEntries([...this.joints].map(([name, m]) => [name, m.to]))
  }

  isOpen(control: Control) {
    return control.do.some(d => 'open' in d && d.open.some((name) => { const m = this.joints.get(name); return !!m && Math.abs(m.to - closed(m.joint)) > 1e-9 }))
  }

  press(control: Control) {
    const shut = this.isOpen(control)
    for (const m of this.joints.values()) if (m.joint.press && m.joint.nodes.some(i => control.nodes.includes(i))) this.go(m, open(m.joint), 0.09, true)
    for (const d of control.do) {
      if ('open' in d) for (const name of d.open) { const m = this.joints.get(name); if (m) this.go(m, shut ? closed(m.joint) : open(m.joint), 0.6) }
      if ('state' in d) this.toggle(d.state, d.toggle)
    }
  }

  set(name: string, value: number, secs = 0.6) {
    const m = this.joints.get(name)
    if (m) this.go(m, MathUtils.clamp(value, ...m.joint.range), secs)
  }

  drive(all: Iterable<{ name: string; value: number; shift?: Matrix4 }>) {
    for (const { name, value, shift } of all) {
      const m = this.joints.get(name)
      if (m) Object.assign(m, { value, to: value, t: 1, shift })
    }
    this.place()
  }

  private go(m: Moving, to: number, secs: number, back = false) {
    Object.assign(m, { from: m.value, to, t: 0, secs, back })
    for (const x of this.joints.values()) if (x.joint.lead?.joint === m.joint.name) this.go(x, x.value + (to - m.value) * x.joint.lead.ratio, secs)
  }

  private toggle(name: string, names: string[]) {
    const now = this.shown.get(name), state = this.data.states.find(s => s.name === name)
    if (!now || !state || !names.length) return
    now.state = names[(names.indexOf(now.state) + 1) % names.length]!
    for (const [o, m] of now.objects) { m.decompose(o.position, o.quaternion, o.scale); o.visible = true }
    now.objects.clear()
    for (const p of state.poses[now.state] ?? []) {
      const pivot = new Vector3(...p.pivot), turn = new Quaternion().setFromAxisAngle(new Vector3(...p.up), MathUtils.degToRad(p.spin))
      for (const [axis, deg] of p.lean) turn.premultiply(new Quaternion().setFromAxisAngle(new Vector3(...axis), MathUtils.degToRad(deg)))
      const delta = new Matrix4().compose(pivot.clone().add(new Vector3(...p.move)), turn, new Vector3().setScalar(p.grow)).multiply(new Matrix4().makeTranslation(pivot.negate()))
      for (const i of p.nodes) {
        const o = this.nodes.get(i)
        if (!o || now.objects.has(o)) continue
        o.updateMatrix()
        now.objects.set(o, o.matrix.clone())
        this.apply(o, delta, o.matrix.clone())
        if (p.hide) o.visible = false
      }
    }
  }

  private apply(o: Object3D, delta: Matrix4, local: Matrix4) {
    const up = (o.parent ?? new Group()).matrixWorld, frame = this.base.clone().invert().multiply(up)
    frame.clone().invert().multiply(delta).multiply(frame).multiply(local).decompose(o.position, o.quaternion, o.scale)
    o.updateMatrixWorld(true)
  }

  private own(m: Moving) {
    const turn = this.turned(m)
    return m.shift ? turn.premultiply(m.shift) : turn
  }

  private turned({ joint, value }: Moving) {
    const d = value - joint.value, axis = new Vector3(...joint.axis), at = new Vector3(...joint.at)
    if (joint.kind === 'rail') return new Matrix4().makeTranslation(axis.multiplyScalar(d))
    return new Matrix4().makeTranslation(at).multiply(new Matrix4().makeRotationAxis(axis, MathUtils.degToRad(d))).multiply(new Matrix4().makeTranslation(at.negate()))
  }

  private place() {
    const turns = new Map(this.order.map(m => [m, this.own(m)]))
    const world = (o: Object3D) => (this.chains.get(o) ?? []).reduce((w, m) => w.multiply(turns.get(m)!), new Matrix4()).multiply(this.homes.get(o)!)
    for (const o of this.movers) {
      const local = world(o)
      if (o.parent && this.homes.has(o.parent)) local.premultiply(world(o.parent).invert())
      local.decompose(o.position, o.quaternion, o.scale)
      o.updateMatrixWorld(true)
    }
  }

  step(dt: number) {
    let busy = false
    for (const m of this.joints.values()) {
      if (m.t >= 1) continue
      busy = true
      m.t = Math.min(1, m.t + dt / m.secs)
      m.value = MathUtils.lerp(m.from, m.to, ease(m.t))
      if (m.t === 1 && m.back) this.go(m, closed(m.joint), 0.16)
    }
    if (busy) this.place()
    return busy
  }
}

export function operable(model: { parts: Map<string, Object3D[]>; operator?: Operator | null } | null | undefined, id: string) {
  const operator = model?.operator, control = operator?.control(model?.parts.get(id)?.[0] ?? null)
  return operator && control ? { name: control.name, opens: control.do.some(d => 'open' in d), open: operator.isOpen(control), press: () => operator.press(control) } : null
}
