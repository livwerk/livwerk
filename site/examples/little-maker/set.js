import { ball, box, lathe, mm, union } from "livwerk"
import Clock from "../astronomical-clock/packages/clockwork/clock.livwerk.js"
import Curtain from "../workshop/packages/workshop/curtain.livwerk.js"
import Jar from "../workshop/packages/workshop/jar.livwerk.js"
import Pendant from "../workshop/packages/workshop/pendant.livwerk.js"
import Hall from "../workshop/packages/workshop/room.livwerk.js"
import Shelf from "../workshop/packages/workshop/shelf.livwerk.js"
import Workbench from "../workshop/packages/workshop/workbench.livwerk.js"
import { Books, GearBox, velvet } from "./cast.js"

export const PLACE = { books: [-0.195, 0, 0.035], box: [-0.52, 0, 0.12], arm: [0.2, 0, 0.03], glass: [0.372, 0.155, 0.055], show: [0.325, 0, 0.212], pad: [-0.3, 0, 0.27], socket: [-0.075, 0.257, 0.0073], crown: 0.474, sun: 0.5675, cord: [-0.33, 0.135, 0.22] }

const HOME = [-0.25, -0.9, 1.05], put = (x, y, z) => [x + HOME[0], y + HOME[1], z + HOME[2]], WALL = HOME[2] - 1.8
export const LAMPS = [0.62, 0.02, -0.58].map((x, i) => [x, 1.7, -0.28 + 0.1 * (i % 2)])

export function Room({ lamps = 0 } = {}) {
  const wide = 5.2
  Hall({ width: wide, depth: 3.6, windows: 2 }).at(put(0, 0, 0), { by: "origin" })
  const table = Workbench({ width: 2.3, depth: 0.95 }).at(put(0.25, 0, -1.02))
  Curtain({ width: 1.5, height: 1.42, closed: 0.3 }).pin(put(1.225, 1.04, -1.8), { by: [0, 0, 0] })
  Shelf({ width: 0.84, tiers: 3, step: 0.31 }).pin([-0.47, 0.3, WALL], { by: [0, 0, 0] })
  const jars = [[0, -0.28, "balls", 0.6], [0, -0.12, "pins", 0.5], [0, 0.24, "balls", 0.3], [1, -0.05, "pins", 0.8], [1, 0.12, "balls", 0.5], [2, -0.2, "balls", 0.4], [2, 0.16, "pins", 0.6]]
  jars.forEach(([tier, x, goods, fill], i) => Jar({ goods, fill, seed: i + 1, height: 0.12 + 0.025 * (i % 3) }).at([-0.47 + x, 0.3 + 0.31 * tier + mm(28), WALL + 0.12]))
  const row = (x, tier, tints) => tints.forEach((color, i) => box("tome", { size: [0.03 + 0.008 * (i % 2), 0.15 + 0.02 * ((i * 3) % 4), 0.14], round: 0.003, mat: { color, rough: 0.8 } }).at([x + i * 0.036, 0.3 + 0.31 * tier + mm(28), WALL + 0.11]))
  row(-0.5, 0, ["#4b5d52", "#6d4a35", "#3d4a5c"])
  row(-0.8, 1, ["#5c3a34", "#3d4a5c", "#7a6238", "#4b5d52", "#55483c"])
  const lights = LAMPS.map((at) => Object.assign(Pendant({ drop: 0.6, power: lamps }).pin(at, { by: [0, 0, 0] }), { spot: [at[0], at[1] - 0.56, at[2]] }))
  return { table, lights }
}

const WATER = { color: "#f2f9fb", rough: 0, clear: 1, ior: 1.33 }

export const Flag = () => box("flag", { size: [1.5, 0.01, 1.1], mat: { color: "#222222", rough: 1 } }).center([0.75, 1.5, 0], { float: true, through: true })

export const MORNING = { pitch: 34, yaw: 46, color: [1, 0.84, 0.62], intensity: 3.1, sky: [0.5, 0.6, 0.74], horizon: [0.95, 0.9, 0.8], ground: [0.24, 0.18, 0.12] }
export const DUSK = { pitch: 9, yaw: 62, color: [1, 0.55, 0.28], intensity: 1.6, sky: [0.16, 0.2, 0.34], horizon: [0.3, 0.24, 0.24], ground: [0.06, 0.05, 0.05] }

export const Works = (o = {}) => Clock({ hour: 7, minute: 52, complete: false, unfolded: 0, ...o })
export const Props = ({ books = true, box: crate = true } = {}) => ({ books: books && Books({ at: PLACE.books }), crate: crate && GearBox({ at: PLACE.box, spin: -14 }) })

export const Drape = () => lathe("drape", { profile: [[0, 0.668], [0.03, 0.664], [0.085, 0.63], [0.112, 0.56], [0.13, 0.485], [0.158, 0.425], [0.154, 0.425], [0.126, 0.485], [0.108, 0.56], [0.08, 0.626], [0, 0.66]], curve: true, mat: velvet }).at([0, 0.445, -0.02], { float: true, through: true })

export function Puddle([x, , z]) {
  const blob = (r, a, far) => ball("pool", { radius: [r, 0.0035, r * 0.86] }).center([x + far * Math.cos(a), 0.0004, z + far * 0.8 * Math.sin(a)])
  union("puddle", ...[[0.062, 0, 0], [0.04, 0.5, 0.062], [0.034, 1.5, 0.056], [0.045, 2.6, 0.06], [0.026, 3.5, 0.086], [0.036, 4.3, 0.062], [0.03, 5.4, 0.072], [0.016, 0.1, 0.108]].map((b) => blob(...b)), { blend: 0.016, mat: WATER, through: true, float: true })
  for (let i = 0; i < 9; i++) {
    const a = i * 2.4 + 0.7, far = 0.115 + 0.05 * ((i * 5) % 7) / 6, r = 0.003 + 0.0045 * ((i * 3) % 5) / 4
    ball("bead", { radius: [r, r * 0.45, r], mat: WATER }).center([x + far * Math.cos(a), r * 0.2, z + far * 0.8 * Math.sin(a)], { through: true, float: true })
  }
}
