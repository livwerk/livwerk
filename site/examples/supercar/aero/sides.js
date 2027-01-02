import { both, box, cosd, cyl, group, lathe, loft, sheet, sind, tube } from "livwerk"
import { steps, Z, intakeS } from "@livwerk/bodywork/body/skins"
import { sideX } from "@livwerk/bodywork/shape/section"
import { skirtTop } from "@livwerk/bodywork/shape/profile"
import { honeycomb, slab2 } from "@livwerk/bodywork/body/honeycomb"
import { DRIVE } from "../cabin/layout.js"

const skirt = (m) => {
  const S = steps(0.345, 2.3, 26)
  const kick = (s) => {
    const t = Math.max(0, (s - 1.9) / 0.4)
    return 0.03 * t * t
  }

  const row = (f) =>
    S.map((s) => {
      const x = sideX(s, skirtTop(s) + 0.004)
      const [a, y] = f(s, x)

      return [a, y, Z(s)]
    })
  const bend = (round) => ({ from: 0, to: 1, round })

  const lines = [
    row((s, x) => [x - 0.03, skirtTop(s) + 0.002]),
    { path: row((s, x) => [x + 0.003, skirtTop(s) - 0.003]), fold: bend(0.003) },
    row((s, x) => [x - 0.004, (skirtTop(s) + 0.13) / 2]),
    { path: row((s, x) => [x + 0.004, 0.134 + kick(s)]), fold: bend(0.01) },
    row((s, x) => [(x + 1.0) / 2 + 0.004, 0.127 + kick(s)]),
    { path: row((s) => [1.004, 0.124 + kick(s)]), fold: bend(0.002) },
    { path: row((s) => [1.004, 0.112 + kick(s)]), fold: bend(0.002) },
    row((s) => [0.95, 0.105 + kick(s) * 0.6]),
    row(() => [0.86, 0.102]),
  ]
  return sheet("side skirt", { lines: lines, fit: 0.0012, face: "left", mat: m.carbon, float: true })
}

export const sideKit = (m, car, cabin) => {
  const left = skirt(m)
  const right = left.clone("side skirt right").mirror()
  const blade = both((_, k) =>
    slab2(
      "skirt fence",
      [[2.12, 0.125], { at: [2.3, 0.132], round: 0.006 }, { at: [2.315, 0.225], round: 0.012 }, { at: [2.26, 0.215], round: 0.02 }],
      k * 1.0,
      0.0045,
      { mat: m.carbon, float: true, through: true },
    ),
  )
  const net = both((_, k) => {
    const o = [[intakeS(0.755) - 0.006, 0.755], [2.05, 0.755], [1.83, 0.335], [intakeS(0.335) + 0.004, 0.335]]
    return honeycomb("side intake mesh", { outline: o.map(([s, y]) => [s - 1.35, y]), mat: m.mesh, w: 0.038, h: 0.0215, lean: 0.32, rim: 0.006 }).pin(
      [k * 0.838, 0, 0],
      { by: [0, 0, 0], spin: 90 - k * 6, float: true, through: true },
    )
  })
  const dark = both((_, k) =>
    slab2(
      "intake duct",
      [[1.63, 0.29], [2.1, 0.29], [2.1, 0.8], [1.83, 0.8], [1.785, 0.7], [1.72, 0.54], [1.66, 0.4]],
      k * 0.765,
      0.05,
      { round: 0, mat: m.deep, float: true, through: true },
    ),
  )
  const mirror = (k) => {
    const cx = k * 0.872
    const cy = 0.921
    const dome = (rx, ry, up) => [
      ...steps(0, 180, 16).map((a) => [rx * cosd(a), up * ry * sind(a) ** 0.8]),
      ...steps(-0.8, 0.8, 4).map((q) => [rx * q, -up * 0.0015]),
    ]

    const at = [
      [0.572, 0.012, 0.008], [0.582, 0.036, 0.02], [0.61, 0.064, 0.034], [0.655, 0.085, 0.046], [0.71, 0.097, 0.053], [0.765, 0.1, 0.055],
      [0.79, 0.0985, 0.054],
    ]
    const half = (n, up, h, mat) =>
      loft(n, {
        sections: at.map(([s, rx, ry]) => ({ at: [cx + k * (rx - 0.1) * 0.35, cy + up * 0.0008, Z(s)], section: dome(rx, ry * h * 1.18, up) })),
        curve: true,
        up: [0, 1, 0],
        mat,
        float: true,
        through: true,
      })
    const face = lathe("mirror glass", {
      profile: [
        { radius: 0, height: 0 }, { radius: 0.092, height: 0 }, { radius: 0.092, height: 0.002, round: 0.0006 }, { radius: 0, height: 0.003 },
      ],
      segs: 72,
    })
      .grow([1, 1, 0.44])
      .lay("back")
      .center([cx, cy + 0.008, Z(0.792)], { float: true, through: true })
      .look(m.mirror)
    const foot = car.raycast({ origin: [k * 0.815, 2, Z(0.665)], direction: [0, -1, 0] }).point
    const arm = loft("mirror arm", {
      sections: [
        [foot[0], foot[1] - 0.006, 0.665, 0.02, 0.05], [k * 0.822, 0.838, 0.672, 0.0125, 0.036], [k * 0.834, 0.868, 0.684, 0.011, 0.032],
        [k * 0.852, 0.9, 0.698, 0.02, 0.042],
      ].map(([x, y, s, a, b]) => ({
        at: [x, y, Z(s)],
        section: Array.from({ length: 14 }, (_, i) => [a * cosd((i * 360) / 14), b * sind((i * 360) / 14)]),
        facing: [0, 1, 0],
      })),
      curve: true,
      up: [0, 0, 1],
      mat: m.black,
      float: true,
      through: true,
    })
    return [half("mirror shell", 1, 1, m.orange), half("mirror base", -1, 0.62, m.gloss), face, arm]
  }
  const glassAt = (x, s, up) => {
    const h = cabin.raycast({ origin: [DRIVE * x, 3, Z(s)], direction: [0, -1, 0] })
    return h.point.map((v, i) => v + h.normal[i] * up)
  }
  const wiper = [
    tube("wiper arm", {
      path: [[0.3, 0.226, 0.014], [0.22, 0.212, 0.019], [0.08, 0.222, 0.02], [-0.07, 0.25, 0.016]].map((p) => glassAt(...p)),
      section: [[-0.006, -0.003], [0.006, -0.003], [0.005, 0.003], [-0.005, 0.003]],
      mat: m.black,
      float: true,
      through: true,
    }),
    tube("wiper blade", {
      path: steps(0, 1, 12).map((t) => glassAt(0.17 - 0.5 * t, 0.172 + 0.15 * t, 0.0075)),
      section: [[-0.005, -0.006], [0.005, -0.006], [0.0025, 0.005], [-0.0025, 0.005]],
      mat: m.black,
      float: true,
      through: true,
    }),
    cyl("wiper shaft", { radius: 0.013, height: 0.024, round: 0.003 })
      .center(glassAt(0.3, 0.226, 0.01), { float: true, through: true })
      .look(m.black),
    cyl("wiper cap", { radius: 0.0085, height: 0.03, segs: 6, round: 0.001 })
      .center(glassAt(0.3, 0.226, 0.012), { float: true, through: true })
      .look(m.steel),
    box("wiper clip", { size: [0.045, 0.011, 0.016], round: 0.003 })
      .center(glassAt(-0.07, 0.247, 0.013), { spin: 14, float: true, through: true })
      .look(m.black),
  ]
  const blades = group("wiper", wiper, { float: true, through: true })
  const kit = group("side kit", [left, right, blade, net, dark], { float: true, through: true })

  return { kit, wiper: blades, mirrors: { L: mirror(1), R: mirror(-1) } }
}
