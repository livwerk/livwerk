import { sheet } from "livwerk"
import { spline, mix, smooth } from "../shape/math.js"
import { steps, Z } from "./skins.js"
import { front, topY } from "../shape/section.js"

const ease = (a, b, x) => {
  const t = Math.min(1, Math.max(0, (x - a) / (b - a)))
  return t * t * t * (t * (6 * t - 15) + 10)
}
const headY = spline([
  [0, 0.504], [0.3, 0.503], [0.45, 0.503], [0.6, 0.521], [0.74, 0.557], [0.82, 0.585], [0.88, 0.608], [0.94, 0.633], [0.99, 0.652], [1.03, 0.662],
])
const crease = spline([[0, 0.402], [0.2, 0.402], [0.39, 0.404], [0.6, 0.426], [0.8, 0.45], [0.95, 0.462], [1.3, 0.48]])
const under = spline([[0, 0.5], [0.4, 0.48], [0.7, 0.3], [0.95, 0.1], [1.1, 0.03], [1.4, 0.02]])
const outer = spline([[0.08, 0.032], [0.12, 0.022], [0.2, 0.01], [0.3, 0.002], [0.38, 0], [0.45, 0.003], [0.55, 0.013], [0.65, 0.03], [0.75, 0.05]])

const slip = (l, t) => {
  const a = front.at(l)
  return [a.p[0] + a.n[0] * t, a.p[1] + a.n[1] * t]
}
const low = (l, y) => {
  const c = crease(l)
  const flat = 0.02 * (0.46 - y) + Math.max(0, c - y) * under(l)

  return [...slip(l, mix(flat, outer(y), smooth(0.55, 1.12, l))), y]
}
const head = (l) => {
  const y = headY(front.at(l).p[1])
  let a = -0.02
  let b = 0.3

  for (let i = 0; i < 40; i++) {
    const m = (a + b) / 2
    if (topY(...slip(l, m)) < y) a = m
    else b = m
  }
  return { t: (a + b) / 2, p: [...slip(l, (a + b) / 2), y] }
}
const RISE = [0.15, 0.115, 0.085, 0.058, 0.034, 0.015]
const UP = [0, 0.2, 0.4, 0.6, 0.8, 1]
const DOWN = [0.07, 0.17, 0.3, 0.45, 0.62, 0.8, 1]
const BASE = 0.105

export const makeNose = (car, onto, fit = 0.002) => {
  const at = ([s, x, y]) => [x, y, Z(s)]
  const last = 0.9
  const n = RISE.length

  const side = (s, y) => {
    for (let k = 0; k < 9; k++) {
      const h = car.raycast({ origin: [2, y + k * 0.008, Z(s)], direction: [-1, 0, 0] })
      if (h) return [h.point[0], y, h.point[2]]
    }
    throw new Error("side missed at s=" + s + " y=" + y)
  }
  const heights = (y0, y1) => [...UP.map((q) => y0 + (y1 - y0) * q), ...DOWN.map((q) => y1 + (BASE - y1) * q)]
  const over = (l) => {
    const h = head(l)
    return RISE.map((d) => {
      const [s, x] = slip(l, h.t + d * 0.9)
      return [x, topY(s, x), Z(s)]
    })
  }
  const plate = (l) => {
    const { t, p } = head(l)
    const yc = crease(l)
    const H = p[2] - yc
    const a = front.at(l)
    const c = low(l, yc)
    const tc = (c[0] - a.p[0]) * a.n[0] + (c[1] - a.p[1]) * a.n[1]
    const rise = Math.max(0.5, (topY(...slip(l, t + 0.012)) - topY(...slip(l, t))) / 0.012)
    const k = -H / rise - (tc - t)

    return (y) => {
      if (y <= yc) return low(l, y)
      const q = (p[2] - y) / H
      return [...slip(l, t + (tc - t) * q + k * q * (1 - q) ** 3), y]
    }
  }
  const column = (l) => {
    const f = plate(l)
    const y = heights(head(l).p[2], crease(l))

    return [
      ...onto(car, over(l), () => 1),
      ...onto(
        car,
        y.map((v) => at(f(v))),
        (_, i) => (i === 0 ? 1 : ease(0.5, 0.88, l) * (1 - ease(0, 5, i))),
      ),
    ]
  }
  const cy = crease(1.2)
  const flank = [-0.3, -0.255, -0.21, -0.165].map((s) => [
    ...RISE.map((d) => side(s, 0.655 + d * 0.86)),
    ...heights(0.655, cy).map((y) => side(s, Math.max(0.128, y))),
  ])

  const a = plate(last)
  const b = plate(last - 0.05)

  const turn = [0.08, 0.16, 0.24, 0.32, 0.4, 0.48, 0.56, 0.64, 0.72, 0.8, 0.88].map((t) => {
    const l = last + (front.L - last) * t
    const ys = heights(head(l).p[2], crease(l))
    const pts = ys.map((y, i) => {
      const p = a(y)
      const o = b(y)
      const e = flank[0][n + i]
      const f = flank[1][n + i]
      const p0 = [p[1], p[0]]
      const d0 = [p[1] - o[1], p[0] - o[0]]
      const p1 = [e[0], 1.35 - e[2]]
      const d1 = [f[0] - e[0], e[2] - f[2]]
      const len = Math.hypot(p1[0] - p0[0], p1[1] - p0[1]) * 1.06

      const h = [2 * t ** 3 - 3 * t * t + 1, t ** 3 - 2 * t * t + t, 3 * t * t - 2 * t ** 3, t ** 3 - t * t]
      const g = (k) => h[0] * p0[k] + ((h[1] * d0[k]) / Math.hypot(...d0)) * len + h[2] * p1[k] + ((h[3] * d1[k]) / Math.hypot(...d1)) * len

      return [g(0), y, Z(g(1))]
    })

    return [...onto(car, over(l), () => 1), ...onto(car, pts, (_, i) => 1 - ease(0, 5, i))]
  })
  const half = [...steps(0, last, 13).map(column), ...turn, ...flank]
  const edge = n + UP.length - 1

  const rows = half[0].map((_, k) => {
    const path = [
      ...half
        .slice(1)
        .reverse()
        .map((c) => [-c[k][0], c[k][1], c[k][2]]),
      ...half.map((c) => c[k]),
    ]
    return k === edge ? { path, fold: { from: 0.13, to: 0.87, round: [0.02, 0.006, 0.005, 0.005, 0.006, 0.02] } } : path
  })
  return sheet("nose skin", { lines: rows, fit, face: "front" })
}
