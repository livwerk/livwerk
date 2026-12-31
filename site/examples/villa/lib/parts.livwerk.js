import { box } from "livwerk"
import { dice, join, placed, skin, softbox } from "./mesh.livwerk.js"

export const span = (name, a, b, mat, round = 0.002) => {
  const size = a.map((x, i) => Math.abs(b[i] - x)), thin = Math.min(...size)
  return box(name, { size: size, round: Math.min(round, thin * 0.3), mat }).center(a.map((x, i) => (x + b[i]) / 2))
}

const bar = (a, b, r = 0.0015) => placed(softbox(a.map((x, i) => b[i] - x), { r: Math.min(r, ...a.map((x, i) => (b[i] - x) * 0.3)), seg: 1, cuts: [1, 1, 1] }), { at: a.map((x, i) => (x + b[i]) / 2) })
const facing = (m, axis, side) => {
  const tris = []
  for (let t = 0; t < m.tris.length; t += 3) {
    const [a, b, c] = m.tris.slice(t, t + 3).map((i) => m.pos[i]), u = b.map((v, i) => v - a[i]), v = c.map((x, i) => x - a[i]), n = [u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0]], l = Math.hypot(...n)
    if (l > 1e-14 && (n[axis] / l) * side > -0.5) tris.push(...m.tris.slice(t, t + 3))
  }
  return { ...m, tris }
}

const lay = ({ x0, x1, z0, z1, y0, y1, wide = 0.12, gap = 0.008, long = 3, dir = "x", seed = 1, side = 1 }) => {
  const r = dice(seed), [a0, a1, b0, b1] = dir === "x" ? [x0, x1, z0, z1] : [z0, z1, x0, x1], rows = Math.max(1, Math.round((b1 - b0) / (wide + gap))), step = (b1 - b0) / rows, list = []
  for (let i = 0; i < rows; i++) {
    const p = b0 + i * step + gap / 2, q = b0 + (i + 1) * step - gap / 2
    for (let a = a0 - r() * long * 0.85; a < a1; a += long) {
      const s = Math.max(a0, a + 0.001), e = Math.min(a1, a + long - 0.001), dip = 0.001 * r(), du = 9 * r(), dv = 9 * r()
      if (e - s < 0.03) continue
      const m = facing(dir === "x" ? bar([s, y0 + (side < 0 ? dip : 0), p], [e, y1 - (side > 0 ? dip : 0), q]) : bar([p, y0 + (side < 0 ? dip : 0), s], [q, y1 - (side > 0 ? dip : 0), e]), 1, side)
      m.uv = m.pos.map(([x, , z]) => (dir === "x" ? [z + du, x + dv] : [x + du, z + dv]))
      m.color = m.pos.map(() => { const k = 0.9 + 0.1 * ((du * 7) % 1); return [k, k * (0.97 + 0.03 * ((dv * 5) % 1)), k * (0.95 + 0.05 * ((dv * 3) % 1))] })
      list.push(m)
    }
  }
  return join(list)
}
export const planks = (name, mat, o) => skin(name, lay(o), mat, 30)
export const boards = (name, stock, { polish = 0.2, ...o }) => {
  const m = lay(o), all = skin(name, { ...m, color: null }, undefined, 30), along = o.dir === "z" ? "d" : "w"
  all.material = stock.cut({ w: o.x1 - o.x0, d: o.z1 - o.z0, grain: along, leaf: o.wide ?? 0.12 }).polish(polish)
  return all
}

export const slats = (name, stock, { axis, at, face, a, b, y0, y1, pitch = 0.062, wide = 0.036, deep = 0.036, polish = 0.16, back }) => {
  const n = Math.floor((b - a) / pitch), put = (p, q, d0, d1) => { const [s, e] = [at + face * d0, at + face * d1].sort((u, v) => u - v); return axis === "z" ? [[s, y0, p], [e, y1, q]] : [[p, y0, s], [q, y1, e]] }
  span(name + "Back", ...put(a, b, 0, 0.006), back, 0)
  const all = skin(name, Array.from({ length: n }, (_, i) => { const p = a + (i + 0.5) * pitch; return facing(bar(...put(p - wide / 2, p + wide / 2, 0.006, 0.006 + deep), 0.002), axis === "z" ? 0 : 2, face) }), undefined, 30)
  all.material = stock.cut({ w: b - a, h: y1 - y0, grain: "h", leaf: pitch }).polish(polish)
  return all
}
