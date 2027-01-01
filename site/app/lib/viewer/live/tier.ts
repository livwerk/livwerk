export type Tier = 'low' | 'medium' | 'high'

export interface Grade {
  ratio: [number, number]
  scale: number
  settle: number
  error: number
  shadow: number
  sky: [number, number]
  occlusion: { scale: number; samples: number } | null
  mirror: { scale: number; quality: number } | null
  mist: number
  grass: number
  ambient: boolean
  glow: boolean
  anisotropy: number
}

export const grades: Record<Tier, Grade> = {
  low: { ratio: [0.75, 1], scale: 0.67, settle: 12, error: 2.4, shadow: 1024, sky: [2048, 320], occlusion: null, mirror: null, mist: 0, grass: 0.35, ambient: false, glow: false, anisotropy: 2 },
  medium: { ratio: [1, 1.25], scale: 0.77, settle: 20, error: 1.4, shadow: 2048, sky: [3072, 512], occlusion: { scale: 0.5, samples: 8 }, mirror: null, mist: 16, grass: 0.65, ambient: true, glow: true, anisotropy: 4 },
  high: { ratio: [1.25, 2], scale: 0.8, settle: 28, error: 0.9, shadow: 4096, sky: [4096, 640], occlusion: { scale: 0.5, samples: 16 }, mirror: { scale: 0.5, quality: 0.35 }, mist: 24, grass: 1, ambient: true, glow: true, anisotropy: 8 },
}

const order: Tier[] = ['low', 'medium', 'high']
const SLOW = 1000 / 20
const PATIENCE = 24

export class Governor {
  private late = 0
  private seen = 0
  private stuck = 0
  private marks: number[] = []
  fps = 0

  constructor(private lower: (tier: Tier) => void, private fail: () => void) {}

  rest() {
    this.marks.length = 0
    this.late = 0
  }

  reset() {
    this.rest()
    this.seen = this.stuck = 0
  }

  mark(now: number, tier: Tier, auto: boolean) {
    const last = this.marks.at(-1)
    this.marks.push(now)
    if (this.marks.length > 40) this.marks.shift()
    if (last === undefined) return
    const gap = now - last
    this.fps = (this.marks.length - 1) * 1000 / (now - this.marks[0]!)
    if (++this.seen < 12 || document.hidden) return
    this.stuck = gap > 900 ? this.stuck + 1 : 0
    if (this.stuck > 8) return this.fail()
    this.late = gap > SLOW ? this.late + Math.min(4, gap / SLOW) : Math.max(0, this.late - 2)
    if (this.late < PATIENCE) return
    this.late = 0
    const at = order.indexOf(tier)
    if (at > 0 && auto) this.lower(order[at - 1]!)
  }
}
