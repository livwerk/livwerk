import { box, cosd, group, plate, ribbon, sheet, sind, solid, tube } from "livwerk"
import { steps } from "@livwerk/bodywork/body/skins"
import { spline } from "@livwerk/bodywork/shape/math"
import { seatPt, BELT } from "./layout.js"
import { noise, mesh, grid } from "@livwerk/bodywork/shape/strand"
import { welt } from "./stitching.js"
import { sew } from "./dash.js"

const spine = [
  [-0.02, 0.46], [-0.034, 0.36], [-0.048, 0.23], [-0.056, 0.09], [-0.054, -0.05], [-0.03, -0.155], [0.03, -0.215], [0.12, -0.252], [0.23, -0.3],
  [0.35, -0.353], [0.47, -0.409], [0.57, -0.462], [0.67, -0.515], [0.765, -0.55],
]
const far = spine.reduce((l, p, i) => [...l, i ? l[i - 1] + Math.hypot(p[0] - spine[i - 1][0], p[1] - spine[i - 1][1]) : 0], [])
const END = far.at(-1)
const run = spline(spine.map((p, i) => [far[i] / END, p]))

const wide = spline([
  [0, 0.232], [0.2, 0.238], [0.36, 0.23], [0.45, 0.222], [0.6, 0.25], [0.72, 0.272], [0.8, 0.238], [0.88, 0.158], [0.95, 0.138], [1, 0.115],
])
const wing = spline([[0, 0.05], [0.12, 0.085], [0.32, 0.115], [0.45, 0.125], [0.6, 0.13], [0.74, 0.135], [0.83, 0.1], [0.9, 0.07], [1, 0.045]])

const at = (t, u, off = 0) => {
  const [y, z] = run(t)
  const a = run(Math.max(0, t - 0.004))
  const b = run(Math.min(1, t + 0.004))
  const l = Math.hypot(b[0] - a[0], b[1] - a[1])
  const n = [-(b[1] - a[1]) / l, (b[0] - a[0]) / l]
  const w = wide(t)
  const rise = wing(t) * Math.abs(u) ** 3.2

  return [u * w * (1 + 0.05 * Math.abs(u)), y + n[0] * (rise + off), z + n[1] * (rise + off)]
}

const curveLen = (t0, t1) => (t1 - t0) * END
const wideAt = (t0, t1, u0, u1) => wide((t0 + t1) / 2) * (u1 - u0)

const over = (t, u, h) => at(t, u, 0.004 + h)
export const seat = (m, k) => {
  const o = { float: true, through: true }
  const P = (p) => seatPt(p, k)
  const U = steps(-1, 1, 20)
  const flip = (r) => (k > 0 ? r.slice().reverse() : r)

  const shell = sheet("seat shell", {
    lines: flip(steps(0, 1, 22).map((t) => U.map((u) => P(at(t, u))))),
    fit: 0.0018,
    thick: 0.007,
    mat: m.carbon,
    float: true,
  })
  const edge = tube("shell edging", {
    path: [
      ...steps(0, 1, 40).map((t) => P(at(t, 1, 0.002))),
      ...steps(1, -1, 12)
        .slice(1, -1)
        .map((u) => P(at(1, u, 0.002))),
      ...steps(1, 0, 40).map((t) => P(at(t, -1, 0.002))),
      ...steps(-1, 1, 12)
        .slice(1, -1)
        .map((u) => P(at(0, u, 0.002))),
    ],
    section: Array.from({ length: 10 }, (_, i) => [0.0058 * cosd(i * 36), 0.0058 * sind(i * 36)]),
    loop: true,
    curve: false,
    mat: m.leather,
    ...o,
  })
  const pad = (n, [t0, t1], [u0, u1], fat, mat, { ribs = 0, seed = 5, taper = 0, crown = 0.008, bead } = {}) => {
    const H = curveLen(t0, t1)
    const wmid = wideAt(t0, t1, u0, u1)
    const soft = noise(seed)
    const mark = noise(seed + 9)
    const nu = 44
    const Q = [0.004, 0.01, 0.018, 0.028]
      .flatMap((v) => [v / H, 1 - v / H])
      .concat(steps(0, 1, ribs ? ribs * 10 : Math.max(24, Math.round(H / 0.007))))
      .sort((a, b) => a - b)
      .filter((v, i, l) => !i || v - l[i - 1] > 0.0015 || v === 1)
    const nv = Q.length - 1
    const pitch = ribs ? H / ribs : 1

    const tight = (p) => {
      const x = p * 2 - 1
      return (0.55 * x + 0.45 * Math.sin((Math.PI / 2) * x) + 1) / 2
    }
    const roll = (e, r) => Math.sqrt(Math.max(0, 1 - (1 - Math.min(1, e / r)) ** 2))

    const lift = (p, q) => {
      const ep = Math.min(p, 1 - p) * wmid
      const eq = Math.min(q, 1 - q) * H
      const r = Math.min(0.026, fat * 0.85)
      const full = roll(ep, r) * roll(eq, r)
      const d = ribs ? Math.abs(((q * H + pitch / 2) % pitch) - pitch / 2) : 1
      const groove = ribs && q > 0.02 && q < 0.98 ? 0.0085 * Math.exp(-((d / 0.0055) ** 2)) + 0.004 * (1 - Math.min(1, d / (pitch * 0.5))) ** 2 : 0

      return (
        fat * full +
        crown * Math.sin(Math.PI * p) * Math.sin(Math.PI * q) -
        groove * full +
        0.0016 * soft(p * 7, q * H * 24) * full +
        0.0011 * mark(p * 46, q * H * 90) * Math.exp(-((Math.min(ep, eq) / 0.02) ** 2)) * full
      )
    }
    const spot = (p, q, h) => {
      const t = t0 + (t1 - t0) * q
      const squeeze = 1 - taper * q

      return P(over(t, (u0 + u1) / 2 + (p - 0.5) * (u1 - u0) * squeeze, h))
    }
    const g = mesh()

    grid(
      g,
      nu,
      nv,
      (p, j) => {
        const q = Q[Math.round(j * nv)]
        return spot(tight(p), q, lift(tight(p), q))
      },
      (p, j) => [tight(p) * wmid, Q[Math.round(j * nv)] * H],
      k > 0,
    )
    const rows = ribs
      ? steps(1, ribs - 1, Math.max(1, ribs - 2)).map((i) => {
          const q = i / ribs
          return sew(
            n + " stitching",
            steps(0.05, 0.95, 26).map((p) => spot(p, q, lift(p, q) + 0.0012)),
            [0, 0.6, 0.5],
            m.stitch,
          )
        })
      : []
    const frame = bead
      ? [
          welt(
            n + " piping",
            [
              ...steps(0.012, 0.988, 20).map((p) => [p, 0.012]),
              ...steps(0.012, 0.988, 34)
                .slice(1)
                .map((q) => [0.988, q]),
              ...steps(0.988, 0.012, 20)
                .slice(1)
                .map((p) => [p, 0.988]),
              ...steps(0.988, 0.012, 34)
                .slice(1, -1)
                .map((q) => [0.012, q]),
            ].map(([p, q]) => spot(p, q, lift(p, q) + 0.001)),
            { r: 0.0021, mat: bead },
          ),
        ]
      : []
    return [solid(n, { ...g, crease: 80, mat, float: true, through: true }), ...rows, ...frame]
  }
  const pads = [
    pad("seat cushion", [0.02, 0.345], [-0.62, 0.62], 0.04, m.perf, { ribs: 7, seed: 5, bead: m.stitch }),
    pad("left thigh bolster", [0.015, 0.345], [0.63, 0.985], 0.03, m.leather, { seed: 7 }),
    pad("right thigh bolster", [0.015, 0.345], [-0.985, -0.63], 0.03, m.leather, { seed: 8 }),
    pad("lumbar pad", [0.415, 0.565], [-0.62, 0.62], 0.036, m.perf, { ribs: 4, seed: 12, bead: m.stitch }),
    pad("back pad", [0.575, 0.785], [-0.62, 0.62], 0.034, m.perf, { ribs: 5, seed: 13, bead: m.stitch }),
    pad("left side bolster", [0.4, 0.785], [0.63, 0.985], 0.03, m.leather, { seed: 15 }),
    pad("right side bolster", [0.4, 0.785], [-0.985, -0.63], 0.03, m.leather, { seed: 16 }),
    pad("headrest", [0.855, 0.98], [-0.86, 0.86], 0.036, m.alcantara, { seed: 21, bead: m.stitch }),
  ]
  const slots = [-0.3, 0.3].map((u) =>
    group(
      "harness slot",
      [
        box("harness slot frame", { size: [0.08, 0.034, 0.01], round: 0.005 }).look(m.satin),
        box("harness slot inner", { size: [0.062, 0.016, 0.0104], round: 0.004 }) .look(m.deep) .center([0, 0.017, 0], o),
      ],
      o,
    ).center(P(at(0.82, u, 0.004)), { lean: { back: 26 }, ...o }),
  )
  const rails = [-0.14, 0.14].map((x) =>
    box("seat rail", { size: [0.03, 0.014, 0.46], round: 0.003 })
      .center(P([x, -0.064, 0.14]), o)
      .look(m.black),
  )
  const tag = P(at(0.915, 0, 0.0445))
  const crest = group(
    "headrest badge",
    [-0.0075, 0.002, 0.0115].map((y, i) =>
      plate("headrest chevron", {
        outline: [
          [-0.014 + i * 0.002, y - 0.002], [0, y - 0.0085], [0.014 - i * 0.002, y - 0.002], [0.014 - i * 0.002, y + 0.0022], [0, y - 0.0043],
          [-0.014 + i * 0.002, y + 0.0022],
        ],
        depth: 0.0016,
        round: 0.0004,
        mat: i === 1 ? m.stitch : m.bright,
        ...o,
      }).pin([0, 0, 0], { by: [0, 0, 0] }),
    ),
    o,
  ).pin(tag, { by: [0, 0, 0], lean: { back: 22 }, ...o })

  return { body: group(k > 0 ? "left seat" : "right seat", [shell, edge, pads, slots, crest, rails], o) }
}

export const belts = (m, k) => {
  const o = { float: true, through: true }
  const W = (p) => [k * p[0], p[1], p[2]]
  const { ring, reel, low, buckle } = BELT
  const mid = (a, b, t, d = [0, 0, 0]) => a.map((v, i) => v + (b[i] - v) * t + d[i])

  const strap = (n, pts, side) => ribbon(n, { path: pts.map(W), width: 0.047, thick: 0.0016, side, mat: m.belt, ...o })
  const tongueAt = BELT.tongue
  const web = strap("shoulder belt", [mid(ring, BELT.path[0], 0.03, [0, -0.012, 0.004]), BELT.path[0], tongueAt, BELT.path[1], low], [0, 0.5, 0.87])
  const back = strap("retractor belt", [[ring[0] + 0.006, ring[1] - 0.012, ring[2] - 0.006], mid(ring, reel, 0.5), reel], [0, 0, 1])

  const loop = group(
    "belt guide",
    [
      box("guide base", { size: [0.02, 0.05, 0.062], round: 0.006 }).look(m.black),
      box("guide bar", { size: [0.012, 0.012, 0.056], round: 0.004 }) .center([k * -0.014, 0.012, 0], o) .look(m.bright),
    ],
    o,
  ).center(W([ring[0] + 0.014, ring[1], ring[2]]), o)
  const tongue = group(
    "belt tongue",
    [
      box("tongue shell", { size: [0.012, 0.03, 0.056], round: 0.004 }).look(m.black),
      box("tongue blade", { size: [0.003, 0.036, 0.024], round: 0.001 }) .center([0, -0.02, 0], o) .look(m.bright),
    ],
    o,
  ).center(W(tongueAt), { lean: { back: 0 }, ...o })
  const latch = group(
    (k > 0 ? "left" : "right") + " buckle",
    [
      box("buckle shell", { size: [0.026, 0.07, 0.044], round: 0.006 }).look(m.black),
      box("buckle button", { size: [0.018, 0.006, 0.024], round: 0.002 }) .center([0, 0.071, 0], o) .look(m.orange),
      box("buckle stalk", { size: [0.008, 0.07, 0.026], round: 0.002 }) .center([0, -0.03, 0], o) .look(m.black),
    ],
    o,
  ).center(W(buckle), { lean: { [k > 0 ? "right" : "left"]: 14 }, ...o })
  const foot = box("lower anchor", { size: [0.014, 0.03, 0.05], round: 0.004 })
    .center(W(low), o)
    .look(m.bright)
  return { belt: group((k > 0 ? "left" : "right") + " belt", [web, back, loop, tongue, foot], o), buckle: latch }
}
