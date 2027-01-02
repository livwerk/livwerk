import { rough } from './draft'
import type { Node, Point, Sketch, WorldIndex } from './format'

const MARGIN = 8

export class Relief {
  private sketch?: Sketch
  private hidden = new Map<string, boolean>()
  private due = 0
  culled = 0

  constructor(index: WorldIndex) {
    this.sketch = index.file.world.sketch
  }

  private blocked(from: Point, x: number, y: number, z: number) {
    const { size, n } = this.sketch!, dx = x - from[0], dy = y - from[1], dz = z - from[2], steps = Math.min(200, Math.floor(Math.hypot(dx, dz) * n / size))
    for (let s = 1; s < steps; s++) if (rough(this.sketch!, from[0] + dx * s / steps, from[2] + dz * s / steps) - MARGIN > from[1] + dy * s / steps) return true
    return false
  }

  begin(now: number) {
    if (now < this.due) return
    this.due = now + 0.12
    this.hidden.clear()
    this.culled = 0
  }

  hides(n: Node, eye: Point) {
    if (!this.sketch) return false
    const had = this.hidden.get(n.key)
    if (had !== undefined) return had
    const [a, , c, d, top, f] = n.info.box
    const near = eye[0] > a - 80 && eye[0] < d + 80 && eye[2] > c - 80 && eye[2] < f + 80
    const parts = Math.min(8, Math.ceil((d - a) / 64))
    let out = !near
    for (let i = 0; out && i <= parts; i++) for (let j = 0; out && j <= parts; j++) out = this.blocked(eye, a + (d - a) * i / parts, top, c + (f - c) * j / parts)
    if (out) this.culled++
    this.hidden.set(n.key, out)
    return out
  }
}
