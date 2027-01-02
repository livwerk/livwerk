import { clamp, cosd, cyl, group, lathe, lerp, loft, look, sind, torus } from "livwerk"
import { spline } from "@livwerk/bodywork/shape/math"
import { sizes } from "./tread.js"

export const part = {
  name: "Forged rim",
  provide: "vehicle.rim",
  error: 0.08,
  tags: ["wheel", "rim"],
  note: "Axle along up, outer face up, origin at the wheel center",
  params: {
    rim: sizes.rim,
    rimWidth: sizes.rimWidth,
    dish: { value: 0.044, min: 0, max: 0.11, unit: "m", note: "How far the hub sits behind the edge" },
    spokes: { value: 10, min: 5, max: 14, step: 1, note: "Spokes per wheel" },
    accent: { value: "#e9540a", role: "accent", note: "Center lock color" },
  },
  physics: { density: 2700 },
}

const mm = (v) => v / 1000
const through = { float: true, through: true }

const stations = [
  [58, 43, 30, 0], [82, 32, 31, 0], [110, 24, 32, 0.8], [150, 19, 31, 1], [190, 18.8, 28.5, 1], [214, 21, 28, 0.6], [236, 29, 29.5, 0],
  [246, 40, 31, 0], [251, 56, 33.5, 0],
]

const profile = spline(stations.map(([r, ...rest]) => [r, rest]))
const shape = (r) => {
  const [w, d, groove] = profile(r)
  return [r, w, d, clamp(groove, 0, 1)]
}

export default ({ rim, rimWidth, dish, spokes, accent }) => {
  const R = rim * 12.7, H = rimWidth * 12.7, F = Math.round(H + 2.65), D = dish * 1000
  const satin = look({ name: "forged", color: "#6b6e73", metal: 1, rough: 0.38, on: [{ noise: 5, rough: 0.46, mix: 0.35 }] })
  const machined = look({ name: "machined", color: "#a9adb2", metal: 1, rough: 0.26 })
  const barrel = look({ name: "barrel", color: "#3b3d41", metal: 1, rough: 0.4 })

  const orange = look({ name: "center lock", color: accent, metal: 0.6, rough: 0.3, coat: 0.8, coat_rough: 0.1 })
  const dark = look({ name: "cap", color: "#17181a", metal: 1, rough: 0.42 })

  const P = (radius, height, round) => ({ radius: mm(radius), height: mm(height), ...(round && { round: mm(round) }) })
  const turned = (name, points, segs = 96) => lathe(name, { profile: points, segs }).pin([0, 0, 0], { by: [0, 0, 0], ...through })
  const outside = [
    P(R + 17.5, H + 6), P(R + 17.5, H), P(R + 1, H, 4), P(R - 4, H - 33, 3), P(R - 17, H - 66, 7), P(R - 17, H - 108, 7), P(R - 4, -H + 34, 3),
    P(R + 1, -H, 4), P(R + 17.5, -H, 2.8), P(R + 17.5, -H - 7, 2.8),
  ]
  const inside = [
    P(R - 5, -H - 7, 3), P(R - 10, -H + 36, 6), P(R - 22.5, H - 110, 7), P(R - 22.5, H - 64, 7), P(R - 10, H - 16, 5), P(R - 7, H + 2, 3),
  ]
  const lip = [
    P(R - 7.3, H + 0.6), P(R - 7.3, H + 2.3, 1.2), P(R + 1.8, H + 4.4, 1.6), P(R + 5.8, H + 8.9, 1.6), P(R + 13.2, H + 8.9, 2),
    P(R + 17.9, H + 6.1, 2), P(R + 17.9, H + 0.8), P(R - 7.3, H + 0.6),
  ]
  const base = F - D - 2
  const hub = [
    P(33, base - 44), P(33, base - 4, 2), P(40, base, 1.5), P(72, base, 5), P(80, base - 12, 7), P(80, base - 38, 5), P(74, base - 44, 2),
    P(33, base - 44),
  ]

  const k = (R - 4) / 250
  const wide = Math.min(1.35, Math.sqrt(10 / spokes))

  const rise = (r) => {
    const t = clamp((r - 66) / (R - 74), 0, 1)
    return base - 3 + (D - 1) * t * t * (1.75 - 0.75 * t)
  }
  const beam = (w, d, groove) => {
    const a = w / 2
    const waist = lerp(a, a * 0.5, groove)
    const half = [[a * 0.62, 0], [a * 0.94, -a * 0.3], [a, -d * 0.3], [waist, -d * 0.44], [waist, -d * 0.74], [a * 0.96, -d * 0.86], [a * 0.86, -d]]

    return [
      ...half,
      ...half
        .slice()
        .reverse()
        .map(([x, y]) => [-x, y]),
    ].map((p) => p.map(mm))
  }
  const spoke = loft("spoke", {
    sections: Array.from({ length: 19 }, (_, i) => shape(58 + (193 * i) / 18)).map(([r, w, d, groove]) => ({
      at: [0, mm(rise(r * k)), mm(r * k)],
      section: beam(w * wide, d, groove),
      facing: [0, 0, 1],
    })),
    up: [0, 1, 0],
    crease: 32,
    mat: satin,
    ...through,
  })
  const star = Array.from({ length: spokes }, (_, i) =>
    (i ? spoke.instance("spoke") : spoke).pin([0, 0, 0], { by: [0, 0, 0], spin: (i * 360) / spokes, ...through }),
  )
  const ring = (name, count, r, y, make, turn = 0) =>
    Array.from({ length: count }, (_, i) => {
      const a = ((i + turn) * 360) / count
      return make(name).center([mm(r * sind(a)), mm(y), mm(r * cosd(a))], { spin: a, ...through })
    })
  const bolts = ring(
    "rim bolt",
    spokes,
    57,
    base + 2.5,
    (n) => cyl(n, { radius: mm(4.6), height: mm(6), segs: 12, round: mm(0.6) }).look(machined),
    0.5,
  )
  const lock = [
    turned("lock plate", [P(0, base), P(45.5, base), P(46, base + 3, 1), P(42, base + 7, 1.5), P(0, base + 7)], 64),
    cyl("lock nut", { radius: mm(39), height: mm(21), segs: 6, round: mm(2) }).center([0, mm(base + 16), 0], through),
  ]
  const cap = [
    cyl("lock cap", { radius: mm(23.6), height: mm(3), segs: 48, round: mm(0.6) }).center([0, mm(base + 27), 0], through),
    torus("cap ring", { radius: mm(20), tube: mm(1.1), segs: 48 }).center([0, mm(base + 29), 0], through),
    cyl("cap pin", { radius: mm(6), height: mm(6), segs: 24, round: mm(1.2) }).center([0, mm(base + 31), 0], through),
  ]
  const valve = cyl("valve", { radius: mm(4.2), height: mm(30), segs: 16, round: mm(1) }).center(
    [mm((R - 26) * sind(18)), mm(H - 44), mm((R - 26) * cosd(18))],
    through,
  )
  return group("rim", [
    turned("barrel", [...outside, ...inside, P(R + 2, H + 4), outside[0]], 128).look(barrel), turned("rim lip", lip, 128).look(machined),
    turned("hub", hub, 64).look(satin), star, bolts, group("center lock", lock, { mat: orange, ...through }),
    group("center cap", cap, { mat: dark, ...through }), valve.look(dark),
  ])
}
