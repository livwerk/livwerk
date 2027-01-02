import { MathUtils, type PerspectiveCamera, Spherical, Vector3 } from 'three'
import type { Stage } from '~/lib/viewer/stage'

export interface Shot { at: Vector3; wide: number; high: number; turn: number; rise: number; follow: number }

export const shot = (at: [number, number, number], wide: number, high: number, turn: number, rise: number, follow = 1): Shot => ({ at: new Vector3(...at), wide, high, turn, rise, follow })

export const glide = (t: number) => { const u = MathUtils.clamp(t, 0, 1); return u * u * u * (u * (u * 6 - 15) + 10) }

export function mix(a: Shot, b: Shot, k: number): Shot {
  const l = (x: number, y: number) => MathUtils.lerp(x, y, k)
  return { at: a.at.clone().lerp(b.at, k), wide: a.wide * (b.wide / a.wide) ** k, high: a.high * (b.high / a.high) ** k, turn: l(a.turn, b.turn), rise: l(a.rise, b.rise), follow: l(a.follow, b.follow) }
}

export class Director {
  readonly camera: PerspectiveCamera
  private hand: PerspectiveCamera
  private start: Spherical
  private target: Vector3

  constructor(view: NonNullable<ReturnType<Stage['view']>>) {
    const { camera, controls } = view
    this.camera = camera
    this.target = controls.target
    camera.position.copy(this.target).add(new Vector3(0, 0.0001, 1))
    this.hand = camera.clone()
    this.start = this.aim()
    controls.object = this.hand
    Object.assign(controls, { minPolarAngle: 1.2, maxPolarAngle: 1.8, minAzimuthAngle: -0.75, maxAzimuthAngle: 1.2 })
  }

  private aim() {
    return new Spherical().setFromVector3(this.hand.position.clone().sub(this.target))
  }

  frame({ at, wide, high, turn, rise, follow }: Shot, w: number, h: number) {
    const now = this.aim(), side = w >= 1024, room = side ? { x: 0.57, y: 0.9, left: 0.215, up: 0 } : { x: 0.94, y: 0.9, left: 0, up: 0 }
    const tall = 2 * Math.tan(MathUtils.degToRad(this.camera.fov / 2)), away = Math.max(high / (tall * room.y), wide / (tall * (w / h) * room.x))
    const around = turn + (now.theta - this.start.theta) * follow, over = Math.PI / 2 - rise + (now.phi - this.start.phi) * follow
    this.camera.position.setFromSpherical(new Spherical(away, MathUtils.clamp(over, 0.5, 1.64), around)).add(at)
    this.camera.lookAt(at)
    this.camera.setViewOffset(w, h, -w * room.left, h * room.up, w, h)
    this.camera.updateMatrixWorld()
  }
}
