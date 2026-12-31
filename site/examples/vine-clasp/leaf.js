import { cosd, mod, sind } from "livwerk"
import { add, cross, ease, grid, mix, range } from "./geometry.js"
import { bead, wire } from "./metalwork.js"
import { pave } from "./stones.js"

const GRID = { 1: [56, 6], 2: [90, 12], 3: [180, 30] }

export const leaf = ({ gold, satin, gems }, from, o, fine = 1) => {
  const { turn, long, wide, bend = 0, lift = 8, curl = 40, late = 2.2, twist = 0, cup = 0.24, lean = 0, veins = 7, stones } = o
  const [rows, half] = GRID[fine], rim = 0.1, thick = 0.12

  const path = [from]
  const ribs = range(rows + 1, (j) => {
    const t = j / rows, a = turn + bend * t, f = lift + curl * t ** late - 10 * sind(180 * t)
    const way = [cosd(a) * cosd(f), sind(a) * cosd(f), sind(f)], side = [-sind(a), cosd(a), 0], up = cross(way, side)
    if (j < rows) path.push(add(path[j], way, long / rows))
    const k = lean + twist * t
    return { side: add(side.map((v) => v * cosd(k)), up, sind(k)), up: add(up.map((v) => v * cosd(k)), side, -sind(k)) }
  })
  const width = (t) => {
    const q = Math.max(0, (t - 0.05) / 0.95)
    return (wide * 0.5 * q ** 0.72 * (1 - q) ** 0.98) / 0.3098 + 0.012
  }
  const relief = (t, a) => {
    const f = t * veins * 1.25 - a * 1.05, ridge = 1 - Math.abs(2 * mod(f, 1) - 1) ** 2.6
    const hair = fine > 2 ? 0.07 * (1 - Math.abs(2 * mod(f * 4 + a * 7, 1) - 1) ** 4) : 0
    const inside = ease(0.06, 0.24, a) * (1 - ease(0.72, 0.97, a)) * ease(0.08, 0.2, t) * (1 - ease(0.82, 0.95, t))
    return 0.055 * (ridge + hair) * inside
  }
  const spot = (j, v, face) => {
    const t = j / rows, w = width(t), a = Math.abs(v), { side, up } = ribs[j]
    const bowl = cup * a ** 1.8 * (1 + 0.5 * v * Math.sign(bend || -1)) + 0.15 * sind(180 * a ** 0.85) + 0.07 * Math.sin(t * 12 + v * 2.4) * a * a
    return add(add(path[j], side, v * w * (1 - 0.12 * cup * a)), up, w * (bowl + relief(t, a)) + (face * thick) / 2)
  }
  for (const face of [1, -1]) {
    grid(satin, range(rows + 1, (j) => range(2 * half + 1, (i) => spot(j, (1 - i / half) * face, face))))
  }

  const slim = (t) => rim * (0.55 + 0.45 * sind(180 * Math.min(1, t * 1.05)) ** 0.6)
  for (const v of [1, -1]) wire(gold, range(rows + 1, (j) => mix(spot(j, v, 1), spot(j, v, -1), 0.5)), slim, { sides: 7, fine })
  bead(gold, path[rows], rim * 0.7, fine)
  const spine = (face) => range(rows, (j) => add(spot(j, 0, face), ribs[j].up, 0.02 * face))
  wire(gold, spine(1), (t) => rim * (stones ? 1.9 : 1.45) * (1 - 0.72 * t), { sides: 7, fine })
  if (fine > 1) wire(gold, spine(-1), (t) => rim * 1.3 * (1 - 0.7 * t), { sides: 7, fine })
  if (stones) pave(gold, gems, range(40, (i) => {
    const j = Math.round((0.06 + (0.72 * i) / 39) * rows)
    return { p: add(spot(j, 0, 1), ribs[j].up, rim * 1.2), n: ribs[j].up }
  }), (t) => stones * (1 - 0.55 * t), { fine })
}
