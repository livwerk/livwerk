import { ball, cyl, group, look, mm, rod, solid, torus } from "livwerk"
import { brass } from "./skins.js"

export const part = {
  name: "Curtain",
  provide: "furnishing.curtain",
  note: "Linen on brass rings, drawn aside by any share. The wall is at z = 0, the floor end at the origin",
  error: 0.3,
  params: {
    width: { value: 1.5, min: 0.6, max: 4, unit: "m", note: "Length of the rail" },
    height: { value: 1.5, min: 0.4, max: 3.2, unit: "m" },
    closed: { value: 0.32, min: 0.15, max: 1, note: "1 covers the window" },
    folds: { value: 7, min: 3, max: 20, step: 1, note: "Folds in each half" },
    color: { value: "#a9553f", role: "fabric" },
  },
  physics: { density: 400 },
}

export default ({ width, height, closed, folds, color }) => {
  const z = mm(85), linen = look({ color, rough: 0.95, soft: 0.35, two_sided: true, size: 512, on: [{ noise: [3, 60], color: "#d9a58c", mix: 0.16 }, { noise: [60, 3], color: "#6f3021", mix: 0.14 }] })
  const half = (side) => {
    const cols = folds * 10, rows = 16, wide = (width / 2) * closed, deep = Math.min(mm(48), (width / 2 / folds) * 0.34 / closed ** 0.4), pos = [], tris = []
    for (const back of [0, 1]) for (let j = 0; j <= rows; j++) for (let i = 0; i <= cols; i++) {
      const u = i / cols, v = j / rows, turn = u * folds * 2 * Math.PI, loose = 0.55 + 0.45 * v, sway = 0.25 * Math.sin(v * 2.3 + u * 7 + side) * v
      const x = side * (width / 2 - wide * u) + side * mm(10) * v * Math.sin(u * 9), y = height * (1 - v) - mm(6) * Math.cos(turn) * (1 - v), d = deep * loose * Math.sin(turn + sway)
      pos.push([x, y, z + d - back * mm(1.6)])
    }
    const n = (cols + 1) * (rows + 1)
    for (const back of [0, 1]) for (let j = 0; j < rows; j++) for (let i = 0; i < cols; i++) {
      const a = back * n + j * (cols + 1) + i, quad = [[a, a + cols + 1, a + cols + 2], [a, a + cols + 2, a + 1]]
      tris.push(...(back === 0 === side < 0 ? quad : quad.map((t) => [t[0], t[2], t[1]])))
    }
    const edge = [...Array.from({ length: rows }, (_, j) => [j * (cols + 1), (j + 1) * (cols + 1)]), ...Array.from({ length: rows }, (_, j) => [(j + 2) * (cols + 1) - 1, (j + 1) * (cols + 1) - 1]), ...Array.from({ length: cols }, (_, i) => [i + 1, i]), ...Array.from({ length: cols }, (_, i) => [rows * (cols + 1) + i, rows * (cols + 1) + i + 1])]
    for (const [a, b] of edge) { const q = [[a, b, b + n], [a, b + n, a + n]]; tris.push(...(side < 0 ? q.map((t) => [t[0], t[2], t[1]]) : q)) }
    const rings = Array.from({ length: folds }, (_, i) => torus("ring", { radius: mm(14), tube: mm(2), segs: 20, mat: brass }).lay("left").center([side * (width / 2 - wide * ((i + 0.5) / folds)), height + mm(12), z]))
    return group(side > 0 ? "left half" : "right half", [solid("linen", { pos, tris, mat: linen }), ...rings])
  }
  const long = width + 0.16, y = height + mm(20)
  return group("curtain", [
    rod("rail", { radius: mm(8), height: long, mat: brass }).lay("left").center([0, y, z]), ...[1, -1].map((s) => ball("finial", { radius: mm(17), mat: brass }).center([(s * long) / 2, y, z])),
    ...[1, -1].flatMap((s) => [rod("bracket", { radius: mm(6), height: z, mat: brass }).lay("front").center([s * (width / 2 + mm(45)), y, z / 2]), cyl("foot", { radius: mm(20), height: mm(6), round: mm(2), mat: brass }).lay("front").center([s * (width / 2 + mm(45)), y, mm(3)])]),
    half(1), half(-1),
  ])
}
