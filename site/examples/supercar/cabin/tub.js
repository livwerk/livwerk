import { both, box, cyl, group, loft, plate, sheet, slab, tube } from "livwerk"
import { skinX, LOOP, FLOOR, ring, inward } from "./layout.js"
import { Z, foot as rootLine, steps } from "@livwerk/bodywork/body/skins"
import { spline } from "@livwerk/bodywork/shape/math"
import { slab2 } from "@livwerk/bodywork/body/honeycomb"

export const tub = (m, cabin, deck) => {
  const X = skinX(cabin)
  const o = { float: true, through: true }
  const wrap = (l) => l.map((r) => [...r, r[0]])

  const frame = both((_, k) => {
    const rows = wrap(
      ring(X, k, [[0.0245, -0.003], [0.036, -0.001], [0.042, 0.013], [0.064, 0.016], [0.1, 0.018], [0.15, 0.021], [0.2, 0.024]]),
    )
    return sheet("door frame", { lines: k > 0 ? rows : rows.slice().reverse(), through: false, fit: 0.004, thick: 0.0025, mat: m.black, float: true })
  })
  const low = LOOP.map(([, y], i) => i).filter((i) => LOOP[i][1] < 0.795 && !(LOOP[i][0] < 0.64 && LOOP[i][1] > 0.7))
  const cut = low.findIndex((v, i) => i && v - low[i - 1] > 1)
  const run = [...low.slice(cut), ...low.slice(0, cut)]

  const lip = both((_, k) => {
    const rows = ring(X, k, [[0.0045, -0.0045], [0.0125, -0.0045], [0.0225, -0.004]]).map((r) => run.map((i) => r[i]))
    return sheet("sill flange", { lines: k > 0 ? rows : rows.slice().reverse(), fit: 0.0012, thick: 0.0015, mat: m.paint, float: true })
  })
  const seal = both((_, k) =>
    tube("frame seal", { path: wrap(ring(X, k, [[0.0445, 0.0075]]))[0], radius: 0.0062, curve: false, mat: m.rubber, ...o }),
  )
  const floor = slab("cabin floor", {
    outline: [
      [0.565, 0.28], [0.565, 0.52], [0.63, 0.525], [0.63, 1.84], [-0.63, 1.84], [-0.63, 0.525], [-0.565, 0.52], [-0.565, 0.28],
    ].map(([x, s]) => [x, Z(s)]),
    depth: 0.01,
    round: 0.001,
    ...o,
  })
    .look(m.carpet)
    .at([0, FLOOR - 0.01, Z(1.06)])
  const sill = both((_, k) =>
    loft("sill beam", {
      sections: [0.4, 0.5, 0.9, 1.35, 1.6, 1.84].map((s) => ({
        at: [k * 0.74, 0.22, Z(s)],
        facing: [0, 0, -1],
        section: [
          [-0.135, -0.105], [0.14, -0.105], [0.14, 0.03], [0.075, 0.045], [0.052, 0.088], [0.03, 0.1], [-0.105, 0.1], [-0.135, 0.07],
        ].map(([a, b]) => ({ at: [-k * a, b], round: 0.008 })),
      })),
      up: [0, 1, 0],
      mat: m.carbon,
      ...o,
    }),
  )
  const tread = both((_, k) =>
    box("sill plate", { size: [0.12, 0.004, 0.52], round: 0.0015 })
      .center([k * 0.7, 0.3215, Z(1.0)], o)
      .look(m.rubber),
  )
  const post = both((_, k) =>
    slab2(
      "door front post",
      [[0.375, 0.12], [0.51, 0.12], [0.49, 0.36], [0.462, 0.45], [0.436, 0.6], [0.468, 0.79], [0.44, 0.8], [0.375, 0.76]],
      k * 0.725,
      0.2,
      { round: 0.006, mat: m.black, ...o },
    ),
  )
  const foot = both((_, k) =>
    slab2(
      "footwell side",
      [[0.275, 0.115], [0.52, 0.115], [0.5, 0.36], [0.47, 0.6], [0.275, 0.68]],
      k * 0.572,
      0.014,
      { round: 0.003, mat: m.carpet, ...o },
    ),
  )
  const inner = both((_, k) =>
    slab2(
      "B pillar lining",
      [[1.788, 0.78], [1.862, 0.78], [1.862, 0.925], [1.805, 0.94], [1.79, 0.9]],
      k * 0.612,
      0.03,
      { round: 0.008, mat: m.leather, ...o },
    ),
  )
  const rear = both((_, k) =>
    slab2(
      "door rear post",
      [[1.36, 0.12], [1.84, 0.12], [1.84, 0.79], [1.785, 0.79], [1.75, 0.7], [1.665, 0.52], [1.54, 0.365], [1.4, 0.275]],
      k * 0.735,
      0.21,
      { round: 0.006, mat: m.black, ...o },
    ),
  )
  const top = (x, s) => {
    for (const [a, b] of [[0, 0], [0.003, 0.002], [-0.003, -0.002], [0.004, -0.006], [-0.006, 0.006]])
      for (const p of [cabin, deck]) {
        const h = p.raycast({ origin: [x + a, 3, Z(s + b)], direction: [0, -1, 0] })
        if (h) return h.point[1]
      }
    throw new Error("roof没量到 " + x + " " + s)
  }
  const lining = sheet("headliner", {
    lines: [0, 0.1, 0.2, 0.3, 0.4, 0.47, 0.52].map((x) =>
      steps(1.03, 1.772, 14).map((s) => [x, top(x, s) - 0.011 - 0.012 * Math.max(0, (x - 0.4) / 0.12), Z(s)]),
    ),
    fit: 0.002,
    both: true,
    face: "bottom",
    thick: 0.002,
    mat: m.headliner,
    float: true,
  })
  const wall = plate("rear bulkhead", {
    outline: [
      [-0.62, 0.12], [0.62, 0.12], [0.62, 0.8], [0.56, 1.0], [0.42, 1.064], [-0.42, 1.064], [-0.56, 1.0], [-0.62, 0.8],
    ].map((p) => ({ at: p, round: 0.03 })),
    depth: 0.02,
    round: 0.002,
    holes: [[[-0.4, 0.86], [0.4, 0.86], [0.36, 1.035], [-0.36, 1.035]]],
    ...o,
  })
    .look(m.alcantara)
    .pin([0, 0, Z(1.865)], { by: [0, 0, 0] })
  const pane = box("bulkhead glass", { size: [0.8, 0.185, 0.004], round: 0 })
    .center([0, 0.948, Z(1.867)], o)
    .look(m.glass)
  const fire = both((_, k) =>
    plate("front bulkhead", {
      outline: [[0, 0.12], [k * 0.56, 0.12], [k * 0.56, 0.62], [0, 0.72]],
      depth: 0.012,
      round: 0,
      ...o,
    })
      .look(m.carpet)
      .pin([0, 0, Z(0.28)], { by: [0, 0, 0] }),
  )
  const tunnel = loft("center tunnel", {
    sections: [[0.3, 0.33], [0.7, 0.34], [0.95, 0.33], [1.2, 0.31], [1.5, 0.31], [1.84, 0.33]].map(([s, h]) => ({
      at: [0, 0.11, Z(s)],
      facing: [0, 0, -1],
      section: [[-0.115, 0], [0.115, 0], [0.106, h - 0.11], [-0.106, h - 0.11]].map((p, i) => ({ at: p, round: i > 1 ? 0.03 : 0.002 })),
    })),
    up: [0, 1, 0],
    curve: true,
    mat: m.leather,
    ...o,
  })
  const root = spline(rootLine)
  const cowl = sheet("cowl panel", {
    lines: [0, 0.3, 0.6, 0.85, 1].map((t) =>
      steps(-0.64, 0.64, 26).map((x) => {
        const a = Math.min(0.62, Math.abs(x))
        const s0 = root(a)
        const s1 = 0.21 + 0.55 * a * a
        const s = s0 - 0.012 + (s1 - s0 + 0.012) * t

        return [x, Math.min(top(Math.max(0.004, a), Math.max(s0 + 0.006, s)) - 0.016 - 0.018 * t, 0.786), Z(s)]
      }),
    ),
    fit: 0.003,
    face: "top",
    thick: 0.002,
    mat: m.black,
    float: true,
  })
  const dam = sheet("cowl filler", {
    lines: [0, 0.5, 1].map((t) =>
      steps(-0.62, 0.62, 40).map((x) => {
        const a = Math.min(0.62, Math.abs(x))
        const s = root(a) + 0.009
        const h = top(Math.max(0.004, a), s)

        return [x, h - 0.0025 + (Math.min(h - 0.024, 0.78) - h + 0.0025) * t, Z(s)]
      }),
    ),
    fit: 0.002,
    face: "back",
    thick: 0.0015,
    mat: m.black,
    float: true,
  })

  const pillar = both((_, k) =>
    tube("A pillar lining", {
      path: [[0.66, 0.6], [0.63, 0.7], [0.585, 0.82], [0.545, 0.93], [0.51, 1.04]].map(([x, s]) => [k * x, top(x, s) - 0.034, Z(s)]),
      section: [[-0.034, -0.016], [0.034, -0.016], [0.03, 0.014], [-0.03, 0.014]],
      up: [0, 1, 0],
      mat: m.alcantara,
      ...o,
    }),
  )
  const header = tube("windshield header", {
    path: steps(-0.5, 0.5, 12).map((x) => [x, top(x, 1.045) - 0.03, Z(1.045)]),
    section: [[-0.035, -0.012], [0.035, -0.012], [0.035, 0.012], [-0.035, 0.012]],
    up: [0, 1, 0],
    mat: m.alcantara,
    ...o,
  })
  const at = (i) => [LOOP[i][0], LOOP[i][1]]
  const near = LOOP.map(([s, y], i) => [Math.hypot(s - 1.69, y - 0.6), i]).sort((a, b) => a[0] - b[0])[0][1]

  const lock = both((_, k) => {
    const [s, y] = at(near)
    const n = inward[near]

    return group(
      "striker",
      [
        box("striker base", { size: [0.032, 0.066, 0.005], round: 0.002 }).look(m.satin),
        ...[-0.024, 0.024].map((q) =>
          cyl("striker screw", { radius: 0.0055, height: 0.003, segs: 24, round: 0.001 })
            .lay("front")
            .center([0, 0.033 + q, 0.0035], o)
            .look(m.steel),
        ),
        tube("striker loop", {
          path: [[0, 0.047, 0.001], [0, 0.047, 0.006], [0, 0.043, 0.0095], [0, 0.023, 0.0095], [0, 0.019, 0.006], [0, 0.019, 0.001]],
          radius: 0.0036,
          curve: false,
          mat: m.steel,
          ...o,
        }),
      ],
      o,
    ).pin([k * (X(s, y) - 0.088), y + n[1] * 0.0185, Z(s + n[0] * 0.0185)], {
      by: [0, 0.033, 0],
      lean: { back: Math.atan2(n[1], -n[0]) * 57.3 },
      ...o,
    })
  })
  return group(
    "tub",
    [frame, lip, seal, floor, sill, tread, post, foot, inner, rear, lining, wall, pane, fire, tunnel, cowl, dam, pillar, header, lock],
    o,
  )
}
