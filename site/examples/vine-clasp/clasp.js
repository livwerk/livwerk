import { lerp, sind } from "livwerk"
import { add, ease, mesh, spline } from "./geometry.js"
import { bead, ring, tendril, wire } from "./metalwork.js"
import { brilliant, dish, pave, setting } from "./stones.js"
import { leaf } from "./leaf.js"

const LEAVES = [
  [[1.6, 0, 1.2], { turn: 112, long: 14.2, wide: 5, bend: 34, lift: 50, curl: -48, late: 0.7, lean: -14, veins: 10, stones: 0.43 }],
  [[5, 2.2, 1.2], { turn: 78, long: 13.4, wide: 4.6, bend: -62, lift: 14, curl: 46, twist: 150, lean: -14, cup: 0.2, veins: 10 }],
  [[8.2, 2.5, 1], { turn: -58, long: 10.6, wide: 3.9, bend: 52, lift: 8, curl: 40, lean: 12, veins: 9, stones: 0.34 }],
  [[-10.4, -4.3, 1.3], { turn: 146, long: 10.2, wide: 3.3, bend: -64, lift: 30, curl: 4, lean: 12, veins: 8 }],
  [[-6.8, -4.4, 1], { turn: -62, long: 11, wide: 3.9, bend: 44, lift: 14, curl: 60, lean: 10, veins: 9 }],
  [[11, 2.4, 1.3], { turn: 26, long: 9, wide: 2.9, bend: 38, lift: 16, curl: 34, lean: -18, veins: 8 }],
  [[-12, -4.2, 0.9], { turn: -112, long: 7.8, wide: 2.6, bend: -56, lift: 12, curl: 64, lean: -8 }],
  [[-1.2, -2, 0.6], { turn: -84, long: 7.4, wide: 2.3, bend: 44, lift: -2, curl: 26, lean: -8, veins: 6 }],
  [[-15.3, -0.6, 0.9], { turn: 62, long: 7, wide: 2.4, bend: 34, lift: 18, curl: 26, lean: 10 }],
  [[6.4, -5.5, 0.85], { turn: -80, long: 7, wide: 2.3, bend: 56, lift: 10 }],
  [[12, -6.7, 0.85], { turn: 40, long: 5.6, wide: 1.8, bend: -48, lift: 16, curl: 34, veins: 6 }],
  [[13.6, 6.6, 0.9], { turn: 54, long: 5.4, wide: 1.7, bend: 48, lift: 10, curl: 50, veins: 5 }],
  [[-15.4, 3.4, 0.9], { turn: 96, long: 5.2, wide: 1.7, bend: -52, lift: 10, curl: 50, veins: 5 }],
  [[16.2, 0.4, 1], { turn: -38, long: 4.6, wide: 1.6, bend: 34, lift: 10, veins: 5 }],
  [[-17.2, -4.7, 0.85], { turn: -80, long: 4.2, wide: 1.35, bend: -44, veins: 5 }],
  [[16.4, -6.1, 0.85], { turn: -62, long: 4, wide: 1.35, bend: 44, veins: 5 }],
]
const VINES = [
  [[[-13.6, -3.85, 0.7], [-15.4, -0.8, 0.65], [-15, 2.6, 0.7], [-16.9, 5, 0.75], [-19.45, 5.05, 0.9]], 0.56, 0.32],
  [[[-16.2, -2.6, 0.7], [-16.9, -4.5, 0.7], [-19.45, -5.05, 0.9]], 0.4, 0.32],
  [[[6.6, 2.65, 0.8], [10.2, 5.9, 0.7], [15.2, 6.8, 0.75], [19.45, 5.05, 0.9]], 0.56, 0.32],
  [[[0.6, -0.5, 0.75], [4, -4.2, 0.65], [10, -6.6, 0.65], [15.8, -6.3, 0.75], [19.45, -5.05, 0.9]], 0.58, 0.32],
  [[[2.5, 0.9, 0.9], [2.4, 2.4, 0.6], [2.9, 4, 0.45]], 0.34, 0.24],
  [[[-13.2, -3.8, 0.75], [-13.1, -1.6, 0.55], [-12, 0.3, 0.4]], 0.32, 0.24],
]
const TENDRILS = [
  [[1.9, -2.2, 0.75], -18, 4, { hand: -1, radius: 0.36 }],
  [[11.4, 6.3, 0.75], 96, 3.1, { hand: -1 }],
  [[-15.35, 0.9, 0.7], 158, 2.7],
  [[9.4, -6.45, 0.7], -24, 2.7],
  [[-9.3, -4.4, 0.8], -140, 2.9, { hand: -1 }],
]
const STEM = [[-19.95, 0, 0.95], [-17, -2.2, 0.85], [-12.6, -4.1, 0.8], [-7.4, -4.35, 0.8], [-2.2, -2.5, 0.85],
  [2.6, 0.9, 1], [7.4, 2.8, 1.05], [12.2, 2.1, 1], [16.6, 0.3, 0.95], [19.95, 0, 0.95]]

const stem = ({ gold, gems }, diamonds, fine) => {
  const line = spline(STEM), last = line.length - 1
  const thick = (t) => 0.42 + 0.5 * sind(180 * t) ** 0.7
  if (!diamonds) return wire(gold, line, thick, { sides: 20, fine })
  const sunk = (t) => 0.66 * ease(0.07, 0.12, t) * ease(0.96, 0.91, t)
  const seat = (t) => line[Math.round(t * last)][2] + thick(t) * (1 - sunk(t))
  wire(gold, line, thick, { sides: 20, fine, top: seat })
  const track = line.map(([x, y], i) => ({ p: [x, y, seat(i / last) + 0.02], n: [0, 0, 1] }))
  const size = (t) => 0.23 + 0.27 * sind(180 * Math.min(1, t * 0.94 + 0.03)) ** 0.8
  pave(gold, gems, track.slice(Math.round(last * 0.1), Math.round(last * 0.925)), size, { gap: 0.05, rails: true, fine })
}

export const clasp = ({ leaves, curl, stoneSize, diamonds, fine }) => {
  const parts = { gold: mesh(), satin: mesh(), stone: mesh(), accents: mesh(), gems: mesh() }
  const { gold, stone, accents } = parts
  stem(parts, diamonds, fine)
  for (const [line, from, to] of VINES) wire(gold, spline(line), (t) => lerp(from, to, t), { sides: 12, fine })
  for (const [from, heading, size, o] of TENDRILS) tendril(gold, from, heading, size, { ...o, fine })
  for (const [from, o] of LEAVES.slice(0, leaves)) {
    leaf(parts, from, { ...o, curl: (o.curl ?? 40) * curl, stones: diamonds ? o.stones : undefined }, fine)
  }

  const oval = { turn: -24, long: 1.3 }, heart = [-5.2, 0.7, 2.95]
  brilliant(stone, heart, stoneSize, oval)
  setting(gold, heart, stoneSize, { ...oval, claws: 8, fine })
  dish(gold, heart, stoneSize, oval)
  for (const [x, y, r] of [[2.9, 4.3, 1.3], [-11.9, 0.5, 1.15]]) {
    brilliant(accents, [x, y, 1.75], r, { turn: 11 })
    setting(gold, [x, y, 1.75], r, { turn: 11, fine })
  }
  for (const s of [-1, 1]) {
    ring(gold, [21.4 * s, 0, 0.95], 1.42, 0.42, { sides: 17, fine })
    bead(gold, [19.8 * s, 0, 0.95], 0.5, fine)
    for (const y of [5, -5]) {
      ring(gold, [20.1 * s, y, 0.95], 0.77, 0.32, { sides: 14, fine })
      bead(gold, [19.3 * s, y * 1.01, 0.95], 0.36, fine)
      bead(gold, [21 * s, y, 0.85], 0.6, fine)
    }
  }
  for (const p of [[6.4, 2.6, 0.95], [0.4, -0.7, 0.95], [-13.5, -3.9, 0.95]]) bead(gold, p, 0.6, fine)
  return parts
}
