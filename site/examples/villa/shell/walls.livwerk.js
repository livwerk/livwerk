import { solid } from "livwerk"
import { walls } from "../plan.livwerk.js"
import { concrete, limeWash } from "../stock.livwerk.js"

const sorted = (l) => [...new Set(l)].sort((p, q) => p - q)
const inside = (h, a, y) => a > h.a && a < h.b && y > h.y0 && y < h.y1

const face = (name, w, d, normal, [a0, a1]) => {
  const A = sorted([a0, a1, ...w.holes.flatMap((h) => [h.a, h.b])]), Y = sorted([w.y0, w.y1, ...w.holes.flatMap((h) => [h.y0, h.y1])]), pos = [], tris = []
  const put = (a, y) => pos.push(w.axis === "x" ? [a, y, w.at + d] : [w.at + d, y, a]) - 1
  for (let j = 0; j + 1 < Y.length; j++) for (let i = 0; i + 1 < A.length; i++) {
    if (w.holes.some((h) => inside(h, (A[i] + A[i + 1]) / 2, (Y[j] + Y[j + 1]) / 2))) continue
    const q = [put(A[i], Y[j]), put(A[i + 1], Y[j]), put(A[i + 1], Y[j + 1]), put(A[i], Y[j + 1])]
    tris.push(...(normal > 0 === (w.axis === "x") ? [q[0], q[1], q[2], q[0], q[2], q[3]] : [q[0], q[2], q[1], q[0], q[3], q[2]]))
  }
  return solid(name, { pos, tris, crease: 20 })
}

const reveals = (name, w) => {
  const T = w.t / 2, pos = [], tris = []
  const at = (a, y, d) => (w.axis === "x" ? [a, y, w.at + d] : [w.at + d, y, a])
  const strip = (p, q, up) => {
    const n = pos.length, v = [at(...p, -T), at(...q, -T), at(...q, T), at(...p, T)]
    pos.push(...v)
    tris.push(...(up === (w.axis === "x") ? [n, n + 2, n + 1, n, n + 3, n + 2] : [n, n + 1, n + 2, n, n + 2, n + 3]))
  }
  for (const h of w.holes) {
    strip([h.a, h.y0], [h.a, h.y1], false)
    strip([h.b, h.y0], [h.b, h.y1], true)
    strip([h.a, h.y1], [h.b, h.y1], false)
    if (h.y0 > w.y0 + 0.01) strip([h.a, h.y0], [h.b, h.y0], true)
  }
  if (!w.out) {
    strip([w.a, w.y0], [w.a, w.y1], true)
    strip([w.b, w.y0], [w.b, w.y1], false)
  }
  strip([w.a, w.y1], [w.b, w.y1], true)
  return solid(name, { pos, tris, crease: 20 })
}

export default (which = Object.keys(walls)) => {
  const lime = limeWash.cut({ tile: [4.8, 4.8] }), poured = concrete.cut({ tile: [1.8, 0.9], tie: [0.6, 0.45], many: [4, 4] }).polish(0.1)
  for (const name of which) {
    const w = walls[name], T = w.t / 2, wide = w.out && w.axis === "z" ? [w.a - 0.3, w.b + 0.3] : [w.a, w.b]
    for (const s of [-1, 1]) face(name + (s > 0 ? "Front" : "Back"), w, s * T, s, s === w.out ? wide : [w.a, w.b]).material = s === w.out ? poured : lime
    if (w.holes.length || !w.out) reveals(name + "Reveal", w).material = w.out ? poured : lime
  }
}
