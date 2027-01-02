import { center, cluster, icon } from "./screens.js"
import { box, cyl, group, loft, sheet, tube, words } from "livwerk"
import { steps, Z } from "@livwerk/bodywork/body/skins"
import { stitches } from "./stitching.js"
import { WHEEL, DRIVE, SEAT, FLOOR } from "./layout.js"

const o = { float: true, through: true }
const walk = (pts) => {
  const far = pts.reduce((q, p, i) => [...q, i ? q[i - 1] + Math.hypot(...p.map((v, k) => v - pts[i - 1][k])) : 0], [])
  return {
    length: far.at(-1),
    at: (s) => {
      let i = 1
      while (i < far.length - 1 && far[i] < s) i++
      const q = (s - far[i - 1]) / (far[i] - far[i - 1] || 1)
      return pts[i - 1].map((v, k) => v + (pts[i][k] - v) * q)
    },
  }
}
export const sew = (name, pts, up, mat) => {
  const l = walk(pts)
  return stitches(
    name,
    (s, d) => {
      const p = l.at(s)
      return p.map((v, k) => v + up[k] * (d + 0.0004))
    },
    l.length,
    { long: 0.0055, gap: 0.003, r: 0.0008, mat },
  )
}

export const dash = (m, cabin) => {
  const roof = (x, s) => cabin.raycast({ origin: [Math.max(0.004, Math.abs(x)), 3, Z(s)], direction: [0, -1, 0] })?.point[1] ?? 0.84
  const crown = (x, s, y) => Math.min(y, roof(x, Math.max(0.12, s)) - 0.03)

  const H = [0.1, 0.2, 0.3, 0.4, 0.5, 0.58, 0.64, 0.675]
  const X = [
    ...H.slice()
      .reverse()
      .map((x) => -x),
    0,
    ...H,
  ]
  const cowl = (x) => 0.13 + 0.55 * x * x
  const lean = (x) => 0.05 * (x / 0.675) ** 2
  const s1 = (x) => 0.775 - lean(x)
  const s0 = (x) => cowl(x) + 0.03
  const at = (x, q, y, out = 0) => [x, y, Z(s0(x) + (s1(x) - s0(x)) * q + out)]

  const face = [
    [0, 0.795], [0.35, 0.808], [0.7, 0.806], [0.9, 0.794], [0.975, 0.778], [1, 0.752], [0.985, 0.72], [0.955, 0.69], [0.945, 0.65], [0.93, 0.6],
    [0.86, 0.565], [0.7, 0.555],
  ]
  const bent = (rows) =>
    rows.map(([q, y], i) =>
      X.map((x) => {
        const s = s0(x) + (s1(x) - s0(x)) * q
        return [x, y > 0.75 ? crown(x, s, y) : y - Math.max(0, 0.752 - crown(x, s, 0.752)), Z(s)]
      }),
    )
  const upper = sheet("dash top", {
    lines: bent(face.slice(0, 7)).map((path, i) => (i === 5 ? { path, fold: { from: 0, to: 1, round: 0.016 } } : path)),
    fit: 0.003,
    face: "top",
    thick: 0.004,
    mat: m.alcantara,
    float: true,
  })
  const lower = sheet("dash lower", {
    lines: bent([[0.982, 0.7185], ...face.slice(7)]),
    fit: 0.003,
    face: "back",
    thick: 0.004,
    mat: m.leather,
    float: true,
  })
  const band = sheet("dash trim", {
    lines: [[0.978, 0.71], [0.961, 0.695], [0.951, 0.672], [0.945, 0.655]].map(([q, y]) => steps(-0.655, 0.655, 28).map((x) => at(x, q, y, 0.0045))),
    fit: 0.0015,
    face: "back",
    thick: 0.003,
    mat: m.satin,
    float: true,
  })
  const glow = tube("dash ambient light", {
    path: steps(-0.645, 0.645, 60)
      .map((x) => at(Math.abs(x), 0.944, 0.6485, 0.004))
      .map((p, i) => [steps(-0.645, 0.645, 60)[i], p[1], p[2]]),
    radius: 0.0019,
    curve: false,
    mat: m.ambient,
    ...o,
  })
  const seam = sew(
    "dash stitching",
    steps(-0.63, 0.63, 70).map((x) => {
      const p = at(Math.abs(x), 0.992, 0.7345, 0.006)
      return [x, p[1], p[2]]
    }),
    [0, 0.25, -0.97],
    m.stitch,
  )
  const vents = [-0.56, -0.2, 0.2, 0.56].map((x) =>
    group(
      "air vent",
      [
        box("vent frame", { size: [0.118, 0.038, 0.03], round: 0.008 }).look(m.satin),
        box("vent inner", { size: [0.104, 0.026, 0.004], round: 0 })
          .look(m.deep)
          .center([0, 0.019, -0.0142], o),
        ...[-0.0085, 0, 0.0085].map((y) =>
          box("vent slat", { size: [0.102, 0.0018, 0.016], round: 0.0006 })
            .look(m.black)
            .center([0, 0.019 + y, -0.0125], { lean: { back: 14 }, ...o }),
        ),
        box("vent tab", { size: [0.007, 0.013, 0.012], round: 0.002 })
          .look(m.orange)
          .center([0.018, 0.019, -0.018], o),
      ],
      o,
    ).center([x, 0.608, Z(0.717 - lean(Math.abs(x)) + 0.004)], o),
  )
  const hood = loft("cluster hood", {
    sections: [[-0.165, 0.7], [-0.13, 1], [0, 1.08], [0.13, 1], [0.165, 0.7]].map(([x, k]) => ({
      at: [WHEEL.x + x, 0.849, Z(0.765)],
      facing: [1, 0, 0],
      section: [
        [-0.03, 0], [0.12, 0], [0.12, 0.022 * k], [0.05, 0.046 * k], [-0.03, 0.05 * k], [-0.036, 0.042 * k],
      ].map((p, i) => ({ at: p, round: i === 2 ? 0 : 0.004 })),
    })),
    up: [0, 1, 0],
    curve: true,
    mat: m.leather,
    ...o,
  }).fillet([0.004, 0.012, 0.004], [WHEEL.x, 0.8728, Z(0.765) - 0.12])
  const flat = (n, w, h, draw) =>
    group(
      n,
      [
        box(n + " frame", { size: [w + 0.012, h + 0.012, 0.012], round: 0.006 }).look(m.gloss),
        box(n + " face", { size: [w, h, 0.0012], round: 0.0002 }) .look(m.screen) .center([0, h / 2 + 0.006, 0.0063], o),
        draw(m, [0, h / 2 + 0.006, 0.0071]),
      ],
      o,
    )
  const gauges = flat("instrument cluster", 0.25, 0.1, cluster).center([WHEEL.x, 0.768, Z(0.797)], { spin: 180, lean: { front: 12 }, ...o })
  const tablet = flat("center screen", 0.193, 0.255, center).center([0, 0.62, Z(0.82)], { spin: 180, lean: { front: 18 }, ...o })
  const spineOf = [[0.7, 0.56, 0.11], [0.84, 0.49, 0.108], [0.96, 0.405, 0.106], [1.1, 0.36, 0.108], [1.45, 0.362, 0.11], [1.62, 0.35, 0.11]]
  const stack = loft("console slope", {
    sections: spineOf.map(([s, y, w]) => ({
      at: [0, 0.3, Z(s)],
      facing: [0, 0, -1],
      section: [[-w, 0], [w, 0], [w * 0.96, y - 0.3], [-w * 0.96, y - 0.3]].map((p, i) => ({ at: p, round: i > 1 ? 0.018 : 0.002 })),
    })),
    up: [0, 1, 0],
    curve: true,
    mat: m.carbon,
    ...o,
  })
  const topY = (s) => {
    const h = stack.raycast({ origin: [0.012, 2, Z(s)], direction: [0, -1, 0] })
    return h ? h.point[1] : 0.36
  }
  const slope = (s) => Math.atan2(topY(s - 0.012) - topY(s + 0.012), 0.024) * 57.3

  const deck = sheet("console panel", {
    lines: [-0.084, -0.045, 0, 0.045, 0.084].map((x) => steps(0.862, 1.19, 18).map((s) => [x, topY(s) + 0.0035, Z(s)])),
    fit: 0.0015,
    face: "top",
    thick: 0.003,
    mat: m.satin,
    float: true,
  })
  const on = (p, x, s, lift = 0.0035) => p.center([x, topY(s) + lift, Z(s)], { lean: { back: slope(s) }, ...o })
  const keys = ["lift", "wing", "sound", "lamp", "hazard", "lock"].map((sign, i) => {
    const x = [-0.052, 0, 0.052][i % 3]
    const s = 0.915 + Math.floor(i / 3) * 0.042

    return on(
      group(
        "console key",
        [
          box("key base", { size: [0.047, 0.008, 0.031], round: 0.0026 }).look(m.black),
          box("key face", { size: [0.043, 0.0269, 0.0009], round: 0.0002 }) .look(sign === "hazard" ? m.orange : m.screen) .lay("back") .center([0, 0.0083, 0], { spin: 180, ...o }),
          icon(m, sign, [0.043, 0.0269], [0, 0, 0]) .lay("back") .center([0, 0.0089, 0], { spin: 180, ...o }),
        ],
        o,
      ),
      x,
      s,
    )
  })
  const start = on(
    group(
      "start",
      [
        cyl("start base", { radius: 0.026, height: 0.007, round: 0.002, segs: 64 }).look(m.bright),
        cyl("start guard", { radius: 0.0205, height: 0.011, round: 0.003, segs: 64 }).look(m.orange),
        words("start script", { text: "START", size: 0.0085, depth: 0.0008 }) .look(m.white) .lay("back") .center([0, 0.0112, 0], { spin: 180, ...o }),
      ],
      o,
    ),
    0,
    1.028,
  )
  const flick = [-0.054, 0.054].flatMap((x) =>
    [0, 1].map((i) =>
      on(
        group(
          "toggle switch",
          [
            cyl("toggle base", { radius: 0.0085, height: 0.004, segs: 6, round: 0.0006 }).look(m.steel),
            cyl("toggle", { radius: 0.0032, top: 0.0046, height: 0.021, segs: 20, round: 0.0016 }).look(m.bright),
          ],
          o,
        ),
        x + (i ? 0.02 : -0.012) * Math.sign(x),
        1.028,
      ),
    ),
  )
  const tray = on(
    group(
      "phone tray",
      [
        box("phone tray frame", { size: [0.112, 0.006, 0.118], round: 0.003 }).look(m.gloss),
        box("phone tray pad", { size: [0.098, 0.0068, 0.104], round: 0.002 }).look(m.rubber),
      ],
      o,
    ),
    0,
    1.122,
  )
  const rest = sheet("armrest", {
    lines: [-1, -0.92, -0.75, -0.4, 0, 0.4, 0.75, 0.92, 1].map((u) =>
      steps(0, 1, 16).map((v) => {
        const e = Math.min(1, Math.min(v, 1 - v) / 0.09) ** 0.5
        const r = Math.sqrt(Math.max(0, 1 - Math.abs(u) ** 5))

        return [u * 0.1, 0.35 + 0.044 * r * e + 0.004 * Math.sin(Math.PI * v), Z(1.215 + 0.33 * v)]
      }),
    ),
    fit: 0.0015,
    face: "top",
    mat: m.leather,
    float: true,
  })
  const lines = [-0.05, 0.05].map((x) =>
    sew(
      "armrest stitching",
      steps(1.245, 1.515, 20).map((s) => {
        const h = rest.raycast({ origin: [x, 1, Z(s)], direction: [0, -1, 0] })
        return h ? h.point : [x, 0.394, Z(s)]
      }),
      [0, 1, 0],
      m.stitch,
    ),
  )
  return group("dash", [upper, lower, band, glow, seam, vents, hood, gauges, tablet, stack, deck, keys, start, flick, tray, rest, lines], o)
}

const PEDALS = { gas: [DRIVE * 0.29, 0.26, 0.372], brake: [DRIVE * 0.398, 0.272, 0.388], rest: [DRIVE * 0.51, 0.248, 0.382] }
export const pedals = (m) => {
  const pad = (id, n, [x, y, s], w, h) =>
    group(
      id,
      [
        box(n + " face", { size: [w, h, 0.008], round: 0.003 }).look(m.bright),
        ...steps(-1, 1, 4).map((q) =>
          box("pedal grip", { size: [w * 0.82, 0.005, 0.004], round: 0.0015 })
            .center([0, h / 2 + q * h * 0.36, -0.0055], o)
            .look(m.rubber),
        ),
        box("pedal arm", { size: [0.018, y - FLOOR + 0.02, 0.012], round: 0.003 })
          .look(m.black)
          .at([0, h / 2 - (y - FLOOR) - 0.01, 0.012], o),
      ],
      o,
    ).center([x, y - 0.04, Z(s)], { lean: { front: 24 }, ...o })
  const step = group(
    "foot rest",
    [
      box("foot rest face", { size: [0.4, 0.19, 0.008], round: 0.003 }).look(m.satin),
      ...steps(-1, 1, 5).map((q) =>
        box("foot rest grip", { size: [0.34, 0.006, 0.004], round: 0.0015 })
          .center([0, 0.095 + q * 0.066, -0.0055], o)
          .look(m.rubber),
      ),
    ],
    o,
  ).center([-DRIVE * SEAT.x, 0.225, Z(0.375)], { lean: { front: 38 }, ...o })
  const left = group(
    "dead pedal",
    [
      box("dead pedal face", { size: [0.08, 0.17, 0.008], round: 0.003 }).look(m.bright),
      ...steps(-1, 1, 4).map((q) =>
        box("dead pedal grip", { size: [0.064, 0.005, 0.004], round: 0.0015 })
          .center([0, 0.085 + q * 0.06, -0.0055], o)
          .look(m.rubber),
      ),
    ],
    o,
  ).center([PEDALS.rest[0], PEDALS.rest[1] - 0.02, Z(PEDALS.rest[2])], { lean: { front: 34 }, ...o })
  return [pad("gas pedal", "gas pedal", PEDALS.gas, 0.055, 0.15), pad("brake pedal", "brake pedal", PEDALS.brake, 0.085, 0.085), left, step]
}
