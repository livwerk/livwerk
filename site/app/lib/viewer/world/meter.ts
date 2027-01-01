import type { Look, Wanted } from './select'
import type { World } from './stream'

const MB = 1024 * 1024

export class Meter {
  private gaps: number[] = []
  private waits: number[] = []
  private slow = 0
  private frames = 0
  private late = 0
  private holes = 0
  private top = 0
  failures = 0

  frame(dt: number, cut: Wanted[], world: World, look: Look) {
    this.frames++
    this.gaps.push(dt * 1000)
    if (this.gaps.length > 600) this.gaps.shift()
    if (dt > 0.05) this.slow++
    this.top = Math.max(this.top, world.used)
    let late = false, hole = false
    for (const { node } of cut) {
      if (world.tiles.get(node.key)?.on) continue
      let up = node.up
      while (up && !world.tiles.get(up.key)?.on) up = up.up
      if (!up) hole ||= !node.kids.some(k => world.tiles.get(k.key)?.on)
      else late ||= world.selector.error(up, look) > look.tau * 3
    }
    if (late) this.late++
    if (hole) this.holes++
  }

  arrived(ms: number) {
    this.waits.push(ms)
    if (this.waits.length > 400) this.waits.shift()
  }

  reset() {
    Object.assign(this, { gaps: [], waits: [], slow: 0, frames: 0, late: 0, holes: 0, top: 0, failures: 0 })
  }

  report(world: World) {
    const at = (l: number[], k: number) => Math.round([...l].sort((a, b) => a - b)[Math.floor((l.length - 1) * k)] ?? 0)
    const levels: Record<number, number> = {}
    let shown = 0, loading = 0
    for (const h of world.tiles.values()) {
      if (h.on) levels[h.node.level] = (levels[h.node.level] ?? 0) + 1, shown++
      if (!h.made) loading++
    }
    return {
      tiles: { shown, held: world.tiles.size, loading, levels, hidden: world.relief.culled },
      copies: { drawn: world.copies.drawn, triangles: world.copies.tris, draws: world.copies.draws, ...world.copies.status() },
      memory: { usedMB: Math.round(world.used / MB), peakMB: Math.round(this.top / MB), budgetMB: Math.round(world.budget / MB), tilesMB: Math.round(world.gpu / MB) },
      error: +world.error.toFixed(2),
      wait: { middle: at(this.waits, 0.5), worst: at(this.waits, 1) },
      frames: { count: this.frames, middle: at(this.gaps, 0.5), p95: at(this.gaps, 0.95), worst: at(this.gaps, 1), over50ms: this.slow },
      late: this.late,
      holes: this.holes,
      failures: this.failures,
    }
  }
}
