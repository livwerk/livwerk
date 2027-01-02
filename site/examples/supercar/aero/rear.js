import { both, box, cosd, cyl, group, lathe, panel, plate, sheet, sind, slab, solid, torus, tube } from "livwerk"
import { spline } from "@livwerk/bodywork/shape/math"
import { steps, Z } from "@livwerk/bodywork/body/skins"
import { honeycomb, slab2 } from "@livwerk/bodywork/body/honeycomb"
import { tailPlan, axle } from "@livwerk/bodywork/shape/profile"

const plan = (x) => tailPlan(Math.min(0.99, Math.abs(x)))
const twinPath = (r) => [
  ...r
    .slice(1)
    .reverse()
    .map(([x, y, z]) => [-x, y, z]),
  ...r,
]
const burn = (m, x) => {
  const row = [[3.4, 0.0484], [3.42, 0.0484], [3.45, 0.0485], [3.48, 0.0487], [3.49, 0.0489], [3.498, 0.0494], [3.504, 0.0499]]
  const n = 96
  const g = { pos: [], uv: [], tris: [] }

  row.forEach(([s, r]) =>
    steps(0, n, n).forEach((i) => {
      const a = (i * 360) / n
      g.pos.push([x + r * cosd(a), 0.632 + r * sind(a), Z(s)])
      g.uv.push([i / n, (3.504 - s) / 0.104])
    }),
  )
  for (let i = 0; i + 1 < row.length; i++)
    for (let q = 0; q < n; q++) {
      const a = i * (n + 1) + q
      g.tris.push([a, a + n + 2, a + n + 1], [a, a + 1, a + n + 2])
    }
  return solid("exhaust inner wall", { ...g, mat: m.burnt, float: true, through: true })
}
export const tailKit = (m, deck, car) => {
  const lipY = spline(
    steps(0, 0.92, 14).map((x) => {
      const h = deck.raycast({ origin: [x, 3, Z(plan(x) - 0.006)], direction: [0, -1, 0] })
      return [x, h ? h.point[1] : 0.76]
    }),
  )
  const under = (x) => lipY(Math.min(0.92, Math.abs(x)))

  const R = 2.14
  const arc = (x) => R * Math.asin(x / R)
  const half = [[0, 0.5], [0.33, 0.5], [0.42, 0.475], [0.735, 0.475], [0.75, 0.6], [0.75, 0.69], [0.74, 0.75], [0.45, 0.78], [0, 0.79]]

  const net = honeycomb("tail mesh", {
    outline: [
      ...half.map(([x, y]) => [arc(x), y]),
      ...half
        .slice()
        .reverse()
        .filter(([x]) => x > 0)
        .map(([x, y]) => [-arc(x), y]),
    ],
    mat: m.mesh,
    w: 0.044,
    h: 0.025,
    wall: 0.0032,
    depth: 0.014,
    lean: 0.32,
    rim: 0.006,
  })
    .bend({ back: (((2 * arc(0.75)) / R) * 180) / Math.PI })
    .pin([0, 0, Z(3.385)], { by: [0, 0, 0], spin: 180, float: true, through: true })
  const dark = sheet("tail shadow", {
    lines: [0.36, 0.55, 0.77].map((y) => steps(-0.755, 0.755, 16).map((x) => [x, y, Z(plan(x) - 0.13)])),
    through: true,
    mat: m.deep,
    float: true,
  })
  const pane = sheet("tail lamp skin", {
    lines: [0.68, 0.7, 0.72, 0.74, 0.76, 0.785, 0.81].map((y) =>
      steps(0.33, 0.945, 24).map((x) => [x, y, Z(plan(x) - 0.012 - 0.25 * (0.79 - y) * 0.3)]),
    ),
    fit: 0.0008,
    face: "back",
    float: true,
  })
  const rise = spline([[0.35, 0.0022], [0.55, 0.0025], [0.69, 0.0032], [0.75, 0.004], [0.81, 0.005], [0.87, 0.0055], [0.93, 0.0052]])
  const brow = (x) => under(x) - 0.021 + rise(x)
  const roofline = steps(0.36, 0.905, 14).map((x) => [x, brow(x)])
  const shape = {
    from: "back",
    line: [
      { at: [0.352, brow(0.352)], round: 0.004 }, ...roofline.slice(1, -1), { at: [0.919, brow(0.919)], round: 0.002 }, [0.902, 0.718], [0.85, 0.702],
      [0.7, 0.693], { at: [0.5, 0.703], round: 0.03 }, { at: [0.42, 0.74], round: 0.015 },
    ],
    curve: true,
  }

  const lampL = panel("tail lamp", { base: pane, inside: shape, gap: 0, hem: 0.022, round: 0.003, mat: m.tail, float: true })
  const lampR = lampL.clone("tail lamp right").mirror()

  const bar = both((_, k) =>
    [[0.028, 0.0042, 0.403, 0.898], [0.052, 0.0026, 0.449, 0.87]].map(([d, r, x0, x1]) =>
      tube("tail light strip", {
        path: steps(x0, x1, 22).map((x) => [k * x, under(x) - 0.012 - d, Z(plan(x) - 0.0095 - 0.075 * (0.79 - under(x) + 0.012 + d))]),
        radius: r,
        mat: m.red,
        float: true,
        through: true,
      }),
    ),
  )
  const blink = both((_, k) =>
    tube("rear turn strip", {
      path: steps(0.62, 0.85, 16).map((x) => [k * x, under(x) - 0.012 - 0.071, Z(plan(x) - 0.0095 - 0.075 * (0.79 - under(x) + 0.083))]),
      radius: 0.0022,
      mat: m.turn,
      float: true,
      through: true,
    }),
  )
  const reverse = both((_, k) =>
    group(
      "reverse light",
      [
        box("reverse housing", { size: [0.075, 0.03, 0.03], round: 0.005 }).look(m.gloss),
        box("reverse lens", { size: [0.062, 0.018, 0.004], round: 0.002 }) .look(m.reverse) .center([0, 0.015, -0.0145], { float: true, through: true }),
      ],
      { float: true, through: true },
    ).center([k * 0.092, 0.458, Z(3.507)], { float: true, through: true }),
  )
  const pipes = both((_, k) => [
    lathe("exhaust pipe", { profile: [{ radius: 0.052, height: 0 }, { radius: 0.0545, height: 0 }, { radius: 0.0575, height: 0.12 }, { radius: 0.0605, height: 0.184, round: 0.003 }, { radius: 0.051, height: 0.19, round: 0.003 }, { radius: 0.0495, height: 0.17, round: 0.004 }, { radius: 0.049, height: 0.1 }, { radius: 0.052, height: 0 }], segs: 128 }) .lay("back") .center([k * 0.0685, 0.632, Z(3.415)], { float: true, through: true }) .look(m.titan),
    burn(m, k * 0.0685),
    cyl("exhaust baffle", { radius: 0.0485, height: 0.004 }) .lay("back") .center([k * 0.0685, 0.632, Z(3.4)], { float: true, through: true }) .look(m.deep),
    torus("exhaust core ring", { radius: 0.028, tube: 0.0024 }) .lay("back") .center([k * 0.0685, 0.632, Z(3.405)], { float: true, through: true }) .look(m.cast),
  ])
  const edge = (round) => ({ from: 0, to: 1, round })
  const cut = spline([
    [2.98, [0.125, 0.128, 0.128]], [3.12, [0.128, 0.142, 0.14]], [3.25, [0.13, 0.19, 0.172]], [3.34, [0.133, 0.262, 0.228]],
    [3.43, [0.137, 0.33, 0.283]], [3.555, [0.143, 0.355, 0.306]],
  ])

  const endS = (x) => 3.555 - 0.09 * Math.max(0, (x - 0.7) / 0.205) ** 1.4
  const rimLine = [[0, 0.306], [0.25, 0.306], [0.337, 0.356], [0.73, 0.356], [0.905, 0.145]]
  const seg = rimLine.slice(1).map((p, i) => Math.hypot(p[0] - rimLine[i][0], p[1] - rimLine[i][1]))
  const whole = seg.reduce((a, b) => a + b)

  const rimAt = (t) => {
    let d = t * whole
    let i = 0

    while (i < seg.length - 1 && d > seg[i]) d -= seg[i++]
    return rimLine[i].map((v, k) => v + ((rimLine[i + 1][k] - v) * d) / seg[i])
  }
  const topLip = (x) =>
    0.524 -
    0.031 *
      (() => {
        const t = Math.min(1, Math.max(0, (x - 0.335) / 0.055))
        return t * t * (3 - 2 * t)
      })()
  const T = steps(0, 1, 40)

  const band = (q, out) =>
    T.map((t) => {
      const [x1, y1] = rimAt(t)
      const x0 = 0.772 * t ** 0.95
      const y0 = topLip(x0)
      const s0 = plan(x0) + 0.036 - 0.085 * Math.max(0, (t - 0.8) / 0.2) ** 2
      const s1 = endS(x1) - 0.004
      const x = x0 + (x1 - x0) * q

      return [x, y0 + (y1 + 0.013 - y0) * q, Z(s0 + (s1 - s0) * q ** 1.25 + out)]
    })
  const apron = sheet("rear apron", {
    lines: [
      band(0, -0.08),
      band(0, -0.03),
      { path: band(0, 0), fold: edge(0.005) },
      band(0.22, 0.004),
      band(0.5, 0.003),
      band(0.8, 0),
      { path: band(1, 0), fold: edge(0.003) },
      T.map((t) => {
        const [x, y] = rimAt(t)
        return [x, y + 0.01, Z(endS(x) - 0.03)]
      }),
    ].map((r) => (r.path ? { ...r, path: twinPath(r.path) } : twinPath(r))),
    fit: 0.0015,
    face: "back",
    mat: m.carbon,
    float: true,
  })
  const station = steps(2.98, 3.555, 24)
  const run = (x, f) =>
    station.map((s0) => {
      const s = x > 0.6 ? 3.09 + (s0 - 2.98) * ((endS(x) - 3.09) / 0.575) : s0
      return [x, f(cut(s0)), Z(s)]
    })

  const diff = sheet("diffuser", {
    lines: [
      run(0, (c) => c[2]),
      run(0.12, (c) => c[2]),
      { path: run(0.25, (c) => c[2]), fold: edge(0.004) },
      { path: run(0.337, (c) => c[1]), fold: edge(0.004) },
      run(0.5, (c) => c[1]),
      run(0.65, (c) => c[1]),
      { path: run(0.73, (c) => c[1]), fold: edge(0.006) },
      run(0.82, (c) => (c[0] + c[1]) / 2),
      run(0.905, (c) => c[0]),
    ],
    fit: 0.0012,
    both: true,
    thick: 0.012,
    mat: m.carbon,
    float: true,
  })
  const line = [
    ...steps(0.72, 0.905, 6)
      .reverse()
      .map((x) => [x, 0.356 + (0.145 - 0.356) * Math.max(0, (x - 0.73) / 0.175)]),
    [0.337, 0.356],
    [0.25, 0.306],
  ]
  const stripe = tube("diffuser pinstripe", {
    path: [
      ...line.map(([x, y]) => [-x, y + 0.002, Z(endS(x) + 0.004)]),
      ...line
        .slice()
        .reverse()
        .map(([x, y]) => [x, y + 0.002, Z(endS(x) + 0.004)]),
    ],
    section: [[-0.0035, -0.0045], [0.0035, -0.0045], [0.0035, 0.0045], [-0.0035, 0.0045]],
    up: [0, 0, 1],
    curve: false,
    mat: m.orange,
    float: true,
    through: true,
  })

  const roofOf = (s, x) => {
    const q = cut(s)
    return (Math.abs(x) < 0.27 ? q[2] : q[1]) - 0.004
  }
  const fins = both((_, k) =>
    [[0.231, 3.21], [0.437, 3.2], [0.649, 3.2]].map(([x, s0]) => {
      const up = [3.54, 3.47, 3.4, 3.33, 3.26].filter((s) => s > s0 + 0.02)
      return slab2(
        "diffuser fin",
        [
          [s0, roofOf(s0, x)],
          { at: [3.475, 0.086], round: 0.012 },
          { at: [3.532, 0.112], round: 0.01 },
          { at: [3.549, roofOf(3.549, x) - 0.012], round: 0.012 },
          ...up.map((s) => [s, roofOf(s, x) + 0.002]),
        ],
        k * x,
        0.0085,
        { round: 0.0028, mat: m.carbon, float: true, through: true },
      )
    }),
  )
  const spotOn = (t, q, out) => {
    const [x1, y1] = rimAt(t)
    const x0 = 0.772 * t ** 0.95
    const y0 = topLip(x0)
    const s0 = plan(x0) + 0.036
    const s1 = endS(x1) - 0.004

    return [x0 + (x1 - x0) * q, y0 + (y1 + 0.013 - y0) * q, Z(s0 + (s1 - s0) * q ** 1.25 + out)]
  }
  const marks = both((_, k) => {
    const rows = [0.24, 0.32, 0.4, 0.47].map((q) =>
      steps(0.5, 0.715, 10).map((t) => {
        const p = spotOn(t - (0.03 * (q - 0.24)) / 0.23, q, 0.0125)
        return [k * p[0], p[1], p[2]]
      }),
    )
    return sheet("rear reflector", { lines: k > 0 ? rows : rows.slice().reverse(), fit: 0.0006, face: "back", thick: 0.006, float: true }).look(
      m.reflector,
    )
  })
  const rain = group(
    "rain light",
    [
      box("rain light housing", { size: [0.046, 0.12, 0.03], round: 0.006 }).look(m.gloss),
      box("rain light lens", { size: [0.034, 0.106, 0.006], round: 0.0025 })
        .look(m.tail)
        .center([0, 0.06, -0.0145], { through: true, float: true }),
      ...[0, 1, 2, 3, 4].map((i) =>
        box("rain light emitter", { size: [0.024, 0.012, 0.002], round: 0.0008 })
          .look(m.rain)
          .center([0, 0.0245 + i * 0.0178, -0.0177], { through: true, float: true }),
      ),
    ],
    { float: true, through: true },
  ).center([0, 0.435, Z(3.508)], { float: true, through: true })
  const hook = group(
    "rear tow hook assembly",
    [
      plate("rear tow hook", {
        outline: [[-0.012, -0.034], [0.012, -0.034], ...steps(-58, 238, 28).map((a) => [0.029 * cosd(a), 0.029 * sind(a) + 0.004])],
        depth: 0.011,
        round: 0.003,
        holes: [steps(0, 345, 23).map((a) => [0.0175 * cosd(a), 0.0175 * sind(a) + 0.004])],
        mat: m.orange,
        float: true,
        through: true,
      }),
      cyl("rear tow shank", { radius: 0.0085, height: 0.08, round: 0.001 })
        .lay("front")
        .center([0, -0.03, 0.036], { float: true, through: true })
        .look(m.steel),
      cyl("rear tow mount", { radius: 0.017, height: 0.012, segs: 6, round: 0.0015 })
        .lay("front")
        .center([0, -0.03, 0.02], { float: true, through: true })
        .look(m.steel),
    ],
    { float: true, through: true },
  ).pin([0.2, 0.41, Z(3.55)], { by: [0, 0, 0], float: true, through: true })
  const curtain = both((_, k) =>
    slab2(
      "tail side panel",
      [[3.095, 0.3], [3.22, 0.3], [3.28, 0.42], [3.28, 0.68], [3.095, 0.72]],
      k * 0.7,
      0.004,
      { round: 0, mat: m.deep, float: true, through: true },
    ),
  )
  return group("tail kit", [net, dark, lampL, lampR, bar, pipes, apron, diff, stripe, fins, marks, rain, blink, reverse, hook, curtain], {
    float: true,
    through: true,
  })
}

export const underKit = (m, car) => {
  const outer = (s, y, low) => {
    const h = car.raycast({ origin: [2, Math.max(0.16, y), Z(s)], direction: [-1, 0, 0] })
    return Math.max(low, (h ? h.point[0] : 0.9) - 0.022)
  }
  const liner = (n, [s, y, r], x0, a0, a1) => {
    const A = steps(a0, a1, 30)
    const at = (a) => [s + (r + 0.012) * cosd(a), Math.max(0.1, y + (r + 0.012) * sind(a))]
    const rim = A.map((a) => outer(...at(a), x0 + 0.05))

    return both((_, k) => [
      sheet(n, {
        lines: [0, 0.5, 1].map((t) =>
          A.map((a, i) => {
            const [q, h] = at(a)
            return [k * (x0 + (rim[i] - 0.02 - x0) * t), h, Z(q)]
          }),
        ),
        fit: 0.0015,
        mat: m.black,
        float: true,
      }),
      slab2(n + " inner wall", A.map(at), k * x0, 0.004, { round: 0, mat: m.black, float: true, through: true }),
    ])
  }
  const halfFloor = [
    [0, -0.95], [0.62, -0.85], [0.9, -0.55], [0.9, -0.45], [0.62, -0.42], [0.62, 0.38], [0.94, 0.42], [0.94, 2.25], [0.6, 2.29], [0.6, 3.05],
    [0, 3.05],
  ]
  const floor = slab("underfloor", {
    outline: [
      ...halfFloor,
      ...halfFloor
        .slice(1, -1)
        .reverse()
        .map(([x, s]) => [-x, s]),
    ].map(([x, s]) => [x, Z(s)]),
    depth: 0.008,
    round: 0,
    float: true,
    through: true,
  })
    .look(m.black)
    .shift({ up: 0.098 })
  const bay = [box("engine bay box", { size: [1.15, 0.5, 0.9], round: 0.02 }) .center([0, 0.5, Z(2.8)], { float: true, through: true }) .look(m.deep)]
  return group("under", [liner("front wheel liner", axle.front, 0.6, -30, 212), liner("rear wheel liner", axle.rear, 0.58, -14, 208), floor, bay], {
    float: true,
    through: true,
  })
}
