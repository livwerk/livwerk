import { box, cyl, go, group, lathe, look, plate, rod, solid, torus } from "livwerk"

const white = { color: "#dcd8cc", rough: 0.75 }, red = { color: "#9c2f22", rough: 0.55 }, iron = { color: "#23282b", metal: 0.7, rough: 0.5 }, stone = { color: "#77726a", rough: 0.95 }

export function lighthouse(tall) {
  const top = tall - 3.6, wide = (y) => 2.9 - y * 0.062, band = (from, to) => lathe("band", { profile: [[wide(from) + 0.03, from], [wide(to) + 0.03, to]], segs: 48, mat: red }).at([0, from, 0])
  return group("lighthouse", [
    cyl("plinth", { radius: 3.9, height: 1.3, mat: stone }).at([0, -0.6, 0]),
    lathe("tower", { profile: [[wide(0), 0], [wide(top * 0.5), top * 0.5], [wide(top), top]], segs: 48, mat: white }).at([0, 0, 0]),
    band(top * 0.22, top * 0.42), band(top * 0.64, top * 0.84),
    cyl("gallery", { radius: wide(top) + 0.85, height: 0.2, mat: iron }).at([0, top, 0]),
    ...Array.from({ length: 18 }, (_, i) => { const a = i * 20 * Math.PI / 180, r = wide(top) + 0.75; return rod("post", { radius: 0.03, height: 1, mat: iron }).at([r * Math.sin(a), top + 0.2, r * Math.cos(a)]) }),
    ...[0.55, 1.05].map((y) => torus("rail", { radius: wide(top) + 0.75, tube: 0.03, mat: iron }).center([0, top + 0.2 + y, 0])),
    cyl("lantern", { radius: 1.25, height: 2.1, mat: { color: "#ffe9b8", rough: 0.05, alpha: 0.25 } }).at([0, top + 0.2, 0]),
    ...Array.from({ length: 8 }, (_, i) => { const a = i * Math.PI / 4; return rod("bar", { radius: 0.04, height: 2.1, mat: iron }).at([1.27 * Math.sin(a), top + 0.2, 1.27 * Math.cos(a)]) }),
    cyl("lamp", { radius: 0.45, height: 1.2, mat: { color: "#fff2cf", glow: { color: "#ffe2a8", power: 30 } } }).at([0, top + 0.6, 0]),
    lathe("cap", { profile: [[1.65, 0], [1.15, 0.7], [0.16, 1.25], [0, 1.3]], segs: 48, mat: red }).at([0, top + 2.3, 0]),
    rod("vane", { radius: 0.03, height: 1.2, mat: iron }).at([0, top + 3.5, 0]),
    box("door", { size: [1, 2.1, 0.3], round: 0, mat: { color: "#2e4a45", rough: 0.5 } }).at([0, 0.65, wide(0) - 0.05]),
    ...[0.32, 0.52, 0.72].map((k, i) => box("window", { size: [0.5, 0.9, 0.3], round: 0, mat: { color: "#ffd58a", glow: { color: "#ffc978", power: 5 } } }).at([wide(top * k) * Math.sin(i * 1.1 + 0.5) * 0.98, top * k, wide(top * k) * Math.cos(i * 1.1 + 0.5) * 0.98], { spin: (i * 1.1 + 0.5) * 180 / Math.PI })),
  ], { float: true, through: true })
}

export function beam(far = 70) {
  const rows = 12, segs = 28
  const shells = [[1, 1, 0.015], [0.8, 0.9, 0.02], [0.62, 0.8, 0.03], [0.46, 0.7, 0.04], [0.32, 0.6, 0.06], [0.2, 0.5, 0.09], [0.1, 0.4, 0.14]].map(([long, thick, alpha]) => {
    const pos = [], uv = [], tris = []
    for (const way of [1, -1]) for (let j = 0; j <= rows; j++) for (let i = 0; i <= segs; i++) {
      const t = j / rows, a = i / segs * 2 * Math.PI, r = 0.3 + 4.2 * t * long * thick, n = pos.length
      pos.push([way * (1 + far * t * long), r * Math.sin(a), r * Math.cos(a)])
      uv.push([i / segs, t])
      if (i < segs && j < rows) tris.push(n, n + segs + 1, n + segs + 2, n, n + segs + 2, n + 1)
    }
    return solid(long < 0.15 ? "beam core" : "beam", { pos, uv, tris, crease: 180 }, { mat: look({ name: "light beam", color: "#fff0c8", rough: 1, alpha, glow: { color: "#ffe7b0", power: 0.12 }, two_sided: true }) }).pin([0, 0, 0], { by: "origin" })
  })
  return go(group("beams", shells, { float: true, through: true }), { spin: 360, every: 14, about: "center" })
}

export function keepers() {
  const roof = { color: "#3f4347", rough: 0.7 }
  return group("keepers house", [
    box("walls", { size: [9, 3, 5.4], round: 0, mat: white }).at([0, 0, 0]),
    plate("gables", { outline: [[-2.7, 0], [2.7, 0], [0, 1.95]], depth: 8.9, round: 0, mat: white }).pin([0, 3, 0], { by: "origin", spin: 90 }),
    plate("roof", { outline: [[-3.15, -0.32], [0, 1.97], [3.15, -0.32], [3.15, -0.16], [0, 2.17], [-3.15, -0.16]], depth: 9.8, round: 0, mat: roof }).pin([0, 3, 0], { by: "origin", spin: 90 }),
    box("chimney", { size: [0.8, 2.4, 0.8], round: 0, mat: stone }).at([3, 3.4, 0]),
    box("door", { size: [0.95, 2.05, 0.12], round: 0, mat: { color: "#7e2b20", rough: 0.5 } }).at([0, 0.05, 2.7]),
    ...[-3, -1.6, 1.6, 3].map((x) => box("window", { size: [0.85, 1.1, 0.1], round: 0, mat: { color: "#ffcf86", glow: { color: "#ffc978", power: 4 } } }).at([x, 1.05, 2.7])),
  ], { float: true, through: true })
}
