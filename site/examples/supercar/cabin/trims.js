import { both, box, cosd, group, loft, plate, rod, sind, slab, tube, words } from "livwerk"
import { Z, steps } from "@livwerk/bodywork/body/skins"
import { DRIVE, FLOOR } from "./layout.js"

const o = { float: true, through: true }
export const trims = (m, cabin) => {
  const top = (x, s) => cabin.raycast({ origin: [Math.max(0.004, Math.abs(x)) * (Math.sign(x) || 1), 3, Z(s)], direction: [0, -1, 0] }).point[1]
  const rug = (k) => {
    const l = [[0.135, 0.47], [0.535, 0.47], [0.555, 0.56], [0.555, 0.92], [0.5, 0.965], [0.16, 0.965], [0.128, 0.93]]
    const pts = l
      .flatMap((p, i) => {
        const a = l[(i + 6) % 7]
        const b = l[(i + 1) % 7]
        const to = (q) => {
          const d = Math.hypot(q[0] - p[0], q[1] - p[1])
          const r = Math.min(0.03, d * 0.45)

          return [p[0] + ((q[0] - p[0]) * r) / d, p[1] + ((q[1] - p[1]) * r) / d]
        }
        const A = to(a)
        const B = to(b)

        return steps(0, 1, 4).map((t) => A.map((v, j) => v * (1 - t) ** 2 + 2 * p[j] * t * (1 - t) + B[j] * t * t))
      })
      .map(([x, s]) => [k * x, Z(s)])

    return group(
      k > 0 ? "left mat" : "right mat",
      [
        slab("floor mat", { outline: pts, depth: 0.009, round: 0.002, mat: m.velour, ...o }).shift({ up: FLOOR + 0.001 }),
        tube("mat edging", {
          path: pts.map(([x, z]) => [x, FLOOR + 0.0085, z]),
          section: Array.from({ length: 8 }, (_, i) => [0.0042 * cosd(i * 45), 0.0042 * sind(i * 45)]),
          loop: true,
          curve: false,
          mat: m.stitch,
          ...o,
        }),
        box("mat plaque", { size: [0.075, 0.003, 0.026], round: 0.001 })
          .look(m.satin)
          .center([k * 0.34, FLOOR + 0.0105, Z(0.9)], o),
        words("mat script", { text: "TRACK C", size: 0.013, depth: 0.0012 })
          .look(m.stitch)
          .mirror()
          .lay("front")
          .center([k * 0.34, FLOOR + 0.0125, Z(0.9)], o),
      ],
      o,
    )
  }
  const visor = (k) => {
    const s0 = 1.075
    const x0 = 0.3
    const y0 = top(k * x0, s0) - 0.034
    const pts = [[-0.15, 0], [0.15, 0], [0.14, 0.125], [-0.14, 0.125]]

    return group(
      k > 0 ? "left visor" : "right visor",
      [
        slab("sun visor", { outline: pts.map(([x, d]) => ({ at: [k * x0 + x, Z(s0 + d)], round: 0.02 })), depth: 0.012, round: 0.004, mat: m.headliner, ...o }).shift({ up: y0 }),
        rod("visor rod", { radius: 0.0045, height: 0.32 }) .lay("left") .center([k * x0, y0 + 0.006, Z(s0 - 0.004)], o) .look(m.black),
      ],
      o,
    )
  }
  const y1 = top(0, 1.03) - 0.045
  const mirror = group(
    "cabin mirror",
    [
      loft("cabin mirror shell", {
        sections: [[0.022, 0.72], [0.012, 0.95], [0, 1]].map(([z, k]) => ({
          at: [0, 0, z],
          facing: [0, 0, 1],
          section: [[-0.105, 0.03], [0.105, 0.03], [0.095, -0.028], [-0.095, -0.028]].map(([x, y]) => ({ at: [x * k, y * k], round: 0.016 * k })),
        })),
        up: [0, 1, 0],
        mat: m.black,
        ...o,
      }),
      plate("cabin mirror glass", {
        outline: [[-0.103, 0.0285], [0.103, 0.0285], [0.0935, -0.0265], [-0.0935, -0.0265]].map((p) => ({ at: p, round: 0.0155 })),
        depth: 0.002,
        round: 0.0006,
        mat: m.mirror,
        ...o,
      }).pin([0, 0, -0.0012], { by: [0, 0, 0] }),
      tube("cabin mirror arm", {
        path: [[0, 0.004, 0.018], [0, 0.022, 0.034], [0, 0.05, 0.036]],
        radius: 0.0068,
        mat: m.black,
        ...o,
      }),
    ],
    o,
  ).pin([0, y1 - 0.012, Z(1.045)], { by: [0, 0, 0], spin: DRIVE * -14, lean: { back: 6 }, ...o })

  const light = group(
    "dome",
    [
      box("dome base", { size: [0.15, 0.012, 0.075], round: 0.005 }).look(m.gloss),
      ...[-1, 1].map((k) =>
        box("dome lens", { size: [0.05, 0.004, 0.03], round: 0.0015 })
          .look(m.dome)
          .center([k * 0.038, -0.0015, 0], o),
      ),
    ],
    o,
  ).center([0, top(0, 1.17) - 0.031, Z(1.17)], o)
  const kick = both((_, k) => [
    box("sill trim", { size: [0.075, 0.003, 0.42], round: 0.0012 }) .look(m.satin) .center([k * 0.693, 0.3255, Z(1.02)], o),
    words("sill script", { text: "TRACK C", size: 0.034, depth: 0.0012 }) .look(m.stitch) .mirror() .lay([-k, 0, 0]) .center([k * 0.693, 0.3275, Z(1.02)], o),
    box("sill light", { size: [0.0032, 0.0022, 0.42], round: 0.0006 }) .look(m.ambient) .center([k * 0.647, 0.3258, Z(1.02)], o),
  ])
  const under = both((_, k) =>
    box("footwell light", { size: [0.3, 0.005, 0.02], round: 0.001 })
      .look(m.footlight)
      .center([k * 0.33, 0.546, Z(0.56)], o),
  )
  return [rug(-1), rug(1), visor(-1), visor(1), mirror, light, group("trims", [kick, under], o)]
}
