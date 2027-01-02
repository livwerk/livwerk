import { both, box, cosd, cyl, group, plate, sheet, sind, tube } from "livwerk"
import { arcCurve } from "@livwerk/bodywork/shape/math"
import { steps, Z } from "@livwerk/bodywork/body/skins"
import { honeycomb, slab2 } from "@livwerk/bodywork/body/honeycomb"

const ease = (a, b, x) => {
  const t = Math.min(1, Math.max(0, (x - a) / (b - a)))
  return t * t * (3 - 2 * t)
}
const edge = arcCurve([
  [0, -1.13], [0.15, -1.129], [0.3, -1.122], [0.44, -1.1], [0.6, -1.045], [0.78, -0.925], [0.92, -0.75], [0.985, -0.575], [0.999, -0.41],
])
const high = (x) => 0.098 + 0.015 * (1 - ease(0.3, 0.46, Math.abs(x)))
const lipAt = (l, t, up = 0) => {
  const [x, s] = edge.at(Math.abs(l))
  const k = l < 0 ? -1 : 1
  const d = [-x * 0.9, -0.25 - s]
  const n = Math.hypot(...d)

  return [k * (x + (d[0] / n) * t), high(x) + up, Z(s + (d[1] / n) * t)]
}
const lerp3 = (a, b, t) => a.map((v, i) => v + (b[i] - v) * t)

export const noseKit = (m, nose) => {
  const L = edge.length
  const across = steps(-L, L, 84)
  const on = (x, y, d = 0) => {
    const h = nose.raycast({ origin: [x, y, 4], direction: [0, 0, -1] })
    return [x, y, (h ? h.point[2] : Z(-0.7)) - d]
  }

  const blade = sheet("splitter", {
    lines: [0, 0.02, 0.05, 0.09, 0.15, 0.22, 0.3, 0.38].map((t) =>
      across.map((l) => lipAt(l, t * (1 - 0.74 * ease(L * 0.66, L * 0.97, Math.abs(l))), 0.018)),
    ),
    fit: 0.0007,
    face: "top",
    thick: 0.016,
    mat: m.carbon,
    float: true,
  })
  const stripe = tube("splitter pinstripe", {
    path: steps(-L, L, 140).map((l) => lipAt(l, -0.0012, 0.0095)),
    section: [[-0.003, -0.0055], [0.003, -0.0055], [0.003, 0.0055], [-0.003, 0.0055]],
    up: [0, 1, 0],
    curve: false,
    mat: m.orange,
    float: true,
    through: true,
  })
  const A = on(0.363, 0.31, 0.004)
  const B = [0.468, 0.112, Z(-1.0)]
  const D1 = [0.474, 0.338, A[2] - 0.17]
  const D2 = [0.568, 0.162, Z(-0.79)]
  const sideTop = [[0.585, 0.376], [0.72, 0.404], [0.803, 0.404]]

  const vane = both((_, k) => {
    const rows = steps(0, 1, 4).map((t) => {
      const f = lerp3(A, B, t)
      const r = lerp3(D1, D2, t)

      return steps(0, 1, 5).map((q) => {
        const p = lerp3(f, r, q)
        return [k * (p[0] - 0.006 * Math.sin(Math.PI * q)), p[1], p[2]]
      })
    })
    return sheet("duct vane", { lines: k > 0 ? rows : rows.slice().reverse(), through: true, thick: 0.011, mat: m.carbon, float: true })
  })
  const rim = both((_, k) =>
    tube("vane edge", {
      path: steps(0, 1, 6).map((t) => {
        const p = lerp3(A, B, t)
        return [k * (p[0] - 0.004), p[1], p[2] + 0.002]
      }),
      radius: 0.0042,
      curve: false,
      mat: m.bright,
      float: true,
      through: true,
    }),
  )
  const lintel = both((_, k) => {
    const top = [[0.363, 0.316], [0.474, 0.35], [0.6, 0.386], [0.735, 0.407], [0.79, 0.405]]
    const rows = [0.009, 0.08, 0.15].map((d) =>
      top.map(([x, y], i) => {
        const p = on(x, y - 0.004, d)
        return [k * p[0], y - d * 0.16, p[2]]
      }),
    )

    return sheet("mouth lintel", { lines: k > 0 ? rows : rows.slice().reverse(), through: true, thick: 0.004, mat: m.carbon, float: true })
  })
  const shelf = both((_, k) => {
    const f = [[0.468, 0.114, -1.0], [0.62, 0.114, -0.955], [0.76, 0.114, -0.86], [0.868, 0.114, -0.72]]
    const r = [[0.566, 0.164, -0.795], [0.66, 0.166, -0.735], [0.76, 0.168, -0.67], [0.842, 0.168, -0.6]]

    const rows = [0, 0.18, 0.5, 0.82, 1].map((t) =>
      f.map((p, i) => {
        const q = lerp3(p, r[i], t)
        return [k * q[0], 0.117 + (q[1] - 0.114) * (0.25 * t + 0.75 * t * t), Z(q[2])]
      }),
    )
    return sheet("mouth shelf", { lines: k > 0 ? rows : rows.slice().reverse(), fit: 0.0015, face: "top", thick: 0.004, mat: m.carbon, float: true })
  })
  const centre = honeycomb("center mesh", {
    outline: [[-0.49, 0.112], [0.49, 0.112], [0.4, 0.322], [-0.4, 0.322]],
    mat: m.mesh,
    w: 0.038,
    h: 0.0215,
    lean: 0.32,
    rim: 0.006,
  })
    .bend({ back: 10 })
    .pin([0, 0, Z(-0.885)], { by: [0, 0, 0], float: true, through: true })
  const side = both((_, k) => {
    const a = [0.468, -0.8]
    const b = [0.845, -0.575]
    const turn = (Math.atan2(b[1] - a[1], b[0] - a[0]) * 180) / Math.PI
    const w = Math.cos((turn * Math.PI) / 180)
    const shape = [[0.47, 0.334], ...sideTop, [0.848, 0.166], [0.566, 0.162]].map(([x, y]) => [(k * (x - a[0])) / w, y])

    return honeycomb("side mesh", { outline: k > 0 ? shape : shape.reverse(), mat: m.mesh, w: 0.038, h: 0.0215, rim: 0.006 }).pin(
      [k * a[0], 0, Z(a[1])],
      { by: [0, 0, 0], spin: k * turn, float: true, through: true },
    )
  })
  const cheek = both((_, k) => {
    const f = [[0.803, 0.404], [0.826, 0.28], [0.848, 0.166]].map(([x, y]) => on(x, y, 0.02))
    const rows = [0, 0.5, 1].map((t) => f.map((p) => [k * (p[0] + 0.004 - 0.004 * t), p[1], p[2] - 0.13 * t]))

    return sheet("mouth cheek", { lines: k > 0 ? rows.slice().reverse() : rows, through: true, thick: 0.003, mat: m.black, float: true })
  })
  const canard = both((_, k) => {
    const root = steps(0, 1, 6).map((t) => {
      const s = -0.63 + 0.225 * t
      const y = 0.15 + 0.185 * t
      const h = nose.raycast({ origin: [k * 2, y, Z(s)], direction: [-k, 0, 0] })

      return h ? h.point : [k * 0.9, y, Z(s)]
    })
    const wide = [0.006, 0.036, 0.056, 0.068, 0.075, 0.079, 0.08]
    const rows = [0, 0.4, 0.8, 1].map((q) => root.map((p, i) => [p[0] + k * (wide[i] * q - 0.006), p[1] + 0.018 * q * q * (i / 6), p[2]]))

    return sheet("canard", { lines: k > 0 ? rows : rows.slice().reverse(), through: true, thick: 0.0045, mat: m.carbon, float: true })
  })
  const plateEnd = both((_, k) =>
    slab2(
      "splitter end plate",
      [[-0.615, 0.117], { at: [-0.418, 0.117], round: 0.004 }, { at: [-0.418, 0.318], round: 0.006 }, { at: [-0.45, 0.306], round: 0.006 }],
      k * 0.982,
      0.005,
      { round: 0.001, mat: m.carbon, float: true, through: true },
    ),
  )
  const rads = [
    both((_, k) =>
      box("nose side panel", { size: [0.004, 0.2, 0.4], round: 0 })
        .center([k * 0.447, 0.253, Z(-0.68)], { float: true, through: true })
        .look(m.deep),
    ),
    box("nose inner panel", { size: [1.24, 0.3, 0.004], round: 0 })
      .center([0, 0.265, Z(-0.485)], { float: true, through: true })
      .look(m.deep),
    box("center radiator", { size: [0.86, 0.2, 0.035], round: 0.004 })
      .center([0, 0.225, Z(-0.8)], { float: true, through: true })
      .look(m.radiator),
    both((_, k) =>
      box("side radiator", { size: [0.4, 0.23, 0.035], round: 0.004 })
        .center([k * 0.655, 0.28, Z(-0.58)], { spin: k * 31, float: true, through: true })
        .look(m.radiator),
    ),
  ]
  const spot = nose.raycast({ origin: [0, 0.4375, 4], direction: [0, 0, -1] })
  const chev = (y, w, t) => [[-w, y + 0.0058], [0, y - 0.0012], [w, y + 0.0058], [w, y + 0.0058 + t], [0, y - 0.0012 + t], [-w, y + 0.0058 + t]]
  const crestLine = (k) =>
    [
      [-0.029, 0.021], [0.029, 0.021], [0.0305, 0.003], [0.019, -0.0165], [0, -0.0265], [-0.019, -0.0165], [-0.0305, 0.003],
    ].map(([x, y]) => ({ at: [x * k, y * k], round: 0.005 * k }))

  const badge = group(
    "nose badge",
    [
      plate("badge base", {
        outline: crestLine(1),
        depth: 0.0042,
        round: 0.0014,
        holes: [crestLine(0.87)],
        mat: m.bright,
        float: true,
        through: true,
      }),
      plate("badge face", { outline: crestLine(0.88), depth: 0.0018, round: 0, mat: m.gloss, float: true, through: true }).pin([0, 0, -0.0006], {
        by: [0, 0, 0],
      }),
      ...[[0.0068, 0.0185, 0.0042], [-0.0022, 0.0165, 0.0042], [-0.0112, 0.0125, 0.0042]].map(([y, w, t], i) =>
        plate("badge chevron", {
          outline: chev(y, w, t),
          depth: 0.0034,
          round: 0.0009,
          mat: i === 1 ? m.orange : m.bright,
          float: true,
          through: true,
        }).pin([0, 0, 0.0008], { by: [0, 0, 0] }),
      ),
    ],
    { float: true, through: true },
  ).pin([spot.point[0], spot.point[1], spot.point[2] + 0.0008], {
    by: [0, 0, 0],
    lean: { back: Math.asin(spot.normal[1]) * 57.3 },
    float: true,
    through: true,
  })
  const slatAt = (x, y) => {
    const q = Math.abs(x) / 0.42
    return [x, y, Z(-1.022 + 0.05 * q * q)]
  }
  const slats = [[0.262, 0.402], [0.205, 0.436]].map(([y, w]) =>
    tube("grille slat", {
      path: steps(-w, w, 24).map((x) => slatAt(x, y)),
      section: [[-0.02, -0.0035], [0.016, -0.0055], [0.02, 0], [0.016, 0.0055], [-0.02, 0.0035]].map(([a, b]) => ({ at: [b, a], round: 0.0012 })),
      up: [0, 0, 1],
      curve: false,
      mat: m.satin,
      float: true,
      through: true,
    }),
  )

  const props = [-0.2, 0, 0.2].map((x) =>
    box("slat support", { size: [0.006, 0.075, 0.03], round: 0.002 })
      .center([x, 0.2335, slatAt(x, 0.23)[2] - 0.006], { float: true, through: true })
      .look(m.black),
  )
  const hook = group(
    "front tow hook",
    [
      plate("tow hook", {
        outline: [[-0.012, -0.034], [0.012, -0.034], ...steps(-58, 238, 28).map((a) => [0.029 * cosd(a), 0.029 * sind(a) + 0.004])],
        depth: 0.011,
        round: 0.003,
        holes: [steps(0, 345, 23).map((a) => [0.0175 * cosd(a), 0.0175 * sind(a) + 0.004])],
        mat: m.orange,
        float: true,
        through: true,
      }),
      cyl("tow shank", { radius: 0.0085, height: 0.1, round: 0.001 })
        .lay("back")
        .center([0, -0.03, -0.045], { float: true, through: true })
        .look(m.steel),
      cyl("tow mount", { radius: 0.017, height: 0.012, segs: 6, round: 0.0015 })
        .lay("back")
        .center([0, -0.03, -0.02], { float: true, through: true })
        .look(m.steel),
    ],
    { float: true, through: true },
  ).pin([0.27, 0.178, Z(-1.052)], { by: [0, 0, 0], spin: -8, float: true, through: true })
  return group("nose kit", [blade, stripe, vane, rim, lintel, shelf, centre, side, cheek, canard, plateEnd, rads, badge, slats, props, hook], {
    float: true,
    through: true,
  })
}
