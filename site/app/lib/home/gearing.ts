import { MathUtils, Matrix4, Quaternion, Vector3 } from 'three'
import type { Interact, Joint, Operator, Pose } from '~/lib/viewer/operate'

export interface Arbor {
  name: string
  joint: Joint
  from?: Arbor
  ratio: number
  step: number
  next: Arbor[]
  angle: number
  speed: number
  slip: number
  away: number
  loose: boolean
  pose?: Pose
}

const POWER = 34, TRAVEL = 1.05, COAST = 0.22, CATCH = 0.07

const ease = (t: number) => { const u = MathUtils.clamp(t, 0, 1); return u * u * u * (u * (u * 6 - 15) + 10) }

function pitch(ratio: number) {
  for (let n = 1; n <= 240; n++) if (Math.abs(ratio * n - Math.round(ratio * n)) < 1e-6) return 360 / n
  return 360
}

const nearest = (gap: number, step: number) => gap - Math.round(gap / step) * step

export class Gearing {
  readonly arbors: Arbor[] = []
  readonly loose: Arbor[] = []
  private roots: Arbor[] = []
  private clock = 0

  constructor(data: Interact, private operator: Operator) {
    const all = new Map<string, Arbor>()
    for (const joint of data.joints) {
      const poses = data.states.find(s => s.name === joint.name)?.poses
      all.set(joint.name, { name: joint.name.split('.').at(-1)!, joint, ratio: joint.lead?.ratio ?? 1, step: pitch(joint.lead?.ratio ?? 1), next: [], angle: 0, speed: 0, slip: 0, away: 0, loose: false, pose: poses && Object.values(poses).flat().find(p => p.move.some(Boolean)) })
    }
    for (const arbor of all.values()) {
      arbor.from = arbor.joint.lead && all.get(arbor.joint.lead.joint)
      arbor.from?.next.push(arbor)
      this.arbors.push(arbor)
      if (arbor.pose) this.loose.push(arbor)
    }
    this.roots = this.arbors.filter(a => !a.from && a.next.length)
  }

  find(name: string) {
    const key = name.toLowerCase()
    return this.arbors.find(a => a.name.toLowerCase() === key || a.name.toLowerCase() === key + ' wheel')
  }

  ownerOf(part: string) {
    return this.loose.find(a => part.startsWith(a.joint.name + '.'))
  }

  gap(arbor?: Arbor): Arbor | undefined {
    return arbor && (this.gap(arbor.from) ?? (arbor.loose ? arbor : undefined))
  }

  toggle(arbor: Arbor) {
    arbor.loose = !arbor.loose
  }

  private seated(arbor: Arbor) {
    return !arbor.loose && arbor.away === 0
  }

  private seat(arbor: Arbor) {
    if (arbor.from && this.seated(arbor.from)) arbor.slip += nearest(arbor.from.angle * arbor.ratio - arbor.angle, arbor.step)
    for (const next of arbor.next) if (this.seated(next)) next.slip += nearest((arbor.angle + arbor.slip) * next.ratio - next.angle, next.step)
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

  private shift({ pose, away, joint }: Arbor) {
    if (!pose || !away) return
    const axis = new Vector3(...joint.axis), move = new Vector3(...pose.move)
    const out = axis.clone().multiplyScalar(move.dot(axis)), aside = move.sub(out), settled = ease((away - 0.35) / 0.65)
    const at = new Vector3(...joint.at), to = at.clone().addScaledVector(out, ease(away / 0.6)).addScaledVector(aside, settled)
    to.y += Math.sin(this.clock * 1.3) * 0.0022 * settled
    const lean = new Quaternion().setFromAxisAngle(new Vector3(0, 1, 0), Math.sin(this.clock * 0.7) * 0.09 * settled)
    for (const [about, deg] of pose.lean) lean.multiply(new Quaternion().setFromAxisAngle(new Vector3(...about), MathUtils.degToRad(deg) * settled))
    return new Matrix4().compose(to, lean, new Vector3(1, 1, 1)).multiply(new Matrix4().makeTranslation(at.negate()))
  }

  spot(arbor: Arbor, out: Vector3) {
    out.set(...arbor.joint.at)
    const shift = this.shift(arbor)
    return shift ? out.applyMatrix4(shift) : out
  }

  step(dt: number) {
    this.clock += dt
    for (const arbor of this.loose) {
      const was = arbor.away
      arbor.away = MathUtils.clamp(was + (arbor.loose ? dt : -dt) / TRAVEL, 0, 1)
      if (was > 0 && arbor.away === 0) this.seat(arbor)
    }
    for (const root of this.roots) this.turn(root, dt, this.seated(root) ? POWER * dt : null)
    this.operator.drive(this.arbors.map(a => ({ name: a.joint.name, value: a.joint.value + a.angle, shift: this.shift(a) })))
  }
}
