export type Tier = 'low' | 'medium' | 'high'

export interface Grade {
  ratio: [number, number]
  shadow: number
  occlusion: { scale: number; samples: number }
  glow: boolean
  anisotropy: number
}

export const grades: Record<Tier, Grade> = {
  low: { ratio: [0.7, 1], shadow: 2048, occlusion: { scale: 0.5, samples: 8 }, glow: false, anisotropy: 2 },
  medium: { ratio: [1, 1.25], shadow: 2048, occlusion: { scale: 0.5, samples: 16 }, glow: true, anisotropy: 4 },
  high: { ratio: [1.4, 2], shadow: 4096, occlusion: { scale: 0.75, samples: 16 }, glow: true, anisotropy: 8 },
}

const order: Tier[] = ['low', 'medium', 'high']
const SLOW = 1000 / 20
const PATIENCE = 24

export class Governor {
  private late = 0
  private seen = 0
  private marks: number[] = []
  fps = 0

  constructor(private lower: (tier: Tier) => void, private fail: () => void) {}

  rest() {
    this.marks.length = 0
    this.late = 0
  }

  reset() {
    this.rest()
    this.seen = 0
  }

  mark(now: number, tier: Tier, auto: boolean) {
    const last = this.marks.at(-1)
    this.marks.push(now)
    if (this.marks.length > 40) this.marks.shift()
    if (last === undefined) return
    const gap = now - last
    this.fps = (this.marks.length - 1) * 1000 / (now - this.marks[0]!)
    if (++this.seen < 12 || document.hidden) return
    this.late = gap > SLOW ? this.late + Math.min(4, gap / SLOW) : Math.max(0, this.late - 2)
    if (this.late < PATIENCE) return
    this.late = 0
    const at = order.indexOf(tier)
    if (at > 0 && auto) this.lower(order[at - 1]!)
    else if (gap > 900) this.fail()
  }
}
