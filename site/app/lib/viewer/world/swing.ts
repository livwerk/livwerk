import * as T from 'three/webgpu'
import type { Interact, Joint, Pose } from '../operate'
import type { WorldState } from './state'

const turnBy = (axis: number[], deg: number) => new T.Quaternion().setFromAxisAngle(new T.Vector3().fromArray(axis), T.MathUtils.degToRad(deg))

function joint(j: Joint, value: number) {
  const d = value - j.value, axis = new T.Vector3(...j.axis), at = new T.Vector3(...j.at)
  if (j.kind === 'rail') return new T.Matrix4().makeTranslation(axis.multiplyScalar(d))
  return new T.Matrix4().makeTranslation(at).multiply(new T.Matrix4().makeRotationAxis(axis, T.MathUtils.degToRad(d))).multiply(new T.Matrix4().makeTranslation(at.negate()))
}

function posed(p: Pose) {
  const pivot = new T.Vector3(...p.pivot), turn = turnBy(p.up, p.spin)
  for (const [axis, deg] of p.lean) turn.premultiply(turnBy(axis, deg))
  return new T.Matrix4().compose(pivot.clone().add(new T.Vector3(...p.move)), turn, new T.Vector3().setScalar(p.grow)).multiply(new T.Matrix4().makeTranslation(pivot.negate()))
}

export function swing(data: Interact, part: number, state: WorldState, id: string, unit: number, mid: T.Vector3): T.Matrix4 | 'hidden' | null {
  const out = new T.Matrix4()
  let moved = false
  for (const s of data.states) for (const p of s.poses[state.pose(id, s.name)] ?? []) {
    if (!p.nodes.includes(part)) continue
    if (p.hide) return 'hidden'
    out.multiply(posed(p))
    moved = true
  }
  for (const j of data.joints.filter(j => j.nodes.includes(part)).sort((a, b) => b.nodes.length - a.nodes.length)) {
    const now = state.value(id, j)
    if (now === j.value) continue
    out.multiply(joint(j, now))
    moved = true
  }
  if (!moved) return null
  const inner = new T.Matrix4().makeTranslation(mid).scale(new T.Vector3().setScalar(unit))
  return inner.clone().invert().multiply(out).multiply(inner)
}
