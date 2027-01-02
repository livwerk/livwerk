import * as T from 'three/webgpu'
import type { Meadow as Grass, Patch, Turf } from '../live/grass'
import type { Live } from '../live/live'
import { over } from './grids'
import type { Grid } from './tile'

const TOP = 45, HEIGHT = 0.3
const curve = Uint8Array.from({ length: 1024 }, (_, i) => 255 * new T.Color(i / 1023, 0, 0).convertLinearToSRGB().r + 0.5)
const encode = (v: number) => curve[v * 4.01 | 0]!

export class Meadow {
  private grass: Grass | undefined
  private stamp = -1
  private shown = true
  private tier = ''

  constructor(private live: Live, private pitch: number, private grids: () => Iterable<Grid>) {
    this.grow()
  }

  private grow() {
    this.tier = this.live.tier
    this.grass = this.live.meadow({ height: HEIGHT, fill: (at, out) => this.fill(at, out) })
  }

  private fill(patch: Patch, { height, cover, tint }: Parameters<Turf['fill']>[1]) {
    cover.fill(0)
    height.fill(-1e4)
    if (!this.shown) return
    over(this.grids(), this.pitch, patch, (at, g, k, s, t) => {
      const l = k + g.side, p = g.high[k]!, q = g.high[k + 1]!, r = g.high[l]!, w = g.high[l + 1]!
      height[at] = (p * (1 - s) + q * s) * (1 - t) + (r * (1 - s) + w * s) * t
      const mix = (c: number) => (g.tint[k * 4 + c]! * (1 - s) + g.tint[k * 4 + 4 + c]! * s) * (1 - t) + (g.tint[l * 4 + c]! * (1 - s) + g.tint[l * 4 + 4 + c]! * s) * t
      const red = mix(0), green = mix(1), rise = Math.hypot(q - p + w - r, r - p + w - q) / 2 / this.pitch
      cover[at] = T.MathUtils.smoothstep(green - red * 0.96, 1, 8) * (1 - T.MathUtils.smoothstep(rise, 0.5, 0.8))
      tint[at * 4] = encode(red)
      tint[at * 4 + 1] = encode(green)
      tint[at * 4 + 2] = encode(mix(2))
      tint[at * 4 + 3] = 255
    })
  }

  update(eye: T.Vector3, floor: number, stamp: number) {
    const shown = eye.y - floor < TOP
    if (this.tier !== this.live.tier) this.grow()
    if (this.grass && this.grass.visible !== shown) this.grass.visible = shown
    if (shown && (stamp !== this.stamp || !this.shown)) {
      this.grass?.renew()
      this.stamp = stamp
    }
    this.shown = shown
  }

  dispose() {
    if (!this.live.disposed) this.live.meadow(null)
  }
}
