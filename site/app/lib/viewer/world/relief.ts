import type { Node, Point, WorldIndex } from './format'

const NONE = -9999
const MARGIN = 2

export class Relief {
  private low: number[] = []
  private cell = 1
  private many = 0
  private half = 0
  private hidden = new Map<string, boolean>()
  private due = 0
  culled = 0

  constructor(index: WorldIndex) {
    const { relief, size } = index.file.world
    if (!relief?.low?.length) return
    this.low = relief.low
    this.cell = relief.cell
    this.many = Math.round(size / relief.cell)
    this.half = size / 2
  }

  private blocked(from: Point, x: number, y: number, z: number) {
    const dx = x - from[0], dy = y - from[1], dz = z - from[2], far = Math.hypot(dx, dz)
    const steps = Math.min(200, Math.floor(far / this.cell))
    for (let s = 1; s < steps; s++) {
      const k = s / steps, i = Math.floor((this.half - from[0] - dx * k) / this.cell), j = Math.floor((from[2] + dz * k + this.half) / this.cell)
      if (i < 0 || j < 0 || i >= this.many || j >= this.many) continue
      const h = this.low[j * this.many + i]!
      if (h !== NONE && h - MARGIN > from[1] + dy * k) return true
    }
    return false
  }

  begin(now: number) {
    if (now < this.due) return
    this.due = now + 0.12
    this.hidden.clear()
    this.culled = 0
  }

  hides(n: Node, eye: Point) {
    if (!this.many) return false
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
