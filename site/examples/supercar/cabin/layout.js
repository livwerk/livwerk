import { cosd, sind } from "livwerk"
import { sideX } from "@livwerk/bodywork/shape/section"
import { Z, steps, doorBack } from "@livwerk/bodywork/body/skins"
import { spline } from "@livwerk/bodywork/shape/math"

export const DRIVE = -1
export const SEAT = { x: 0.37, y: 0.19, s: 1.285, recline: 36 }
export const WHEEL = { x: DRIVE * 0.37, y: 0.64, s: 0.955, tilt: 22, half: [0.172, 0.156] }
export const AXIS = { at: [1.08, 0.6, 0.855], dir: [-sind(43) * cosd(27.5), cosd(43) * cosd(27.5), -sind(27.5)], push: 0.1, by: 1.5, open: 70 }
export const FLOOR = 0.118
export const BELT = {
  ring: [0.572, 0.87, -0.462],
  reel: [0.6, 0.36, -0.455],
  low: [0.612, 0.338, -0.07],
  buckle: [0.15, 0.352, 0.012],
  tongue: [0.668, 0.6, -0.205],
  path: [[0.632, 0.735, -0.33], [0.655, 0.47, -0.13]],
}

export const seatPt = (p, k = 1) => [k * (SEAT.x - p[0]), SEAT.y + p[1], Z(SEAT.s) + p[2]]

const windowTop = [[0.66, 0.838], [0.73, 0.9], [0.85, 0.972], [1.0, 1.034], [1.15, 1.071], [1.3, 1.084], [1.5, 1.08], [1.63, 1.066], [1.757, 1.042]]
const back = spline(doorBack.map(([s, y]) => [y, s]))
const front = [
  [0.68, 0.268], [0.6, 0.277], [0.545, 0.3], [0.505, 0.345], [0.474, 0.42], [0.452, 0.52], [0.446, 0.6], [0.455, 0.7], [0.468, 0.762], [0.492, 0.79],
]

const raw = [
  ...steps(0.8, 1.3, 5)
    .reverse()
    .map((s) => [s, 0.263]),
  ...front,
  [0.55, 0.796],
  [0.605, 0.802],
  [0.63, 0.818],
  ...windowTop,
  [1.775, 0.95],
  ...[0.86, 0.78, 0.68, 0.58, 0.48, 0.38, 0.31].map((y) => [back(y), y]),
  [1.385, 0.272],
]
const even = (l, n) => {
  const all = [...l, l[0]]
  const far = [0]

  for (let i = 1; i < all.length; i++) far.push(far[i - 1] + Math.hypot(all[i][0] - all[i - 1][0], all[i][1] - all[i - 1][1]))
  return Array.from({ length: n }, (_, k) => {
    const d = (far.at(-1) * k) / n
    let i = 1
    while (far[i] < d) i++
    const t = (d - far[i - 1]) / (far[i] - far[i - 1])
    return all[i - 1].map((v, j) => v + (all[i][j] - v) * t)
  })
}
const soft = (l, times) => {
  for (let q = 0; q < times; q++)
    l = l.map((p, i) => {
      const a = l[(i + l.length - 1) % l.length]
      const b = l[(i + 1) % l.length]

      return p.map((v, j) => v * 0.5 + (a[j] + b[j]) * 0.25)
    })
  return l
}
export const LOOP = soft(even(raw, 120), 2)
const mid = [1.12, 0.62]
export const inward = LOOP.map((p, i) => {
  const a = LOOP[(i + LOOP.length - 1) % LOOP.length]
  const b = LOOP[(i + 1) % LOOP.length]
  const t = [b[0] - a[0], b[1] - a[1]]
  const l = Math.hypot(...t)
  const n = [-t[1] / l, t[0] / l]
  const to = [mid[0] - p[0], mid[1] - p[1]]

  return n[0] * to[0] + n[1] * to[1] > 0 ? n : n.map((v) => -v)
})
export const skinX = (cabin) => {
  const memo = new Map()
  return (s, y) => {
    const k = s.toFixed(3) + "," + y.toFixed(3)
    if (memo.has(k)) return memo.get(k)
    const lowX = sideX(s, Math.min(0.8, y))
    const h = y > 0.8 ? cabin.raycast({ origin: [2, y, Z(s)], direction: [-1, 0, 0] }) : null
    const up = h ? h.point[0] : lowX
    const t = Math.min(1, Math.max(0, (y - 0.8) / 0.05))
    const x = lowX + (up - lowX) * t

    memo.set(k, x)
    return x
  }
}
const calm = (l, n) => {
  for (let q = 0; q < n; q++) l = l.map((v, i) => v * 0.5 + (l[(i + l.length - 1) % l.length] + l[(i + 1) % l.length]) * 0.25)
  return l
}
const blend = (y, a, b) => {
  const t = Math.min(1, Math.max(0, (y - a) / (b - a)))
  return t * t * (3 - 2 * t)
}
export const nook = (s, y) =>
  0.042 * Math.exp(-(((s - 0.57) / 0.11) ** 2)) * blend(y, 0.68, 0.78) + 0.014 * Math.exp(-(((s - 1.775) / 0.045) ** 2)) * blend(y, 0.74, 0.8)
export const sunk = (y, s = 1) => 0.012 * (1 - (s > 1.5 ? blend(y, 0.88, 0.96) : blend(y, 0.74, 0.83)))
export const duck = (n, y) => blend(n[1], 0.35, 0.85) * (1 - blend(y, 0.4, 0.55))
export const ring = (X, k, list) => {
  const face = calm(
    LOOP.map((p, i) => Math.min(X(...p), p[1] < 0.8 ? X(p[0] + inward[i][0] * 0.028, Math.min(0.83, p[1] + inward[i][1] * 0.028)) : 9)),
    3,
  )
  const wide = calm(
    LOOP.map(([, y]) => 1 - 0.9 * blend(y, 0.7, 0.88)),
    3,
  )

  return list.map(([deep, inset]) =>
    LOOP.map(([s, y], i) => {
      const d = (deep < 0.04 ? deep : 0.04 + (deep - 0.04) * wide[i]) + (deep < 0.018 ? 0 : sunk(y, s)) + (deep < 0.021 ? 0 : 0.32 * nook(s, y))
      const n = inset + (deep < 0.021 ? 0 : nook(s, y)) - (inset < 0.01 ? 0.011 * duck(inward[i], y) : 0)

      return [k * (face[i] - d), y + inward[i][1] * n, Z(s + inward[i][0] * n)]
    }),
  )
}
export const doorThick = spline([[0.25, 0.075], [0.32, 0.095], [0.42, 0.125], [0.52, 0.155], [0.6, 0.165], [0.7, 0.185], [0.78, 0.16], [0.84, 0.07]])
