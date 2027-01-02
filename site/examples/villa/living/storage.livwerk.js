import { book, cyl, fabric, group } from "livwerk"
import { dice } from "../lib/mesh.livwerk.js"
import { slats, span } from "../lib/parts.livwerk.js"
import { brass, bronze, paint, walnut, whiteMarble } from "../stock.livwerk.js"

export const openShelf = () => {
  const W = 2.3, D = 0.32, tiers = [0.44, 0.9], top = 1.32, wood = walnut.cut({ grain: "w" }).polish(0.3), tall = walnut.cut({ grain: "h" }).polish(0.3), parts = []
  const add = (name, a, b, mat, round) => { const p = span(name, a, b, undefined, round); p.material = mat; parts.push(p) }
  add("kick", [-W / 2 + 0.05, 0, -D / 2 + 0.035], [W / 2 - 0.05, 0.06, D / 2 - 0.035], wood)
  add("line", [-W / 2 + 0.03, 0.06, -D / 2 + 0.015], [W / 2 - 0.03, 0.068, D / 2 - 0.015], brass, 0.001)
  add("body", [-W / 2, 0.068, -D / 2], [W / 2, 0.414, D / 2], wood, 0.004)
  for (let i = 0; i < 4; i++) for (const s of [-1, 1]) {
    const x = -W / 2 + (W / 4) * (i + 0.5), z = s * (D / 2 + 0.008)
    add("drawer", [x - W / 8 + 0.004, 0.078, z - 0.008], [x + W / 8 - 0.004, 0.422, z + 0.008], wood, 0.003)
    add("pull", [x - 0.08, 0.41, z + s * 0.011 - 0.006], [x + 0.08, 0.415, z + s * 0.011 + 0.006], brass, 0.001)
  }
  for (const y of [...tiers, top + 0.034]) {
    add("board", [-W / 2, y - 0.028, -D / 2], [W / 2, y, D / 2], wood, 0.003)
    for (const s of [-1, 1]) add("edge", [-W / 2, y - 0.017, s * (D / 2 + 0.0015) - 0.0015], [W / 2, y - 0.011, s * (D / 2 + 0.0015) + 0.0015], brass, 0.0006)
  }
  for (const y of [tiers[1] - 0.028, top + 0.006]) parts.push(span("shelfLight", [-W / 2 + 0.05, y - 0.0025, -D / 2 + 0.03], [W / 2 - 0.05, y - 0.0005, -D / 2 + 0.04], paint.ledWarm, 0))
  for (const s of [-1, 1]) add("end", [s * (W / 2 - 0.013) - 0.013, tiers[0], -D / 2], [s * (W / 2 - 0.013) + 0.013, top + 0.006, D / 2], tall, 0.003)
  for (let i = 1; i < 5; i++) for (const s of [-1, 1]) for (const [a, b] of [[tiers[0], tiers[1] - 0.028], [tiers[1], top + 0.006]]) parts.push(cyl("post", { radius: 0.0042, height: b - a, mat: bronze.cut().brush(0.2).polish(0.4) }).at([-W / 2 + (W / 5) * i, a, s * (D / 2 - 0.02)]))
  return group("openShelf", parts)
}

export const console = () => {
  const parts = [span("carcass", [-0.83, 0.15, -0.18], [0.83, 0.66, 0.16], paint.shadow)], wood = walnut.cut({ grain: "w" }).polish(0.2)
  const add = (name, a, b, mat, round) => { const p = span(name, a, b, undefined, round); p.material = mat; parts.push(p) }
  for (const s of [-1, 1]) add("side", [s * 0.84 - 0.011, 0.13, -0.19], [s * 0.84 + 0.011, 0.68, 0.19], walnut.cut({ grain: "h" }).polish(0.2), 0.0025)
  for (const y of [0.139, 0.661]) add("deck", [-0.829, y - 0.011, -0.19], [0.829, y + 0.011, 0.19], wood, 0.0025)
  add("stone", [-0.865, 0.672, -0.1975], [0.865, 0.69, 0.1975], whiteMarble.with({ seed: 61 }).cut({ w: 1.73, h: 0.03, d: 0.395, mm: 1 }).polish(0.88), 0.003)
  parts.push(span("plinth", [-0.79, 0, -0.16], [0.79, 0.128, 0.14], paint.shadow))
  for (let i = 0; i < 48; i++) { const x = -0.8035 + i * 0.03419 + (i < 24 ? -0.0015 : 0.0015); add("slat", [x - 0.0107, 0.152, 0.166], [x + 0.0107, 0.648, 0.188], walnut.cut({ grain: "h" }).polish(0.2), 0.0022) }
  return group("console", parts)
}

const CLOTH = ["#cfc6b4", "#3f4a40", "#b9a27f", "#2f3136", "#8b6a4c", "#e4ddcf", "#6d7566", "#93493a"]
export const bookRow = (name, long, seed, lean = true) => {
  const r = dice(seed), list = []
  let x = 0
  for (let i = 0; x < long; i++) {
    const w = 0.15 + 0.04 * r(), h = 0.205 + 0.07 * r(), n = 90 + Math.floor(150 * r())
    if (x + n * 0.00011 + 0.0048 > long) break
    const cover = fabric({ name: "cloth" + Math.floor(8 * r()), color: CLOTH[Math.floor(CLOTH.length * r())], thread: 0.7 }).cut(), b = book("book", { width: w, height: h, sheets: n, seed: seed * 40 + i, cover }), t = b.bounds().size[0]
    list.push(b.at([x + t / 2, 0, -w / 2]))
    x += t + 0.001
  }
  void lean
  return group(name, list)
}
export const bookPile = (name, seed, n = 3) => {
  const r = dice(seed), list = []
  let y = 0
  for (let i = 0; i < n; i++) {
    const w = 0.2 - i * 0.012 + 0.02 * r(), h = 0.27 - i * 0.02 + 0.02 * r(), b = book("book", { width: w, height: h, sheets: 90 + Math.floor(90 * r()), seed: seed * 70 + i, cover: fabric({ name: "cloth" + i, color: CLOTH[Math.floor(CLOTH.length * r())], thread: 0.7 }).cut() }).lay("left", 90), t = b.bounds().size[1]
    list.push(b.at([0.006 * (r() - 0.5), y, 0.006 * (r() - 0.5)], { spin: 14 * (r() - 0.5) }))
    y += t
  }
  return group(name, list)
}
void slats
