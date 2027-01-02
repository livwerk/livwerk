import { both, box, cosd, cyl, group, loft, panel, sheet, sind, tube, words } from "livwerk"
import { steps, Z } from "@livwerk/bodywork/body/skins"

const o = { float: true, through: true }
export const engine = (m, deck) => {
  const G = (s, x = 0.3) => deck.raycast({ origin: [x, 3, Z(s)], direction: [0, -1, 0] })?.point[1] ?? 0.95
  const top = steps(1.86, 2.62, 10).map((s) => [s, G(s)])
  const Y = (s) => {
    let i = 1
    while (i < top.length - 1 && top[i][0] < s) i++
    const t = (s - top[i - 1][0]) / (top[i][0] - top[i - 1][0])
    return top[i - 1][1] + (top[i][1] - top[i - 1][1]) * t
  }

  const tray = sheet("engine tray skin", {
    lines: steps(-0.52, 0.52, 10).map((x) => steps(1.885, 2.6, 14).map((s) => [x, Y(s) - 0.085 - (0.03 * Math.abs(x) ** 3) / 0.14, Z(s)])),
    fit: 0.002,
    face: "top",
  })
  const hole = {
    from: "top",
    line: [[-0.33, 2.0], [0.33, 2.0], [0.35, 2.42], [0.27, 2.505], [-0.27, 2.505], [-0.35, 2.42]].map(([x, s]) => ({ at: [x, Z(s)], round: 0.045 })),
  }
  const cover = panel("engine tray", {
    base: tray,
    gap: 0,
    hem: 0.004,
    round: 0.002,
    thick: 0.003,
    outside: [{ ...hole, hem: 0.045, round: 0.008 }],
    mat: m.carbon,
    float: true,
  })
  const trim = tube("tray trim", {
    path: steps(0, 1, 90)
      .slice(0, -1)
      .map((t) => {
        const l = [[-0.345, 1.985], [0.345, 1.985], [0.365, 2.42], [0.278, 2.52], [-0.278, 2.52], [-0.365, 2.42]]
        const q = t * 6
        const i = Math.floor(q)
        const a = l[i]
        const b = l[(i + 1) % 6]
        const x = a[0] + (b[0] - a[0]) * (q - i)
        const s = a[1] + (b[1] - a[1]) * (q - i)

        return [x, Y(s) - 0.0835 - (0.03 * Math.abs(x) ** 3) / 0.14, Z(s)]
      }),
    radius: 0.0022,
    mat: m.orange,
    ...o,
  })
  const bolts = both((_, k) =>
    [[0.42, 1.94], [0.42, 2.12], [0.43, 2.32], [0.41, 2.52], [0.2, 1.935], [0.18, 2.56]].map(([x, s]) =>
      group(
        "tray bolt",
        [
          cyl("washer", { radius: 0.0095, height: 0.002, segs: 32, round: 0.0005 }).look(m.orange),
          cyl("bolt head", { radius: 0.006, height: 0.007, segs: 24, round: 0.0012 }).look(m.steel),
          cyl("hex socket", { radius: 0.0032, height: 0.0072, segs: 6 }).look(m.deep),
        ],
        o,
      ).center([k * x, Y(s) - 0.078, Z(s)], o),
    ),
  )
  const unit = (v) => {
    const l = Math.hypot(...v)
    return v.map((x) => x / l)
  }
  const side = (d) => {
    const u = Math.abs(d[1]) > 0.9 ? [1, 0, 0] : [0, 1, 0]
    const c = [d[1] * u[2] - d[2] * u[1], d[2] * u[0] - d[0] * u[2], d[0] * u[1] - d[1] * u[0]]

    return unit(c)
  }

  const clampOn = (at, dir, r) => {
    const d = unit(dir)
    const u = side(d)
    const up = [d[1] * u[2] - d[2] * u[1], d[2] * u[0] - d[0] * u[2], d[0] * u[1] - d[1] * u[0]].map((v, _, a) => (a[1] < 0 ? -v : v))
    const P = (a, b, c) => at.map((v, i) => v + up[i] * a + u[i] * b + d[i] * c)

    return group(
      "pipe clamp",
      [
        tube("clamp band", {
          path: Array.from({ length: 25 }, (_, i) => P((r + 0.0007) * cosd(i * 15), (r + 0.0007) * sind(i * 15), 0)),
          section: [[-0.0009, -0.0042], [0.0009, -0.0042], [0.0009, 0.0042], [-0.0009, 0.0042]],
          up: d,
          curve: false,
          mat: m.steel,
          ...o,
        }),
        box("clamp seat", { size: [0.009, 0.007, 0.0095], round: 0.0012 })
          .look(m.steel)
          .center(P(r + 0.004, 0, 0), o),
        cyl("clamp bolt", { radius: 0.0021, height: 0.026, segs: 16 })
          .lay(u)
          .center(P(r + 0.0045, 0.002, 0), o)
          .look(m.bright),
        cyl("clamp nut", { radius: 0.0038, height: 0.004, segs: 6 })
          .lay(u)
          .center(P(r + 0.0045, 0.0125, 0), o)
          .look(m.steel),
      ],
      o,
    )
  }
  const plenum = both((_, k) => {
    const rows = [[2.02, 0.7, 0.72], [2.035, 0.9, 0.9], [2.07, 1, 1], [2.24, 1, 1.03], [2.4, 1, 1], [2.44, 0.92, 0.9], [2.455, 0.72, 0.7]]
    const body = loft("intake manifold", {
      sections: rows.map(([s, a, b]) => ({
        at: [k * 0.108, Y(s) - 0.155, Z(s)],
        facing: [0, 0, -1],
        section: [
          [-0.07, -0.045], [0.07, -0.045], [0.078, 0.012], [0.052, 0.046], [-0.052, 0.046], [-0.074, 0.012],
        ].map(([x, y]) => ({ at: [x * a, y * b], round: 0.016 })),
      })),
      up: [0, 1, 0],
      curve: true,
      mat: m.crinkle,
      ...o,
    })
    const ribs = steps(2.09, 2.38, 7).map((s) =>
      box("manifold rib", { size: [0.108, 0.006, 0.0045], round: 0.0015 })
        .look(m.cast)
        .center([k * 0.108, Y(s) - 0.1055, Z(s)], { lean: { front: -12 }, ...o }),
    )
    const flange = [2.03, 2.445].map((s) =>
      box("manifold flange", { size: [0.15, 0.1, 0.009], round: 0.004 })
        .look(m.cast)
        .center([k * 0.108, Y(s) - 0.207, Z(s)], o),
    )
    const runners = steps(2.095, 2.375, 3).map((s) => [
      tube("intake runner", {
        path: [[0.16, -0.15], [0.205, -0.128], [0.248, -0.15], [0.268, -0.2], [0.272, -0.25]].map(([x, y]) => [k * x, Y(s) + y, Z(s)]),
        radius: 0.0195,
        mat: m.cast,
        ...o,
      }),
      clampOn([k * 0.19, Y(s) - 0.1335, Z(s)], [k * 0.78, 0.62, 0], 0.0205),
      clampOn([k * 0.2665, Y(s) - 0.193, Z(s)], [k * 0.2, -0.98, 0], 0.0205),
      box("injector", { size: [0.016, 0.03, 0.022], round: 0.003 })
        .look(m.black)
        .center([k * 0.243, Y(s) - 0.115, Z(s) + 0.002], { lean: { [k > 0 ? "left" : "right"]: 28 }, ...o }),
    ])
    const rail = tube("fuel rail", {
      path: [[0.247, 2.06], [0.247, 2.41]].map(([x, s]) => [k * x, Y(s) - 0.082, Z(s)]),
      radius: 0.0085,
      mat: m.bright,
      ...o,
    })
    const head = loft("cam cover", {
      sections: [2.05, 2.07, 2.24, 2.4, 2.42].map((s, i) => ({
        at: [k * 0.318, Y(s) - 0.235, Z(s)],
        facing: [0, 0, -1],
        section: [
          [-0.045, -0.035], [0.045, -0.035], [0.05, 0.02], [0.03, 0.042], [-0.036, 0.042], [-0.048, 0.02],
        ].map(([x, y]) => ({ at: [k * x * [0.85, 1, 1, 1, 0.85][i], y * [0.85, 1, 1, 1, 0.85][i]], round: 0.012 })),
      })),
      up: [0, 1, 0],
      mat: m.crinkleBlack,
      ...o,
    })
    const coils = steps(2.1, 2.37, 3).map((s) =>
      group(
        "ignition coil",
        [
          box("coil base", { size: [0.034, 0.024, 0.042], round: 0.005 }).look(m.black),
          box("coil head", { size: [0.022, 0.034, 0.02], round: 0.003 }).look(m.orange),
        ],
        o,
      ).center([k * 0.318, Y(s) - 0.195, Z(s)], o),
    )
    const plugs = steps(2.1, 2.37, 3).map((s) => [
      tube("coil lead", {
        path: [[0.318, -0.168, 0], [0.336, -0.15, 0.006], [0.352, -0.162, 0.012], [0.357, -0.178, 0.02]].map(([x, y, d]) => [k * x, Y(s) + y, Z(s) - d]),
        radius: 0.0026,
        mat: m.black,
        ...o,
      }),
      box("coil plug", { size: [0.013, 0.014, 0.016], round: 0.002 })
        .look(m.black)
        .center([k * 0.324, Y(s) - 0.166, Z(s) - 0.004], o),
    ])
    const loom = tube("loom", {
      path: steps(0, 1, 50).map((t) => {
        const s = 2.06 + 0.38 * t
        return [k * 0.358, Y(s) - 0.181 + 0.004 * sind(t * 500), Z(s)]
      }),
      section: Array.from({ length: 10 }, (_, i) => [0.0065 * cosd(i * 36), 0.0065 * sind(i * 36)]),
      scale: steps(0, 1, 50).map((_, i) => (i % 2 ? 1 : 0.86)),
      up: [0, 1, 0],
      curve: false,
      mat: m.black,
      ...o,
    })

    const studs = [[2.075, 0.036], [2.15, -0.03], [2.24, 0.036], [2.33, -0.03], [2.41, 0.036]].map(([s, x]) =>
      group(
        "cover bolt",
        [
          cyl("flange", { radius: 0.0066, height: 0.002, segs: 24, round: 0.0004 }).look(m.steel),
          cyl("hex", { radius: 0.0044, height: 0.0055, segs: 6, round: 0.0005 }).look(m.bright),
        ],
        o,
      ).center([k * (0.318 + x), Y(s) - 0.191 - Math.abs(x) * 0.12, Z(s)], o),
    )
    const screws = [2.052, 2.424].flatMap((s) =>
      [-0.05, 0.05].map((x) =>
        cyl("manifold bolt", { radius: 0.0046, height: 0.005, segs: 6, round: 0.0005 })
          .look(m.steel)
          .center([k * (0.108 + x), Y(s) - 0.107, Z(s)], o),
      ),
    )

    return [body, ribs, flange, runners, rail, head, coils, plugs, loom, studs, screws]
  })
  const duct = both((_, k) =>
    loft("intake duct", {
      sections: [
        [0.03, -0.045, 1.875, 0.05, 0.03], [0.05, -0.05, 1.93, 0.052, 0.034], [0.085, -0.105, 1.985, 0.05, 0.036],
        [0.108, -0.15, 2.035, 0.052, 0.036],
      ].map(([x, y, s, a, b]) => ({
        at: [k * x, Y(Math.max(1.87, s)) + y - 0.02, Z(s)],
        facing: [0, 0, -1],
        section: [[-a, -b], [a, -b], [a, b], [-a, b]].map((p) => ({ at: p, round: 0.02 })),
      })),
      up: [0, 1, 0],
      curve: true,
      mat: m.carbon,
      ...o,
    }),
  )
  const valley = box("engine block", { size: [0.62, 0.05, 0.56], round: 0.01 })
    .look(m.crinkleBlack)
    .center([0, Y(2.24) - 0.32, Z(2.24)], o)
  const text = (n, t, size, x, z, mat, y = 0.0052) =>
    words(n, { text: t, size, depth: 0.0011 })
      .look(mat)
      .mirror()
      .lay("back")
      .center([x, y, z], { spin: -90, ...o })
  const plate2 = group(
    "engine plaque",
    [
      box("plaque frame", { size: [0.058, 0.004, 0.214], round: 0.0016 }).look(m.bright),
      box("plaque plate", { size: [0.051, 0.0047, 0.207], round: 0.0012 }).look(m.gloss),
      text("plaque title", "V8 4.0", 0.024, 0.006, 0.045, m.orange),
      text("plaque text", "TRACK C", 0.0135, 0.005, -0.058, m.bright),
      text("firing order", "1-8-4-3-6-5-7-2", 0.0062, -0.0175, 0.035, m.bright),
      text("serial", "NO.001", 0.0062, -0.0175, -0.062, m.stitch),
      box("plaque line", { size: [0.0009, 0.0052, 0.19], round: 0.0002 })
        .look(m.orange)
        .center([-0.0105, 0.0026, 0], o),
      ...[-1, 1].flatMap((a) =>
        [-1, 1].map((b) =>
          cyl("plaque pin", { radius: 0.0026, height: 0.0064, segs: 20, round: 0.0006 })
            .look(m.steel)
            .center([a * 0.0215, 0.0032, b * 0.0995], o),
        ),
      ),
    ],
    o,
  ).center([0, Y(2.25) - 0.0975, Z(2.25)], { lean: { front: -12 }, ...o })
  const bridge = box("plaque base", { size: [0.07, 0.03, 0.3], round: 0.006 })
    .look(m.cast)
    .center([0, Y(2.25) - 0.13, Z(2.25)], { lean: { front: -12 }, ...o })
  const mid = [0, Y(2.47) - 0.07, Z(2.47)]
  const brace = both((_, k) => {
    const a = [k * 0.4, Y(1.95) - 0.05, Z(1.95)]
    const b = [k * 0.03, mid[1], mid[2]]

    return [
      tube("brace bar", { path: [a, b], radius: 0.0115, mat: m.carbon, grain: "along", ...o }),
      ...[[a, b, 0.03], [b, a, 0.03]].map(([p, q, d]) => {
        const l = Math.hypot(...p.map((v, i) => q[i] - v))
        const n = q.map((v, i) => (v - p[i]) / l)

        return cyl("brace end", { radius: 0.0135, height: 0.05, round: 0.003 })
          .lay(n)
          .center(
            p.map((v, i) => v + n[i] * d),
            o,
          )
          .look(m.bright)
      }),
      group(
        "brace mount",
        [
          box("mount plate", { size: [0.06, 0.008, 0.05], round: 0.003 }).look(m.cast),
          box("mount ear", { size: [0.022, 0.034, 0.03], round: 0.004 }).look(m.cast),
          cyl("mount pin", { radius: 0.0065, height: 0.034, segs: 6 }).lay("left").center([0, 0.022, 0], o).look(m.steel),
        ],
        o,
      ).center([a[0], a[1] - 0.018, a[2]], o),
    ]
  })

  const joint = group(
    "brace hub",
    [
      box("hub plate", { size: [0.13, 0.012, 0.06], round: 0.005 }).look(m.cast),
      cyl("hub cap", { radius: 0.02, height: 0.012, round: 0.003 }).look(m.orange).center([0, 0.018, 0], o),
    ],
    o,
  ).center([mid[0], mid[1] - 0.004, mid[2]], o)
  const caps = [
    cyl("oil cap", { radius: 0.021, height: 0.02, segs: 10, round: 0.004 }) .look(m.orange) .center([0.318, Y(2.05) - 0.186, Z(2.055)], o),
    group("coolant tank", [box("tank body", { size: [0.1, 0.075, 0.075], round: 0.018 }).look(m.crinkleBlack), cyl("tank cap", { radius: 0.02, height: 0.018, segs: 12, round: 0.003 }).look(m.bright).center([0.01, 0.084, 0], o)], o).center([-0.27, Y(2.02) - 0.17, Z(2.03)], o),
  ]
  const ROUTES = [
    [[-0.247, -0.082, 2.062], [-0.235, -0.07, 2.02], [-0.12, -0.085, 1.995], [0.12, -0.085, 1.995], [0.235, -0.07, 2.02], [0.247, -0.082, 2.062]],
    [[0.247, -0.082, 2.41], [0.22, -0.1, 2.47], [0.05, -0.13, 2.49], [-0.2, -0.105, 2.475], [-0.247, -0.082, 2.41]],
    [[-0.29, -0.13, 2.06], [-0.33, -0.12, 2.15], [-0.34, -0.14, 2.3], [-0.3, -0.2, 2.42]],
  ]
  const lines = ROUTES.map((l, i) =>
    tube("line", { path: l.map(([x, y, s]) => [x, Y(s) + y, Z(s)]), radius: [0.0085, 0.0095, 0.006][i], mat: [m.hose, m.hose, m.black][i], ...o }),
  )

  const lineAt = (l, t) => {
    const q = t * (l.length - 1)
    const i = Math.min(l.length - 2, Math.floor(q))
    const f = q - i

    return l[i].map((v, k) => v + (l[i + 1][k] - v) * f)
  }
  const real = (l) => l.map(([x, y, s]) => [x, Y(s) + y, Z(s)])

  const joints = [[ROUTES[0], 0.0085], [ROUTES[1], 0.0095]].flatMap(([l, r]) => {
    const p = real(l)
    const ends = [[p[0], p[1]], [p.at(-1), p.at(-2)]].map(([a, b]) => {
      const d = unit(b.map((v, i) => v - a[i]))
      const P = (t) => a.map((v, i) => v + d[i] * t)

      return group(
        "line fitting",
        [
          cyl("fitting hex", { radius: r * 1.62, height: 0.012, segs: 6, round: 0.0008 }) .lay(d) .center(P(0.008), o) .look(m.orange),
          cyl("fitting sleeve", { radius: r * 1.36, height: 0.022, segs: 32, round: 0.002 }) .lay(d) .center(P(0.025), o) .look(m.bright),
          cyl("fitting ring", { radius: r * 1.5, height: 0.003, segs: 32 }) .lay(d) .center(P(0.037), o) .look(m.black),
        ],
        o,
      )
    })

    const mids = [0.35, 0.65].map((t) => {
      const a = lineAt(p, t)
      const b = lineAt(p, t + 0.03)

      return clampOn(
        a,
        b.map((v, i) => v - a[i]),
        r,
      )
    })
    return [...ends, ...mids]
  })
  const thin = [
    [[-0.18, -0.108, 2.12], [-0.05, -0.088, 2.1], [0.05, -0.088, 2.1], [0.18, -0.108, 2.12]],
    [[0.03, -0.112, 2.405], [0.045, -0.086, 2.37], [0.08, -0.088, 2.345], [0.1, -0.112, 2.335]],
    [[-0.03, -0.112, 2.405], [-0.045, -0.086, 2.37], [-0.08, -0.088, 2.345], [-0.1, -0.112, 2.335]],
  ].map((l) => tube("vacuum hose", { path: real(l), radius: 0.0033, mat: m.black, ...o }))
  const tag = group(
    "heat label",
    [
      box("label base", { size: [0.062, 0.0012, 0.024], round: 0.0004 }).look(m.label),
      words("label text", { text: "HOT", size: 0.013, depth: 0.0005 }) .look(m.black) .mirror() .lay("back") .center([0, 0.0015, 0], { spin: 180, ...o }),
    ],
    o,
  ).center([-0.3, Y(2.555) - 0.0835, Z(2.552)], { lean: { front: -12 }, ...o })
  const back = sheet("heat shield", {
    lines: steps(0, 1, 5).map((t) => steps(-0.5, 0.5, 12).map((x) => [x, Y(2.6) - 0.085 - 0.35 * t, Z(2.6 - 0.05 * t)])),
    through: true,
    thick: 0.002,
    mat: m.gold,
    float: true,
  })
  const sides = both((_, k) =>
    sheet("bay wall", {
      lines: (k > 0 ? steps(0, 1, 3) : steps(1, 0, 3)).map((t) => steps(1.89, 2.6, 8).map((s) => [k * 0.4, Y(s) - 0.095 - 0.35 * t, Z(s)])),
      through: true,
      mat: m.deep,
      float: true,
    }),
  )

  return group("engine", [cover, trim, bolts, plenum, duct, valley, plate2, bridge, brace, joint, caps, lines, joints, thin, tag, back, sides], o)
}
