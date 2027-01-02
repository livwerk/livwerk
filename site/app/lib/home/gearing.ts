import { MathUtils, Matrix4, Quaternion, Vector3 } from 'three'
import type { Interact, Joint, Operator, Pose } from '~/lib/viewer/operate'
import { GREAT_TEETH, HOME, type Plan, plan } from './teeth'

export interface Arbor {
  id: string
  name: string
  joint: Joint
  from?: Arbor
  ratio: number
  pitch: number
  next: Arbor[]
  angle: number
  speed: number
  slip: number
  rest: number
  away: number
  lift: number
  move: Vector3
  loose: boolean
  pose?: Pose
}

const POWER = 34, TRAVEL = 1.05, COAST = 0.22, CATCH = 0.07, TEETH = 13
const counts: Record<string, number> = { middle: HOME, winding: HOME, third: 28, ratchet: 28, fourth: 26, reverser: 26, seconds: 27 }
const front = new Vector3(0, 0, 1)

const ease = (t: number) => { const u = MathUtils.clamp(t, 0, 1); return u * u * u * (u * (u * 6 - 15) + 10) }
const nearest = (gap: number, step: number) => gap - Math.round(gap / step) * step

export class Gearing {
  readonly arbors: Arbor[] = []
  readonly loose: Arbor[] = []
  readonly home: Plan = plan(HOME)
  teeth = HOME
  goal = HOME
  private roots: Arbor[] = []
  private clock = 0

  constructor(data: Interact, private operator: Operator) {
    const all = new Map<string, Arbor>()
    for (const joint of data.joints) {
      const poses = data.states.find(s => s.name === joint.name)?.poses, name = joint.name.split('.').at(-1)!, id = name.toLowerCase().replace(' wheel', '')
      all.set(joint.name, {
        id, name, joint, ratio: joint.lead?.ratio ?? 1, pitch: 360 / (counts[id] ?? 1), next: [], angle: 0, speed: 0, slip: 0, rest: 0, away: 0, lift: 0, move: new Vector3(), loose: false,
        pose: poses && Object.values(poses).flat().find(p => p.move.some(Boolean)),
      })
    }
    for (const arbor of all.values()) {
      arbor.from = arbor.joint.lead && all.get(arbor.joint.lead.joint)
      arbor.from?.next.push(arbor)
      this.arbors.push(arbor)
      if (arbor.pose) this.loose.push(arbor)
    }
    this.roots = this.arbors.filter(a => !a.from && a.next.length)
  }

  find(id: string) {
    return this.arbors.find(a => a.id === id.toLowerCase())
  }

  ownerOf(part: string) {
    return this.arbors.find(a => part.startsWith(a.joint.name + '.'))
  }

  private seated(arbor: Arbor) {
    return !arbor.loose && arbor.away === 0
  }

  private catch(arbor: Arbor) {
    if (arbor.from && this.seated(arbor) && this.seated(arbor.from)) arbor.slip = nearest(arbor.from.angle * arbor.ratio - arbor.angle, arbor.pitch)
  }

  private turn(arbor: Arbor, dt: number, pushed: number | null) {
    const before = arbor.angle
    if (pushed === null) {
      arbor.speed *= Math.exp(-dt / COAST)
      arbor.angle += arbor.speed * dt
    } else {
      arbor.angle += pushed
      arbor.speed = pushed / dt
    }
    const catching = Math.abs(arbor.slip) < 1e-3 ? arbor.slip : arbor.slip * (1 - Math.exp(-dt / CATCH))
    arbor.slip -= catching
    arbor.angle += catching
    for (const next of arbor.next) this.turn(next, dt, this.seated(arbor) && this.seated(next) ? (arbor.angle - before) * next.ratio : null)
  }

  private lay(dt: number) {
    if (this.teeth === this.goal) return
    this.teeth = Math.abs(this.goal - this.teeth) <= TEETH * dt ? this.goal : this.teeth + Math.sign(this.goal - this.teeth) * TEETH * dt
    const now = plan(this.teeth), there = this.teeth === this.goal
    for (const arbor of this.arbors) {
      const at = now.at[arbor.id], was = this.home.at[arbor.id]
      if (!at || !was) continue
      arbor.move.set((at[0] - was[0]) / 1000, (at[1] - was[1]) / 1000, 0)
      if (arbor.id === 'middle' || arbor.id === 'winding') Object.assign(arbor, { ratio: -GREAT_TEETH / this.teeth, pitch: 360 / this.teeth })
      if (!there) continue
      const rest = MathUtils.radToDeg(this.home.turned[arbor.id]! - now.turned[arbor.id]!)
      arbor.angle += arbor.rest - rest
      arbor.rest = rest
    }
    if (there) for (const arbor of this.arbors) if (now.at[arbor.id]) this.catch(arbor)
  }

  private seat(arbor: Arbor) {
    const { move, joint, pose, away, lift } = arbor, at = new Vector3(...joint.at).add(move), to = at.clone()
    const lean = new Quaternion()
    if (pose && away) {
      const axis = new Vector3(...joint.axis), aside = new Vector3(...pose.move), out = axis.clone().multiplyScalar(aside.dot(axis)), settled = ease((away - 0.35) / 0.65)
      to.addScaledVector(out, ease(away / 0.6)).addScaledVector(aside.sub(out), settled)
      to.y += Math.sin(this.clock * 1.3) * 0.0022 * settled
      lean.setFromAxisAngle(new Vector3(0, 1, 0), Math.sin(this.clock * 0.7) * 0.09 * settled)
      for (const [about, deg] of pose.lean) lean.multiply(new Quaternion().setFromAxisAngle(new Vector3(...about), MathUtils.degToRad(deg) * settled))
    }
    to.z += lift
    return new Matrix4().compose(to, lean, new Vector3(1, 1, 1))
  }

  private shift(arbor: Arbor) {
    if (!arbor.away && !arbor.lift && !arbor.move.lengthSq()) return
    return this.seat(arbor).multiply(new Matrix4().makeTranslation(new Vector3(...arbor.joint.at).negate()))
  }

  spot(arbor: Arbor, out: Vector3) {
    return out.set(0, 0, -0.004 - arbor.joint.at[2]).applyMatrix4(this.seat(arbor))
  }

  turned(arbor: Arbor) {
    return this.seat(arbor).multiply(new Matrix4().makeRotationAxis(front, -MathUtils.degToRad(arbor.rest + arbor.angle)))
  }

  step(dt: number, still = false) {
    this.clock += dt
    this.lay(dt)
    for (const arbor of this.loose) {
      const was = arbor.away
      arbor.away = MathUtils.clamp(was + (arbor.loose ? dt : -dt) / TRAVEL, 0, 1)
      if (was > 0 && arbor.away === 0) for (const a of [arbor, ...arbor.next]) this.catch(a)
    }
    for (const root of this.roots) this.turn(root, dt, this.seated(root) ? (still ? 0 : POWER * dt) : null)
    this.operator.drive(this.arbors.map(a => ({ name: a.joint.name, value: a.joint.value + a.rest + a.angle, shift: this.shift(a) })))
  }
}
