import { cyl, fabric, group, limb, tube } from "livwerk"
import { fbm, join, noise, placed, pose, skin, smooth, softbox } from "../lib/mesh.livwerk.js"
import { span } from "../lib/parts.livwerk.js"
import { brassTurned, paint, walnut } from "../stock.livwerk.js"

export const linen = fabric({ name: "setteeLinen", color: "#a39884", weft: "#b4aa97", thread: 2.1, slub: 0.35 })
export const pipe = fabric({ name: "setteePipe", color: "#857a67", thread: 1.4 })

const swell = (x, n) => Math.max(0, 1 - Math.abs(x) ** n) ** 0.625

export const upholstered = (size, { r = 0.06, crown = 0.02, dent = 0, seams = [], seed, cuts = [28, 6, 28], gather = 0.0034, slack = 0.008, tuck = 0 }) => {
  const h = size.map((s) => s / 2), { sin, abs, exp, sign, max } = Math
  const bend = (p) => {
    const q = p.map((x, i) => x / h[i]), e = q.map((x, i) => (1 - abs(x)) * h[i]), out = [...p], [px, py, pz] = q.map((x) => swell(x, 3.4))
    out[1] += sign(q[1]) * crown * px * pz * smooth(0.2, 1, abs(q[1]))
    out[0] += q[0] * crown * 0.55 * py * pz
    out[2] += q[2] * crown * 0.7 * py * px
    if (tuck && q[1] > 0) out[1] -= tuck * exp(-(((q[2] - 0.2) / 0.5) ** 2)) * smooth(0.95, 0.5, abs(q[0])) * max(0, sin(p[2] * 46 + 3.2 * noise(p[0] * 3.1, seed, 2) + 5 * abs(q[0]))) ** 3
    if (dent && q[1] > 0) out[1] -= dent * exp(-(((q[0] - 0.08 * sin(seed)) / 0.5) ** 2 + ((q[2] + 0.12) / 0.55) ** 2)) * smooth(0, 1, q[1])
    const side = max(abs(q[0]), abs(q[2])), onX = abs(q[0]) > abs(q[2]), walk = onX ? p[2] : p[0]
    for (const y of seams) {
      const push = gather * sin(walk * 74 + 5 * noise(walk * 9, seed, y * 7)) * (0.35 + 0.65 * noise(walk * 5, y * 3, seed)) * exp(-abs(p[1] - y) / 0.034) * smooth(0.8, 0.97, side)
      onX ? (out[0] += sign(q[0]) * push) : (out[2] += sign(q[2]) * push)
    }
    const corner = exp(-(e[0] + e[2]) / 0.09) * smooth(0, 0.7, abs(q[1]))
    out[1] += 0.0034 * sin((p[0] - p[2] * sign(q[0] * q[2])) * 60 + seed) * corner * sign(q[1]) + slack * (fbm(p[0] * 5 + seed, p[1] * 5, p[2] * 5, 3) - 0.5)
    return out
  }
  const loops = seams.map((y) => {
    const lift = max(0, abs(y) - h[1] + r), cr = Math.sqrt(max(0, r * r - lift * lift)), a = h[0] - r, b = h[2] - r, line = []
    for (let k = 0; k < 4; k++) {
      const [sx, sz] = [[1, 1], [-1, 1], [-1, -1], [1, -1]][k], along = k % 2 ? 2 * b : 2 * a, n = max(3, Math.round(along / 0.05))
      for (let i = 0; i <= 6; i++) { const t = ((k * 90 + i * 15) * Math.PI) / 180; line.push([sx * a + cr * Math.cos(t), y, sz * b + cr * Math.sin(t)]) }
      for (let i = 1; i < n; i++) line.push(k % 2 ? [sx * (a + cr) , y, sz * b - (sz * along * i) / n] : [sx * a - (sx * along * i) / n, y, sz * (b + cr)])
    }
    return line.map((p) => { const q = bend(p), l = Math.hypot(p[0], p[2]) || 1; return [q[0] + (0.0018 * p[0]) / l, q[1], q[2] + (0.0018 * p[2]) / l] })
  })
  return { mesh: softbox(size, { r, seg: 6, cuts, bend }), loops, bend }
}

export default (name, W, D, seats, seed) => {
  const arm = 0.24, inner = W - 2 * arm, w = inner / seats, bodies = [], cords = []
  const put = (size, o, place) => { const s = upholstered(size, o), f = pose(place); bodies.push(placed(s.mesh, f)); for (const l of s.loops) cords.push(l.map(f)) }
  put([W - 0.03, 0.155, D - 0.05], { r: 0.045, crown: 0.003, seed: seed + 1, seams: [-0.052], cuts: [60, 4, 20], gather: 0.0006, slack: 0.0015 }, { at: [0, 0.265, 0.02] })
  put([W - 0.04, 0.62, 0.21], { r: 0.095, crown: 0.012, seed: seed + 2, cuts: [56, 14, 6], slack: 0.004 }, { at: [0, 0.5, -D / 2 + 0.125], pitch: -5 })
  for (const s of [-1, 1]) put([arm, 0.45, D - 0.01], { r: 0.105, crown: 0.012, seed: seed + 3 + s, seams: [-0.2], cuts: [6, 12, 36], gather: 0.0006, slack: 0.003 }, { at: [s * (W / 2 - arm / 2), 0.405, 0.015], roll: -s * 3 })
  for (let i = 0; i < seats; i++) {
    const x = -inner / 2 + w * (i + 0.5)
    put([w + 0.004, 0.175, D - 0.25], { r: 0.058, crown: 0.022, dent: 0.03 + 0.008 * Math.sin(i * 2 + seed), tuck: 0.007, seed: seed + 7 + i, seams: [0.052, -0.052], cuts: [44, 6, 44] }, { at: [x, 0.417, 0.115], yaw: 0.5 * Math.sin(seed + i * 2) })
    put([w - 0.012, 0.44, 0.19], { r: 0.082, crown: 0.034, seed: seed + 17 + i, cuts: [24, 20, 6] }, { at: [x + 0.004 * Math.sin(i * 3), 0.71, -D / 2 + 0.31], pitch: -14 - 1.5 * Math.sin(i + seed), roll: 0.8 * Math.sin(i * 4 + seed) })
  }
  const base = span("base", [-W / 2 + 0.05, 0.14, -D / 2 + 0.06], [W / 2 - 0.05, 0.19, D / 2 - 0.06], undefined, 0.012)
  base.material = walnut.cut({ grain: "w" }).polish(0.3)
  const legs = [-1, 1].flatMap((x) => [-1, 1].flatMap((z) => { const p = [x * (W / 2 - 0.17), 0, z * (D / 2 - 0.15)]; return [limb("leg", { path: [p, [p[0] - x * 0.012, 0.15, p[2] - z * 0.012]], radius: [0.011, 0.017], mat: paint.steelBlack }), cyl("ferrule", { radius: 0.0145, height: 0.034, mat: brassTurned }).at(p)] }))
  return group(name, [skin("upholstery", join(bodies), linen.cut().polish(0.06)), ...cords.map((l) => tube("piping", { path: l, section: 0.0042, loop: true, mat: pipe.cut() })), base, ...legs])
}

export const pillow = (name, mat, { w = 0.5, h = 0.5, t = 0.17, seed = 1, n = 40 } = {}) => {
  const { sin, abs, max, PI } = Math, k = seed * 2.7
  const flat = (u, v) => { const c = abs(u * v) ** 5 * 0.05; return [u * (1 - 0.07 * (1 - v * v) - c), v * (1 - 0.07 * (1 - u * u) - c)] }
  const rim = [], sides = [1, -1].map((s) => softside(s))
  function softside(s) {
    const m = { pos: [], uv: [], color: null, tris: [] }
    for (let j = 0; j <= n; j++) for (let i = 0; i <= n; i++) {
      const u = sin((i / n - 0.5) * PI), v = sin((j / n - 0.5) * PI), e = max(0, (1 - abs(u) ** 3) * (1 - abs(v) ** 3)) ** 0.46, [x, y] = flat(u, v), edge = max(abs(u), abs(v))
      const crease = (0.5 + 0.5 * sin((abs(u) > abs(v) ? v : u) * 11 + k + 2 * sin(k + u * 2))) ** 3 * smooth(0.45, 0.95, edge) * (1 - smooth(0.95, 1, edge)), wr = 0.016 * (fbm(u * 2.4 + k, v * 2.4, s, 3) - 0.5) - 0.007 * crease
      const chop = 0.045 * smooth(0.55, 1, v) * Math.exp(-((u / 0.42) ** 2))
      m.pos.push([(x * w) / 2, (y * h) / 2 - chop, s * (e * t * 0.5 + wr * smooth(0, 0.4, e)) + 0.02 * u * v])
      m.uv.push([(u * w) / 2, (v * h) / 2])
    }
    for (let j = 0; j < n; j++) for (let i = 0; i < n; i++) { const a = j * (n + 1) + i, b = a + 1, c = a + n + 1, d = c + 1; m.tris.push(...(s > 0 ? [a, b, c, b, d, c] : [a, c, b, b, c, d])) }
    return m
  }
  for (let e = 0; e < 4; e++) for (let i = 0; i < 24; i++) { const q = -1 + i / 12, [u, v] = [[q, -1], [1, q], [-q, 1], [-1, -q]][e], [x, y] = flat(u, v); rim.push([(x * w) / 2, (y * h) / 2 - 0.045 * smooth(0.55, 1, v) * Math.exp(-((u / 0.42) ** 2)), 0.02 * u * v]) }
  return group(name, [skin("cover", sides, mat, 80), tube("welt", { path: rim, section: 0.0042, loop: true, mat })])
}
