import { ball, box, cyl, fabric, group, limb, look, rod, slab } from "livwerk"
import { grid, join, skin, smooth, softbox } from "../lib/mesh.livwerk.js"
import { bowl, moonJar, tallVase } from "../living/ceramics.livwerk.js"
import { diningDrapes, rug } from "../living/textiles.livwerk.js"
import painting from "../living/art.livwerk.js"
import { branches } from "../plants/bouquet.livwerk.js"
import { bronze, bronzeTurned, brass, brassTurned, paint, walnut } from "../stock.livwerk.js"

const { sin, cos, abs, sign, PI } = Math
const boat = (w, d, n = 160) => Array.from({ length: n }, (_, i) => { const a = (i / n) * 2 * PI, c = cos(a), s = sin(a), p = 2 / 3.6; return [(w / 2) * sign(c) * abs(c) ** p, (d / 2) * sign(s) * abs(s) ** p] })

const table = () => {
  const top = slab("tableTop", { outline: boat(3.1, 1.16), depth: 0.036, round: 0.01 }).at([0, 0.716, 0])
  top.material = walnut.with({ log: 900 }).cut({ w: 3.12, d: 1.18, grain: "w", turn: 80, leaf: 0.3 }).polish(0.55)
  const drums = [-1, 1].flatMap((s) => {
    const k = 44, r = 0.25, body = skin("drum", grid(k * 10, 1, (u, v) => { const f = ((u * k) % 1) * 2 - 1, q = r + 0.012 * Math.sqrt(Math.max(0, 1 - f * f)), a = u * 2 * PI; return [s * 0.84 + q * sin(a), 0.034 + 0.664 * v, q * cos(a) * 1.16] }, { uv: (u, v) => [u * 1.6, v * 0.664] }), undefined, 50)
    body.material = walnut.with({ log: 900 }).cut({ w: 0.6, h: 0.7, d: 0.62, grain: "h" }).polish(0.36)
    const plate = (name, q, y0, y1) => slab(name, { outline: Array.from({ length: 72 }, (_, i) => [q * cos((i / 36) * PI), 1.16 * q * sin((i / 36) * PI)]), depth: y1 - y0, round: 0.002, mat: bronzeTurned }).at([s * 0.84, y0, 0])
    return [body, plate("foot", 0.3, 0, 0.034), plate("neck", 0.272, 0.698, 0.716)]
  })
  return group("diningTable", [top, ...drums])
}

const wool = fabric({ name: "chairWool", color: "#8d8271", weft: "#a0957f", thread: 2.4, slub: 0.4 }).cut()
const chair = () => {
  const seat = skin("seatPad", softbox([0.5, 0.085, 0.48], { r: 0.038, seg: 6, cuts: [14, 2, 14], bend: ([x, y, z]) => [x * (1 - 0.12 * smooth(0.1, -0.24, z)), y + 0.016 * (1 - (x / 0.25) ** 2) * (1 - (z / 0.24) ** 2) * (y > 0 ? 1 : 0), z] }), wool, 80)
  const back = skin("backPad", softbox([0.5, 0.36, 0.058], { r: 0.027, seg: 6, cuts: [24, 14, 1], bend: ([x, y, z]) => [x, y, z + 1.05 * x * x - 0.1 * (y / 0.18) ** 2 * 0.2 - 0.2 * (y + 0.18)] }), wool, 80)
  const legs = [-1, 1].flatMap((s) => [
    limb("frontLeg", { path: [[s * 0.205, 0.42, 0.18], [s * 0.225, 0, 0.215]], radius: [0.017, 0.011] }),
    limb("backLeg", { path: [[s * 0.23, 0, -0.27], [s * 0.2, 0.4, -0.2], [s * 0.2, 0.62, -0.215], [s * 0.195, 0.8, -0.25]], radius: [0.011, 0.018, 0.016, 0.012] }),
    limb("sideRail", { path: [[s * 0.2, 0.4, 0.18], [s * 0.198, 0.4, -0.2]], radius: 0.012 }),
  ])
  const frame = group("chairFrame", [...legs, limb("frontRail", { path: [[-0.2, 0.4, 0.18], [0.2, 0.4, 0.18]], radius: 0.012 }), limb("backRail", { path: [[-0.2, 0.4, -0.2], [0.2, 0.4, -0.2]], radius: 0.012 })])
  frame.material = walnut.cut().polish(0.36)
  return group("diningChair", [frame, seat.center([0, 0.455, 0]), back.center([0, 0.735, -0.195])])
}

const pendant = () => {
  const glass = look({ name: "pearlGlass", color: "#f1e8da", rough: 0.12, alpha: 0.42, two_sided: true, soft: 0.6 }), lamp = look({ name: "filament", color: "#fff0dc", glow: { color: "#ffcf9a", power: 7 } }), parts = [box("beam", { size: [0.024, 0.036, 2.3], round: 0.004, mat: bronze.cut({ grain: "d" }).brush(0.2).polish(0.36) }).center([0, 1.8, 0]), box("canopy", { size: [0.07, 0.026, 1.95], round: 0.003, mat: bronze.cut({ grain: "d" }).brush(0.2).polish(0.36) }).center([0, 3.187, 0])]
  ;[0, 0.05, 0.015, 0.06, 0.02, 0.045].forEach((drop, i) => {
    const z = -1 + i * 0.4, y = 1.68 - drop
    parts.push(ball("globe", { radius: 0.088, mat: glass }).center([0, y, z]), ball("filament", { radius: 0.02, mat: lamp }).center([0, y - 0.01, z]), cyl("cap", { radius: 0.02, height: 0.022, mat: brassTurned }).at([0, y + 0.078, z]))
    if (drop) parts.push(rod("stem", { radius: 0.004, height: drop + 0.01, mat: brass }).at([0, y + 0.098, z]))
  })
  for (const z of [-0.85, 0.85]) parts.push(rod("drop", { radius: 0.005, height: 1.38, mat: bronzeTurned }).at([0, 1.81, z]))
  return group("diningPendant", parts)
}
void join

export default () => {
  const put = (p, at, spin = 0) => p.pin(at, { by: [0, 0, 0], spin })
  put(rug("diningRug", 3.4, 4.6, { color: "#8f8474", edge: "#766a58" }), [9.5, 0.001, 4.5])
  put(table(), [9.5, 0.012, 4.5], 90)
  for (let i = 0; i < 3; i++) for (const s of [-1, 1]) put(chair(), [9.5 + s * 0.86, 0.012, 3.55 + i * 0.95], (s < 0 ? 90 : -90) + (i - 1) * 4)
  for (const s of [-1, 1]) put(chair(), [9.5, 0.012, 4.5 + s * 1.86], s < 0 ? 0 : 180)
  put(pendant(), [9.5, 0, 4.5])
  put(group("diningVase", [tallVase(paint.stoneware), branches("diningBranches", { count: 11, high: 0.7, spread: 0.36, seed: 12 }).pin([0, 0.36, 0], { by: [0, 0, 0] })]), [9.5, 0.764, 4.2])
  put(bowl(0.17, 0.08, paint.celadon), [9.47, 0.764, 5.05])
  put(moonJar(), [12.45, 0, 1.75])
  put(painting("diningPainting", "strata", 1.2, 1.3, { wood: walnut }), [12.84, 1.6, 2.95], -90)
  diningDrapes()
}
