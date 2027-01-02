import { box, cyl, go, group, lathe, look, plate, subtract } from "livwerk"
import Clock from "../astronomical-clock/packages/clockwork/clock.livwerk.js"
import { Books, GearBox, oak, velvet } from "./cast.js"

export const PLACE = { books: [-0.195, 0, 0.035], box: [-0.52, 0, 0.12], arm: [0.2, 0, 0.03], glass: [0.372, 0.13, 0.095], show: [0.25, 0, 0.22], pad: [-0.3, 0, 0.27], socket: [-0.075, 0.257, 0.0073], crown: 0.474, sun: 0.582, cord: [-0.33, 0.135, 0.22] }

export function Room({ lamps = 0 } = {}) {
  box("table", { size: [1.9, 0.04, 0.95], round: 0.006, mat: look({ color: "#8c5a38", rough: 0.5, on: { noise: [3, 90], color: "#6a4127", mix: 0.45 } }) }).center([0, -0.02, 0.02])
  const wall = box("wall", { size: [4.2, 2.6, 0.06], mat: { color: "#8f7a63", rough: 0.95 } }).center([0, 0.45, -0.95])
  const hole = box("opening", { size: [0.9, 1.1, 0.2] }).center([0.95, 0.75, -0.95])
  wall.subtract(hole)
  const wood = { color: "#4d3423", rough: 0.6 }
  group("window", [...[0.5, 0.95, 1.4].map((x) => box("mullion", { size: [0.03, 1.1, 0.05], mat: wood }).center([x, 0.75, -0.95], { through: true })), ...[0.2, 0.75, 1.3].map((y) => box("bar", { size: [0.93, 0.03, 0.05], mat: wood }).center([0.95, y, -0.95], { through: true }))], { float: true })
  for (const [k, y] of [0.42, 0.78, 1.14].entries()) {
    box("shelf", { size: [1.3, 0.025, 0.2], mat: oak }).center([-0.75, y, -0.82], { float: true })
    for (let i = 0; i < 9; i++) {
      const tall = 0.1 + 0.16 * Math.abs(Math.sin(i * 1.9 + k * 2.3)), color = ["#7a5a36", "#39556b", "#a8803f", "#6c3a31", "#4f6048"][(i + k * 2) % 5]
      if ((i + k) % 4 === 1) cyl("jar", { radius: 0.045, height: tall * 0.8, round: 0.01, mat: { color, rough: 0.3 } }).center([-0.22 - i * 0.135, y + 0.0125 + tall * 0.4, -0.82])
      else box("thing", { size: [0.09, tall, 0.12], round: 0.004, mat: { color, rough: 0.7 } }).center([-0.22 - i * 0.135, y + 0.0125 + tall / 2, -0.82])
    }
  }
  return [-0.62, 0.05, 0.72].map((x, i) => {
    const glow = { color: "#ffb765", power: 9 * lamps }
    const shade = lathe("shade", { profile: [[0.016, 0.1], [0.085, 0], [0.081, 0], [0.012, 0.094]], mat: { color: "#35574f", rough: 0.35, coat: 0.6 } }).center([x, 1.02 + 0.06 * (i % 2), -0.38], { float: true })
    const bulb = lathe("bulb", { profile: [[0, 0], [0.018, 0.008], [0.022, 0.024], [0.012, 0.046], [0, 0.05]], mat: { color: "#fff1d6", rough: 0.4, ...(lamps && { glow }) } }).center([x, 0.99 + 0.06 * (i % 2), -0.38], { float: true, through: true })
    cyl("flex", { radius: 0.002, height: 0.7, mat: { color: "#221a14", rough: 0.7 } }).center([x, 1.42 + 0.06 * (i % 2), -0.38], { float: true, through: true })
    return { bulb, shade, at: [x, 0.96 + 0.06 * (i % 2), -0.38] }
  })
}

export const MORNING = { pitch: 34, yaw: 46, color: [1, 0.84, 0.62], intensity: 3.1, sky: [0.36, 0.42, 0.52], horizon: [0.46, 0.4, 0.34], ground: [0.2, 0.15, 0.1] }
export const DUSK = { pitch: 9, yaw: 62, color: [1, 0.55, 0.28], intensity: 0.9, sky: [0.1, 0.12, 0.2], horizon: [0.16, 0.12, 0.12], ground: [0.06, 0.05, 0.05] }

export const Works = (o = {}) => Clock({ hour: 7, minute: 52, complete: false, unfolded: 0, ...o })
export const Props = ({ books = true, box: crate = true } = {}) => ({ books: books && Books({ at: PLACE.books }), crate: crate && GearBox({ at: PLACE.box, spin: -14 }) })

export const Drape = () => lathe("drape", { profile: [[0, 0.668], [0.03, 0.664], [0.085, 0.63], [0.112, 0.56], [0.13, 0.485], [0.158, 0.425], [0.154, 0.425], [0.126, 0.485], [0.108, 0.56], [0.08, 0.626], [0, 0.66]], curve: true, mat: velvet }).at([0, 0.445, -0.02], { float: true, through: true })

export const WET = ([x, , z]) => cyl("puddle", { radius: 0.13, height: 0.0016, round: 0.0007, mat: { color: "#5a4436", rough: 0.02, coat: 1 } }).center([x + 0.02, 0.0008, z - 0.01], { through: true })
