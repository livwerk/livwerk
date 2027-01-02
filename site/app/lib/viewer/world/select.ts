import type { Node, Point, WorldIndex } from './format'

export interface Look {
  eyes: Point[]
  way: Point
  cone: number
  px: number
  tau: number
}

export interface Wanted { node: Node; weight: number }

const KEEP = 0.8
const SIDE = 0.35

export class Selector {
  private split = new Set<string>()

  constructor(private index: WorldIndex) {}

  private away(n: Node, e: Point) {
    let sum = 0
    for (let k = 0; k < 3; k++) {
      const d = Math.max(0, Math.abs(e[k]! - n.mid[k]!) - n.half[k]!)
      sum += d * d
    }
    return Math.sqrt(sum)
  }

  private faces(n: Node, { eyes: [e], way, cone }: Look) {
    const to = n.mid.map((v, k) => v - e![k]!), d = Math.hypot(...to)
    if (d <= n.round) return true
    const turn = Math.acos(Math.min(1, Math.max(-1, (to[0]! * way[0] + to[1]! * way[1] + to[2]! * way[2]) / d)))
    return turn <= cone + Math.asin(Math.min(1, n.round / d))
  }

  error(n: Node, look: Look) {
    let best = 0
    look.eyes.forEach((e, i) => { best = Math.max(best, n.info.err * look.px / Math.max(0.5, this.away(n, e)) * (i ? 0.9 : 1)) })
    return this.faces(n, look) ? best : best * SIDE
  }

  run(look: Look) {
    const cut: Wanted[] = [], need = new Map<string, Wanted>()
    const go = (n: Node) => {
      const e = this.error(n, look), was = this.split.has(n.key)
      const split = n.kids.length > 0 && e > look.tau * (was ? KEEP : 1)
      need.set(n.key, { node: n, weight: e + n.level * 1000 })
      if (split) {
        this.split.add(n.key)
        n.kids.forEach(go)
        return
      }
      this.split.delete(n.key)
      const near = Math.min(...look.eyes.map(p => this.away(n, p)))
      cut.push(need.get(n.key)!)
      need.get(n.key)!.weight = (this.faces(n, look) ? 400 : 100) / (1 + near / 200) + n.level
    }
    this.index.roots.forEach(go)
    return { cut, need, open: (n: Node) => this.split.has(n.key) }
  }
}
