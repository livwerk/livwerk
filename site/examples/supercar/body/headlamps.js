import { box, cosd, group, loft, plate, sind, solid, tube, words } from "livwerk"
import { spline } from "../shape/math.js"
import { steps } from "./skins.js"
import { mesh, grid } from "../shape/strand.js"

const o = { float: true, through: true }
export const lamps = (m, nose) => {
  const skin = (x, y) => {
    const h = nose.raycast({ origin: [x, y, 4], direction: [0, 0, -1] })
    return h ? h.point[2] : 1.9
  }
  const low = spline([[0.437, 0.501], [0.47, 0.489], [0.505, 0.4845], [0.62, 0.4855], [0.74, 0.497], [0.8, 0.52], [0.84, 0.553], [0.874, 0.603]])
  const high = (x) =>
    x < 0.65 ? 0.501 + ((x - 0.437) * 0.055) / 0.213 : x < 0.86 ? 0.556 + ((x - 0.65) * 0.0535) / 0.21 : 0.6095 - (x - 0.86) * 0.32

  const under = (x, y, d) => {
    const h = nose.raycast({ origin: [x, y, 4], direction: [0, 0, -1] })
    return h ? h.point.map((v, i) => v - h.normal[i] * d) : [x, y, 1.9]
  }
  const xs = steps(0.462, 0.853, 34)
  const back = spline([[0.437, 2.18], [0.52, 2.1], [0.62, 2.035], [0.72, 1.96], [0.82, 1.885], [0.88, 1.85]])
  const tall = (x) => Math.max(0, high(x) - low(x))

  const loop = [
    ...xs.map((x) => [x, low(x) + 0.001]),
    ...xs
      .slice()
      .reverse()
      .map((x) => [x, high(x) - 0.001]),
  ]
  const cup = mesh()
  const rows = [0, 0.12, 0.45, 1]
  const deep = (x, z) => Math.min(z - 0.02, back(x))

  grid(
    cup,
    loop.length,
    rows.length - 1,
    (p, q) => {
      const [x, y] = loop[Math.round(p * loop.length) % loop.length]
      const t = rows[Math.round(q * (rows.length - 1))]
      const s = under(x, y, 0.005)
      const mid = (low(x) + high(x)) / 2

      return [s[0] - 0.006 * t, s[1] + (mid - s[1]) * 0.12 * t, s[2] + (deep(x, s[2]) - s[2]) * t]
    },
    (p, q) => [p * 1.1, q * 0.12],
    false,
  )
  grid(
    cup,
    xs.length - 1,
    4,
    (p, q) => {
      const x = xs[Math.round(p * (xs.length - 1))]
      const y = low(x) + tall(x) * (0.03 + 0.94 * q)
      const s = under(x, y, 0.005)
      const mid = (low(x) + high(x)) / 2

      return [s[0] - 0.006, s[1] + (mid - s[1]) * 0.12, deep(x, s[2]) + 0.0005]
    },
    (p, q) => [p * 0.4, q * 0.08],
    false,
  )
  const wall = solid("lamp chamber", { ...cup, crease: 50, mat: m.lampBody, ...o })
  const unit = (x, w, h, i) => {
    const y = (low(x) + high(x)) / 2 - 0.003
    const z = Math.min(...[-1, 0, 1].flatMap((a) => [-1, 1].map((b) => skin(x + a * w * 0.6, y + b * h * 0.75)))) - 0.012
    const oval = (k) =>
      Array.from({ length: 36 }, (_, q) => {
        const c = cosd(q * 10)
        const s = sind(q * 10)
        const r = (Math.abs(c) ** 4.2 + Math.abs(s) ** 4.2) ** (-1 / 4.2)

        return [(w / 2) * k * c * r, (h / 2) * k * s * r]
      })

    const lens = loft("projector lens", {
      sections: [[-0.002, 1], [0.001, 1], [0.006, 0.94], [0.0105, 0.78], [0.013, 0.5], [0.0138, 0.2]].map(([d, k]) => ({ at: [0, 0, d], facing: [0, 0, 1], section: oval(k) })),
      up: [0, 1, 0],
      mat: m.lampLens,
      ...o,
    })
    const bezel = plate("lens ring", { outline: oval(1.2), depth: 0.025, round: 0.002, holes: [oval(1.035)], mat: m.satin, ...o }).pin(
      [0, 0, -0.0105],
      { by: [0, 0, 0] },
    )
    const tray = plate("reflector bowl", { outline: oval(1.02), depth: 0.003, round: 0, mat: m.chrome, ...o }).pin([0, 0, -0.02], { by: [0, 0, 0] })

    const chip = [-0.28, 0, 0.28].map((q) =>
      box("emitter", { size: [w * 0.25, h * 0.52, 0.003], round: 0.0006 })
        .look(m.beam)
        .center([w * q, 0, -0.0145], o),
    )
    const case2 = loft("projector housing", {
      sections: [[-0.0215, 1.15], [-0.032, 1.08], [-0.064, 0.8]].map(([d, k]) => ({ at: [0, 0, d], facing: [0, 0, 1], section: oval(k) })),
      up: [0, 1, 0],
      mat: m.black,
      ...o,
    })

    const fins = steps(-1, 1, 4).map((q) =>
      box("heat sink", { size: [w * 1.3, 0.0016, 0.03], round: 0.0004 })
        .look(m.satin)
        .center([0, q * h * 0.44, -0.042], o),
    )
    return group("projector" + (i + 1), [lens, bezel, tray, chip, case2, fins], o).pin([x, y, z], { by: [0, 0, 0], spin: 5 })
  }
  const units = [[0.592, 0.052, 0.03], [0.672, 0.06, 0.036], [0.757, 0.062, 0.04]].map(([x, w, h], i) => unit(x, w, h, i))
  const bar = (n, line, w, t, mat, d) => {
    const S = steps(line[0], line[1], 70)
    const g = mesh()
    const at = (x, q, e) => under(x, line[2](x) - q * w * line[3] * Math.min(1, tall(x) / 0.034), d + e)

    grid(
      g,
      S.length - 1,
      4,
      (p, j) => {
        const x = S[Math.round(p * (S.length - 1))]
        const [q, e] = [[0, 0], [1, 0], [1, t], [0, t], [0, 0]][Math.round(j * 4)]

        return at(x, q, e)
      },
      (p, q) => [p * 0.4, q * 0.03],
      line[3] < 0,
    )
    for (const [x, f] of [[S[0], line[3] < 0], [S.at(-1), line[3] > 0]]) {
      const b = g.pos.length
      ;[[0, 0], [1, 0], [1, t], [0, t]].forEach(([q, e]) => {
        g.pos.push(at(x, q, e))
        g.uv.push([q * 0.01, e])
      })
      g.tris.push(
        ...(f
          ? [[b, b + 1, b + 2], [b, b + 2, b + 3]]
          : [[b, b + 2, b + 1], [b, b + 3, b + 2]]),
      )
    }
    return solid(n, { ...g, crease: 40, mat, float: true, through: true })
  }
  const drl = bar("daylight strip", [0.484, 0.85, (x) => high(x) - Math.min(0.0062, tall(x) * 0.2), 1], 0.006, 0.0035, m.drl, 0.0085)
  const hood = bar("daylight base", [0.478, 0.852, (x) => high(x) - Math.min(0.0035, tall(x) * 0.1), 1], 0.0125, 0.002, m.lampBody, 0.0145)

  const foot = bar("turn strip", [0.505, 0.8, (x) => low(x) + 0.0058, -1], 0.0028, 0.0028, m.turn, 0.0085)
  const shelf = steps(0, 1, 3).map((t) =>
    tube("lamp shelf", {
      path: steps(0.5 + 0.02 * t, 0.83 - 0.012 * t, 24).map((x) => {
        const p = under(x, low(x) + 0.006, 0.016)
        return [x, p[1] + 0.002 + 0.0035 * t, p[2] - 0.018 * (t * 3 + 0.4) * Math.min(1, (x - 0.46) / 0.12)]
      }),
      radius: 0.0011,
      curve: false,
      mat: m.satin,
      ...o,
    }),
  )
  const half = group("left headlamp", [wall, units, drl, hood, foot, shelf], o)
  const tag = (k) => {
    const p = under(0.548, 0.5025, 0.02)
    return words("lamp script", { text: "TRACK C", size: 0.0075, depth: 0.0008 })
      .look(m.bright)
      .pin([k * p[0], p[1], p[2]], { by: [0, 0.004, 0], spin: k * 26, lean: { back: 30 }, ...o })
  }

  return [half, half.clone("right headlamp").mirror(), tag(1), tag(-1)]
}
