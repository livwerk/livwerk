import { both, box, cosd, cyl, group, loft, plate, sind, torus, tube } from "livwerk"
import { icon } from "./screens.js"
import { WHEEL } from "./layout.js"
import { steps } from "@livwerk/bodywork/body/skins"
import { stitches } from "./stitching.js"

const o = { float: true, through: true }
const [A, B] = WHEEL.half
const edge = (t) => {
  const c = cosd(t)
  const s = sind(t)
  const p = 2.7
  const r = (Math.abs(c) ** p + Math.abs(s) ** p) ** (-1 / p)

  return [(A - 0.0125) * c * r, (B - 0.011) * s * r * (s < 0 ? 0.94 : 1), 0]
}

const bell = (x) => Math.exp(-x * x)
const fold = (t) => Math.abs(((t + 540) % 360) - 180)
const side = (t) => Math.min(fold(t), Math.abs(180 - fold(t)))

const fat = (t) => {
  const d = side(t)
  const up = sind(t) > 0

  return [
    0.0104 + 0.0042 * bell(d / 34) + (up ? 0.0048 * bell((d - 33) / 9) : 0), 0.0128 + 0.0044 * bell(d / 36) + (up ? 0.0026 * bell((d - 33) / 9) : 0),
  ]
}
const RING = Array.from({ length: 20 }, (_, i) => {
  const a = i * 18
  return [0.01 * cosd(a), 0.01 * sind(a)]
})

export const steering = (m) => {
  const arc = (n, a, b, mat, k = 1) => {
    const T = steps(a, b, Math.max(4, Math.round((b - a) / 3)))
    return tube(n, { path: T.map(edge), section: RING, scale: T.map((t) => fat(t).map((v) => v * 100 * k)), up: [0, 0, 1], curve: false, mat, ...o })
  }
  const rim = [
    arc("left grip", -40, 44, m.perf),
    arc("right grip", 136, 220, m.perf),
    arc("rim top", 44, 136, m.suede),
    arc("rim bottom", 220, 320, m.suede),
    ...[44, 136, 220, 320].map((t) => arc("rim seam", t - 1.6, t + 1.6, m.leather, 1.035)),
  ]
  const inner = (a, b) => {
    const T = steps(a, b, 60)
    const pts = T.map((t) => {
      const p = edge(t)
      const l = Math.hypot(p[0], p[1])
      const r = fat(t)[0]

      return [p[0] * (1 - r / l), p[1] * (1 - r / l), 0]
    })
    const far = pts.reduce((q, p, i) => [...q, i ? q[i - 1] + Math.hypot(p[0] - pts[i - 1][0], p[1] - pts[i - 1][1]) : 0], [])

    return {
      length: far.at(-1),
      at: (s, lift) => {
        let i = 1
        while (i < far.length - 1 && far[i] < s) i++
        const q = (s - far[i - 1]) / (far[i] - far[i - 1] || 1)
        const p = pts[i - 1].map((v, k) => v + (pts[i][k] - v) * q)
        const l = Math.hypot(p[0], p[1])

        return [p[0] * (1 - lift / l), p[1] * (1 - lift / l), -0.003]
      },
    }
  }
  const sewn = [[-38, 42], [138, 218], [46, 134], [222, 318]].map(([a, b]) => {
    const l = inner(a, b)
    return stitches("rim stitching", (s, d) => l.at(s, d + 0.0004), l.length, { long: 0.0048, gap: 0.0028, r: 0.0007, mat: m.stitch })
  })
  const mark = box("center mark", { size: [0.012, 0.0235, 0.0275], round: 0.004 })
    .center([0, B - 0.011, 0], o)
    .look(m.orange)
  const blade = both((_, k) =>
    plate("wheel spoke", {
      outline: [[0.046, 0.038], [0.1, 0.034], [0.153, 0.03], [0.155, -0.012], [0.118, -0.034], [0.05, -0.04]].map(([x, y], i) => ({ at: [k * x, y], round: [0.004, 0.02, 0.004, 0.006, 0.014, 0.004][i] })),
      depth: 0.01,
      round: 0.003,
      mat: m.satin,
      ...o,
    }).pin([0, 0, 0.011], { by: [0, 0, 0] }),
  )
  const pod = both((_, k) =>
    plate("button pod", {
      outline: [[0.066, 0.027], [0.137, 0.022], [0.138, -0.008], [0.11, -0.026], [0.066, -0.028]].map(([x, y]) => ({ at: [k * x, y], round: 0.006 })),
      depth: 0.008,
      round: 0.002,
      mat: m.gloss,
      ...o,
    }).pin([0, 0, 0.0035], { by: [0, 0, 0] }),
  )
  const low = both((_, k) =>
    plate("lower spoke", {
      outline: [[0.014, -0.042], [0.032, -0.042], [0.024, -0.14], [0.012, -0.14]].map(([x, y]) => ({ at: [k * x, y], round: 0.004 })),
      depth: 0.01,
      round: 0.003,
      mat: m.satin,
      ...o,
    }).pin([0, 0, 0.011], { by: [0, 0, 0] }),
  )
  const hub = loft("wheel hub", {
    sections: [[0.02, 0.94], [0.006, 1], [-0.006, 0.98], [-0.014, 0.86], [-0.018, 0.6]].map(([z, k]) => ({
      at: [0, -0.002, z],
      facing: [0, 0, 1],
      section: [[-0.058, 0.043], [0.058, 0.043], [0.05, -0.047], [-0.05, -0.047]].map(([x, y]) => ({ at: [x * k, y * k], round: 0.024 * k })),
    })),
    up: [0, 1, 0],
    mat: m.leather,
    ...o,
  })
  const crest = group(
    "hub badge",
    [
      torus("badge ring", { radius: 0.0135, tube: 0.0011 }).lay("back").center([0, 0, 0], o).look(m.bright),
      ...[-0.0048, 0.0012, 0.0072].map((y, i) =>
        plate("hub chevron", {
          outline: [
            [-0.0085 + i * 0.0012, y - 0.0012], [0, y - 0.0052], [0.0085 - i * 0.0012, y - 0.0012], [0.0085 - i * 0.0012, y + 0.0014],
            [0, y - 0.0026], [-0.0085 + i * 0.0012, y + 0.0014],
          ],
          depth: 0.0014,
          round: 0.0003,
          mat: i === 1 ? m.orange : m.bright,
          ...o,
        }).pin([0, 0, 0], { by: [0, 0, 0] }),
      ),
    ],
    o,
  ).center([0, -0.002, -0.0186], o)
  const button = (x, y, sign) =>
    group(
      "wheel button",
      [
        box("key cap", { size: [0.0175, 0.0145, 0.005], round: 0.0022 }).look(m.black),
        box("key face", { size: [0.0142, 0.0142, 0.0008], round: 0.0002 }) .look(["mode", "pit"].includes(sign) ? m.orange : m.screen) .center([0, 0.00725, 0.0027], o),
        icon(m, sign, [0.0142, 0.0142], [0, 0.00725, 0.0032]),
      ],
      o,
    ).center([x, y, -0.0025], { spin: 180, ...o })
  const spots = [[0.083, 0.0125], [0.1035, 0.0115], [0.083, -0.0105], [0.1035, -0.0095]]
  const keys = [
    ...spots.map(([x, y], i) => button(-x, y, ["phone", "louder", "beam", "softer"][i])),
    ...spots.map(([x, y], i) => button(x, y, ["mode", "radio", "pit", "wipe"][i])),
  ]

  const dials = both((_, k) =>
    cyl("dial", { radius: 0.0085, height: 0.011, segs: 28, round: 0.0014 })
      .lay("back")
      .center([k * 0.126, 0.007, -0.004], o)
      .look(m.bright),
  )
  const at = [WHEEL.x, WHEEL.y, 1.35 - WHEEL.s]
  const tilt = { lean: { front: WHEEL.tilt } }

  const wheel = group("steering wheel", [rim, sewn, mark, blade, pod, low, hub, crest, keys, dials], o)
  const flap = (k) =>
    group(
      k > 0 ? "left paddle" : "right paddle",
      [
        plate("shift paddle", {
          outline: [
            [0.05, 0.03], [0.108, 0.078], [0.132, 0.08], [0.143, 0.05], [0.14, -0.034], [0.128, -0.05], [0.106, -0.046], [0.05, -0.02],
          ].map(([x, y]) => ({ at: [k * x, y], round: 0.008 })),
          depth: 0.0042,
          round: 0.0015,
          mat: m.carbon,
          ...o,
        }).pin([0, 0, 0.04], { by: [0, 0, 0] }),
        box("paddle mark", { size: [0.014, 0.0026, 0.001], round: 0.0003 })
          .look(m.orange)
          .center([k * 0.124, 0.062, 0.0374], o),
        ...(k > 0
          ? [box("paddle mark upright", { size: [0.0026, 0.014, 0.001], round: 0.0003 }) .look(m.orange) .center([k * 0.124, 0.062, 0.0374], o)]
          : []),
      ],
      o,
    )
  const c = cosd(WHEEL.tilt)
  const s = sind(WHEEL.tilt)
  const to = (d) => [at[0], at[1] - s * d, at[2] + c * d]

  const column = [
    cyl("column shroud", { radius: 0.045, top: 0.036, height: 0.13, round: 0.006 }).lay([0, s, -c]).center(to(0.14), o).look(m.leather),
    cyl("steering column", { radius: 0.02, height: 0.22 }).lay([0, s, -c]).center(to(0.25), o).look(m.steel),
    ...[1, -1].map((k) =>
      tube("light stalk", {
        path: [[k * 0.03, 0.0, 0.09], [k * 0.09, 0.006, 0.085], [k * 0.13, 0.01, 0.075]].map(([x, y, z]) => [at[0] + x, at[1] + y * c - z * s, at[2] + z * c + y * s]),
        radius: 0.0055,
        mat: m.black,
        ...o,
      }),
    ),
  ]
  return {
    wheel: wheel.pin(at, { by: [0, 0, 0], ...tilt, ...o }),
    paddles: [1, -1].map((k) => flap(k).pin(at, { by: [0, 0, 0], ...tilt, ...o })),
    column: group("column", column, o),
  }
}
