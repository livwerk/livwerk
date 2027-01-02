import { box, cosd, cyl, furniture, group, lathe, limb, livwerk, look, rand, sind, solid, tube } from "livwerk"
import Fern from "@livwerk/garden/fern"
import { flat } from "@livwerk/garden/flat"
import Monstera from "@livwerk/garden/monstera"
import Palm from "@livwerk/garden/palm"
import PaperLantern from "@livwerk/garden/paper-lantern"
import Rock from "@livwerk/garden/rock"
import Jar from "@livwerk/workshop/jar"
import Lantern from "@livwerk/workshop/lantern"
import Shelf from "@livwerk/workshop/shelf"
import Workbench from "@livwerk/workshop/workbench"
import { bars, EAVES, HALF, LONG, RIDGE } from "./frame.js"

const slab = look({ name: "wet slabs", color: "#7d786d", rough: 0.5, size: 1024, on: [{ grid: [520, 380], shift: 0.5, gap: 16, color: "#4f5440", bump: 6, rough: 0.9 }, { noise: [240, 320], color: "#5f6152", mix: 0.5, rough: 0.3 }, { noise: [20, 26], color: "#8f897b", mix: 0.3, bump: 0.6 }] })
const soil = look({ name: "soil", color: "#3a2b20", rough: 1, size: 1024, on: [{ noise: [60, 70], color: "#241a13", mix: 0.6, bump: 9 }, { noise: [14, 16], color: "#58442f", mix: 0.35, bump: 3 }] })
const curb = look({ name: "mossy curb", color: "#8a8375", rough: 0.9, on: [{ noise: [160, 200], color: "#5d6b3c", mix: 0.55, bump: 2 }] })
const clay = look({ name: "terracotta", color: "#b0623f", rough: 0.9, on: [{ noise: [70, 90], color: "#d2b9a0", mix: 0.35 }] })
const bronze = look({ name: "bronze", color: "#6b5a35", metal: 0.9, rough: 0.45, on: { noise: 60, color: "#3f6b5c", mix: 0.55, metal: 0, rough: 0.8 } }), zinc = look({ name: "zinc", color: "#8d9698", metal: 0.85, rough: 0.5, on: { noise: [40, 60], color: "#6b7476", mix: 0.4 } })
const POND = [0, -0.7], RIM = [1.45, 2.05]
const ring = (rx, rz, n = 56) => Array.from({ length: n }, (_, i) => [POND[0] + rx * sind(i * 360 / n), POND[1] + rz * cosd(i * 360 / n)])
const walk = (z) => { const t = (z - POND[1]) / (RIM[1] + 1.15); return Math.max(0.85, Math.abs(t) < 1 ? (RIM[0] + 0.95) * Math.sqrt(1 - t * t) : 0) }
const inner = Array.from({ length: 33 }, (_, i) => 5.5 - i * 0.28).map((z) => [walk(z), z])

export const floor = () => [
  box("floor", { size: [2 * HALF - 0.24, 0.08, 2 * LONG - 0.24], round: 0, mat: slab }).at([0, -0.06, 0]),
  ...[-1, 1].flatMap((s) => {
    const line = [...inner.map(([x, z]) => [s * (x + 0.06), z]), [s * (HALF - 0.14), inner.at(-1)[1]], [s * (HALF - 0.14), inner[0][1]]]
    return [flat("bed", line, 0.2, { depth: 0.2, round: 0.03, mat: soil }), tube("curb", { path: [[s * (HALF - 0.15), 0.1, inner[0][1]], ...inner.map(([x, z]) => [s * x, 0.1, z]), [s * (HALF - 0.15), 0.1, inner.at(-1)[1]]], radius: 0.085, mat: curb })]
  }),
]

export const pond = () => {
  const water = look({ name: "water", color: "#1d3a33", rough: 0.03, alpha: 0.82 }), pad = look({ name: "pad", color: "#4d7a3a", rough: 0.5, two_sided: true })
  const disc = (r, turn) => Array.from({ length: 15 }, (_, i) => [r * sind(turn + 12 + i * 24), r * cosd(turn + 12 + i * 24)])
  const pads = Array.from({ length: 11 }, (_, i) => { const a = 360 * rand(i * 3 + 5), k = 0.35 + 0.5 * rand(i * 7 + 1), x = POND[0] + RIM[0] * k * sind(a), z = POND[1] + RIM[1] * k * cosd(a); return flat("lily pad", [[x, z], ...disc(0.1 + 0.11 * rand(i + 9), 360 * rand(i * 5)).map(([u, v]) => [x + u, z + v])], 0.292, { key: i + 1, depth: 0.004, round: 0.001, mat: pad }) })
  const bloom = (x, z, n) => group("lotus", Array.from({ length: 3 }, (_, r) => Array.from({ length: 8 }, (_, i) => {
    const a = i * 45 + r * 22, up = 25 + r * 25, far = 0.075 - r * 0.012, at = (t, w) => [x + sind(a) * far * t * cosd(up) + cosd(a) * w, 0.3 + far * t * sind(up) + 0.01 * r, z + cosd(a) * far * t * cosd(up) - sind(a) * w]
    return solid("petal", { key: n * 100 + r * 10 + i + 1, pos: [at(0, 0), at(0.55, -0.014), at(0.55, 0.014), at(1, 0)], tris: [[0, 1, 2], [1, 3, 2]], mat: look({ name: "lotus", color: r ? "#f2c9d6" : "#e79ab4", rough: 0.6, two_sided: true, soft: 0.5 }), float: true })
  })).flat(), { float: true })
  return [
    flat("basin floor", ring(RIM[0] - 0.06, RIM[1] - 0.06), 0.03, { depth: 0.05, round: 0, mat: look({ name: "basin", color: "#33413a", rough: 0.9 }) }),
    flat("basin rim", ring(...RIM), 0.36, { depth: 0.36, round: 0.025, holes: [ring(RIM[0] - 0.24, RIM[1] - 0.24)], mat: curb }),
    flat("water", ring(RIM[0] - 0.235, RIM[1] - 0.235), 0.286, { depth: 0.01, round: 0, mat: water }), ...pads, bloom(-0.55, -1.6, 1), bloom(0.62, -0.1, 2),
    lathe("fountain", { profile: [[0.16, 0], [0.13, 0.07], [0.045, 0.14], [0.04, 0.42], [0.06, 0.46], [0.2, 0.53], [0.25, 0.6], [0.235, 0.605], [0.16, 0.56], [0.02, 0.55], [0.018, 0.68], [0, 0.69]], segs: 48, mat: bronze }).pin([POND[0], 0.24, POND[1]], { by: "origin" }),
  ]
}

const pot = (r, h) => lathe("pot", { profile: [[0, 0], [r * 0.68, 0], [r * 0.94, h * 0.84], [r * 1.06, h * 0.84], [r * 1.06, h], [r * 0.92, h], [r * 0.9, h * 0.88], [0, h * 0.88]], segs: 36, mat: clay })
const vine = (k, stem) => {
  const id = "vine " + k, crown = stem.slice(1).flatMap((p, i) => [0.25, 0.75].map((t) => ({ at: p.map((v, d) => v + (stem[i][d] - v) * t), size: [0.34, 0.26, 0.34], hollow: 0 })))
  livwerk.mesh.tree({ id, height: 5, seed: 30 + k, wind: true, stems: [{ path: stem }], crown, points: 1300, kill: 0.07, reach: 0.5, step: 0.07, base: 0.028, tip: 0.004, bark: look({ color: "#5b4a38", rough: 0.95 }).mat, leaf: { many: 4200, size: 0.05, under: 0.03, deep: 0.4, colors: [[0.05, 0.13, 0.03], [0.16, 0.26, 0.06]] } })
  return solid(id)
}
const on = (x, z, y = 0.2) => [x, y, z]

export const plants = () => [
  Palm({ height: 3.1, reach: 1.75, fronds: 19, lean: 0.1, seed: 3 }).at(on(-3.05, -2.5)), Palm({ height: 1.9, reach: 1.35, fronds: 15, lean: -0.2, seed: 8 }).at(on(3.1, -3)), Palm({ height: 1.2, reach: 1.1, fronds: 13, lean: 0.25, seed: 5 }).at(on(3.25, 1.9)),
  ...[[-3.1, 0.3, 1.7, 15, 2], [3.15, -0.6, 1.9, 17, 4], [-3.2, 3.4, 1.35, 12, 6], [3.3, 4.2, 1.15, 10, 9], [-2.7, -4.6, 1.2, 11, 12]].map(([x, z, size, leaves, seed]) => Monstera({ size, leaves, seed }).at(on(x, z), { spin: seed * 50 })),
  ...[[-2.6, -1.4, 1], [-2.95, 1.7, 1.15], [-2.15, 2.4, 0.75], [-1.5, 3.6, 0.8], [-3.3, 4.9, 1], [2.75, 0.7, 1.1], [2.35, 2.5, 0.8], [1.55, 3.7, 0.75], [2.9, 3.2, 0.95], [2.8, -1.9, 0.9], [-2.4, -3.5, 0.85], [1.9, -3.4, 0.8]].map(([x, z, size], i) => Fern({ size, fronds: 20, seed: i + 1, color: i % 3 ? "#4f8a3a" : "#6a9a45" }).at(on(x, z))),
  ...[[-2.2, 0.9, 0.34], [2.3, -2.5, 0.4], [-1.95, -2.6, 0.3], [1.95, 1.7, 0.28]].map(([x, z, size], i) => Rock({ size, tall: 0.55, seed: i + 5, moss: 0.7 }).at(on(x, z, 0.15), { float: true })),
  vine(1, [[-3.75, 0.1, -3.9], [-3.82, 1.4, -3.95], [-3.78, 2.8, -3.8], [-3.05, 3.45, -3.5], [-2, 4.25, -3.1], [-0.9, 5.05, -2.5]]), vine(2, [[3.75, 0.1, 2.6], [3.82, 1.5, 2.65], [3.75, 2.85, 2.8], [2.9, 3.55, 3.2], [1.9, 4.3, 3.5]]), vine(3, [[3.8, 0.1, -5.4], [3.82, 1.6, -5.35], [3.72, 2.9, -5], [3, 3.5, -4.4]]),
]

const hanging = (x, z, drop, seed) => {
  const y = RIDGE - (RIDGE - EAVES) * Math.abs(x) / HALF - drop
  return group("hanging fern", [
    lathe("basket", { profile: [[0, 0], [0.11, 0.02], [0.17, 0.1], [0.185, 0.17], [0.17, 0.17], [0, 0.14]], segs: 30, mat: look({ name: "coir", color: "#6b4a2e", rough: 1, on: { noise: 20, bump: 4, mix: 0.4, color: "#4a3220" } }) }).pin([x, y, z], { by: "origin" }),
    Fern({ size: 0.85, fronds: 24, seed }).pin([x, y + 0.15, z], { by: "origin" }),
    bars("chains", [0, 120, 240].map((a) => [[x + 0.17 * sind(a), y + 0.17, z + 0.17 * cosd(a)], [x, y + drop, z], [cosd(a), 0, -sind(a)]]), 0.006, 0.006, zinc),
  ], { float: true })
}

export const corner = (lit) => {
  const top = 0.9, bx = 1.9, bz = -5.75, page = look({ name: "paper", color: "#efe6cf", rough: 0.95 }), leather = look({ name: "leather", color: "#6a3d28", rough: 0.7 }), ink = look({ name: "ink", color: "#3b4a5c", rough: 0.9 })
  const table = [0.1, -5.1], wood = look({ name: "painted wood", color: "#c9cdb9", rough: 0.75, on: { noise: [200, 30], color: "#9a8d72", mix: 0.35 } })
  const book = (y) => [
    box("cover", { size: [0.34, 0.012, 0.23], round: 0.003, mat: leather }).at([table[0] - 0.1, y, table[1]], { spin: 14 }),
    ...[-1, 1].map((s) => box("pages", { size: [0.158, 0.014, 0.215], round: 0.004, mat: page }).at([table[0] - 0.1 + s * 0.081 * cosd(14), y + 0.012, table[1] - s * 0.081 * sind(14)], { spin: 14 })),
    ...Array.from({ length: 7 }, (_, i) => box("line", { key: i + 1, size: [0.07 + 0.04 * rand(i), 0.0006, 0.0025], round: 0, mat: ink }).at([table[0] - 0.19, y + 0.0262, table[1] - 0.05 + i * 0.021], { spin: 14, float: true })),
  ]
  const can = group("watering can", [
    lathe("can", { profile: [[0, 0], [0.12, 0], [0.125, 0.02], [0.105, 0.22], [0.11, 0.235], [0.1, 0.235], [0.095, 0.03], [0, 0.03]], segs: 40, mat: zinc }).at([0, 0, 0]),
    limb("spout", { path: [[0.1, 0.05, 0], [0.2, 0.12, 0], [0.33, 0.29, 0]], radius: [0.022, 0.016, 0.012], mat: zinc }), cyl("rose", { radius: 0.035, top: 0.014, height: 0.04, mat: bronze }).center([0.345, 0.31, 0], { lean: { left: 130 } }),
    tube("handle", { path: [[-0.1, 0.06, 0], [-0.19, 0.14, 0], [-0.17, 0.27, 0], [0, 0.33, 0], [0.07, 0.24, 0]], radius: 0.009, mat: zinc }),
  ])
  const shelfPots = [[-3.4, -5.6], [-3.05, -5.75], [-2.7, -5.55], [-3.3, -5.15]].map(([x, z], i) => group("potted fern", [pot(0.13 + 0.03 * (i % 2), 0.22), Fern({ size: 0.45 + 0.1 * (i % 3), fronds: 14, detail: 0.6, seed: i + 30 }).at([0, 0.19, 0])]).at([x, 0, z], { spin: 70 * i }))
  return [
    Workbench({ width: 1.7, depth: 0.62 }).at([bx, 0, bz]), ...[[-0.6, 0.1], [-0.38, -0.12], [-0.12, 0.08]].map(([x, z], i) => pot(0.075 + 0.012 * i, 0.13 + 0.02 * i).at([bx + x, top, bz + z])),
    pot(0.09, 0.16).at([bx + 0.3, top, bz - 0.1]), Fern({ size: 0.4, fronds: 12, detail: 0.6, seed: 44 }).at([bx + 0.3, top + 0.14, bz - 0.1]), ...[0.52, 0.66].map((x, i) => Jar({ radius: 0.05, height: 0.14 + 0.03 * i, fill: 0.6 - 0.25 * i, goods: i ? "pins" : "balls" }).at([bx + x, top, bz + 0.05 - 0.14 * i])),
    cyl("table top", { radius: 0.42, height: 0.03, round: 0.008, mat: wood }).at([table[0], 0.69, table[1]]), cyl("table stem", { radius: 0.03, height: 0.66, mat: wood }).at([table[0], 0.03, table[1]]), cyl("table foot", { radius: 0.24, top: 0.05, height: 0.05, mat: wood }).at([table[0], 0, table[1]]),
    ...book(0.72), lathe("cup", { profile: [[0, 0], [0.026, 0], [0.03, 0.006], [0.043, 0.05], [0.04, 0.05], [0.027, 0.01], [0, 0.01]], segs: 36, mat: look({ name: "porcelain", color: "#eef0ea", rough: 0.15, coat: 0.6 }) }).at([table[0] + 0.22, 0.728, table[1] + 0.1]), cyl("saucer", { radius: 0.065, height: 0.008, round: 0.003, mat: look({ name: "porcelain", color: "#eef0ea", rough: 0.15, coat: 0.6 }) }).at([table[0] + 0.22, 0.72, table[1] + 0.1]), cyl("tea", { radius: 0.037, height: 0.002, mat: look({ name: "tea", color: "#6b3212", rough: 0.05 }) }).at([table[0] + 0.22, 0.765, table[1] + 0.1], { float: true }),
    furniture.stool({ height: 0.46 }).at([table[0] - 0.15, 0, table[1] + 0.72]), furniture.stool({ height: 0.46, radius: 0.19 }).at([table[0] + 0.75, 0, table[1] - 0.15]),
    can.at([-0.55, 0.02, 3.3], { spin: 215 }), ...shelfPots, ...[[1.15, 5.6, 0.2], [-1.2, 5.75, 0.24]].map(([x, z, r], i) => group("door pot", [pot(r, r * 1.5), Monstera({ size: 0.75, leaves: 8, detail: 0.6, seed: 21 + i }).at([0, r * 1.3, 0])]).at([x + (i ? -0.35 : 0.35), 0, z])),
    hanging(-1.9, 2.6, 1.25, 51), hanging(1.9, -2.2, 1.35, 52), hanging(-1.7, -3.2, 1.1, 53), hanging(2.1, 4.9, 1.2, 54),
    ...[[0.7, 3.6, 1.3, 0.2], [-0.75, 1.9, 1.8, 0.16], [0.9, -1.2, 1.5, 0.18], [-0.95, -2.6, 1.9, 0.15], [0.55, -4.9, 2, 0.2]].map(([x, z, drop, radius]) => PaperLantern({ drop, radius, height: radius * 1.9, power: lit }).pin([x, RIDGE - (RIDGE - EAVES) * Math.abs(x) / HALF - 0.06, z], { by: "origin", float: true })),
    ...[[-2.4, 1.3], [2.4, 1.3], [-2.4, -3.9], [2.4, -3.9]].map(([x, z]) => Lantern({ power: lit * 3, size: 0.2, reach: 0.2 }).pin([x, 3.35, z], { by: "origin", spin: x < 0 ? 90 : -90, float: true })),
  ]
}
