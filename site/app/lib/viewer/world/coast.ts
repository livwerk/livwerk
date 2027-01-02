import type * as T from 'three/webgpu'
import type { Patch } from '../live/grass'
import type { Live } from '../live/live'
import type { Sketch } from './format'
import { over } from './grids'
import type { Grid } from './tile'

const REACH = 220, LOW = 90, SLOW = 60

export class Coast {
  private on = false
  private stamp = 0
  private rest = 0

  constructor(private live: Live, private pitch: number, private sketch: Sketch | undefined, private sea: number | undefined, private grids: () => Iterable<Grid>) {}

  private rough(x: number, z: number) {
    const { n, high, size } = this.sketch!, m = n + 1, u = Math.min(n - 1e-3, Math.max(0, (size / 2 - x) * n / size)), v = Math.min(n - 1e-3, Math.max(0, (z + size / 2) * n / size)), i = u | 0, j = v | 0, s = u - i, t = v - j, k = j * m + i
    return ((high[k]! * (1 - s) + high[k + 1]! * s) * (1 - t) + (high[k + m]! * (1 - s) + high[k + m + 1]! * s) * t) / 10
  }

  private fill(patch: Patch, { height }: { height: Float32Array }) {
    const { x, z, step, n } = patch
    for (let j = 0, at = 0; j < n; j++) for (let i = 0; i < n; i++, at++) height[at] = this.rough(x + i * step, z + j * step)
    over(this.grids(), this.pitch, patch, (at, g, k, s, t) => {
      const l = k + g.side
      height[at] = (g.high[k]! * (1 - s) + g.high[k + 1]! * s) * (1 - t) + (g.high[l]! * (1 - s) + g.high[l + 1]! * s) * t
    })
  }

  private close(eye: T.Vector3) {
    let land = false, water = false
    for (let a = -3; a <= 3; a++) for (let b = -3; b <= 3; b++) this.rough(eye.x + a * REACH / 3, eye.z + b * REACH / 3) > this.sea! ? land = true : water = true
    return land && water
  }

  update(eye: T.Vector3, speed: number, stamp: number, dt: number) {
    if (this.sea === undefined || !this.sketch) return
    this.rest -= dt
    if (this.rest > 0) return
    const high = eye.y - this.sea, on = this.on ? high < LOW * 2 && speed < SLOW * 2 : high < LOW && speed < SLOW && this.close(eye)
    if (on !== this.on) {
      this.on = on
      this.live.shore(on ? { reach: REACH, fill: (at, out) => this.fill(at, out) } : null)
    } else if (on && stamp !== this.stamp) this.live.ocean?.renew()
    else return
    this.stamp = stamp
    this.rest = 1.5
  }

  dispose() {
    if (this.on && !this.live.disposed) this.live.shore(null)
  }
}
