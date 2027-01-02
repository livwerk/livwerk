import { assemble, box, cyl, group, panel, plate, sheet, tube } from "livwerk"
import { AXIS, skinX, LOOP, inward, nook, doorThick, duck, sunk } from "./layout.js"
import { Z, steps } from "@livwerk/bodywork/body/skins"
import { sew } from "./dash.js"

const o = { float: true, through: true }
const BELT = 0.842

const low = (() => {
  const l = LOOP.map((p, i) => ({ p, n: inward[i] })).filter(({ p }) => p[1] < BELT)
  const i = l.findIndex((q, k) => k && Math.hypot(q.p[0] - l[k - 1].p[0], q.p[1] - l[k - 1].p[1]) > 0.1)

  return i > 0 ? [...l.slice(i), ...l.slice(0, i)] : l
})()
const inset = (d) =>
  low.map(({ p, n }) => {
    const q = d + (d > 0.015 ? 1.25 * nook(...p) : 0)
    return [p[0] + n[0] * q, p[1] + n[1] * q]
  })
const along = (l) => {
  const far = l.reduce((a, p, i) => [...a, i ? a[i - 1] + Math.hypot(p[0] - l[i - 1][0], p[1] - l[i - 1][1]) : 0], [])
  return (t) => {
    const d = Math.min(1, Math.max(0, t)) * far.at(-1)
    let i = 1
    while (i < l.length - 1 && far[i] < d) i++
    const q = (d - far[i - 1]) / (far[i] - far[i - 1] || 1)
    return l[i - 1].map((v, k) => v + (l[i][k] - v) * q)
  }
}
const coons = (loop, nu, nv) => {
  const near = (s, y) =>
    loop.reduce(
      (b, p, i) => {
        const d = Math.hypot(p[0] - s, p[1] - y)
        return d < b[0] ? [d, i] : b
      },
      [9, 0],
    )[1]
  const a = near(1.4, 0.28)
  const b = near(0.56, 0.3)
  const c = near(0.5, 0.79)

  const back = along(loop.slice(0, a + 1).reverse())
  const foot = along(loop.slice(a, b + 1).reverse())
  const front = along(loop.slice(b, c + 1))
  const top = along([...loop.slice(c), loop[0]])

  const P = { fl: foot(0), bl: foot(1), ft: top(0), bt: top(1) }
  const mix = (p, q, t) => p.map((v, k) => v + (q[k] - v) * t)

  return steps(0, 1, nv).map((v) =>
    steps(0, 1, nu).map((u) => {
      const A = mix(foot(u), top(u), v)
      const B = mix(front(v), back(v), u)
      const D = mix(mix(P.fl, P.bl, u), mix(P.ft, P.bt, u), v)

      return A.map((x, k) => x + B[k] - D[k])
    }),
  )
}
const soft = (t) => {
  const q = Math.min(1, Math.max(0, t))
  return q * q * (3 - 2 * q)
}
const from = (l, more = {}) => ({
  from: "right",
  line: l.map((p) => (Array.isArray(p) ? [Z(p[0]), p[1]] : { ...p, at: [Z(p.at[0]), p.at[1]] })),
  ...more,
})
const round = (l, r) => l.map((p) => ({ at: p, round: r }))

const rimIds = low
  .map((_, i) => i)
  .filter((i) => !(low[i].p[0] > 1.7 && low[i].p[1] > 0.788))
  .slice(1, -1)
const rimOf = (l) => rimIds.map((i) => l[i])

export const doorInner = (m, cabin) => {
  const X = skinX(cabin)
  const taper = (s) => Math.min(1, 0.45 + 0.55 * soft((s - 0.46) / 0.3)) * Math.min(1, 0.6 + 0.4 * soft((1.78 - s) / 0.3))

  const rest = (s, y) => 0.05 * soft((y - 0.44) / 0.115) * soft((0.64 - y) / 0.06) * soft((s - 0.78) / 0.2) * soft((1.6 - s) / 0.16)
  const flat = (s, y) => {
    let a = 0
    for (const [ds, dy, w] of [[0, 0, 2], [0.03, 0, 1], [-0.03, 0, 1], [0, 0.025, 1], [0, -0.025, 1]])
      a += w * X(s + ds, Math.min(0.835, y + dy))
    return a / 6
  }
  const deep = (s, y) => flat(s, y) - Math.max(0.056, doorThick(Math.min(0.83, y)) * taper(s))
  const at = (s, y, d = 0) => [deep(s, y) - rest(s, y) - d, y, Z(s)]

  const lines = [[0.0065, 0.0036], [0.014, 0.0042], [0.025, 0.006], [0.03, 0.023], [0.04, 0.033], [0.055, 0.037], [0.08, 0.04]].map(([d, i], w) =>
    rimOf(low).map(({ p, n }) => {
      const e = i + nook(...p) * (w < 2 ? 0.45 : w < 3 ? 0.85 : 1.25) + (w < 3 ? 0.013 * duck(n, p[1]) : 0)
      const q = [p[0] + n[0] * e, p[1] + n[1] * e]

      return [Math.min(X(...p), X(q[0], Math.min(0.83, q[1]))) - d - (w < 1 ? 0 : sunk(p[1], p[0]) * (w < 2 ? 0.5 : 1)), q[1], Z(q[0])]
    }),
  )
  const last = rimOf(inset(0.042))

  const rim = [
    sheet("door edge", { lines: lines.slice(0, 3), fit: 0.0012, thick: 0.0016, mat: m.paint, float: true }),
    sheet("door channel", {
      lines: [...lines.slice(2), last.map(([s, y]) => [Math.min(X(s, Math.min(0.83, y)) - 0.045, deep(s, y) + 0.004), y, Z(s)])],
      fit: 0.0016,
      thick: 0.0016,
      mat: m.black,
      float: true,
    }),
  ]
  const seal = tube("door seal", {
    path: rimOf(inset(0.0265)).map(([s, y]) => [X(s, Math.min(0.83, y)) - 0.0375 - sunk(y, s), y, Z(s)]),
    radius: 0.0062,
    mat: m.rubber,
    ...o,
  })
  const grid = coons(inset(0.041), 26, 18)
  const base = sheet("door card skin", { lines: grid.map((r) => r.map(([s, y]) => at(s, y))), fit: 0.002, face: "right" })

  const soft2 = round(
    [[0.67, 0.6], [0.75, 0.735], [1.2, 0.752], [1.655, 0.752], [1.615, 0.63], [1.42, 0.505], [0.98, 0.475], [0.76, 0.5]],
    0.03,
  )
  const whole = { gap: 0, hem: 0.008, round: 0.003 }

  const horn = { from: "right", at: [Z(0.725), 0.395], line: 0.07 }
  const card = panel("door card", {
    base: base,
    ...whole,
    outside: [{ ...from(soft2), gap: 0.001, hem: 0.006, round: 0.002 }, { ...horn, gap: 0.001, hem: 0.006, round: 0.001 }],
    mat: m.leather,
    float: true,
  })
  const pad = panel("door pad", { base: base, inside: from(soft2), gap: 0.001, hem: 0.006, round: 0.0025, mat: m.alcantara, float: true })
  const corner = (l, r, n) =>
    l.flatMap((p, i) => {
      const a = l[(i + l.length - 1) % l.length]
      const b = l[(i + 1) % l.length]
      const to = (q) => {
        const d = Math.hypot(q[0] - p[0], q[1] - p[1])
        return [p[0] + ((q[0] - p[0]) * r) / d, p[1] + ((q[1] - p[1]) * r) / d]
      }
      const A = to(a)
      const B = to(b)

      return steps(0, 1, n).map((t) => A.map((v, k) => v * (1 - t) ** 2 + 2 * p[k] * t * (1 - t) + B[k] * t * t))
    })
  const loopAt = (d) => {
    const l = corner(
      soft2.map((p) => p.at),
      0.03,
      5,
    )
    return l.map((p, i) => {
      const a = l[(i + l.length - 1) % l.length]
      const b = l[(i + 1) % l.length]
      const t = [b[0] - a[0], b[1] - a[1]]
      const h = Math.hypot(...t)
      const n = [-t[1] / h, t[0] / h]
      const k = n[0] * (1.16 - p[0]) + n[1] * (0.62 - p[1]) > 0 ? 1 : -1

      return [p[0] + n[0] * d * k, p[1] + n[1] * d * k]
    })
  }
  const ringAt = along([...loopAt(0.012), loopAt(0.012)[0]])
  const thread = sew(
    "door stitching",
    steps(0, 1, 150).map((t) => at(...ringAt(t), 0.0012)),
    [-1, 0, 0],
    m.stitch,
  )

  const strip = loopAt(-0.006).filter(([s, y]) => y < 0.62 || s > 1.64)
  const lit = tube("door ambient light", {
    path: (() => {
      const i = strip.findIndex((p, k) => k && Math.hypot(p[0] - strip[k - 1][0], p[1] - strip[k - 1][1]) > 0.2)
      const l = i > 0 ? [...strip.slice(i), ...strip.slice(0, i)] : strip

      return l.map(([s, y]) => at(s, y, 0.0012))
    })(),
    radius: 0.0018,
    curve: false,
    mat: m.ambient,
    ...o,
  })

  const rail = sheet("door belt line", {
    lines: [0.0, 0.35, 0.7, 1].map((t) =>
      steps(0.745, 1.73, 24).map((s) => {
        const a = at(s, 0.822, -0.002)
        const b = X(s, 0.832) - 0.02

        return [a[0] + (b - a[0]) * t, 0.823 + 0.012 * Math.sin(t * 1.9), Z(s)]
      }),
    ),
    fit: 0.002,
    thick: 0.003,
    mat: m.leather,
    float: true,
  })
  const lever = box("inner release", { size: [0.01, 0.022, 0.075], round: 0.004 })
    .center(at(0.86, 0.69, 0.006), o)
    .look(m.bright)
  const socket = box("release base", { size: [0.006, 0.036, 0.095], round: 0.003 })
    .center(at(0.86, 0.69, 0.001), o)
    .look(m.gloss)

  const mouth = group(
    "speaker",
    [
      cyl("speaker ring", { radius: 0.0695, height: 0.006, round: 0.002 }).look(m.bright),
      cyl("speaker mesh", { radius: 0.0625, height: 0.0075, round: 0.002 }).look(m.mesh),
    ],
    o,
  )
    .lay("right")
    .center(at(0.725, 0.395, -0.001), o)
  const spot = low.reduce((a, q) => (Math.hypot(q.p[0] - 1.69, q.p[1] - 0.6) < Math.hypot(a.p[0] - 1.69, a.p[1] - 0.6) ? q : a))
  const latch = box("door lock", { size: [0.045, 0.075, 0.01], round: 0.003 })
    .center([X(...spot.p) - 0.068, spot.p[1] + spot.n[1] * 0.043, Z(spot.p[0] + spot.n[0] * 0.043)], {
      lean: { back: Math.atan2(spot.n[1], -spot.n[0]) * 57.3 },
      ...o,
    })
    .look(m.steel)

  return { list: [rim, seal, card, pad, thread, lit, rail, lever, socket, mouth, latch], root: [X(0.52, 0.62) - 0.06, 0.62, Z(0.52)] }
}

export const grip = (m, k, skin, out = 0) => {
  const f = { float: true, through: true }
  const back = plate("handle back", {
    outline: [[-0.069, -0.013], [0.069, -0.013], [0.069, 0.013], [-0.069, 0.013]].map((p) => ({ at: p, round: 0.0125 })),
    depth: 0.008,
    round: 0.003,
    mat: m.black,
    ...f,
  }).pin([k * 0.9205, 0.6245, Z(1.4775)], { by: [0, 0, 0], spin: k * 90, ...f })

  const rods = [1.425, 1.53].map((s) =>
    cyl("handle slide", { radius: 0.0055, height: 0.05, segs: 20 })
      .lay("left")
      .center([k * 0.896, 0.6245, Z(s)], f)
      .look(m.steel),
  )
  const well = [
    box("handle well floor", { size: [0.004, 0.05, 0.168], round: 0.001 })
      .look(m.deep)
      .center([k * 0.866, 0.6245, Z(1.4775)], f),
    ...[-1, 1].map((q) =>
      box("handle well lip", { size: [0.05, 0.003, 0.168], round: 0.0008 })
        .look(m.deep)
        .center([k * 0.891, 0.6245 + q * 0.024, Z(1.4775)], f),
    ),
    ...[1.3945, 1.5605].map((s) =>
      box("handle well side", { size: [0.05, 0.05, 0.003], round: 0.0008 })
        .look(m.deep)
        .center([k * 0.891, 0.6245, Z(s)], f),
    ),
  ]
  const slide = group(k > 0 ? "left handle" : "right handle", [skin, back, rods], f)
  return [out ? slide.shift({ [k > 0 ? "left" : "right"]: out }) : slide, group("handle well", well, f)]
}

export const poseDoor = (parts, k, open) => {
  const t = Math.min(1, open / AXIS.by)
  const d = AXIS.push * t * t * (3 - 2 * t)
  const dir = [k * AXIS.dir[0], AXIS.dir[1], AXIS.dir[2]]
  const at = [k * AXIS.at[0], AXIS.at[1], AXIS.at[2]]

  const rod = (n, p) => cyl(n, { radius: 0.0004, height: 0.002, segs: 12 }).lay(dir).center(p, o)
  const own = rod("door axis", at)
  const base = rod(k > 0 ? "left door mount" : "right door mount", [at[0] + k * d, at[1], at[2]])
  const leaf = group(k > 0 ? "left door" : "right door", [...parts, own], o)

  if (!open) return leaf
  return assemble(
    k > 0 ? "left door assembly" : "right door assembly",
    [base, leaf],
    [
      { fix: [base] },
      { hinge: [own.axis, base.axis], seat: [own.tip, base.tip], range: [-90, 90], value: -k * open, name: k > 0 ? "left door" : "right door" },
    ],
    o,
  )
}
