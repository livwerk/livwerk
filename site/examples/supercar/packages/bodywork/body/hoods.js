import { assemble, both, box, cosd, cyl, group, panel, sheet, sind, slab, tube, words } from "livwerk"
import * as L from "./seams.js"
import { Z, steps } from "./skins.js"
import { inset as inner } from "../shape/outline.js"

const o = { float: true, through: true }
export const REAR = { at: [0, 1.2, Z(1.8)], open: 48, strut: { x: 0.485, body: [2.43, 0.885], lid: [2.04, 0.998] } }
export const FRONT = { at: [0, 0.545, Z(-1.085)], open: 45 }
const line = (l) => l.line.map((p) => (Array.isArray(p) ? p : p.at))
const even = (pts, n) => {
  const all = [...pts, pts[0]]
  const far = [0]

  for (let i = 1; i < all.length; i++) far.push(far[i - 1] + Math.hypot(all[i][0] - all[i - 1][0], all[i][1] - all[i - 1][1]))
  return Array.from({ length: n }, (_, k) => {
    const d = (far.at(-1) * k) / n
    let i = 1
    while (far[i] < d) i++
    const t = (d - far[i - 1]) / (far[i] - far[i - 1] || 1)
    return all[i - 1].map((v, j) => v + (all[i][j] - v) * t)
  })
}
const calm = (l, times) => {
  for (let q = 0; q < times; q++)
    l = l.map((p, i) => {
      const a = l[(i + l.length - 1) % l.length]
      const b = l[(i + 1) % l.length]

      return p.map((v, j) => v * 0.5 + (a[j] + b[j]) * 0.25)
    })
  return l
}
export const drop = (skin) => {
  const memo = new Map()
  return (x, z) => {
    const k = x.toFixed(3) + "," + z.toFixed(3)
    if (!memo.has(k)) memo.set(k, skin.raycast({ origin: [Math.abs(x) < 0.003 ? 0.003 : x, 3, z], direction: [0, -1, 0] })?.point[1])
    return memo.get(k)
  }
}

const gutter = (n, m, Y, outline, floor, { inset = 0.003, wide = 0.02, soft = 0, count = 120 } = {}) => {
  const loop = calm(even(outline, count), soft)
  const rows = [
    [inset, 0.026, 0], [inset + 0.001, 0.041, 0], [inset + 0.012, 0.047, 0], [inset + wide * 0.8, 0.055, 0], [inset + wide, 0, 1],
  ].map(([d, down, deep]) =>
    inner(loop, d).map(([x, z], i) => {
      const top = Y(...inner(loop, 0.012)[i]) ?? 0.9
      return [x, deep ? floor(x, z) : top - down, z]
    }),
  )
  const shut = rows.map((r) => [...r, r[0]])

  const wall = sheet(n + "surround", { lines: shut, through: false, fit: 0.008, thick: 0.0018, mat: m.black, float: true })
  const pad = inner(loop, inset + 0.0085).map(([x, z], i) => [x, (Y(...inner(loop, 0.012)[i]) ?? 0.9) - 0.041, z])

  return [
    wall,
    tube(n + "seal", {
      path: pad,
      section: Array.from({ length: 8 }, (_, i) => [0.0058 * cosd(i * 45), 0.0058 * sind(i * 45)]),
      loop: true,
      curve: false,
      mat: m.rubber,
      ...o,
    }),
  ]
}
const strutPart = (n, m, at, d, rod) =>
  group(
    n,
    rod
      ? [
        tube("strut rod", { path: [at(0.01), at(0.232)], radius: 0.0042, mat: m.steel, ...o }),
        cyl("strut piston", { radius: 0.0068, height: 0.004, round: 0.001 }).lay(d).center(at(0.23), o).look(m.steel),
        cyl("strut ball", { radius: 0.0085, height: 0.016, round: 0.003 }).lay("left").center(at(0), o).look(m.steel),
      ]
      : [
        tube("strut tube", { path: [at(0.02), at(0.255)], radius: 0.0095, mat: m.black, ...o }),
        cyl("strut collar", { radius: 0.0105, height: 0.008, round: 0.0015 }).lay(d).center(at(0.252), o).look(m.orange),
        cyl("strut ball", { radius: 0.0085, height: 0.016, round: 0.003 }).lay("left").center(at(0), o).look(m.steel),
      ],
    o,
  )
export const strut = (n, m, S) =>
  both((_, k) => {
    const a = [k * S.x, S.body[1], Z(S.body[0])]
    const b = [k * S.x, S.lid[1], Z(S.lid[0])]
    const l = Math.hypot(...a.map((v, i) => b[i] - v))
    const d = a.map((v, i) => (b[i] - v) / l)

    return group(
      n,
      [
        strutPart(n + " lower", m, (t) => a.map((v, i) => v + d[i] * t), d),
        strutPart(n + " upper", m, (t) => b.map((v, i) => v - d[i] * t), d, true),
      ],
      o,
    )
  })
export const lift = (n, parts, S, open) => {
  const rod = (q) => cyl(q, { radius: 0.0004, height: 0.002, segs: 12 }).lay("left").center(S.at, o)
  const own = rod(n + " axis")
  const base = rod(n + " base")
  const leaf = group(n, [...parts, own], o)

  return open
    ? assemble(n + " assembly", [base, leaf], [{ fix: [base] }, { hinge: [own.axis, base.axis], range: [-200, 200], value: open, name: n }], o)
    : leaf
}

export const rearLid = (m, b, k, roofTail, frit) => {
  const Y = drop(k.deck)
  const frame = panel("engine cover frame", {
    base: k.deck,
    inside: { from: "top", line: calm(inner(even(line(L.lidIn), 120), 0.027), 3), curve: true, gap: 0, hem: 0.01, round: 0.003 },
    outside: [{ ...L.rearGlass, gap: 0.004, hem: 0.01, round: 0.003 }],
    thick: 0.002,
    mat: m.carbon,
    float: true,
  }).shift({ down: 0.0145 })

  const clasp = group(
    "cover latch",
    [
      box("latch plate", { size: [0.05, 0.004, 0.03], round: 0.0015 }).look(m.steel),
      tube("latch loop", { path: [[-0.014, 0, 0], [-0.014, -0.022, 0], [0.014, -0.022, 0], [0.014, 0, 0]], radius: 0.0035, curve: false, mat: m.steel, ...o }),
    ],
    o,
  ).center([0, Y(0.004, Z(2.545)) - 0.032, Z(2.542)], o)
  const ball = both((_, q) =>
    box("strut ear", { size: [0.012, 0.05, 0.026], round: 0.004 })
      .look(m.steel)
      .center([q * (REAR.strut.x + 0.014), REAR.strut.lid[1] + 0.016, Z(REAR.strut.lid[0])], o),
  )
  return [b.lid, b.rearGlass, ...frit, ...roofTail, frame, clasp, ball]
}
export const rearBay = (m, k) => {
  const Y = drop(k.deck)
  const hinge = both((_, q) =>
    box("cover hinge", { size: [0.06, 0.026, 0.014], round: 0.004 })
      .look(m.satin)
      .center([q * 0.34, Y(0.34, Z(1.835)) - 0.07, Z(1.828)], o),
  )
  return group(
    "rear bay",
    [
      hinge,
      ...gutter(
        "engine bay ",
        m,
        Y,
        line(L.lidIn),
        (x, z) => (Y(Math.sign(x || 1) * Math.min(0.5, Math.abs(x)), Math.min(Z(1.86), Math.max(Z(2.55), z))) ?? 0.95) - 0.09,
        { wide: 0.026 },
      ),
    ],
    o,
  )
}

const round4 = (w, d, r, n = 7) =>
  [[1, 1], [-1, 1], [-1, -1], [1, -1]].flatMap(([a, b], i) =>
    steps(0, 90, n).map((t) => {
      const q = i * 90 + t
      return [a * (w / 2 - r) + r * cosd(q), b * (d / 2 - r) + r * sind(q)]
    }),
  )
const TRUNK = { w: 0.68, d: 0.4, s: 0.0, floor: 0.245 }
const frontOutline = (seam, foot) => {
  const l = line(seam.lid).slice(0, 16)
  const side = l.at(-1)[0]
  const right = [
    ...l,
    ...foot
      .filter(([x]) => x < side - 0.02)
      .reverse()
      .map(([x, s]) => [x, Z(s + 0.004)]),
  ]

  return [
    ...right,
    ...right
      .slice(1, -1)
      .reverse()
      .map(([x, z]) => [-x, z]),
  ]
}
export const frontLid = (m, b, k) => {
  const frame = panel("hood frame", {
    base: k.car,
    inside: { ...b.seam.lid, gap: 0.054, hem: 0.01, round: 0.003 },
    outside: [{ ...L.house, gap: 0.064, hem: 0.01, round: 0.003 }, { ...L.vent, gap: 0.012, hem: 0.012, round: 0.003 }],
    thick: 0.002,
    mat: m.carbon,
    float: true,
  }).shift({ down: 0.0145 })
  const Y = drop(k.car)
  const hook = box("hood latch", { size: [0.05, 0.02, 0.012], round: 0.003 })
    .look(m.steel)
    .center([0, Y(0.004, Z(-0.04)) - 0.034, Z(-0.04)], o)

  return [b.hood, b.ventNet, frame, hook]
}
export const frontBay = (m, b, k, foot) => {
  const Y = drop(k.car)
  const low = (x, z) => (Y(Math.sign(x || 1) * Math.min(0.56, Math.abs(x)), Math.min(Z(-0.9), Math.max(Z(0.05), z))) ?? 0.7) - 0.078
  const outline = frontOutline(b.seam, foot)

  const base = sheet("front tray skin", {
    lines: steps(-0.6, 0.6, 16).map((x) => steps(-1.05, 0.4, 22).map((s) => [x, low(x, Z(s)), Z(s)])),
    fit: 0.002,
    face: "top",
  })
  const box4 = round4(TRUNK.w, TRUNK.d, 0.06).map(([x, z]) => [x, z + Z(TRUNK.s)])
  const trunkLine = { from: "top", line: box4 }

  const tray = panel("front tray", {
    base: base,
    inside: { from: "top", line: inner(outline, 0.012) },
    gap: 0,
    hem: 0.004,
    round: 0.002,
    thick: 0.002,
    outside: [{ ...L.vent, gap: 0.006, hem: 0.11, round: 0.006 }, { ...trunkLine, gap: 0, hem: 0.03, round: 0.006 }],
    mat: m.carbon,
    float: true,
  })
  const shrink = (d) => round4(TRUNK.w - d * 2, TRUNK.d - d * 2, 0.055).map(([x, z]) => [x, z + Z(TRUNK.s)])
  const rows = [[0.001, null], [0.004, 0.5], [0.01, 0.32], [0.022, 0.265], [0.05, TRUNK.floor + 0.004]].map(([d, y]) => {
    const l = shrink(d).map(([x, z]) => [x, y ?? low(x, z) - 0.022, z])
    return [...l, l[0]]
  })

  const tub = sheet("trunk", { lines: rows, through: false, fit: 0.003, thick: 0.003, mat: m.velour, float: true })
  const floor = slab("trunk floor", { outline: shrink(0.03), depth: 0.008, round: 0.001, mat: m.velour, ...o }).shift({ up: TRUNK.floor })

  const lip = tube("trunk edging", {
    path: shrink(-0.004).map(([x, z]) => [x, low(x, z) + 0.0015, z]),
    section: Array.from({ length: 8 }, (_, i) => [0.005 * cosd(i * 45), 0.005 * sind(i * 45)]),
    loop: true,
    curve: false,
    mat: m.rubber,
    ...o,
  })
  const plaque = group(
    "trunk plaque",
    [
      box("plaque blank", { size: [0.15, 0.03, 0.002], round: 0.0008 }).look(m.satin),
      words("trunk script", { text: "TRACK C", size: 0.017, depth: 0.0012 }).look(m.stitch).center([0, 0.015, 0.0014], o),
    ],
    o,
  ).center([0, 0.42, Z(TRUNK.s + TRUNK.d / 2 - 0.018)], { spin: 0, ...o })
  const core = box("vent radiator", { size: [1.0, 0.012, 0.52], round: 0 })
    .look(m.radiator)
    .center([0, low(0.3, Z(-0.55)) - 0.13, Z(-0.55)], { lean: { front: 8 }, ...o })
  const bar = [
    tube("tower brace", { path: [-0.5, 0.5].map((x) => [x, low(x, Z(-0.255)) + 0.02, Z(-0.255)]), radius: 0.011, mat: m.satin, ...o }),
    ...[-0.5, 0.5].map((x) =>
      box("brace mount", { size: [0.05, 0.03, 0.045], round: 0.005 })
        .look(m.cast)
        .center([x, low(x, Z(-0.255)) + 0.008, Z(-0.255)], o),
    ),
  ]
  const cap = (n, x, s, mat, r) =>
    group(
      n,
      [
        cyl("reservoir neck", { radius: r * 0.86, height: 0.014, segs: 40 }).look(m.black),
        cyl("tank cap", { radius: r, height: 0.016, segs: 14, round: 0.003 }).look(mat).center([0, 0.02, 0], o),
      ],
      o,
    ).center([x, low(x, Z(s)) + 0.012, Z(s)], o)
  const caps = [
    cap("brake fluid", -0.47, 0.03, m.orange, 0.024), cap("washer fluid", 0.47, 0.03, m.bright, 0.026), cap("coolant", 0.47, -0.1, m.black, 0.022),
  ]
  const bolts = both((_, q) =>
    [[0.08, -0.82], [0.32, -0.8], [0.09, -0.3], [0.42, -0.2], [0.4, 0.2]].map(([x, s]) =>
      cyl("tray clip", { radius: 0.007, height: 0.005, segs: 24, round: 0.0014 })
        .look(m.steel)
        .center([q * x, low(x, Z(s)) + 0.002, Z(s)], o),
    ),
  )

  return group(
    "front bay",
    [
      gutter("front bay ", m, Y, outline, low, { inset: 0.003, wide: 0.024, soft: 5, count: 200 }), tray, tub, floor, lip, plaque, core, bar, caps,
      bolts,
    ],
    o,
  )
}
