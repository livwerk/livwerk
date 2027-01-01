import { livwerk, rand } from "livwerk"

const { sin, cos, PI, min, max, sqrt } = Math
const add = (a, b, k = 1) => [a[0] + b[0] * k, a[1] + b[1] * k, a[2] + b[2] * k]
const mix = (a, b, t) => a.map((x, i) => x + (b[i] - x) * t)
const dice = (seed) => { let n = seed * 977; return () => rand(n++) }

const sheet = () => {
  const m = { pos: [], uv: [], color: [], tris: [] }
  m.put = (p, c) => { m.pos.push(p); m.uv.push([0, 0]); m.color.push([...c.map((x) => Math.round(255 * min(1, max(0, 1.3 * x)))), 255]); return m.pos.length - 1 }
  return m
}

const blade = (m, at, turn, { long, wide, shape, droop, colors, lift }, r) => {
  const along = [sin(turn), cos(turn), 0], side = [cos(turn), -sin(turn), 0], tint = mix(colors[0], colors[1], r()), n = 14, rows = []
  const roll = 0.5 + 0.5 * r(), tip = mix(tint, colors[2], 0.25 * r())
  for (let i = 0; i <= n; i++) {
    const t = i / n, w = wide * shape(t), z = lift + 0.16 * long * sin(t * PI) - droop * long * t * t, c = add(at, along, long * t)
    const edge = mix(tint, tip, t), vein = mix(edge, colors[3], 0.55)
    rows.push([-1, -0.5, 0, 0.5, 1].map((s) => m.put(add([c[0], c[1], c[2] + z - 0.35 * w * s * s], side, s * w * (s < 0 ? 1 : roll)), s === 0 ? vein : edge.map((x) => x * (1 - 0.12 * (i % 2)) * (abs1(s) ? 0.94 : 1)))))
  }
  for (let i = 0; i < n; i++) for (let k = 0; k < 4; k++) m.tris.push(rows[i][k], rows[i][k + 1], rows[i + 1][k + 1], rows[i][k], rows[i + 1][k + 1], rows[i + 1][k])
}
const abs1 = (s) => s === 1 || s === -1

const stick = (m, points, r0, r1, color) => {
  const rows = points.map((p, i) => { const r = r0 + (r1 - r0) * (i / (points.length - 1)); return [-1, 1].map((s) => m.put([p[0] + s * r, p[1], p[2]], color)) })
  for (let i = 0; i + 1 < rows.length; i++) m.tris.push(rows[i][0], rows[i][1], rows[i + 1][1], rows[i][0], rows[i + 1][1], rows[i + 1][0])
}

const LEAFY = {
  birch: { high: 0.42, many: 30, long: 0.05, wide: 0.022, droop: 0.25, spread: 66, shape: (t) => min(1, sqrt(t * 9)) * (1 - t) ** 0.72 * 1.25, colors: [[0.16, 0.26, 0.05], [0.25, 0.36, 0.075], [0.42, 0.4, 0.08], [0.34, 0.44, 0.14]], wood: [0.16, 0.09, 0.06] },
  oak: { high: 0.4, many: 24, long: 0.088, wide: 0.027, droop: 0.2, spread: 82, shape: (t) => sin(PI * t ** 1.35) ** 0.75 * (1 - 0.34 * (0.5 - 0.5 * cos(2 * PI * (4 * t + 0.3)))), colors: [[0.1, 0.2, 0.042], [0.16, 0.285, 0.06], [0.25, 0.3, 0.06], [0.24, 0.36, 0.1]], wood: [0.15, 0.1, 0.065] },
}

const leafy = (kind, seed) => {
  const o = LEAFY[kind], m = sheet(), r = dice(seed), lean = 0.12 * (r() - 0.5), stem = (t) => [lean * o.high * sin(t * 2.2), o.high * 0.8 * t, 0]
  stick(m, Array.from({ length: 9 }, (_, i) => stem(i / 8)), 0.0028, 0.0012, o.wood)
  for (let i = 0; i < o.many; i++) {
    const t = 0.12 + (0.88 * (i + 0.5)) / o.many, side = i % 2 ? 1 : -1, turn = ((side * o.spread * (1 - 0.72 * t) + 26 * (r() - 0.5)) * PI) / 180, reach = 0.012 + (0.02 + 0.1 * r()) * (1 - t)
    const from = stem(t), at = add(from, [sin(turn), cos(turn), 0], reach)
    stick(m, [from, at], 0.0009, 0.0009, o.wood)
    blade(m, at, turn + 0.5 * (r() - 0.5), { ...o, long: o.long * (0.78 + 0.4 * r()), lift: 0.006 * i * (r() - 0.3) }, r)
  }
  return m
}

const needles = (seed) => {
  const m = sheet(), r = dice(seed), wood = [0.24, 0.13, 0.07]
  const shoots = [[0, 0, 0, 0.34], [0, 0.07, 0.72, 0.2], [0, 0.1, -0.7, 0.21], [0.003, 0.18, 0.5, 0.14], [0, 0.2, -0.52, 0.13]]
  for (const [x, y, turn, long] of shoots) {
    const at = (t) => [x + sin(turn) * long * t + 0.02 * sin(t * 3 + seed) * long, y + cos(turn) * long * t, 0]
    stick(m, Array.from({ length: 6 }, (_, i) => at(i / 5)), 0.0032, 0.0015, wood)
    const n = Math.round(long * 620)
    for (let i = 0; i < n; i++) {
      const t = 0.1 + 0.92 * (i / n), side = i % 2 ? 1 : -1, a = turn + side * (0.35 + 0.95 * r() * (1.1 - 0.6 * t)), len = 0.046 * (0.75 + 0.45 * r()), from = at(min(1, t)), w = 0.0011, z = 0.01 * (r() - 0.4)
      const tone = mix([0.085, 0.17, 0.06], [0.17, 0.275, 0.1], r()), end = add(add(from, [sin(a), cos(a), 0], len), [0, 0.006, z]), across = [cos(a) * w, -sin(a) * w, 0]
      m.tris.push(m.put(add(from, across), tone.map((c) => c * 0.72)), m.put(add(from, across, -1), tone.map((c) => c * 0.72)), m.put(end, tone))
    }
  }
  return m
}

const CARD = { birch: { size: [256, 384], trans: 0.95, glow: "#b6d85a" }, oak: { size: [256, 384], trans: 0.85, glow: "#a8cc4c" }, pine: { size: [256, 384], trans: 0.3, glow: "#9cc46a" } }
const made = new Map()

export function sprigs(kind) {
  const mat = "sprig-" + kind, have = made.get(kind)
  if (have && livwerk.stage.list({}).materials?.includes(mat)) return have
  const ids = [1, 2, 3, 4].map((k) => {
    const id = mat + "-model" + k, m = kind === "pine" ? needles(k * 7) : leafy(kind, k * 7)
    livwerk.mesh.raw({ id, pos: m.pos, tris: m.tris, uv: m.uv, color: m.color, mat: mat + "-base", crease: 180 })
    return id
  })
  livwerk.mat.set({ name: mat + "-base", color: "#ffffff", two_sided: true, set: { "surf.rough": 0.6 } })
  const { size, trans, glow } = CARD[kind]
  const card = livwerk.bake.card({ into: mat, size, cols: 4, maps: 512, margin: 3, cut: 0.38, cells: ids.map((id) => ({ ids: [id], from: "front" })) })
  livwerk.mesh.delete({ ids })
  livwerk.mat.set({ name: mat, two_sided: true, set: { "surf.rough": 0.58, "surf.trans": trans, "surf.trans_color": glow } })
  const out = { mat, cells: card.cells }
  made.set(kind, out)
  return out
}
