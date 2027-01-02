import { cosd, group, panel, sind, solid } from "livwerk"
import * as L from "./seams.js"
import { mesh } from "../shape/strand.js"

const flat = (l) => l.line.map((p) => (Array.isArray(p) ? p : p.at))
const smooth = (pts, step) => {
  const n = pts.length
  const out = []

  for (let i = 0; i < n; i++) {
    const a = pts[i]
    const b = pts[(i + 1) % n]
    const d = Math.hypot(b[0] - a[0], b[1] - a[1])
    const k = Math.max(1, Math.round(d / step))

    for (let q = 0; q < k; q++) out.push(a.map((v, j) => v + ((b[j] - v) * q) / k))
  }
  return out
}
const inner = (pts, d) => {
  const n = pts.length
  const area = pts.reduce((s, p, i) => {
    const q = pts[(i + 1) % n]
    return s + p[0] * q[1] - q[0] * p[1]
  }, 0)
  const k = area > 0 ? 1 : -1

  return pts.map((p, i) => {
    const a = pts[(i + n - 2) % n]
    const b = pts[(i + 2) % n]
    const t = [b[0] - a[0], b[1] - a[1]]
    const l = Math.hypot(...t) || 1

    return [p[0] - ((k * t[1]) / l) * d, p[1] + ((k * t[0]) / l) * d]
  })
}
export const frits = (m, cabin, deck) => {
  const band = (n, skin, line, wide, o = {}) =>
    panel(n, {
      base: skin,
      gap: 0.003,
      hem: 0,
      round: 0,
      inside: line,
      outside: [{ ...line, gap: -wide, hem: 0, round: 0 }],
      mat: m.frit,
      float: true,
      ...o,
    })
  const dots = (n, skin, line, wide, from, off) => {
    const g = mesh()
    const put = (at, normal, r) => {
      const u0 = Math.abs(normal[1]) > 0.9 ? [1, 0, 0] : [0, 1, 0]
      const d = u0[0] * normal[0] + u0[1] * normal[1] + u0[2] * normal[2]
      const u1 = u0.map((v, i) => v - normal[i] * d)
      const l = Math.hypot(...u1)
      const u = u1.map((v) => v / l)

      const v = [normal[1] * u[2] - normal[2] * u[1], normal[2] * u[0] - normal[0] * u[2], normal[0] * u[1] - normal[1] * u[0]]
      const b = g.pos.length

      for (let i = 0; i < 5; i++) g.pos.push(at.map((q, j) => q + u[j] * cosd(i * 72) * r + v[j] * sind(i * 72) * r - normal[j] * off))
      g.tris.push([b, b + 1, b + 2], [b, b + 2, b + 3], [b, b + 3, b + 4])
    }
    const pts = smooth(flat(line), 0.0052)
    ;[[0.0035, 0.0017], [0.0078, 0.0013], [0.0117, 0.0009]].forEach(([d, r], w) =>
      skin
        .raycast(
          inner(pts, wide + d)
            .filter((_, i) => (i + w) % 2 === 0)
            .map((p) => (from === "top" ? { origin: [p[0], 3, p[1]], direction: [0, -1, 0] } : { origin: [2, p[1], p[0]], direction: [-1, 0, 0] })),
        )
        .forEach((h) => h && put(h.point, h.normal, r)),
    )
    return g.pos.length ? solid(n, { pos: g.pos, tris: g.tris, mat: m.frit, float: true, through: true }) : null
  }
  const pane = { ...L.sidePane, both: false }
  const front = [
    band("windshield frit", cabin, L.shield, 0.03).shift({ down: 0.0012 }), dots("windshield dots", cabin, L.shield, 0.03, "top", 0.0012),
  ]
  const rear = [
    band("rear window frit", deck, L.rearGlass, 0.026).shift({ down: 0.0012 }), dots("rear window dots", deck, L.rearGlass, 0.026, "top", 0.0012),
  ]
  return { front: group("frits", front.filter(Boolean), { float: true, through: true }), rear: rear.filter(Boolean) }
}
