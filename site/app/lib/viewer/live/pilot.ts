import * as T from 'three/webgpu'
import type { Live } from './live'
import type { Triple } from './setting'

const KEYS: Record<string, [number, number, number]> = { KeyW: [0, 0, 1], ArrowUp: [0, 0, 1], KeyS: [0, 0, -1], ArrowDown: [0, 0, -1], KeyA: [-1, 0, 0], ArrowLeft: [-1, 0, 0], KeyD: [1, 0, 0], ArrowRight: [1, 0, 0], KeyE: [0, 1, 0], KeyQ: [0, -1, 0] }

export interface Flight { points: { eye: Triple; look: Triple }[]; seconds: number; loop?: boolean }

export class Pilot {
  walking = false
  land: { ground(x: number, z: number, eye: number): number; push?(eye: T.Vector3): void } | undefined
  speed = 30
  private down = new Set<string>()
  private turn = { yaw: 0, pitch: 0 }
  private move = new T.Vector3()
  private flight?: Flight & { from: number; done: () => void }
  private off: (() => void)[] = []

  constructor(private live: Live) {
    const { canvas } = live
    canvas.tabIndex = 0
    const on = <K extends keyof HTMLElementEventMap>(name: K, run: (e: HTMLElementEventMap[K]) => void, options?: AddEventListenerOptions) => {
      canvas.addEventListener(name, run, options)
      this.off.push(() => canvas.removeEventListener(name, run))
    }
    on('pointerdown', e => {
      canvas.focus()
      canvas.setPointerCapture(e.pointerId)
    })
    on('pointermove', e => {
      if (!e.buttons || this.flight) return
      const k = 0.0022 * Math.min(1, live.camera.fov / 50)
      this.turn.yaw += e.movementX * k
      this.turn.pitch = T.MathUtils.clamp(this.turn.pitch + e.movementY * k, -1.5, 1.5)
      live.touch()
    })
    on('wheel', e => {
      e.preventDefault()
      this.speed = T.MathUtils.clamp(this.speed * Math.exp(-e.deltaY * 0.001), 1, 400)
    }, { passive: false })
    on('keydown', e => {
      if (e.code === 'KeyF' && !e.repeat) this.walking = !this.walking
      if (!KEYS[e.code]) return
      e.preventDefault()
      this.down.add(e.code)
      live.touch()
    })
    on('keyup', e => void this.down.delete(e.code))
    on('blur', () => this.down.clear())
    this.off.push(live.every(dt => this.step(dt), -10))
  }

  face(eye: Triple, look: Triple) {
    const to = new T.Vector3(...look).sub(new T.Vector3(...eye)).normalize()
    this.live.camera.position.set(...eye)
    this.turn.pitch = Math.asin(T.MathUtils.clamp(to.y, -1, 1))
    this.turn.yaw = Math.atan2(-to.x, -to.z)
    this.aim()
    this.live.touch()
  }

  private aim() {
    const { camera } = this.live
    camera.quaternion.setFromEuler(new T.Euler(this.turn.pitch, this.turn.yaw, 0, 'YXZ'))
    camera.updateMatrixWorld()
  }

  fly(flight: Flight) {
    return new Promise<void>(done => {
      this.flight?.done()
      this.flight = { ...flight, from: -1, done }
      this.live.touch()
    })
  }

  stop() {
    this.flight?.done()
    this.flight = undefined
  }

  private step(dt: number) {
    if (this.flight) return this.follow(this.flight)
    const wish = new T.Vector3()
    for (const k of this.down) wish.add(new T.Vector3(...KEYS[k]!))
    const pace = (this.walking ? 2.2 : this.speed)
    if (wish.lengthSq()) wish.normalize().multiplyScalar(pace)
    this.move.lerp(wish, Math.min(1, dt * 8))
    const { camera } = this.live, was = camera.quaternion.clone()
    this.aim()
    const turned = !was.equals(camera.quaternion)
    if (this.move.lengthSq() < 1e-4 && !this.walking) return turned
    const ahead = new T.Vector3(0, 0, -1).applyQuaternion(camera.quaternion), side = new T.Vector3(1, 0, 0).applyQuaternion(camera.quaternion)
    if (this.walking) ahead.setY(0).normalize()
    const before = camera.position.clone()
    camera.position.addScaledVector(ahead, this.move.z * dt).addScaledVector(side, this.move.x * dt)
    camera.position.y += this.move.y * dt
    if (this.walking) this.land?.push?.(camera.position)
    const floor = this.land?.ground(camera.position.x, camera.position.z, camera.position.y) ?? -Infinity
    if (floor > -1e6) camera.position.y = this.walking ? T.MathUtils.lerp(camera.position.y, floor + 1.7, Math.min(1, dt * 10)) : Math.max(camera.position.y, floor + 1)
    camera.updateMatrixWorld()
    return turned || before.distanceToSquared(camera.position) > 1e-8
  }

  private follow(f: Flight & { from: number; done: () => void }) {
    const now = performance.now() / 1000
    if (f.from < 0) f.from = now
    let k = (now - f.from) / f.seconds
    if (k >= 1 && !f.loop) {
      k = 1
      this.flight = undefined
      f.done()
    }
    k %= f.loop ? 1 : 2
    const curve = (pick: (p: Flight['points'][number]) => Triple) => new T.CatmullRomCurve3(f.points.map(p => new T.Vector3(...pick(p)))).getPoint(k)
    this.face(curve(p => p.eye).toArray() as Triple, curve(p => p.look).toArray() as Triple)
    return true
  }

  dispose() {
    this.stop()
    for (const off of this.off) off()
  }
}
