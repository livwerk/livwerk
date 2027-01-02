import { cosd, sind } from "livwerk"
import { steps, Z, foot, waist, doorBack, lowY, highY, beltY } from "./skins.js"
import { spline } from "../shape/math.js"
import { body, axle, skirtTop, tailPlan } from "../shape/profile.js"
import { lines } from "../shape/cuts.js"

const each = (pts, f) => pts.map((p) => (Array.isArray(p) ? f(p) : { ...p, at: f(p.at) }))
const raw = (p) => (Array.isArray(p) ? p : p.at)

export const top = (pts, o) => ({ from: "top", line: each(pts, ([x, s]) => [x, Z(s)]), ...o })
export const side = (pts, o) => ({ from: "left", both: true, line: each(pts, ([s, y]) => [Z(s), y]), ...o })
export const face = (pts, o) => ({ from: "front", line: pts, ...o })
export const twin = (l) => [
  ...l,
  ...each(
    l
      .slice()
      .reverse()
      .filter((p) => raw(p)[0] !== 0),
    ([x, s]) => [-x, s],
  ),
]
const cut = (x, s, round = 0) => ({ at: [x, s], round })

const creaseX = body[2].x
const base = foot.filter((_, i) => i % 2 === 0)
const out = [[0.72, 2.08], [0.775, 2.2], [0.808, 2.36], [0.832, 2.6], [0.87, 2.85], [0.905, 3.0], [0.9265, 3.078]]
export const house = top(
  twin([
    ...base.map(([x, s]) => [x, s + 0.004]),
    ...waist
      .slice(2)
      .filter((_, i) => i % 3 === 0)
      .map(([x, s]) => [x + 0.009 * Math.min(1, Math.max(0, (1.92 - s) / 0.17)), s]),
    ...out.slice(0, -1),
    cut(...out.at(-1)),
    cut(0.79, 3.1),
    cut(0.79, 3.7),
  ]),
  { curve: true },
)
const roofEnd = [[0, 1.812], [0.2, 1.808], [0.42, 1.795], [0.55, 1.782], [0.68, 1.765]]
export const cabinRim = top(
  twin([
    ...base.map(([x, s]) => [x, s]),
    ...waist
      .slice(2)
      .filter(([, s]) => s < 1.74)
      .filter((_, i) => i % 3 === 0),
    cut(waist.find(([, s]) => s > 1.76)[0] + 0.004, 1.767),
    ...roofEnd.slice().reverse().slice(1),
  ]),
  { curve: true },
)
const lidSide = [[0.532, 2.0], [0.522, 2.25], [0.514, 2.45], cut(0.502, 2.562, 0.032), [0.25, 2.567], [0, 2.568]]
export const lidIn = top(twin([...roofEnd.slice(0, 3), [0.5, 1.7868], cut(0.541, 1.7828, 0.0035), ...lidSide]), { curve: true })
export const lidOut = top(twin([[0, 1.7], [0.3, 1.7], cut(0.5415, 1.7), [0.541, 1.79], ...lidSide]), { curve: true })
export const deckRim = top(
  twin([
    ...roofEnd.slice(0, -1),
    cut(waist.find(([, s]) => s > 1.76)[0] + 0.004, 1.767),
    ...waist.filter(([, s]) => s > 1.8).filter((_, i) => i % 2 === 0),
    ...out.slice(0, -1),
    cut(0.9275, 3.081, 0.012),
    ...[0.905, 0.87, 0.81, 0.72, 0.6, 0.45, 0.3, 0.15, 0].map((x) => [x, tailPlan(x) - 0.003]),
  ]),
  { curve: true },
)
export const shield = top(
  twin([...base.map(([x, s]) => [x * 0.985, s + 0.018]), cut(0.6, 0.52, 0.03), [0.565, 0.8], cut(0.515, 1.02, 0.03), [0.3, 0.985], [0, 0.972]]),
  { curve: true },
)
export const rearGlass = top(
  twin([[0, 1.885], [0.25, 1.862], cut(0.445, 1.83, 0.03), [0.472, 2.1], cut(0.49, 2.44, 0.05), [0.3, 2.505], [0, 2.515]]),
  { curve: true },
)
export const vent = top(
  lines.plan.vent.filter((_, i) => i % 3 === 0).map((p) => [p[1], p[0]]),
  { both: true },
)
export const slots = steps(0, 4, 4).map((i) => {
  const s = -0.25 + i * 0.112
  return top([cut(0.66, s, 0.01), cut(0.885, s + 0.066, 0.01), cut(0.885, s + 0.147, 0.01), cut(0.66, s + 0.079, 0.01)], { both: true })
})
export const fins = steps(0, 4, 4).map((i) => {
  const s = 2.44 + i * 0.104
  return top([cut(0.54, s, 0.009), cut(0.755, s + 0.07, 0.009), cut(0.755, s + 0.144, 0.009), cut(0.54, s + 0.074, 0.009)], { both: true })
})
export const lamp = face(
  [
    [0.437, 0.501], cut(0.505, 0.483, 0.03), cut(0.62, 0.484, 0.05), cut(0.74, 0.495, 0.06), cut(0.82, 0.53, 0.05), cut(0.874, 0.605, 0.008),
    [0.86, 0.6095], [0.65, 0.556],
  ],
  { both: true },
)
const arch = ([s, y, r], o) => ({ from: "left", both: true, at: [Z(s), y], line: r, ...o })
export const wheelF = arch(axle.front)
export const wheelR = arch(axle.rear)

export const door = side(
  [
    cut(0.628, 0.97), cut(0.622, 0.803, 0.012), cut(0.476, 0.792, 0.022), [0.455, 0.7], [0.446, 0.6], [0.474, 0.42], [0.505, 0.345], [0.565, 0.29],
    [0.68, 0.268], [0.95, 0.262], [1.2, 0.265], ...doorBack, cut(1.795, 0.97),
  ],
  { curve: true, through: true },
)
const seamY = spline([[0, 0.504], [0.2, 0.503], [0.437, 0.501], [0.65, 0.53], [0.8, 0.578], [0.87, 0.6035], [1, 0.63]])
export const splitNose = (car, nose = car) => {
  const xs = steps(0, 0.87, 24)
  const hit = xs.map((x) => {
    const h = nose.raycast({ origin: [x, seamY(x), 4], direction: [0, 0, -1] }) ?? car.raycast({ origin: [x, seamY(x), 4], direction: [0, 0, -1] })
    return [x, 1.35 - h.point[2], 0.002 * Math.sqrt(Math.max(0.02, 1 - h.normal[1] ** 2))]
  })
  const end = hit.at(-1)[1]
  const sink = spline(hit.map(([x, , d]) => [x, d]))

  const all = [
    ...hit
      .slice(1)
      .reverse()
      .map(([x, s]) => [-x, s]),
    ...hit.map(([x, s]) => [x, s]),
  ]
  const back = [[end, seamY(0.87)], [end + 0.08, 0.627], [end + 0.17, 0.644], [-0.2, 0.656], [0.1, 0.662]]

  const at = spline(hit)
  return {
    top: top([...all, cut(1.3, end), cut(1.3, -1.5), cut(-1.3, -1.5), cut(-1.3, end)], { through: true }),
    low: side([cut(end, -0.1), ...back.map((p, i) => (i === 0 || i === 4 ? cut(...p) : p)), cut(0.1, -0.1)], { curve: true }),
    up: side([cut(end, 1.4), ...back.map((p, i) => (i === 0 || i === 4 ? cut(...p) : p)), cut(0.1, 1.4)], { curve: true }),
    cut: face(
      [
        ...steps(-0.87, 0.87, 40).map((x) => [x, seamY(Math.abs(x)) - sink(Math.abs(x))]),
        [0.89, 0.65],
        [0.95, 0.68],
        [1.2, 0.7],
        [1.2, 1.4],
        [-1.2, 1.4],
        [-1.2, 0.7],
        [-0.95, 0.68],
        [-0.89, 0.65],
      ],
      { through: true, gap: 0 },
    ),
    lid: top(
      twin([
        ...steps(0, 0.4, 8).map((x) => [x, at(x)]),
        cut(0.437, at(0.437), 0.012),
        ...[-0.7, -0.45, -0.2, 0.05, 0.25].map((s) => [creaseX(s) + 0.02, s]),
        cut(creaseX(0.42) + 0.02, 0.42),
        cut(0.3, 0.6),
      ]),
      { curve: true },
    ),
  }
}
export const mouth = face(
  twin([[0, 0.3125], cut(0.362, 0.3125, 0.006), cut(0.6, 0.381), cut(0.735, 0.404, 0.03), cut(0.797, 0.403, 0.022), cut(0.852, 0.06)]).map((p) => p),
)
export const sill = side([[0.2, -0.1], [0.2, 0.158], ...steps(0.33, 2.3, 16).map((s) => [s, skirtTop(s)]), [2.45, 0.14], [2.45, -0.1]])
export const rump = side(
  [
    cut(2.45, -0.2), cut(2.45, 0.222), cut(3.0, 0.226), [3.075, 0.232], [3.145, 0.252], [3.212, 0.288], [3.268, 0.342], [3.306, 0.41], [3.327, 0.48],
    [3.333, 0.55], [3.326, 0.612], [3.295, 0.65], [3.235, 0.669], [3.17, 0.69], [3.12, 0.72], cut(3.0815, 0.7585), cut(3.0815, 1.2), cut(3.8, 1.2),
    cut(3.8, -0.2),
  ],
  { curve: true },
)

const quarter = [
  cut(1.775, beltY(1.775) - 0.012),
  ...[1.85, 1.92, 1.98].map((s) => [s, beltY(s) - 0.01]),
  cut(2.03, beltY(2.03) - 0.004),
  [2.12, 0.5 * (beltY(2.03) + 0.937) + 0.002],
  cut(2.205, 0.937, 0.005),
  [2.1, 0.97],
  [1.95, 1.003],
  cut(1.775, 1.039),
]
export const quarterGlass = side(quarter, { curve: true })
export const quarterLine = quarter.map(raw).map(([s, y]) => [s, Math.max(y, s < 2.06 ? beltY(s) + 0.004 : y)])
export const quarterHole = {
  ...quarterGlass,
  line: quarterGlass.line.map((p, i, l) =>
    i === 0 ? { ...p, at: [Z(1.755), beltY(1.755) - 0.012] } : i === l.length - 1 ? { ...p, at: [Z(1.755), 1.043] } : p,
  ),
}
export const beyond = top(
  [...waist.filter(([, s]) => s > 1.7).map(([x, s]) => [x + 0.003, s]), [0.723, 2.08], [0.775, 2.2], [0.8, 2.3], cut(1.3, 2.3), cut(1.3, 1.7)],
  { both: true },
)
export const sideGlass = side(
  [
    cut(0.66, 0.838), [0.73, 0.9], [0.85, 0.972], [1.0, 1.034], [1.15, 1.071], [1.3, 1.084], [1.5, 1.08], [1.63, 1.066], cut(1.757, 1.042),
    cut(1.757, 0.7), cut(0.66, 0.7),
  ],
  { curve: true },
)
export const pillarIn = side([cut(1.569, 0.802), cut(1.632, 1.0655), [1.7, 1.0535], cut(1.757, 1.041), cut(1.752, 0.9), cut(1.705, 0.802)])
export const sidePane = side(
  [
    cut(0.66, 0.838), [0.73, 0.9], [0.85, 0.972], [1.0, 1.034], [1.15, 1.071], [1.3, 1.084], [1.5, 1.08], [1.63, 1.066], cut(1.757, 1.042),
    cut(1.757, 0.802), cut(0.69, 0.802),
  ],
  { curve: true },
)
export const postSeal = side([cut(1.69, 0.79), cut(1.735, 0.9), cut(1.735, 1.044), cut(1.764, 1.038), cut(1.764, 0.79)])
export const pillar = side([cut(1.545, 0.7), cut(1.655, 1.2), cut(1.9, 1.2), cut(1.9, 0.7)])
export const bay = side(
  [
    cut(1.49, lowY(1.49)),
    ...steps(1.55, 1.78, 5).map((s) => [s, lowY(s)]),
    cut(1.835, lowY(1.835) + 0.004, 0.03),
    cut(2.012, 0.7, 0.03),
    cut(1.99, highY(1.99) - 0.006, 0.012),
    ...steps(1.72, 1.94, 5)
      .reverse()
      .map((s) => [s, highY(s) - 0.006]),
    cut(1.6, highY(1.6) - 0.006),
  ],
  { curve: true },
)
export const bayFace = side(
  [cut(1.38, 0.283), ...doorBack.slice(1, -1), cut(1.76, 0.79), cut(1.8665, 0.79), cut(1.663, 0.357, 0.035), cut(1.64, 0.3), cut(1.5, 0.3)],
  { curve: true },
)
const pill = (s0, s1, y0, y1, r, tilt = 0) => [cut(s0, y0, r), cut(s1, y0 + tilt, r), cut(s1, y1 + tilt, r), cut(s0, y1, r)]
export const handle = side(pill(1.4, 1.555, 0.606, 0.642, 0.012, 0.006))
export const fuel = {
  from: "left",
  both: true,
  line: Array.from({ length: 40 }, (_, i) => {
    const c = cosd(i * 9)
    const s = sind(i * 9)
    const r = 0.047 * (Math.abs(c) ** 5 + Math.abs(s) ** 5) ** -0.2
    const b = r * s

    return [Z(2.15 + r * c), 0.819 + 0.66 * b - 1.6 * b * b]
  }),
  curve: true,
}
export const marker = side(pill(-0.565, -0.44, 0.476, 0.497, 0.007, 0.012))
export const slotBed = top([cut(0.645, -0.27), cut(0.9, -0.2), cut(0.9, 0.36), cut(0.645, 0.29)], { both: true })
export const finBed = top([cut(0.525, 2.42), cut(0.77, 2.49), cut(0.77, 3.02), cut(0.525, 2.95)], { both: true })
export const gill = side([cut(1.905, 0.868, 0.006), [1.95, 0.86], [2.0, 0.872], cut(2.035, 0.897, 0.006), [1.985, 0.902], [1.94, 0.891]], {
  curve: true,
})
export const chinCut = side([cut(-0.75, -0.2), cut(-0.75, 0.116), cut(-0.2, 0.124), cut(-0.2, -0.2)])
