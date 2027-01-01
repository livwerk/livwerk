import * as T from 'three/webgpu'
import type { Meadow as Grass, Patch, Turf } from '../live/grass'
import type { Live } from '../live/live'
import type { Grid } from './tile'

const TOP = 45, HEIGHT = 0.3
const curve = Uint8Array.from({ length: 1024 }, (_, i) => 255 * new T.Color(i / 1023, 0, 0).convertLinearToSRGB().r + 0.5)
const encode = (v: number) => curve[v * 4.01 | 0]!

export class Meadow {
  private grass: Grass | undefined
  private stamp = -1
  private shown = true

  constructor(private live: Live, private pitch: number, private grids: () => Iterable<Grid>) {
    this.grass = live.meadow({ height: HEIGHT, fill: (at, out) => this.fill(at, out) })
  }

  private fill({ x, z, step, n }: Patch, { height, cover, tint }: Parameters<Turf['fill']>[1]) {
    cover.fill(0)
    height.fill(-1e4)
    if (!this.shown) return
    const wide = step * n
    for (const g of this.grids()) {
      const span = (g.side - 1) * this.pitch
      if (g.x > x + wide || g.z > z + wide || g.x + span < x || g.z + span < z) continue
      const from = (a: number, b: number) => Math.max(0, Math.ceil((a - b) / step)), to = (a: number, b: number) => Math.min(n - 1, Math.floor((a + span - b) / step))
      for (let j = from(g.z, z), last = to(g.z, z); j <= last; j++) for (let i = from(g.x, x), end = to(g.x, x); i <= end; i++) {
        const u = (x + i * step - g.x) / this.pitch, v = (z + j * step - g.z) / this.pitch, a = Math.min(g.side - 2, u | 0), b = Math.min(g.side - 2, v | 0)
        const s = u - a, t = v - b, k = b * g.side + a, l = k + g.side, at = j * n + i
        const p = g.high[k]!, q = g.high[k + 1]!, r = g.high[l]!, w = g.high[l + 1]!
        height[at] = (p * (1 - s) + q * s) * (1 - t) + (r * (1 - s) + w * s) * t
        const mix = (c: number) => (g.tint[k * 4 + c]! * (1 - s) + g.tint[k * 4 + 4 + c]! * s) * (1 - t) + (g.tint[l * 4 + c]! * (1 - s) + g.tint[l * 4 + 4 + c]! * s) * t
        const red = mix(0), green = mix(1), rise = Math.hypot(q - p + w - r, r - p + w - q) / 2 / this.pitch
        cover[at] = T.MathUtils.smoothstep(green - red * 0.96, 1, 8) * (1 - T.MathUtils.smoothstep(rise, 0.5, 0.8))
        tint[at * 4] = encode(red)
        tint[at * 4 + 1] = encode(green)
        tint[at * 4 + 2] = encode(mix(2))
        tint[at * 4 + 3] = 255
      }
    }
  }

  update(eye: T.Vector3, floor: number, stamp: number) {
    const shown = eye.y - floor < TOP
    for (const c of this.live.scene.children) if (c.name === 'grass') c.visible = shown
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
