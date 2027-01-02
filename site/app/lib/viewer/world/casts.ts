import * as T from 'three/webgpu'
import type { Live } from '../live/live'
import type { Batch } from './copies'
import type { Layer } from './layer'

export interface Cast { layer: Layer; from: number; to: number }

const STEP = 10, REST = 0.25

export class Casts {
  private at = new T.Vector3(NaN)
  private wait = 0
  private stale = false
  private line: (() => void)[] = []

  constructor(private live: Live) {}

  touch() {
    this.stale = true
  }

  step(eye: T.Vector3, dt: number, jobs: () => (() => void)[]) {
    this.wait -= dt
    if (!this.line.length) {
      if (this.wait > 0 || !(this.stale || !(eye.distanceTo(this.at) < STEP))) return
      this.wait = REST
      this.stale = false
      this.at.copy(eye)
      this.line = jobs()
    }
    const end = performance.now() + 1.5
    while (this.line.length && performance.now() < end) this.line.pop()!()
    if (!this.line.length) this.live.shade(new T.Box3().setFromCenterAndSize(this.at, new T.Vector3(900, 900, 900)))
  }

  fill(list: Cast[], batches: Iterable<Batch>, wide: number, row: number, anchor: T.Vector3) {
    const eye = this.at, most = Math.max(...list.map(c => c.to))
    for (const c of list) c.layer.begin()
    for (const b of batches) {
      if (b.fade() <= 0 || b.box.distanceToPoint(eye) > most + wide) continue
      const { rows, from } = b, dx = from.x - anchor.x, dz = from.z - anchor.z
      for (let n = 0, o = 0; n < b.count; n++, o += row) {
        if (b.hidden?.has(n)) continue
        const x = rows[o + 12]! + dx, y = rows[o + 13]! + from.y, z = rows[o + 14]! + dz, d = Math.hypot(x + anchor.x - eye.x, y - eye.y, z + anchor.z - eye.z)
        for (const c of list) if (d >= c.from && d < c.to) c.layer.put(rows, o, x, y, z, 1)
      }
    }
    for (const c of list) {
      c.layer.asked = true
      c.layer.flush(anchor)
    }
  }

}
