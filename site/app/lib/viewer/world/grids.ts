import type { Patch } from '../live/grass'
import type { Grid } from './tile'

export function over(grids: Iterable<Grid>, pitch: number, { x, z, step, n }: Patch, run: (at: number, grid: Grid, k: number, s: number, t: number) => void) {
  const wide = step * n
  for (const g of grids) {
    const span = (g.side - 1) * pitch
    if (g.x > x + wide || g.z > z + wide || g.x + span < x || g.z + span < z) continue
    const from = (a: number, b: number) => Math.max(0, Math.ceil((a - b) / step)), to = (a: number, b: number) => Math.min(n - 1, Math.floor((a + span - b) / step))
    const i0 = from(g.x, x), i1 = to(g.x, x), j1 = to(g.z, z)
    for (let j = from(g.z, z); j <= j1; j++) {
      const v = (z + j * step - g.z) / pitch, b = Math.min(g.side - 2, v | 0)
      for (let i = i0; i <= i1; i++) {
        const u = (x + i * step - g.x) / pitch, a = Math.min(g.side - 2, u | 0)
        run(j * n + i, g, b * g.side + a, u - a, v - b)
      }
    }
  }
}
