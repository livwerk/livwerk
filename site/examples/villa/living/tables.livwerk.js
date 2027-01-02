import { ball, box, cosd, cyl, group, lathe, look, rod, sind, slab, torus, tube } from "livwerk"
import { grid, join, skin } from "../lib/mesh.livwerk.js"
import { brass, brassTurned, bronze, bronzeTurned, gilt, greenMarble, walnut, whiteMarble } from "../stock.livwerk.js"

const mm = (l) => l.map(([r, h]) => ({ radius: Math.max(0, r) / 1000, height: h / 1000 }))
export const rounded = (w, d, r, n = 14) => [[1, 1, 0], [-1, 1, 90], [-1, -1, 180], [1, -1, 270]].flatMap(([sx, sz, a]) => Array.from({ length: n + 1 }, (_, i) => [sx * (w / 2 - r) + r * cosd(a + (90 * i) / n), sz * (d / 2 - r) + r * sind(a + (90 * i) / n)]))
const upright = bronze.cut({ grain: "h" }).brush(0.2).polish(0.34), across = bronze.cut({ grain: "w" }).brush(0.2).polish(0.34), deep = bronze.cut({ grain: "d" }).brush(0.2).polish(0.34)

export const longTable = () => {
  const W = 1.72, H = 0.449, D = 0.86, X = W / 2 - 0.13, Z = D / 2 - 0.1, top = slab("top", { outline: rounded(W, D, 0.15), depth: 0.028, round: 0.005 }).at([0, H - 0.028, 0]), shelf = slab("shelf", { outline: rounded(W - 0.236, D - 0.166, 0.05), depth: 0.018, round: 0.002 }).at([0, 0.108, 0])
  top.material = whiteMarble.with({ seed: 41, gap: 360 }).cut({ w: W, h: 0.04, d: D, mm: 1 }).polish(0.9)
  shelf.material = walnut.cut({ w: W - 0.236, d: D - 0.166, grain: "w", turn: 80, leaf: 0.2 }).polish(0.3)
  const bar = (name, size, at, mat) => box(name, { size: size, round: 0.0008, mat }).center(at), parts = [top, shelf]
  for (const x of [-1, 1]) for (const z of [-1, 1]) parts.push(cyl("leg", { radius: 0.0115, height: H - 0.028, mat: upright }).at([x * X, 0, z * Z]))
  for (const y of [H - 0.0345, 0.1015]) {
    for (const z of [-1, 1]) parts.push(bar("railLong", [2 * X, 0.013, 0.009], [0, y, z * Z], across))
    for (const x of [-1, 1]) parts.push(bar("railShort", [0.009, 0.013, 2 * Z], [x * X, y, 0], deep))
  }
  return group("longTable", parts)
}

export const drumTable = () => {
  const n = 60, reeds = grid(n * 10, 1, (u, v) => { const f = ((u * n) % 1) * 2 - 1, r = 0.2115 + 0.0095 * Math.sqrt(Math.max(0, 1 - f * f)), a = u * 360; return [r * sind(a), 0.022 + 0.288 * v, r * cosd(a)] }, { uv: (u, v) => [u * 1.38, v * 0.288] })
  const top = lathe("top", { profile: mm([[0, 322], [372, 322], [388, 326], [398, 338], [400, 350], [397, 358], [391, 360.5], [385, 358], [380, 352.6], [374, 351.7], [0, 351.7]]), segs: 120 })
  top.material = walnut.cut({ w: 0.81, d: 0.81 }).polish(0.5)
  const drum = skin("reeds", reeds, undefined, 50)
  drum.material = walnut.with({ log: 760 }).cut({ w: 0.46, h: 0.3, d: 0.46, grain: "h" }).polish(0.36)
  return group("drumTable", [top, drum, lathe("foot", { profile: mm([[0, 0], [210, 0], [212, 1.5], [212, 21], [211.6, 22.2], [0, 22.2]]), mat: brassTurned, segs: 96 }), lathe("collar", { profile: mm([[0, 309.8], [226, 309.8], [228, 311], [228, 320], [226, 322.2], [0, 322.2]]), mat: brassTurned, segs: 96 })])
}

export const sideTable = () => {
  const top = lathe("top", { profile: mm([[0, 684], [256, 684], [262, 686], [265, 692], [265, 698], [262, 704], [256, 706], [0, 706]]), segs: 96 })
  top.material = greenMarble.with({ seed: 43 }).cut({ w: 0.54, h: 0.03, d: 0.54 }).polish(0.92)
  const rim = lathe("rim", { profile: mm([[252, 676.4], [264, 676.4], [267.4, 678], [267.4, 687], [265.2, 688], [252, 688], [252, 676.4]]), mat: brassTurned, segs: 96 })
  return group("sideTable", [group("disc", [top, rim]).at([0, 0.6764, 0.02]), tube("stem", { path: [[0, 0.01, -0.2], [0, 0.3, -0.2], [0, 0.6, -0.196], [0, 0.65, -0.176], [0, 0.6735, -0.13], [0, 0.678, -0.03]], radius: 0.011, mat: brass }), slab("base", { outline: rounded(0.44, 0.44, 0.2199, 30), depth: 0.0125, round: 0.003, mat: gilt.cut({ grain: "w" }).brush(0.26).polish(0.42) }).at([0, 0, 0])])
}
void join

export const arcLamp = () => {
  const Z = 1.002, base = lathe("base", { profile: mm([[0, 0], [180, 0], [185, 4], [185, 44], [180, 50], [0, 50]]), segs: 96 }), line = [[0, 0.045, -0.12], [0, 0.6, -0.12], [0, 1.18, -0.115], [0, 1.52, -0.05], [0, 1.77, 0.14], [0, 1.895, 0.46], [0, 1.908, 0.78], [0, 1.885, 0.94], [0, 1.872, Z]]
  base.material = greenMarble.with({ seed: 47 }).cut({ w: 0.39, h: 0.06, d: 0.39 }).polish(0.9)
  const shade = grid(96, 6, (u, v) => { const a = u * 360, r = 0.247; return [r * sind(a), 1.52 + 0.32 * v, Z + r * cosd(a)] }, { uv: (u, v) => [u * 1.55, v * 0.32] })
  return group("arcLamp", [
    base, tube("arm", { path: line, radius: 0.0095, mat: bronzeTurned }), rod("hanger", { radius: 0.0045, height: 0.28, mat: bronzeTurned }).at([0, 1.6, Z]),
    skin("shade", shade, look({ name: "shadeLinen", color: "#efe3cd", rough: 0.9, two_sided: true, soft: 0.7, soft_color: "#f0d9b0" })),
    ...[0, 120, 240].map((a) => tube("spoke", { path: [[0, 1.838, Z], [0.247 * sind(a), 1.838, Z + 0.247 * cosd(a)]], radius: 0.0016, mat: bronzeTurned })),
    ...[1.522, 1.838].map((y) => torus("hoop", { radius: 0.247, tube: 0.0024, mat: bronzeTurned }).center([0, y, Z])),
    ball("bulb", { radius: 0.045, mat: look({ name: "bulb", color: "#fff2df", glow: { color: "#ffcf9a", power: 5 } }) }).center([0, 1.66, Z]),
  ])
}

export const lowLamp = () => {
  const shade = grid(72, 4, (u, v) => { const r = 0.142 - 0.034 * v; return [r * sind(u * 360), 1 + 0.196 * v, r * cosd(u * 360)] }, { uv: (u, v) => [u * 0.9, v * 0.2] })
  return group("lowLamp", [
    lathe("foot", { profile: mm([[0, 0], [103, 0], [106, 2], [106, 18], [100, 22], [0, 22]]), mat: look({ name: "footStone", color: "#2a2826", rough: 0.25 }) }),
    cyl("stem", { radius: 0.0062, height: 1.18, mat: brass }).at([0, 0.02, 0]), ball("finial", { radius: 0.009, mat: brass }).center([0, 1.206, 0]),
    skin("shade", shade, look({ name: "shadeCream", color: "#efe3cd", rough: 0.9, two_sided: true, soft: 0.7, soft_color: "#f0d9b0" })),
    ...[0, 120, 240].map((a) => tube("spoke", { path: [[0, 1.19, 0], [0.1085 * sind(a), 1.19, 0.1085 * cosd(a)]], radius: 0.0014, mat: brass })),
    ball("bulb", { radius: 0.03, mat: look({ name: "bulbSmall", color: "#fff2df", glow: { color: "#ffcf9a", power: 5 } }) }).center([0, 1.09, 0]),
  ])
}
